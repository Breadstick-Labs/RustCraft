//! Translate egui events into continuous movement and one-shot actions.
//! Local simulation and network play consume the same action queue.
use web_time::{Duration, Instant};

mod actions;
use super::gamepad;
use crate::preferences::{Binding, Preferences};
pub(super) use actions::Actions;
use eframe::egui::{self, Key};
use glam::Vec2;
use rustcraft_survival::{
    encounter::Ending,
    life::{Command, Explorer, Station, combat, consumable_stack},
    placement,
    progress::Mode,
};
use std::collections::VecDeque;

// Bound outstanding UI gestures and per-draw input bursts independently
// of render rate. Keep an emergency release available on overload.
const GESTURES: usize = 16;
const STROKE: Duration = Duration::from_millis(500);
const SWING: Duration = Duration::from_millis(300);

pub(super) fn locked(explorer: &Explorer) -> bool {
    explorer.journey.ending == Ending::Reading
        || explorer.vitals.health == 0
        || !matches!(explorer.station, Station::Closed)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EditIntent {
    Mine,
    Use,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SlotPress {
    edge: usize,
    pub slot: u8,
    pub intent: EditIntent,
    pub sneak: Option<bool>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum UseGesture {
    Ordinary,
    Meal,
    Weapon,
    Offhand,
    OffhandMeal,
}

#[derive(Default)]
struct Hotbar {
    selection: Option<usize>,
    start: usize,
    earlier: Vec<SlotPress>,
}

#[derive(Default)]
pub(super) struct FrameInput {
    pub walk: Vec2,
    pub walk_tap: Vec2,
    pub jump: bool,
    // Draws may come and go between ticks. A suppressed frame
    // (menu, chat, pause or sleep) clears any unsent tap.
    pub jump_press: Option<bool>,
    // A lectern or book can consume Use before the next simulation tick.
    pub use_press: bool,
    pub look: egui::Vec2,
    pub slot: Option<usize>,
    pub edit: Option<EditIntent>,
    // Only allocated when a click precedes a different action, stance or slot.
    pub earlier: Vec<SlotPress>,
    pub before_motion: usize,
    pub before_jump: usize,
    // Only distinct releases followed by fresh presses of the same button.
    pub extra_clicks: usize,
    pub mine_restart: bool,
    pub mine_ended: bool,
}

#[derive(Default)]
pub(super) struct PlayInput {
    pub pad: gamepad::Frame,
    pub command: Option<Command>,
    held: u64,
    modifiers: [bool; 3],
    #[cfg(not(target_arch = "wasm32"))]
    physical_keys: Vec<(Key, Key)>,
    #[cfg(any(target_arch = "wasm32", test))]
    pub touch: Vec<(Binding, bool)>,
    weapon_pressed: bool,
    inventory: VecDeque<Command>,
    pub mine_held: bool,
    pub last_dig: Option<([i32; 3], u64)>,
    swing: Option<Instant>,
    pub descend: bool,
    dismount_pending: bool,
    pub sprint: bool,
    // Use takes the stance of its press. Releases and movement stay live.
    use_edges: VecDeque<(Command, Option<bool>)>,
    ordinary_press: Option<bool>,
    repeat_placement: bool,
    brushing: bool,
    emptying_bundle: bool,
    pub(super) scoping: bool,
    meal_buttons: u8,
    wheel_remainder: f32,
    placement: RepeatPlacement,
    forward_tap: Option<Instant>,
    double_running: bool,
    last_jump: Option<Instant>,
}

pub(super) fn lost_focus(input: &egui::InputState) -> bool {
    !input.focused || input.events.contains(&egui::Event::WindowFocused(false))
}

pub(super) fn just_pressed(input: &egui::InputState, key: Key) -> bool {
    input.events.iter().any(|event| {
        matches!(event,
        egui::Event::Key { key: k, pressed: true, repeat: false, .. } if *k == key)
    })
}

impl PlayInput {
    /// Changing owners ends all gameplay gestures. Remember what the UI
    /// held until release, including controls pressed while the UI was open.
    pub fn suspend(&mut self, input: &egui::InputState) {
        self.reset_pointer();
        self.suspend_actions(input);
        if matches!(
            self.command,
            Some(
                Command::Attack
                    | Command::PickBlock
                    | Command::Toss
                    | Command::SwapHands
                    | Command::ToggleFlight
            )
        ) {
            self.command = None;
        }
    }

    fn interrupt_gesture(&mut self) {
        if self.weapon_pressed
            || self.meal_buttons != 0
            || matches!(self.use_edges.front(), Some((Command::ReleaseWeapon, _)))
        {
            self.command = Some(Command::CancelWeapon);
        } else if matches!(self.use_edges.front(), Some((Command::EndMeal, _))) {
            // A release can arrive a draw before a blur or a device change.
            self.command = Some(Command::EndMeal);
        }
    }

    pub fn handoff(&mut self, input: &egui::InputState) {
        self.interrupt_gesture();
        self.suspend(input);
    }

    fn reset_pointer(&mut self) {
        self.weapon_pressed = false;
        self.forward_tap = None;
        self.last_jump = None;
        self.double_running = false;
        self.wheel_remainder = 0.;
        self.descend = false;
        self.dismount_pending = false;
        self.sprint = false;
        #[cfg(any(target_arch = "wasm32", test))]
        self.touch.clear();
        self.meal_buttons = 0;
        self.repeat_placement = false;
        self.brushing = false;
        self.emptying_bundle = false;
        self.scoping = false;
        self.use_edges.clear();
        self.placement = Default::default();
        self.ordinary_press = None;
        self.mine_held = false;
        self.swing = None;
        self.last_dig = None;
    }

    pub fn swing_progress(&self) -> f32 {
        self.swing.map_or(1., |start| {
            let duration = if self.brushing { STROKE } else { SWING };
            (start.elapsed().as_secs_f32() / duration.as_secs_f32()).min(1.)
        })
    }

    /// Keep the arc moving over the targeted face, including the delay between
    /// blocks and Creative hits, which never accumulate fracture progress.
    pub fn continue_swing(&mut self) {
        if self.mine_held && self.swing_progress() >= 1. {
            self.swing = Some(Instant::now());
        }
    }

    pub fn reset_commands(&mut self) {
        self.command = None;
        self.inventory.clear();
        self.use_edges.clear();
    }

    pub fn begin_chat(&mut self, actor: &Explorer) {
        self.cancel_use();
        // CancelWeapon is also a wake-up request. Typing in bed must not
        // interrupt sleep or turn a stale gesture into a new command.
        if actor.interaction.resting() {
            self.command = None;
        }
    }

    pub fn cancel_use(&mut self) {
        self.reset_pointer();
        self.inventory.clear();
        self.use_edges.clear();
        self.command = Some(Command::CancelWeapon);
    }

    pub(super) fn repeating_use(&self) -> bool {
        self.brushing || self.emptying_bundle
    }

    /// Preserve press/release order when several input frames fit into one tick.
    pub(super) fn next_action(&mut self) -> (Option<Command>, bool) {
        let mut descend = self.descend;
        let command = self
            .inventory
            .pop_front()
            .or_else(|| self.command.take())
            .or_else(|| {
                let (command, sneak) = self.use_edges.pop_front()?;
                descend = sneak.unwrap_or(descend);
                Some(command)
            })
            .or_else(|| {
                descend = self.ordinary_press.take()?;
                Some(Command::Use)
            })
            .or_else(|| std::mem::take(&mut self.dismount_pending).then_some(Command::Dismount))
            .or_else(|| std::mem::take(&mut self.repeat_placement).then_some(Command::RepeatUse))
            // Sample held items once per simulation tick, even when a slow
            // rendering frame spans multiple ticks. The host validates aim.
            .or(self.repeating_use().then_some(Command::RepeatUse));
        (command, descend)
    }

    #[cfg(test)]
    pub(super) fn next_command(&mut self) -> Option<Command> {
        self.next_action().0
    }

    pub(super) fn inventory_pending(&self) -> bool {
        !self.inventory.is_empty()
    }

    pub(super) fn discard_gestures(&mut self, still_open: bool) {
        let close = still_open
            && self
                .inventory
                .iter()
                .any(|cmd| matches!(cmd, Command::Close));
        self.reset_commands();
        if close {
            self.inventory_action(Command::Close);
        }
    }

    // Do not reinterpret an unguarded gesture against an older window.
    pub(super) fn needs_inventory_ack(&self) -> bool {
        self.inventory.front().is_some_and(|cmd| {
            !matches!(
                cmd,
                Command::PackClick { .. } | Command::Close | Command::Inventory
            )
        })
    }

    pub fn inventory_action(&mut self, cmd: Command) {
        // A quick click-click or click-close sequence can straddle a single
        // world tick. Preserve its order on both local and remote hosts.
        if self.inventory.len() < GESTURES
            || matches!(cmd, Command::Close)
                && !matches!(self.inventory.back(), Some(Command::Close))
        {
            self.inventory.push_back(cmd);
        }
    }

    fn update_sprint(&mut self, actions: &Actions) {
        if actions.pressed(Binding::Forward) {
            let now = Instant::now();
            self.double_running = self
                .forward_tap
                .is_some_and(|prev| now.duration_since(prev) < Duration::from_millis(300));
            self.forward_tap = Some(now);
        }
        if !actions.held(Binding::Forward) {
            self.double_running = false;
        }
        self.sprint = self.double_running
            || actions.held(Binding::Sprint)
            || actions.pressed(Binding::Sprint);
    }

    pub fn opening_inventory(&self) -> bool {
        self.inventory
            .iter()
            .any(|c| matches!(c, Command::Inventory))
    }

    #[cfg(test)]
    pub(super) fn sample(
        &mut self,
        input: &egui::InputState,
        prefs: &Preferences,
        explorer: &mut Explorer,
        slot: usize,
    ) -> FrameInput {
        let actions = self.actions(input, prefs);
        self.sample_actions(input, &actions, explorer, slot)
    }
    pub fn sample_actions(
        &mut self,
        input: &egui::InputState,
        actions: &Actions,
        explorer: &mut Explorer,
        slot: usize,
    ) -> FrameInput {
        // An inventory request may wait several draws for a survival tick.
        let interrupted = lost_focus(input);
        if locked(explorer) || interrupted || self.opening_inventory() {
            if interrupted {
                self.interrupt_gesture();
            }
            self.suspend(input);
            return FrameInput::default();
        }
        let sneak =
            self.pad.sneak || actions.held(Binding::Sneak) || actions.pressed(Binding::Sneak);
        if matches!(
            explorer.mount,
            Some(
                rustcraft_survival::life::Ride::Craft(_)
                    | rustcraft_survival::life::Ride::Pig(_)
                    | rustcraft_survival::life::Ride::Cushion(_)
            )
        ) {
            // A quick tap can end before the next simulation step. Preserve
            // earlier use edges and never send a second command for a hold.
            self.dismount_pending |= self.pad.dismount || (sneak && !self.descend);
        } else {
            self.dismount_pending = false;
        }
        self.descend = sneak;
        self.update_sprint(actions);
        self.sprint |= self.pad.sprint;
        let held = |binding| i32::from(actions.held(binding));
        let walk = self.pad.walk
            + Vec2::new(
                (held(Binding::Right) - held(Binding::Left)) as f32,
                (held(Binding::Forward) - held(Binding::Back)) as f32,
            );
        #[cfg(target_arch = "wasm32")]
        let look = crate::web::mouse_motion();
        #[cfg(not(target_arch = "wasm32"))]
        let look = input
            .events
            .iter()
            .filter_map(|event| match event {
                egui::Event::MouseMoved(delta) => Some(*delta),
                _ => None,
            })
            .fold(egui::Vec2::ZERO, |a, b| a + b);

        // Look applies this frame, including a complete wheel tap.
        let down = |binding| i32::from(actions.held(binding) || actions.pressed(binding));
        let look = look
            + egui::vec2(
                (down(Binding::LookRight) - down(Binding::LookLeft)) as f32,
                (down(Binding::LookDown) - down(Binding::LookUp)) as f32,
            ) * (700. * input.unstable_dt.min(0.1));
        if explorer.interaction.resting() {
            // Wake the sleeper once, without replaying the gesture in the world.
            let end_meal = matches!(self.use_edges.front(), Some((Command::EndMeal, _)));
            self.suspend(input);
            if end_meal {
                self.use_edges.push_back((Command::EndMeal, None));
            }
            if self.pad.hit(gamepad::LT) || actions.pressed(Binding::Use) {
                self.command.get_or_insert(Command::Use);
            } else if self.pad.hit(gamepad::A | gamepad::RT)
                || self.pad.walk != Vec2::ZERO
                || actions.pressed(Binding::Attack)
                || [
                    Binding::Forward,
                    Binding::Back,
                    Binding::Left,
                    Binding::Right,
                    Binding::Jump,
                ]
                .into_iter()
                .any(|key| actions.pressed(key))
            {
                self.command.get_or_insert(Command::CancelWeapon);
            }
            return FrameInput::default();
        }

        // A press and release within one draw belong to one session tick.
        // Keep the tap separate so it cannot become held input during a stall.
        let walk_tap = if walk == Vec2::ZERO {
            let tap = |binding| i32::from(actions.pressed(binding));
            Vec2::new(
                (tap(Binding::Right) - tap(Binding::Left)) as f32,
                (tap(Binding::Forward) - tap(Binding::Back)) as f32,
            )
        } else {
            Vec2::ZERO
        };
        let jump_press = self.pad.hit(gamepad::A) || actions.pressed(Binding::Jump);
        let Hotbar {
            selection,
            start: mut first_use,
            mut earlier,
        } = self.hotbar(actions, slot, explorer);
        self.action_keys(actions, jump_press, explorer);
        let selected = selection.unwrap_or(slot);
        // Only the presses after the last slot change belong to this
        // stack. A frame can pass through a meal and end on a tool.
        if selected != slot || first_use != 0 {
            // The server can still own a held meal during a cooldown or while
            // an acknowledgement is in flight. Even a quick round trip must end it.
            let end_meal = explorer.interaction.eating()
                || self.meal_buttons != 0
                || matches!(self.use_edges.front(), Some((Command::EndMeal, _)));
            let end_hold = self.scoping || explorer.using_spyglass(slot) || self.emptying_bundle;
            self.use_edges.clear();
            self.meal_buttons = 0;
            self.weapon_pressed = false;
            self.repeat_placement = false;
            self.brushing = false;
            self.emptying_bundle = false;
            self.scoping = false;
            if end_hold && selected == slot && self.command.is_none() {
                // A scroll away and back in one draw never changes the host's slot.
                self.command = Some(Command::CancelWeapon);
            } else if end_meal && self.command.is_none() {
                // The host may have started an offhand draw instead of a
                // meal. Scrolling away and back must never fire that draw.
                let weapon = explorer
                    .gear
                    .offhand
                    .is_some_and(|s| combat::holdable(s.id));
                self.command = Some(if weapon {
                    Command::CancelWeapon
                } else {
                    Command::EndMeal
                });
            }
            // A previous frame may have queued Use between simulation ticks.
            // Only a fresh press may use the newly selected stack.
            self.ordinary_press = None;
            self.placement = Default::default();
        }
        #[cfg(target_arch = "wasm32")]
        let cancelled = crate::web::touch_cancel_use();
        #[cfg(not(target_arch = "wasm32"))]
        let cancelled = false;
        if !cancelled && self.ordinary_use(explorer, selected, true) {
            let last = actions.last_click_run(first_use);
            if last != first_use {
                self.keep_clicks(actions, first_use..last, explorer, selected, &mut earlier);
                first_use = last;
            }
        }
        if cancelled {
            earlier.retain(|press| press.intent != EditIntent::Use);
        }
        if !earlier.is_empty() {
            self.swing = Some(Instant::now());
            self.mine_held |= earlier.iter().any(|press| press.intent == EditIntent::Mine);
        }
        let mining = self.mine_held;
        let edit = self.pointer_edit(actions, explorer, selected, cancelled, first_use);
        if edit.is_some() {
            earlier.truncate(GESTURES - 1);
        }
        // The first new press after a release must interrupt the previous
        // swing even if both events arrived between consecutive draws.
        let mine_restart = mining
            && (self.pad.hit(gamepad::RT)
                || actions
                    .edges
                    .iter()
                    .find(|(a, _)| *a == Binding::Attack)
                    .is_some_and(|&(_, pressed)| !pressed));
        let mine_ended = !self.pad.held(gamepad::RT) && !actions.held(Binding::Attack);
        // Meals, weapons, special uses and the controller already have
        // dedicated edge handling. Preserve rapid ordinary mouse/key clicks
        // in the same camera sample, without replaying a hold as a press.
        let extra_clicks = match edit {
            Some(EditIntent::Mine) => actions.more_clicks(EditIntent::Mine, first_use),
            Some(EditIntent::Use) if self.ordinary_press.is_some() && self.use_edges.is_empty() => {
                actions.more_clicks(EditIntent::Use, first_use)
            }
            _ => 0,
        };
        let extra_clicks = extra_clicks.min(GESTURES.saturating_sub(1 + earlier.len()));
        // Only count presses that survived cancellation, hotbar changes
        // and the per-draw limit. Both buttons share a bounded sample.
        let clicks = earlier.iter().map(|press| press.edge).chain(
            actions
                .clicks(first_use..actions.edges.len())
                .filter(|&(_, intent)| Some(intent) == edit)
                .take(1 + extra_clicks)
                .map(|(index, _)| index),
        );
        let (before_motion, before_jump) = actions.order(clicks, &self.pad);
        FrameInput {
            before_motion,
            before_jump,
            extra_clicks,
            earlier,
            mine_restart,
            mine_ended,
            walk,
            walk_tap,
            jump: self.pad.held(gamepad::A) || actions.held(Binding::Jump),
            jump_press: Some(jump_press),
            use_press: actions.edges[first_use..].contains(&(Binding::Use, true)),
            look,
            slot: selection,
            edit,
        }
    }

    fn double_jump(&mut self) -> bool {
        #[cfg(target_arch = "wasm32")]
        if let Some(pair) = crate::web::touch_jump_pair() {
            self.last_jump = None;
            return pair;
        }
        let now = Instant::now();
        let pair = self
            .last_jump
            .is_some_and(|prev| now.duration_since(prev) < Duration::from_millis(320));
        self.last_jump = (!pair).then_some(now);
        pair
    }

    fn action_keys(&mut self, actions: &Actions, jump_press: bool, explorer: &mut Explorer) {
        if jump_press {
            if explorer.mount.is_some() {
                self.last_jump = None;
            } else if self.double_jump() && explorer.mode == Mode::Creative {
                self.command = Some(Command::ToggleFlight);
            }
        }
        if actions.pressed(Binding::SwapHands) {
            self.use_edges.clear();
            self.weapon_pressed = false;
            self.meal_buttons = 0;
            self.brushing = false;
            self.emptying_bundle = false;
            self.scoping = false;
            self.ordinary_press = None;
            self.repeat_placement = false;
            self.placement = Default::default();
            self.command = Some(Command::SwapHands);
            return;
        }
        if self.pad.hit(gamepad::B) || actions.pressed(Binding::Drop) {
            self.command = Some(Command::Toss);
        }
        if self.pad.hit(gamepad::LEFT) || actions.pressed(Binding::Pick) {
            self.command = Some(Command::PickBlock);
        }
    }

    fn hotbar(&self, actions: &Actions, slot: usize, explorer: &Explorer) -> Hotbar {
        // Resolve wheel steps and numbered slots together. An intermediate
        // switch ends a hold even if the last edge returns to the same slot.
        let mut selected = (slot as i32 + i32::from(self.pad.slot_delta())).rem_euclid(9) as usize;
        let mut explicit = false;
        let mut bar = Hotbar::default();
        for (i, &(action, pressed)) in actions.edges.iter().enumerate() {
            if !pressed {
                continue;
            }
            let next = match action {
                Binding::Previous => (selected + 8) % 9,
                Binding::Next => (selected + 1) % 9,
                _ => {
                    let Some(number) = Binding::SLOTS.iter().position(|&key| key == action) else {
                        continue;
                    };
                    explicit = true;
                    number
                }
            };
            if selected != next {
                // A complete click on an earlier stack must not vanish or
                // borrow the tool selected later in the same event batch.
                self.keep_clicks(actions, bar.start..i, explorer, selected, &mut bar.earlier);
                selected = next;
                bar.start = i + 1;
            }
        }
        bar.selection = (explicit || selected != slot).then_some(selected);
        bar
    }

    fn keep_clicks(
        &self,
        actions: &Actions,
        range: std::ops::Range<usize>,
        explorer: &Explorer,
        slot: usize,
        earlier: &mut Vec<SlotPress>,
    ) {
        let continuing = range.start == 0;
        for (index, intent) in actions.clicks(range) {
            if earlier.len() == GESTURES {
                break;
            }
            if intent == EditIntent::Use && !self.ordinary_use(explorer, slot, continuing) {
                continue;
            }
            earlier.push(SlotPress {
                edge: index,
                slot: slot as u8,
                intent,
                sneak: (intent == EditIntent::Use && explorer.mount.is_none() && !explorer.flying)
                    .then(|| self.pad.sneak || actions.use_sneak(index)),
            });
        }
    }

    #[cfg(any(target_arch = "wasm32", test))]
    pub(super) fn touch_meal_label(explorer: &Explorer, slot: usize) -> &'static str {
        if locked(explorer) || explorer.interaction.resting() {
            return "";
        }
        match [explorer.pack.items.belt[slot], explorer.gear.offhand]
            .into_iter()
            .flatten()
            .find(|s| consumable_stack(*s))
        {
            Some(s) if super::activity::is_drink(s.id) => "Drink",
            Some(_) => "Eat",
            None => "",
        }
    }

    // This direct action stays available if a keyboard binding claims F.
    #[cfg(any(target_arch = "wasm32", test))]
    pub(super) fn touch_meal(&mut self, explorer: &Explorer, slot: usize, pressed: bool) {
        if !pressed || !Self::touch_meal_label(explorer, slot).is_empty() {
            // Preserve the order of Use, direct meals and slot changes.
            self.touch.push((Binding::Eat, pressed));
        }
    }

    fn queue_use(&mut self, edge: (Command, Option<bool>)) {
        if self.use_edges.len() < GESTURES {
            self.use_edges.push_back(edge);
        } else if self.use_edges.len() == GESTURES {
            self.use_edges.push_back((Command::CancelWeapon, None));
        }
    }

    fn meal_edge(&mut self, pressed: bool, button: u8, start: Command, sneak: Option<bool>) {
        if pressed {
            if self.meal_buttons == 0 {
                self.queue_use((start, sneak));
            }
            self.meal_buttons |= button;
        } else if self.meal_buttons & button != 0 {
            self.meal_buttons &= !button;
            if self.meal_buttons == 0 {
                self.queue_use((Command::EndMeal, None));
            }
        }
    }

    fn weapon_edge(&mut self, pressed: bool, sneak: Option<bool>) {
        if self.weapon_pressed != pressed {
            self.weapon_pressed = pressed;
            let command = if pressed {
                Command::Use
            } else {
                Command::ReleaseWeapon
            };
            self.queue_use((command, sneak));
        }
    }

    fn use_gesture(&self, explorer: &Explorer, slot: usize, continuing: bool) -> UseGesture {
        let held = explorer.pack.items.belt[slot];
        // A pickup can fill the slot between press and release. Finish a
        // held gesture through the path that began it.
        let weapon = continuing && self.weapon_pressed;
        if continuing && self.meal_buttons != 0 || !weapon && held.is_some_and(consumable_stack) {
            UseGesture::Meal
        } else if held.is_some_and(|stack| combat::holdable(stack.id) || stack.is_bundle()) {
            UseGesture::Weapon
        } else if !weapon && explorer.gear.offhand.is_some_and(consumable_stack) {
            UseGesture::OffhandMeal
        } else if explorer.gear.offhand.is_some_and(|s| {
            combat::holdable(s.id) || s.is_bundle() && explorer.targeting_stack(slot) == Some(s)
        }) {
            // The host decides which hand took the press.
            UseGesture::Offhand
        } else if weapon {
            UseGesture::Weapon
        } else {
            UseGesture::Ordinary
        }
    }

    fn ordinary_use(&self, explorer: &Explorer, slot: usize, continuing: bool) -> bool {
        // Slot changes cancel held gestures, writing and continuous brushing.
        self.use_gesture(explorer, slot, continuing) == UseGesture::Ordinary
            && !explorer.pack.items.belt[slot].is_some_and(|s| matches!(s.id, 386 | 679 | 845))
    }

    fn pointer_edit(
        &mut self,
        actions: &Actions,
        explorer: &Explorer,
        slot: usize,
        cancelled: bool,
        first_use: usize,
    ) -> Option<EditIntent> {
        // Direct Eat is independent of the main weapon's Use gesture.
        let gesture = if !self.weapon_pressed
            && explorer.gear.offhand.is_some_and(consumable_stack)
            && actions.edges[first_use..].contains(&(Binding::Eat, true))
        {
            UseGesture::Meal
        } else {
            self.use_gesture(explorer, slot, true)
        };
        let meal = matches!(gesture, UseGesture::Meal | UseGesture::OffhandMeal);
        let weapon = matches!(gesture, UseGesture::Offhand | UseGesture::Weapon);
        if cancelled {
            self.meal_buttons = 0;
            self.repeat_placement = false;
            self.brushing = false;
            self.emptying_bundle = false;
            self.scoping = false;
            self.ordinary_press = None;
            self.placement = Default::default();
            self.use_edges.clear();
            if (meal || weapon) && !explorer.interaction.resting() {
                self.use_edges.push_back((Command::CancelWeapon, None));
            }
        }
        if meal {
            if self.pad.hit(gamepad::LT) {
                // A fresh press while LT owns the meal implies an intervening release.
                self.meal_edge(false, 8, Command::Use, None);
                self.meal_edge(true, 8, Command::Use, Some(self.descend));
            }
            if self.pad.released & gamepad::LT != 0 {
                self.meal_edge(false, 8, Command::Use, None);
            }
            // A click that begins and ends between ticks must still release.
            // Direct eating works even over a station or pet.
            // Holding two physical controls describes one use. Repeating a
            // press cannot restart the timer, or feed a second animal.
            for (i, &(a, pressed)) in actions.edges.iter().enumerate().skip(first_use) {
                let touch = i >= actions.touch_start;
                match a {
                    Binding::Use => {
                        let sneak = self.pad.sneak || actions.use_sneak(i);
                        self.meal_edge(
                            pressed,
                            if touch { 16 } else { 1 },
                            Command::Use,
                            Some(sneak),
                        )
                    }
                    Binding::Eat => {
                        self.meal_edge(pressed, if touch { 4 } else { 2 }, Command::Eat, None)
                    }
                    _ => {}
                }
            }
        } else {
            self.meal_buttons = 0;
        }
        if !weapon || cancelled {
            self.weapon_pressed = false;
        }
        if weapon {
            for (i, &(a, pressed)) in actions.edges.iter().enumerate().skip(first_use) {
                if a == Binding::Use {
                    let sneak = pressed.then(|| self.pad.sneak || actions.use_sneak(i));
                    self.weapon_edge(pressed, sneak);
                }
            }
            if self.pad.hit(gamepad::LT) {
                self.weapon_edge(true, Some(self.descend));
            }
            if self.pad.released & gamepad::LT != 0 {
                self.weapon_edge(false, None);
            }
        }

        let now = Instant::now();
        // A press inside a menu cannot arm mining when the menu closes.
        let mine = self.pad.hit(gamepad::RT)
            || actions.edges[first_use..].contains(&(Binding::Attack, true));
        if mine {
            self.command = Some(Command::Attack);
        }
        self.mine_held =
            mine || self.mine_held && (self.pad.held(gamepad::RT) || actions.held(Binding::Attack));
        let use_edge = actions.edges[first_use..]
            .iter()
            .position(|&e| e == (Binding::Use, true));
        // Keep the meal's single Use/release pair. If hunger gives the
        // offhand priority, also start its held action.
        let target = explorer.targeting_stack(slot);
        let fallback = gesture == UseGesture::Meal && target != explorer.pack.items.belt[slot];
        let fresh = self.pad.hit(gamepad::LT) || use_edge.is_some();
        let pressed = !self.mine_held
            && (fallback
                || matches!(
                    gesture,
                    UseGesture::Ordinary | UseGesture::Offhand | UseGesture::OffhandMeal
                ))
            && fresh;
        // A main-hand scope uses the held press/release queue. Only the
        // server knows if a chest or a creature claimed that press first.
        let scope = target.is_some_and(|s| s.id == combat::SPYGLASS);
        self.scoping = !cancelled
            && !self.mine_held
            && !explorer.interaction.resting()
            && (scope && fresh || self.scoping && (scope || explorer.using_spyglass(slot)))
            && (self.pad.held(gamepad::LT) || actions.held(Binding::Use));
        let using_stack = explorer.targeting_for_use(slot, !pressed);
        // Reuse the held press/release queue. The host arms repeats only
        // after a successful withdrawal and verifies each replacement ticket.
        self.emptying_bundle = !cancelled
            && !self.mine_held
            && !explorer.interaction.resting()
            && (fresh || self.emptying_bundle)
            && explorer
                .targeting_for_use(slot, !fresh)
                .is_some_and(|s| s.is_bundle() && s.meta != 0)
            && (self.pad.held(gamepad::LT) || actions.held(Binding::Use));
        let brush = using_stack.is_some_and(|s| s.id == 679);
        self.brushing = brush
            && !cancelled
            && !self.mine_held
            && !explorer.interaction.resting()
            && (pressed || self.brushing)
            && (self.pad.held(gamepad::LT) || actions.held(Binding::Use));
        let repeatable =
            !explorer.interaction.resting() && using_stack.and_then(placement::block).is_some();
        let repeat = self.placement.repeat(
            now,
            slot,
            pressed,
            repeatable
                && !self.mine_held
                && (self.pad.held(gamepad::LT) || actions.held(Binding::Use)),
        );
        let using = pressed || repeat;
        if using
            || mine && self.swing_progress() >= 0.5
            || self.brushing && self.swing.is_none_or(|t| t.elapsed() >= STROKE)
        {
            self.swing = Some(now);
        }
        if pressed && gesture == UseGesture::Ordinary {
            self.ordinary_press = Some(use_edge.map_or(self.descend, |i| {
                self.pad.sneak || actions.use_sneak(first_use + i)
            }));
        }
        self.repeat_placement =
            self.ordinary_press.is_none() && !pressed && (self.repeat_placement || repeat);
        if using && !brush {
            Some(EditIntent::Use)
        } else if self.mine_held {
            Some(EditIntent::Mine)
        } else {
            None
        }
    }
}

#[derive(Default)]
struct RepeatPlacement(Option<(usize, Instant)>);
impl RepeatPlacement {
    fn repeat(&mut self, now: Instant, slot: usize, pressed: bool, held: bool) -> bool {
        if !held {
            self.0 = None;
            return false;
        }
        if pressed {
            self.0 = Some((slot, now));
            return false;
        }
        let Some((original, last)) = self.0 else {
            return false;
        };
        if original != slot {
            self.0 = None;
            return false;
        }
        if now.duration_since(last) < Duration::from_millis(200) {
            return false;
        }
        self.0 = Some((slot, now));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    mod interactions;
    mod modal;
    mod slots;

    fn sample(events: Vec<egui::Event>, explorer: &mut Explorer) -> (PlayInput, FrameInput) {
        let mut input = PlayInput::default();
        let ctx = egui::Context::default();
        ctx.begin_pass(egui::RawInput {
            events,
            ..Default::default()
        });
        let frame = ctx.input(|i| input.sample(i, &Preferences::default(), explorer, 0));
        let _ = ctx.end_pass();
        (input, frame)
    }

    fn secondary(pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos: egui::Pos2::ZERO,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    fn f_key(pressed: bool) -> egui::Event {
        egui::Event::Key {
            key: Key::F,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Default::default(),
        }
    }

    #[test]
    fn touch_distinguishes_drinks_from_food_and_empty_bottles() {
        let mut explorer = Explorer::default();
        explorer.vitals.food = 20;
        for (id, label) in [
            (620, "Drink"),
            (335, "Drink"),
            (373, "Drink"),
            (260, "Eat"),
            (374, ""),
        ] {
            explorer.pack.items.belt[0] = Some(rustcraft_survival::Stack::one(id));
            assert_eq!(PlayInput::touch_meal_label(&explorer, 0), label);
        }
    }

    #[test]
    fn one_hold_survives_overlapping_food_buttons_and_ends_on_last_release() {
        let mut explorer = Explorer::default();
        explorer.pack.items.belt[0] = Some(rustcraft_survival::Stack::one(366));
        for (press, expected_key) in [
            (vec![secondary(true), f_key(true)], false),
            (vec![f_key(true), secondary(true)], true),
        ] {
            let mut events = press;
            events.extend([
                secondary(false),
                secondary(false),
                f_key(false),
                f_key(false),
            ]);
            let (mut input, _) = sample(events, &mut explorer);
            let first = input.next_command();
            assert!(matches!(
                (first, expected_key),
                (Some(Command::Eat), true) | (Some(Command::Use), false)
            ));
            assert!(matches!(input.next_command(), Some(Command::EndMeal)));
            assert!(input.next_command().is_none());
        }
    }

    #[test]
    fn chat_or_pause_drops_unsampled_meals_and_releases_flight_controls() {
        let mut explorer = Explorer::default();
        explorer.pack.items.belt[0] = Some(rustcraft_survival::Stack::one(366));
        let (mut input, _) = sample(vec![secondary(true)], &mut explorer);
        input.sprint = true;
        input.descend = true;
        input.cancel_use();
        assert!(!input.sprint && !input.descend);
        assert_eq!(input.meal_buttons, 0);
        assert!(matches!(input.next_command(), Some(Command::CancelWeapon)));
        assert!(input.next_command().is_none());
    }

    #[test]
    fn a_held_block_cannot_repeat_use_in_a_bed() {
        let mut explorer = Explorer::default();
        explorer.pack.items.belt[0] = Some(rustcraft_survival::Stack::one(4));
        explorer.interaction.activity = rustcraft_survival::life::Activity::Resting {
            head: [0, 1, 2],
            foot: [0, 1, 3],
            started: 1,
            health: 20,
            day: 0,
        };
        let (mut input, _) = sample(vec![secondary(true)], &mut explorer);
        assert!(matches!(input.next_command(), Some(Command::Use)));
        assert!(input.placement.0.is_none());
        assert!(input.next_command().is_none());
    }

    #[test]
    fn keyboard_flight_consumes_pairs_and_resets_between_screens() {
        let mut input = PlayInput::default();
        assert!(!input.double_jump());
        assert!(input.double_jump());
        assert!(!input.double_jump());
        input.reset_pointer();
        assert!(!input.double_jump());
        input.last_jump = Some(Instant::now() - Duration::from_secs(1));
        assert!(!input.double_jump());
        assert!(input.double_jump());
    }

    #[test]
    fn mounted_jump_is_never_the_first_or_second_tap_of_creative_flight() {
        let mut input = PlayInput::default();
        let mut explorer = Explorer::default();
        explorer.mode = Mode::Creative;
        explorer.mount = Some(rustcraft_survival::life::Ride::Horse(3));
        let ctx = egui::Context::default();
        input.last_jump = Some(Instant::now());
        for _ in 0..2 {
            let events = [true, false]
                .map(|pressed| egui::Event::Key {
                    key: Key::Space,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                })
                .into();
            ctx.begin_pass(egui::RawInput {
                events,
                ..Default::default()
            });
            let frame = ctx.input(|i| input.sample(i, &Preferences::default(), &mut explorer, 0));
            let _ = ctx.end_pass();
            let mut controls = rustcraft_net::InputBuffer::default();
            let held = rustcraft_net::Input {
                jump: frame.jump,
                ..Default::default()
            };
            controls.push(frame.tap(held).expect("mounted jump press"));
            controls.push(held);
            assert!(controls.sample().jump);
            assert!(!controls.sample().jump);
            assert!(input.next_command().is_none());
            assert!(input.last_jump.is_none());
        }
    }

    #[test]
    fn a_rebound_sneak_tap_dismounts_once_after_queued_use() {
        let mut input = PlayInput::default();
        let mut actor = Explorer::default();
        let prefs = serde_json::from_str(r#"{"bindings":{"sneak":"Z"}}"#).unwrap();
        let ctx = egui::Context::default();
        for mount in [
            rustcraft_survival::life::Ride::Craft(5),
            rustcraft_survival::life::Ride::Pig(6),
        ] {
            actor.mount = Some(mount);
            for events in [
                vec![secondary(true), secondary(false)],
                [true, false]
                    .map(|pressed| egui::Event::Key {
                        key: Key::Z,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    })
                    .into(),
                vec![],
            ] {
                ctx.begin_pass(egui::RawInput {
                    events,
                    ..Default::default()
                });
                ctx.input(|i| input.sample(i, &prefs, &mut actor, 0));
                let _ = ctx.end_pass();
            }
            assert!(matches!(input.next_command(), Some(Command::Use)));
            assert!(matches!(input.next_command(), Some(Command::Dismount)));
            assert!(input.next_command().is_none());
        }
    }

    #[test]
    fn quick_taps_survive_until_one_authoritative_tick() {
        let events = [Key::W, Key::Space]
            .into_iter()
            .flat_map(|key| {
                [true, false].map(|pressed| egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                })
            })
            .collect();
        let (_, frame) = sample(events, &mut Explorer::default());
        assert_eq!((frame.walk, frame.jump), (Vec2::ZERO, false));
        let mut inputs = rustcraft_net::InputBuffer::default();
        let held = rustcraft_net::Input::default();
        inputs.push(frame.tap(held).unwrap());
        inputs.push(held);
        let first = inputs.sample();
        assert_eq!((first.movement, first.jump), ([0, 1], true));
        let idle = inputs.sample();
        assert_eq!((idle.movement, idle.jump), ([0, 0], false));
        inputs.push(rustcraft_net::Input {
            movement: [1, 0],
            jump: true,
            ..Default::default()
        });
        let next = inputs.sample();
        assert_eq!((next.movement, next.jump), ([1, 0], true));
    }

    #[test]
    fn book_shortcuts_only_receive_use_on_the_selected_slot() {
        let mut explorer = Explorer::default();
        explorer.pack.items.belt[0] = Some(rustcraft_survival::Stack::one(585));
        explorer.pack.items.belt[1] = Some(rustcraft_survival::Stack::one(386));
        let switch = egui::Event::Key {
            key: Key::Num2,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let (_, before) = sample(vec![secondary(true), switch.clone()], &mut explorer);
        assert!(!before.use_press);
        let (_, after) = sample(vec![switch, secondary(true)], &mut explorer);
        assert!(after.use_press);
    }

    #[test]
    fn an_offhand_spyglass_yields_to_main_hand_placement_and_weapon_use() {
        let mut explorer = Explorer::default();
        explorer.gear.offhand = Some(rustcraft_survival::Stack::one(840));
        for (item, scopes) in [
            (None, true),
            (Some(264), true),
            (Some(1), false),
            (Some(837), false),
            (Some(261), false),
        ] {
            explorer.pack.items.belt[0] = item.map(rustcraft_survival::Stack::one);
            let (input, _) = sample(vec![secondary(true)], &mut explorer);
            assert_eq!(input.scoping, scopes, "{item:?}");
        }
    }

    #[test]
    fn offhand_zoom_and_placement_start_only_when_the_main_food_yields_use() {
        use rustcraft_survival::Stack;
        for (mode, food, main, yields) in [
            (Mode::Survival, 20, 297, true),
            (Mode::Survival, 19, 297, false),
            (Mode::Creative, 20, 297, false),
            (Mode::Survival, 20, 322, false), // golden apple
            (Mode::Survival, 20, 585, false), // plantable carrot
        ] {
            for left in [840, 4] {
                let mut explorer = Explorer::default();
                explorer.mode = mode;
                explorer.vitals.food = food;
                explorer.pack.items.belt[0] = Some(Stack::one(main));
                explorer.gear.offhand = Some(Stack::one(left));
                assert_eq!(
                    explorer.targeting_stack(0).unwrap().id,
                    if yields { left } else { main }
                );
                let (mut input, _) = sample(vec![secondary(true)], &mut explorer);
                assert_eq!(input.scoping, yields && left == 840);
                assert_eq!(input.placement.0.is_some(), yields && left == 4);
                assert!(matches!(input.next_command(), Some(Command::Use)));
                assert!(input.next_command().is_none());
            }
        }
    }

    #[test]
    fn moving_a_spyglass_to_the_other_hand_requires_a_new_use_press() {
        use rustcraft_survival::{
            Stack,
            life::{Aim, Life},
        };
        let mut world = rustcraft_voxel::World::new(33);
        let mut life = Life::default();
        let mut explorer = Explorer::default();
        let mut input = PlayInput::default();
        let ctx = egui::Context::default();
        let aim = Aim {
            feet: [0.5, 116., 0.5],
            direction: [0., 0., -1.],
            slot: 0,
            hit: None,
            can_place: false,
        };
        explorer.pack.items.belt[0] = Some(Stack::one(840));
        let swap = |pressed| egui::Event::Key {
            key: Key::X,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let mut step = |events| {
            ctx.begin_pass(egui::RawInput {
                events,
                ..Default::default()
            });
            ctx.input(|i| input.sample(i, &Preferences::default(), &mut explorer, 0));
            let _ = ctx.end_pass();
            let command = input.next_command();
            life.act(&mut world, &mut explorer, aim, false, command);
            (input.scoping, command, explorer.gear.offhand)
        };
        for offhand in [Some(Stack::one(840)), None] {
            assert!(step(vec![secondary(true)]).0);
            assert!(step(vec![]).0);
            let (zoomed, command, held) = step(vec![swap(true)]);
            assert!(matches!(command, Some(Command::SwapHands)));
            assert_eq!(held, offhand);
            assert!(!zoomed);
            assert!(!step(vec![swap(false)]).0);
            assert!(!step(vec![]).0);
            assert!(!step(vec![secondary(false)]).0);
        }
    }

    #[test]
    fn spyglass_requires_a_fresh_use_and_cancels_on_release_or_slot_change() {
        let mut explorer = Explorer::default();
        let mut input = PlayInput::default();
        let ctx = egui::Context::default();
        let mut step = |id, events| {
            explorer.pack.items.belt[0] = Some(rustcraft_survival::Stack::one(id));
            ctx.begin_pass(egui::RawInput {
                events,
                ..Default::default()
            });
            ctx.input(|i| input.sample(i, &Preferences::default(), &mut explorer, 0));
            let _ = ctx.end_pass();
            input.scoping
        };
        assert!(!step(840, vec![]));
        assert!(step(840, vec![secondary(true)]));
        assert!(step(840, vec![]));
        assert!(!step(840, vec![secondary(false)]));
        assert!(step(840, vec![secondary(true)]));
        assert!(!step(841, vec![]));
        assert!(!step(840, vec![]));
        assert!(!step(840, vec![secondary(false)]));
    }

    #[test]
    fn hotbar_change_uses_the_new_item_and_preserves_a_quick_press_and_release() {
        let mut explorer = Explorer::default();
        explorer.pack.items.belt[1] = Some(rustcraft_survival::Stack::one(261));
        let switch = egui::Event::Key {
            key: Key::Num2,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let (mut input, frame) = sample(
            vec![switch, secondary(true), secondary(false)],
            &mut explorer,
        );
        assert_eq!(frame.slot, Some(1));
        assert_eq!(frame.edit, None);
        assert!(matches!(input.next_command(), Some(Command::Use)));
        assert!(matches!(input.next_command(), Some(Command::ReleaseWeapon)));
        assert!(input.next_command().is_none());
    }

    #[test]
    fn offhand_spear_release_survives_a_pickup_into_the_selected_slot() {
        for (before, after, meal) in [
            (None, Some(260), false),
            (None, Some(297), false),
            (Some(260), None, true),
        ] {
            let mut explorer = Explorer::default();
            explorer.gear.offhand = Some(rustcraft_survival::Stack::one(536));
            let mut input = PlayInput::default();
            let ctx = egui::Context::default();
            for (item, pressed) in [(before, true), (after, false)] {
                explorer.pack.items.belt[0] = item.map(rustcraft_survival::Stack::one);
                ctx.begin_pass(egui::RawInput {
                    events: vec![secondary(pressed)],
                    ..Default::default()
                });
                ctx.input(|i| input.sample(i, &Preferences::default(), &mut explorer, 0));
                let _ = ctx.end_pass();
                match (pressed, meal) {
                    (true, _) => assert!(matches!(input.next_command(), Some(Command::Use))),
                    (false, true) => {
                        assert!(matches!(input.next_command(), Some(Command::EndMeal)))
                    }
                    _ => assert!(matches!(input.next_command(), Some(Command::ReleaseWeapon))),
                }
                assert!(input.next_command().is_none());
            }
        }
    }

    #[test]
    fn offhand_spear_keeps_one_use_and_release_with_a_block_or_empty_slot() {
        for main in [None, Some(rustcraft_survival::Stack::one(4))] {
            let mut explorer = Explorer::default();
            explorer.gear.offhand = Some(rustcraft_survival::Stack::one(536));
            explorer.pack.items.belt[0] = main;
            let (mut input, _) = sample(vec![secondary(true), secondary(false)], &mut explorer);
            assert!(matches!(input.next_command(), Some(Command::Use)));
            assert!(matches!(input.next_command(), Some(Command::ReleaseWeapon)));
            assert!(input.next_command().is_none());
            let (input, _) = sample(vec![secondary(true)], &mut explorer);
            assert_eq!(input.placement.0.is_some(), main.is_some());
        }
    }

    #[test]
    fn rapid_uses_in_one_draw_retain_the_ray_and_only_count_real_edges() {
        use rustcraft_net::{Edit, Input};
        let mut explorer = Explorer::default();
        explorer.pack.items.belt[0] = Some(rustcraft_survival::Stack::one(4));
        let (mut input, frame) = sample(
            [true, true, false, true, false]
                .into_iter()
                .map(secondary)
                .collect(),
            &mut explorer,
        );
        let request = Input {
            command: input.next_command(),
            edit: Some(Edit::Place([1, 2, 3])),
            yaw: 1.,
            slot: 2,
            ..Input::default()
        };
        let mut queue = rustcraft_net::InputBuffer::default();
        for click in frame.clicks(request) {
            queue.push_remote(click);
        }
        for _ in 0..2 {
            let sent = queue.sample();
            assert!(matches!(sent.command, Some(Command::Use)));
            assert!(matches!(sent.edit, Some(Edit::Place([1, 2, 3]))));
            assert_eq!((sent.slot, sent.yaw), (2, 1.));
        }
        assert!(queue.sample().command.is_none());
        assert!(input.next_command().is_none());
        let unrelated = Input {
            command: Some(Command::Toss),
            ..request
        };
        assert_eq!(frame.clicks(unrelated).count(), 1);
        let (_, held) = sample(vec![secondary(true)], &mut explorer);
        assert_eq!(held.clicks(request).count(), 1);
    }

    #[test]
    fn attacks_in_one_draw_keep_the_release_between_them() {
        use rustcraft_net::{Edit, Input};
        let events = [true, false, true, false].map(|pressed| egui::Event::PointerButton {
            pos: egui::Pos2::ZERO,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        let (mut input, frame) = sample(events.into(), &mut Explorer::default());
        let mut controls = crate::connection::Controls::default();
        let hit = Input {
            command: input.next_command(),
            edit: Some(Edit::Mine([1, 2, 3])),
            ..Default::default()
        };
        for i in frame.clicks(hit) {
            controls.push_frame(i, Some(false), false);
        }
        controls.push_frame(Input::default(), Some(false), false);
        let now = Instant::now();
        for attack in [true, false, true, false] {
            let sent = controls.sample(now, now).unwrap().input;
            assert_eq!(matches!(sent.command, Some(Command::Attack)), attack);
            assert_eq!(sent.edit.is_some(), attack);
        }
        assert!(!controls.urgent());
    }

    #[test]
    fn consecutive_draws_retain_mining_releases_under_backpressure() {
        use rustcraft_net::{Edit, Input};
        for (first, second) in [
            (&[true][..], &[false, true, false][..]),
            (&[true, false][..], &[true, false][..]),
        ] {
            let mut controls = crate::connection::Controls::default();
            let mut input = PlayInput::default();
            let mut actor = Explorer::default();
            let ctx = egui::Context::default();
            for (i, edges) in [first, second].into_iter().enumerate() {
                let mut events: Vec<_> = edges
                    .iter()
                    .map(|&pressed| egui::Event::PointerButton {
                        pos: egui::Pos2::ZERO,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    })
                    .collect();
                if i == 0 {
                    events.extend([true, false].map(|pressed| egui::Event::Key {
                        key: Key::W,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    }));
                }
                ctx.begin_pass(egui::RawInput {
                    events,
                    ..Default::default()
                });
                let frame =
                    ctx.input(|state| input.sample(state, &Preferences::default(), &mut actor, 0));
                let _ = ctx.end_pass();
                let hit = Input {
                    command: input.next_command(),
                    edit: frame.edit.map(|_| Edit::Mine([1, 2, 3])),
                    ..Default::default()
                };
                if let Some(tap) = frame.tap(hit) {
                    assert!(tap.edit.is_none());
                    controls.push_frame(tap, frame.jump_press, false);
                }
                for click in frame.clicks(hit) {
                    controls.push_frame(click, frame.jump_press, false);
                }
            }
            let now = Instant::now();
            for (i, attack) in [true, false, true, false].into_iter().enumerate() {
                let sent = controls
                    .sample(now, now + rustcraft_net::TICK_DURATION)
                    .unwrap()
                    .input;
                assert_eq!(matches!(sent.command, Some(Command::Attack)), attack);
                assert_eq!(sent.edit.is_some(), attack);
                assert_eq!(sent.movement, if i == 0 { [0, 1] } else { [0, 0] });
            }
            assert!(!controls.urgent());
        }
    }

    #[test]
    fn held_actions_have_one_safe_release_at_queue_capacity() {
        let mut input = PlayInput::default();
        for _ in 0..GESTURES * 4 {
            input.weapon_edge(true, None);
            input.weapon_edge(false, None);
        }
        assert_eq!(input.use_edges.len(), GESTURES + 1);
        assert!(matches!(
            input.use_edges.back(),
            Some((Command::CancelWeapon, None))
        ));
    }

    #[test]
    fn block_placement_arms_repeat_and_capture_clears_pending_use() {
        let mut explorer = Explorer::default();
        explorer.pack.items.belt[0] = Some(rustcraft_survival::Stack::one(4));
        let (mut input, frame) = sample(vec![secondary(true)], &mut explorer);
        assert_eq!(frame.edit, Some(EditIntent::Use));
        assert!(input.placement.0.is_some());
        assert_eq!(input.ordinary_press, Some(false));
        input.reset_pointer();
        assert!(input.next_command().is_none());
        assert!(input.placement.0.is_none());
        assert!(input.swing.is_none());
    }

    #[test]
    fn one_shot_actions_take_priority_without_losing_use_edges_or_use() {
        let mut input = PlayInput {
            command: Some(Command::PickBlock),
            use_edges: VecDeque::from([(Command::Use, None), (Command::ReleaseWeapon, None)]),
            ordinary_press: Some(false),
            ..PlayInput::default()
        };
        assert!(matches!(input.next_command(), Some(Command::PickBlock)));
        assert!(matches!(input.next_command(), Some(Command::Use)));
        assert!(matches!(input.next_command(), Some(Command::ReleaseWeapon)));
        assert!(matches!(input.next_command(), Some(Command::Use)));
        assert!(input.next_command().is_none());
    }

    #[test]
    fn inventory_clicks_stay_in_order_when_closed_between_ticks() {
        let mut input = PlayInput::default();
        input.inventory_action(Command::CreativePick(12, false));
        input.inventory_action(Command::Click(rustcraft_survival::Slot::Belt(3), false));
        input.inventory_action(Command::Close);
        assert!(matches!(
            input.next_command(),
            Some(Command::CreativePick(12, false))
        ));
        assert!(matches!(
            input.next_command(),
            Some(Command::Click(rustcraft_survival::Slot::Belt(3), false))
        ));
        assert!(matches!(input.next_command(), Some(Command::Close)));
        assert!(input.next_command().is_none());
    }

    #[test]
    fn changing_slot_before_the_next_tick_discards_pending_use() {
        let mut explorer = Explorer::default();
        explorer.pack.items.belt[0] = Some(rustcraft_survival::Stack::one(4));
        explorer.pack.items.belt[1] = Some(rustcraft_survival::Stack::one(5));
        let (mut input, _) = sample(vec![secondary(true)], &mut explorer);
        let ctx = egui::Context::default();
        ctx.begin_pass(egui::RawInput {
            events: vec![egui::Event::Key {
                key: Key::Num2,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            }],
            ..Default::default()
        });
        let frame = ctx.input(|i| input.sample(i, &Preferences::default(), &mut explorer, 0));
        let _ = ctx.end_pass();
        assert_eq!(frame.slot, Some(1));
        assert!(input.next_command().is_none());
    }

    #[test]
    fn opening_a_station_cancels_continuous_input_and_keeps_the_close_action() {
        let mut input = PlayInput {
            command: Some(Command::Close),
            ordinary_press: Some(false),
            mine_held: true,
            use_edges: VecDeque::from([(Command::Use, None)]),
            wheel_remainder: 0.7,
            placement: RepeatPlacement(Some((0, Instant::now()))),
            ..PlayInput::default()
        };
        let mut explorer = Explorer::default();
        explorer.station = Station::Pack;
        let frame = input.sample(
            &Default::default(),
            &Preferences::default(),
            &mut explorer,
            0,
        );
        assert_eq!(frame.walk, Vec2::ZERO);
        assert!(!frame.jump && frame.edit.is_none());
        assert!(!input.mine_held && input.placement.0.is_none());
        assert_eq!(input.wheel_remainder, 0.);
        assert!(matches!(input.next_command(), Some(Command::Close)));
        assert!(input.next_command().is_none());
    }

    #[test]
    fn placement_is_edge_armed_and_does_not_burst_after_stall() {
        let mut r = RepeatPlacement::default();
        let t = Instant::now();
        let at = |ms| t + Duration::from_millis(ms);
        assert!(!r.repeat(t, 2, false, true));
        assert!(!r.repeat(t, 2, true, true));
        assert!(!r.repeat(at(199), 2, false, true));
        assert!(r.repeat(at(200), 2, false, true));
        assert!(r.repeat(at(900), 2, false, true));
        assert!(!r.repeat(at(901), 2, false, true));
        assert!(!r.repeat(at(1200), 3, false, true));
        assert!(!r.repeat(at(1500), 2, false, true));
    }
    #[test]
    fn wheel_steps_once_per_notch_and_accumulates_small_movements() {
        use egui::MouseWheelUnit::{Line, Page, Point};
        let mut input = PlayInput::default();
        let wheel = |unit, y| egui::Event::MouseWheel {
            unit,
            delta: egui::vec2(0., y),
            modifiers: egui::Modifiers::NONE,
        };
        let mut scroll = |slot, events| {
            let ctx = egui::Context::default();
            ctx.begin_pass(egui::RawInput {
                events,
                focused: true,
                ..Default::default()
            });
            ctx.input(|i| {
                let actions = input.actions(i, &Preferences::default());
                input.hotbar(&actions, slot, &Explorer::default()).selection
            })
        };
        for event in [
            wheel(Point, -100.),
            wheel(Point, -120.),
            wheel(Line, -3.),
            wheel(Page, -1.),
        ] {
            assert_eq!(scroll(8, vec![event]), Some(0));
        }
        assert_eq!(
            scroll(0, vec![wheel(Point, 120.), wheel(Line, 3.)]),
            Some(7)
        );
        // A fast series of presses can arrive in one frame. The last
        // explicit selection wins and clears any partial trackpad step.
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        assert_eq!(
            scroll(
                8,
                vec![
                    wheel(Point, -30.),
                    key(Key::Num1),
                    key(Key::Num2),
                    key(Key::Num3)
                ]
            ),
            Some(2)
        );
        assert_eq!(scroll(2, vec![wheel(Point, -10.)]), None);
        // A number key discards earlier fractions, but subsequent trackpad
        // movement still contributes to the next whole step.
        assert_eq!(scroll(2, vec![key(Key::Num1), wheel(Point, -30.)]), Some(0));
        assert_eq!(scroll(0, vec![wheel(Point, -10.)]), Some(1));
        assert_eq!(scroll(1, vec![key(Key::Num3), wheel(Line, -1.)]), Some(3));
        assert_eq!(scroll(2, vec![]), None);
        assert_eq!(scroll(0, vec![wheel(Point, 30.)]), None);
        assert_eq!(scroll(0, vec![wheel(Point, -30.)]), None);
        assert_eq!(scroll(0, vec![wheel(Point, -10.)]), Some(1));
        assert_eq!(scroll(0, vec![wheel(Line, 0.9), wheel(Line, 3.)]), Some(8));
        assert_eq!(scroll(8, vec![wheel(Line, 0.2)]), None);
        assert_eq!(
            scroll(8, vec![wheel(Point, f32::NAN), wheel(Point, -100.)]),
            Some(0)
        );
    }
}
