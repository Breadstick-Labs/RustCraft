//! Route graphical input through the normal queue, block picker, actor
//! clock and interaction handler. A rendered frame is not a simulation tick.
use super::*;
use rustcraft_survival::{
    ITEMS, Stack,
    life::{Aim, Body, Creature, Feedback, Life, MEAL_TICKS, consumable},
};
use rustcraft_voxel::{Block, World, player::Player};

struct Session {
    input: PlayInput,
    ctx: egui::Context,
    world: World,
    life: Life,
    explorer: Explorer,
    player: Player,
}

impl Session {
    fn with_stack(id: u16, count: u8) -> Self {
        let mut world = World::new(7);
        for x in -3..=3 {
            for z in -5..=2 {
                world.set(x, 115, z, Block::Stone);
                for y in 116..120 {
                    world.set(x, y, z, Block::Air);
                }
            }
        }
        let mut explorer = Explorer::default();
        explorer.pack.items.belt[0] = Some(Stack {
            count,
            ..Stack::one(id)
        });
        explorer.vitals.food = 0;
        explorer.vitals.saturation = 0.;
        let mut life = Life::default();
        life.rules.spawn_animals = false;
        life.rules.spawn_monsters = false;
        let mut player = Player::new(7);
        player.feet = [0.5, 116., 0.5];
        player.yaw = 0.;
        player.pitch = -0.55;
        Self {
            input: PlayInput::default(),
            ctx: Default::default(),
            world,
            life,
            explorer,
            player,
        }
    }

    fn frame(&mut self, events: Vec<egui::Event>) {
        self.ctx.begin_pass(egui::RawInput {
            events,
            ..Default::default()
        });
        let result = self.ctx.input(|i| {
            self.input.sample(
                i,
                &Preferences::default(),
                &mut self.explorer,
                self.player.slot,
            )
        });
        let _ = self.ctx.end_pass();
        if let Some(slot) = result.slot {
            self.player.slot = slot;
        }
    }

    fn tick(&mut self) {
        let p = &self.player;
        self.life
            .tick_players(&mut self.world, [(&self.explorer, p)]);
        self.life
            .tick_actor(&mut self.world, &mut self.explorer, p.feet, false);
        let command = self.input.next_command();
        let held = self
            .explorer
            .targeting_for_use(p.slot, matches!(command, Some(Command::RepeatUse)));
        let target = placement::target(&mut self.world, p, held);
        let aim = Aim {
            feet: p.feet,
            direction: p.forward().to_array(),
            slot: p.slot,
            hit: target.map(|t| t.hit),
            can_place: target.is_some_and(|t| t.clear_of(p)),
        };
        self.life.act_from(
            &mut self.world,
            &mut self.explorer,
            aim,
            self.input.mine_held,
            command,
            Some(p),
        );
    }
}

#[test]
fn every_food_reaches_a_starving_player_through_mouse_keyboard_and_touch() {
    check_food_input(false);
}

#[test]
fn every_offhand_food_reaches_a_starving_player_through_all_four_controls() {
    check_food_input(true);
}

fn check_food_input(offhand: bool) {
    let foods = [
        (199, 2),
        (260, 4),
        (282, 6),
        (297, 5),
        (319, 3),
        (320, 8),
        (322, 4),
        (335, 0),
        (349, 2),
        (350, 5),
        (357, 2),
        (360, 2),
        (363, 3),
        (364, 8),
        (365, 2),
        (366, 6),
        (367, 4),
        (375, 2),
        (411, 3),
        (412, 5),
        (413, 10),
        (423, 2),
        (424, 6),
        (515, 1),
        (516, 2),
        (517, 6),
        (518, 1),
        (584, 6),
        (585, 3),
        (620, 6),
        (650, 4),
        (656, 1),
        (657, 2),
        (659, 1),
        (660, 5),
        (661, 2),
        (677, 0),
        (682, 6),
        (685, 1),
        (686, 6),
        (701, 4),
        (720, 8),
    ];
    let registered: Vec<_> = ITEMS
        .iter()
        .map(|d| d.id)
        .filter(|&id| consumable(id))
        .collect();
    assert_eq!(registered, foods.map(|(id, _)| id));
    for (id, points) in foods {
        for action in ["mouse", "keyboard", "touch", "gamepad"] {
            let mut s = Session::with_stack(id, 1);
            let main = if matches!(action, "keyboard" | "touch") {
                267
            } else {
                278
            };
            if offhand {
                s.explorer.gear.offhand = s.explorer.pack.items.belt[0].replace(Stack::one(main));
            }
            let serving = |s: &Session| {
                if offhand {
                    assert_eq!(s.explorer.pack.items.belt[0], Some(Stack::one(main)));
                    s.explorer.gear.offhand
                } else {
                    s.explorer.pack.items.belt[0]
                }
            };
            let edge = |s: &mut Session, pressed| match action {
                "touch" => {
                    let label = if matches!(id, 335 | 620 | 677) {
                        "Drink"
                    } else {
                        "Eat"
                    };
                    assert_eq!(PlayInput::touch_meal_label(&s.explorer, 0), label);
                    s.input.touch_meal(&s.explorer, 0, pressed);
                    s.frame(vec![]);
                }
                "gamepad" => {
                    s.input.pad = gamepad::Frame {
                        pressed: if pressed { gamepad::LT } else { 0 },
                        down: if pressed { gamepad::LT } else { 0 },
                        released: if pressed { 0 } else { gamepad::LT },
                        ..Default::default()
                    };
                    s.frame(vec![]);
                    s.input.pad.pressed = 0;
                    s.input.pad.released = 0;
                }
                "keyboard" => s.frame(vec![f_key(pressed)]),
                _ => s.frame(vec![secondary(pressed)]),
            };
            // Direct controls must bypass a station even if Use would take the food.
            if matches!(action, "keyboard" | "touch") {
                s.world.set(0, 116, -2, Block::Dispenser);
                assert_eq!(
                    s.player.target(&mut s.world).unwrap().cell.to_array(),
                    [0, 116, -2]
                );
            }
            edge(&mut s, true);
            let duration = match id {
                620 => 40,
                656 => 16,
                _ => MEAL_TICKS,
            };
            for t in 0..duration {
                for _ in 0..t % 4 {
                    s.frame(vec![]);
                }
                s.tick();
                assert!(
                    s.explorer.interaction.eating(),
                    "item {id} at {t} via {action}"
                );
                assert_eq!(serving(&s), Some(Stack::one(id)));
                assert_eq!(s.explorer.vitals.food, 0);
            }
            edge(&mut s, false);
            s.tick();
            assert!(!s.explorer.interaction.eating());
            assert_eq!(s.explorer.vitals.food, points, "item {id}");
            let container = match id {
                282 | 413 | 682 | 686 => Some(281),
                335 => Some(325),
                620 => Some(374),
                _ => None,
            };
            assert_eq!(serving(&s), container.map(Stack::one));
            assert_eq!(PlayInput::touch_meal_label(&s.explorer, 0), "");
            if id != 335 {
                assert_eq!(s.explorer.journal.used[&id], 1);
            }
            let feedback = match id {
                335 => Feedback::Drank,
                620 | 677 => Feedback::FinishedBottle,
                _ => Feedback::Ate(id, points),
            };
            assert_eq!(s.explorer.interaction.message(s.life.time), Some(feedback));
        }
    }
}

#[test]
fn cancellation_and_a_fresh_direct_hold_between_frames_preserve_only_the_new_gesture() {
    for id in [366, 335, 373] {
        let mut s = Session::with_stack(id, 1);
        s.input.touch_meal(&s.explorer, 0, true);
        s.frame(vec![]);
        s.tick();
        assert!(s.explorer.interaction.eating());
        // The old finger was cancelled. A new finger pressed Eat or Drink
        // before the OS gave the game another chance to paint.
        s.input.touch_meal(&s.explorer, 0, false);
        s.input.touch_meal(&s.explorer, 0, true);
        s.ctx.begin_pass(Default::default());
        s.ctx.input(|input| {
            let a = s.input.actions(input, &Preferences::default());
            s.input.pointer_edit(&a, &s.explorer, 0, true, 0);
        });
        let _ = s.ctx.end_pass();
        s.tick();
        assert!(!s.explorer.interaction.eating());
        for _ in 0..=MEAL_TICKS {
            s.tick();
        }
        let left = s.explorer.pack.items.belt[0].map(|slot| slot.id);
        assert_eq!(
            left,
            match id {
                335 => Some(325),
                373 => Some(374),
                _ => None,
            }
        );
        assert_eq!(s.explorer.journal.used.get(&id), Some(&1));
    }
}

#[test]
fn a_release_pause_or_slot_switch_on_the_last_incomplete_tick_keeps_the_meal() {
    for action in 0..3 {
        let mut s = Session::with_stack(366, 1);
        s.explorer.pack.items.belt[1] = Some(Stack::one(366));
        s.frame(vec![secondary(true)]);
        for _ in 0..MEAL_TICKS - 1 {
            s.tick();
        }
        match action {
            0 => s.frame(vec![secondary(false)]),
            1 => s.input.cancel_use(),
            _ => s.frame(vec![egui::Event::Key {
                key: Key::Num2,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            }]),
        }
        for _ in 0..5 {
            s.tick();
        }
        assert_eq!(s.explorer.vitals.food, 0);
        assert!(!s.explorer.interaction.eating());
        assert!(!s.explorer.journal.used.contains_key(&366));
        assert_eq!(s.explorer.pack.items.belt[..2], [Some(Stack::one(366)); 2]);
    }
}

#[test]
fn a_meal_release_queued_before_blur_or_controller_handoff_reaches_the_host() {
    for handoff in [false, true] {
        let mut s = Session::with_stack(260, 1);
        s.frame(vec![secondary(true)]);
        s.tick();
        s.frame(vec![secondary(false)]);
        if handoff {
            s.ctx.input(|i| s.input.handoff(i));
        } else {
            s.frame(vec![egui::Event::WindowFocused(false)]);
        }
        for _ in 0..=MEAL_TICKS {
            s.tick();
        }
        assert_eq!(s.explorer.pack.items.belt[0], Some(Stack::one(260)));
        assert!(!s.explorer.interaction.eating());
        assert_eq!(s.explorer.vitals.food, 0);
    }
}

#[test]
fn a_touch_tap_then_a_direct_hold_keep_their_order_and_release_independently() {
    let mut s = Session::with_stack(366, 2);
    s.input
        .touch
        .extend([(Binding::Use, true), (Binding::Use, false)]);
    s.input.touch_meal(&s.explorer, 0, true);
    s.frame(vec![]);
    assert!(matches!(s.input.next_command(), Some(Command::Use)));
    assert!(matches!(s.input.next_command(), Some(Command::EndMeal)));
    assert!(matches!(s.input.next_command(), Some(Command::Eat)));
    assert!(s.input.next_command().is_none());

    // A physical key can take over a touchscreen hold without a second start.
    s.frame(vec![f_key(true)]);
    s.input.touch_meal(&s.explorer, 0, false);
    s.frame(vec![]);
    assert!(s.input.next_command().is_none());
    s.frame(vec![f_key(false)]);
    assert!(matches!(s.input.next_command(), Some(Command::EndMeal)));
    assert!(s.input.next_command().is_none());

    // The same applies to the two independent sources of generic Use.
    s.input.touch.push((Binding::Use, true));
    s.frame(vec![]);
    assert!(matches!(s.input.next_command(), Some(Command::Use)));
    s.frame(vec![secondary(true)]);
    s.input.touch.push((Binding::Use, false));
    s.frame(vec![]);
    assert!(s.input.next_command().is_none());
    s.frame(vec![secondary(false)]);
    assert!(matches!(s.input.next_command(), Some(Command::EndMeal)));
    assert!(s.input.next_command().is_none());
}

#[test]
fn a_rebound_use_before_a_slot_change_does_not_hide_the_fresh_meal_after_it() {
    let prefs = serde_json::from_str(r#"{"bindings":{"use":"K","slot_2":"Y"}}"#).unwrap();
    let key = |key, pressed| egui::Event::Key {
        key,
        physical_key: Some(key),
        pressed,
        repeat: false,
        modifiers: Default::default(),
    };
    let wheel = egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0., -1.),
        modifiers: Default::default(),
    };
    for switch in [key(Key::Y, true), wheel] {
        let mut s = Session::with_stack(585, 1);
        s.explorer.pack.items.belt[1] = Some(Stack::one(335));
        s.ctx.begin_pass(egui::RawInput {
            events: vec![key(Key::K, true), switch, key(Key::K, false), f_key(true)],
            ..Default::default()
        });
        let result = s
            .ctx
            .input(|i| s.input.sample(i, &prefs, &mut s.explorer, 0));
        let _ = s.ctx.end_pass();
        assert_eq!(result.slot, Some(1));
        assert!(matches!(s.input.next_command(), Some(Command::Eat)));
        assert!(s.input.next_command().is_none());
        s.player.slot = 1;
        // Reselecting the slot occupied by the drink must not end its hold.
        s.frame(vec![key(Key::Num2, true)]);
        assert!(s.input.next_command().is_none());
        s.frame(vec![f_key(false)]);
        assert!(matches!(s.input.next_command(), Some(Command::EndMeal)));
        assert!(s.input.next_command().is_none());
    }
}

fn quick_slot_round_trip(s: &mut Session) {
    for key in [Key::Num2, Key::Num1] {
        s.frame(vec![egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        }]);
    }
    assert_eq!(s.player.slot, 0);
}

#[test]
fn an_offhand_draw_after_a_refused_meal_fires_on_release_unless_the_slot_changed() {
    for switch in [false, true] {
        let mut s = Session::with_stack(297, 1);
        s.explorer.vitals.food = 20;
        s.explorer.gear.offhand = Some(Stack::one(261));
        s.explorer.pack.items.belt[1] = Some(Stack::one(262));
        s.frame(vec![secondary(true)]);
        for _ in 0..20 {
            s.tick();
        }
        assert!(s.explorer.offhand_view().unwrap().pose.is_some());
        if switch {
            quick_slot_round_trip(&mut s);
            s.tick();
        }
        s.frame(vec![secondary(false)]);
        s.tick();
        assert_eq!(s.explorer.offhand_view().unwrap().pose, None);
        assert_eq!(
            s.explorer.pack.items.belt[1],
            switch.then_some(Stack::one(262))
        );
        assert_eq!(
            s.explorer.gear.offhand.unwrap().damage(),
            u16::from(!switch)
        );
        assert_eq!(s.explorer.pack.items.belt[0], Some(Stack::one(297)));
    }
}

#[test]
fn a_quick_slot_round_trip_during_chorus_cooldown_stops_the_hold() {
    let mut s = Session::with_stack(650, 2);
    s.frame(vec![f_key(true)]);
    for _ in 0..=MEAL_TICKS {
        s.tick();
    }
    assert!(!s.explorer.interaction.eating());
    assert_eq!(s.explorer.journal.used[&650], 1);
    quick_slot_round_trip(&mut s);
    assert!(matches!(s.input.command, Some(Command::EndMeal)));
    for _ in 0..=20 + MEAL_TICKS {
        s.tick();
    }
    assert_eq!(s.explorer.pack.items.belt[0], Some(Stack::one(650)));
    assert_eq!(s.explorer.journal.used[&650], 1);
}

#[test]
fn changing_aim_during_one_hold_cannot_turn_a_harvest_into_a_meal_or_back() {
    for harvest in [false, true] {
        let mut s = Session::with_stack(585, 1);
        let ripe = Block::sweet_berry_bush(3);
        s.world.set(0, 115, -2, Block::Dirt);
        s.world.set(0, 116, -2, ripe);
        s.player.pitch = if harvest { -0.55 } else { 0.8 };
        s.frame(vec![secondary(true)]);
        s.tick();
        assert_eq!(s.explorer.interaction.eating(), !harvest);
        assert_eq!(
            s.world.get(0, 116, -2),
            if harvest {
                Block::sweet_berry_bush(1)
            } else {
                ripe
            }
        );
        s.player.pitch = if harvest { 0.8 } else { -0.55 };
        for _ in 1..MEAL_TICKS {
            s.frame(vec![]);
            s.tick();
        }
        s.frame(vec![secondary(false)]);
        s.tick();
        assert_eq!(s.explorer.vitals.food, if harvest { 0 } else { 3 });
        assert_eq!(
            s.explorer.pack.items.belt[0],
            harvest.then_some(Stack::one(585))
        );
        if !harvest {
            assert_eq!(s.world.get(0, 116, -2), ripe);
        }
    }
}

#[test]
fn a_carrot_goes_to_the_composter_or_the_player_exactly_once() {
    for direct in [false, true] {
        let mut s = Session::with_stack(585, 2);
        s.world.set(0, 116, -2, Block::Composter);
        let press = if direct { f_key(true) } else { secondary(true) };
        s.frame(vec![press]);
        for _ in 0..MEAL_TICKS {
            s.tick();
        }
        let release = if direct {
            f_key(false)
        } else {
            secondary(false)
        };
        s.frame(vec![release]);
        s.tick();
        assert_eq!(s.world.get(0, 116, -2), Block::composter(u8::from(!direct)));
        assert_eq!(s.explorer.vitals.food, if direct { 3 } else { 0 });
        assert_eq!(s.explorer.journal.used[&585], 1);
        assert_eq!(s.explorer.pack.items.belt[0], Some(Stack::one(585)));
        assert!(!s.explorer.interaction.eating());
    }
}

#[test]
fn a_carrot_press_cannot_transfer_to_a_newly_selected_block_or_bow() {
    let key = |key| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    };
    let wheel = egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0., -1.),
        modifiers: Default::default(),
    };
    for next in [4, 261] {
        for (slot, events) in [
            (1, vec![secondary(true), key(Key::Num2)]),
            (2, vec![key(Key::Num2), secondary(true), key(Key::Num3)]),
            (2, vec![wheel.clone(), secondary(true), wheel.clone()]),
        ] {
            let mut s = Session::with_stack(1, 1);
            s.explorer.pack.items.belt[slot - 1] = Some(Stack::one(585));
            s.explorer.pack.items.belt[slot] = Some(Stack::one(next));
            s.frame(events);
            assert_eq!(s.player.slot, slot);
            assert!(s.input.next_command().is_none());
            s.frame(vec![secondary(false)]);
            assert!(s.input.next_command().is_none());
            s.frame(vec![secondary(true)]);
            assert!(matches!(s.input.next_command(), Some(Command::Use)));
        }
    }
}

#[test]
fn click_each_chicken_once_then_wait_for_the_chick() {
    let mut s = Session::with_stack(295, 3);
    for x in [-0.5, 1.5] {
        s.life
            .entity([x, 116., -1.5], Body::Creature(Creature::Chicken), 4);
    }
    for (index, x) in [-0.5, 1.5].into_iter().enumerate() {
        s.player.feet[0] = x;
        s.frame(vec![secondary(true), secondary(false)]);
        s.tick();
        assert_eq!(
            s.explorer.interaction.message(s.life.time),
            Some(Feedback::Fed)
        );
        assert_eq!(
            s.life
                .courting_animals(&s.life.visible(s.player.feet))
                .len(),
            index + 1
        );
        s.frame(vec![]);
        s.tick();
    }
    for _ in 0..60 {
        s.tick();
    }
    assert_eq!(s.explorer.pack.items.belt[0], Some(Stack::one(295)));
    assert_eq!(s.explorer.journal.used[&295], 2);
    assert_eq!(
        s.explorer.interaction.message(s.life.time),
        Some(Feedback::Born)
    );
    assert_eq!(
        s.life
            .entities
            .iter()
            .filter(|e| matches!(e.body, Body::Young(Creature::Chicken)))
            .count(),
        1
    );
    assert!(
        s.life
            .courting_animals(&s.life.visible(s.player.feet))
            .is_empty()
    );
}

#[test]
fn a_space_tap_jumps_from_rest_but_cannot_launch_through_a_web() {
    for cover in [Block::Air, Block::Cobweb] {
        let mut s = Session::with_stack(4, 1);
        s.explorer.vitals.food = 10;
        s.world.set(0, 116, 0, cover);
        let events = [true, false].map(|pressed| egui::Event::Key {
            key: Key::Space,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Default::default(),
        });
        let (_, frame) = sample(events.into(), &mut s.explorer);
        let mut apex = 0.0_f32;
        for step in 1..=60 {
            let (walk, jump) = (
                frame.walk,
                step <= 3 && frame.tap(Default::default()).is_some_and(|i| i.jump),
            );
            s.player.step(&mut s.world, walk, jump, 1. / 60.);
            apex = apex.max(s.player.feet[1] - 116.);
            if step % 3 == 0 {
                s.life
                    .tick_avatar(&mut s.world, &mut s.explorer, &mut s.player, false);
            }
        }
        if cover == Block::Air {
            assert!((1.25..1.5).contains(&apex), "{apex}");
        } else {
            assert!((0.01..0.2).contains(&apex), "{apex}");
        }
        assert!(s.player.grounded());
        assert_eq!(s.explorer.vitals.health, 20);
    }
}

#[test]
fn all_brewed_drinks_finish_at_full_food_and_splash_bottles_leave_on_press() {
    use std::collections::BTreeSet;
    let mut seen = BTreeSet::from([0]);
    let mut pending = vec![0];
    while let Some(source) = pending.pop() {
        for item in ITEMS {
            if let Some(product) = rustcraft_survival::alchemy::mix(source, item.id)
                && seen.insert(product)
            {
                pending.push(product);
            }
        }
    }
    assert_eq!(seen.len(), 73);
    use rustcraft_survival::alchemy::{Delivery, Formula};
    let mut legacy_drinks = 0;
    let mut drinks = 0;
    let current = Formula::all()
        .flat_map(|f| {
            [Delivery::Drink, Delivery::Splash, Delivery::Lingering].map(|form| f.stack(form))
        })
        .filter(|s| s.elixir_item());
    let servings: Vec<_> = seen
        .into_iter()
        .map(|n| Stack {
            meta: u64::from(n),
            ..Stack::one(373)
        })
        .chain(current)
        .collect();
    assert_eq!(servings.len(), 167);
    for bottle in servings {
        let meta = bottle.meta;
        let mut s = Session::with_stack(bottle.id, 1);
        s.explorer.pack.items.belt[0] = Some(bottle);
        s.explorer.vitals.food = 20;
        s.explorer.vitals.saturation = 5.;
        if bottle.id == 580 || meta & 0x4000 != 0 {
            assert_eq!(PlayInput::touch_meal_label(&s.explorer, 0), "");
            s.input.touch_meal(&s.explorer, 0, true);
            assert!(s.input.next_command().is_none());
            s.frame(vec![secondary(true)]);
            s.tick();
            assert!(!s.explorer.interaction.eating());
            assert_eq!(s.explorer.pack.items.belt[0], None);
            let shot = s
                .life
                .entities
                .iter()
                .find(|e| matches!(e.body, Body::Thrown { item: 373, .. }))
                .unwrap();
            let scene = s
                .life
                .elixir_view(shot.at, &s.life.visible(shot.at), &s.explorer, []);
            assert_eq!(scene.projectile(shot.id), Some(bottle));
            continue;
        }
        assert_eq!(PlayInput::touch_meal_label(&s.explorer, 0), "Drink");
        drinks += 1;
        legacy_drinks += usize::from(!bottle.elixir_item());
        for (button, release) in [(secondary as fn(bool) -> _, 31), (f_key, 32)] {
            s.frame(vec![button(true)]);
            for t in 0..release {
                if t > 0 {
                    s.frame(vec![]);
                }
                s.tick();
                assert!(s.explorer.interaction.eating(), "{meta} at {t}");
                assert_eq!(s.explorer.pack.items.belt[0], Some(bottle));
                assert!(s.explorer.gear.effects.is_empty());
            }
            s.frame(vec![button(false)]);
            s.tick();
            assert!(!s.explorer.interaction.eating());
            let done = release == MEAL_TICKS;
            assert_eq!(
                s.explorer.pack.items.belt[0],
                Some(if done { Stack::one(374) } else { bottle })
            );
            assert_eq!(
                s.explorer.interaction.message(s.life.time),
                Some(if done {
                    Feedback::FinishedBottle
                } else {
                    Feedback::Hold
                })
            );
            assert_eq!(
                s.explorer.journal.used.get(&373).copied().unwrap_or(0),
                if done { 1 } else { 0 }
            );
        }
    }
    assert_eq!(legacy_drinks, 34);
    assert_eq!(drinks, 55);
}

#[test]
fn a_held_pointer_fills_once_through_the_cauldron_opening_but_never_through_a_cover() {
    for (item, before, covered, hand, after) in [
        (374, Block::cauldron(1), true, 374, Block::cauldron(1)),
        (374, Block::cauldron(1), false, 373, Block::Cauldron),
        (373, Block::cauldron(2), false, 374, Block::CauldronFull),
        (373, Block::CauldronFull, false, 373, Block::CauldronFull),
        (325, Block::CauldronFull, false, 326, Block::Cauldron),
        (326, Block::cauldron(1), false, 325, Block::CauldronFull),
        (326, Block::cauldron(2), false, 325, Block::CauldronFull),
        (326, Block::CauldronFull, false, 326, Block::CauldronFull),
        (327, Block::cauldron(2), false, 325, Block::LavaCauldron),
        (325, Block::LavaCauldron, true, 325, Block::LavaCauldron),
        (325, Block::LavaCauldron, false, 327, Block::Cauldron),
        (374, Block::LavaCauldron, false, 374, Block::LavaCauldron),
    ] {
        let mut s = Session::with_stack(item, 1);
        s.player.relocate([0.5, 119.82, -1.5]);
        s.player.pitch = -1.54;
        s.world.set(0, 116, -2, before);
        if covered {
            s.world.set(0, 118, -2, Block::Stone);
        }
        s.frame(vec![secondary(true)]);
        for _ in 0..40 {
            s.tick();
            s.frame(vec![]);
        }
        s.frame(vec![secondary(false)]);
        s.tick();
        assert_eq!(
            s.explorer.pack.items.belt[0],
            Some(Stack::one(hand)),
            "{item} {before:?} covered={covered}"
        );
        assert!(!s.explorer.interaction.eating());
        assert_eq!(
            s.world.get(0, 116, -2),
            after,
            "{item} {before:?} covered={covered}"
        );
    }
}

#[test]
fn note_block_takes_one_tune_per_click_and_one_preview_per_primary_press() {
    let primary = |pressed| egui::Event::PointerButton {
        pos: egui::Pos2::ZERO,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    for held in [5, 366] {
        let mut s = Session::with_stack(held, 1);
        s.world.set(0, 116, -2, Block::NoteBlock);
        for events in [
            vec![secondary(true)],
            vec![],
            vec![secondary(false)],
            vec![secondary(true), secondary(false)],
            vec![primary(true)],
            vec![],
            vec![],
            vec![primary(false)],
            vec![primary(true), primary(false)],
        ] {
            s.frame(events);
            s.tick();
        }
        let heard: Vec<_> = s.life.notes.iter().map(|n| (n.tick, n.pitch)).collect();
        assert_eq!(heard, [(1, 1), (4, 2), (5, 2), (9, 2)]);
        assert_eq!(s.explorer.pack.items.belt[0], Some(Stack::one(held)));
        assert!(!s.explorer.interaction.eating());
        assert_eq!(s.world.get(0, 116, -1), Block::Air);
    }
}

#[test]
fn a_bed_over_a_ledge_stays_in_hand_until_placed_then_aim_picks_the_mattress() {
    let mut s = Session::with_stack(355, 1);
    s.player.pitch = -0.78;
    s.life.set_world_time(15500);
    s.world.set(0, 115, -3, Block::Air);
    let press = |s: &mut Session| {
        s.frame(vec![secondary(true), secondary(false)]);
        s.tick();
        s.tick();
        s.explorer.interaction.message(s.life.time)
    };
    assert_eq!(press(&mut s), Some(Feedback::BedSite));
    assert_eq!(s.explorer.pack.items.belt[0], Some(Stack::one(355)));
    assert_eq!(s.world.get(0, 116, -2), Block::Air);
    s.world.set(0, 115, -3, Block::Stone);
    assert_eq!(press(&mut s), None);
    assert_eq!(s.explorer.pack.items.belt[0], None);
    assert_eq!(s.world.get(0, 116, -2), Block::BedFootNorth);
    assert_eq!(s.world.get(0, 116, -3), Block::BedHeadNorth);
    assert_eq!(press(&mut s), Some(Feedback::AimBed));
    assert!(s.explorer.bed.is_none());
    assert!(!s.explorer.interaction.resting());
    s.player.pitch = -0.55;
    assert_eq!(press(&mut s), None);
    assert!(s.explorer.interaction.resting());
    assert_eq!(s.explorer.bed, Some([0, 116, -3]));
}

fn asleep_with_food() -> Session {
    let mut s = Session::with_stack(366, 1);
    s.explorer.vitals.food = 10;
    s.life.set_world_time(15000);
    s.world.set(0, 116, -2, Block::BedFootNorth);
    s.world.set(0, 116, -3, Block::BedHeadNorth);
    s.frame(vec![secondary(true), secondary(false)]);
    s.tick();
    s.tick();
    assert!(s.explorer.interaction.resting());
    s
}

#[test]
fn cancelled_touch_use_with_food_cannot_wake_a_sleeper() {
    let mut s = asleep_with_food();
    assert_eq!(PlayInput::touch_meal_label(&s.explorer, 0), "");
    for sleeping in [true, false] {
        // touch.js removes an unsampled press and sends a release and cancel flag.
        s.ctx.begin_pass(egui::RawInput {
            events: vec![secondary(false)],
            ..Default::default()
        });
        s.ctx.input(|input| {
            let a = s.input.actions(input, &Preferences::default());
            s.input.pointer_edit(&a, &s.explorer, 0, true, 0);
        });
        let _ = s.ctx.end_pass();
        s.tick();
        assert_eq!(s.explorer.interaction.resting(), sleeping);
        assert!(!s.explorer.interaction.eating());
        assert_eq!(s.explorer.pack.items.belt[0], Some(Stack::one(366)));
        if sleeping {
            s.frame(vec![secondary(true), secondary(false)]);
            s.tick();
            s.tick();
            assert!(!s.explorer.interaction.resting());
            s.frame(vec![f_key(true)]);
            s.tick();
            assert!(s.explorer.interaction.eating());
        }
    }
}

#[test]
fn a_move_or_jump_tap_between_samples_wakes_a_sleeper_once() {
    for key in [Key::W, Key::Space] {
        let mut s = asleep_with_food();
        // The harmless release from entering bed with a meal must not eat the tap.
        if key == Key::Space {
            s.input.use_edges.push_back((Command::EndMeal, None));
        }
        s.ctx.begin_pass(egui::RawInput {
            events: [true, false]
                .map(|pressed| egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: Default::default(),
                })
                .into(),
            ..Default::default()
        });
        let frame = s.ctx.input(|input| {
            s.input
                .sample(input, &Preferences::default(), &mut s.explorer, 0)
        });
        let _ = s.ctx.end_pass();
        assert_eq!((frame.walk, frame.jump), (glam::Vec2::ZERO, false));
        s.tick();
        assert!(!s.explorer.interaction.resting());
        assert_eq!(
            s.explorer.interaction.message(s.life.time),
            Some(Feedback::Interrupted)
        );
        if key == Key::Space {
            assert!(matches!(s.input.next_command(), Some(Command::EndMeal)));
        }
        assert!(s.input.next_command().is_none());
    }
}

#[test]
fn online_jump_taps_between_packets_leave_exactly_one_launch() {
    use crate::connection::Controls;
    use rustcraft_net::{Input, TICK_DURATION};

    let mut baseline = None;
    for (press, release, held_ticks) in [
        (&[true, false][..], &[][..], 0),
        (&[true], &[false], 0),
        (&[true, false, true, false], &[], 0),
        (&[true, false], &[true, false], 0),
        (&[true], &[false], 10),
    ] {
        let mut s = Session::with_stack(4, 1);
        s.explorer.vitals.food = 10;
        let mut controls = Controls::default();
        let mut draw = |edges: &[bool], controls: &mut Controls| {
            s.ctx.begin_pass(egui::RawInput {
                events: edges
                    .iter()
                    .map(|&pressed| egui::Event::Key {
                        key: Key::Space,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers: Default::default(),
                    })
                    .collect(),
                ..Default::default()
            });
            let frame = s.ctx.input(|i| {
                s.input
                    .sample(i, &Preferences::default(), &mut s.explorer, 0)
            });
            let _ = s.ctx.end_pass();
            controls.push_frame(
                Input {
                    jump: frame.jump,
                    ..Default::default()
                },
                frame.jump_press,
                false,
            );
        };
        draw(press, &mut controls);
        let start = Instant::now();
        let inputs: Vec<_> = (0..20)
            .map(|tick| {
                if tick == held_ticks {
                    draw(release, &mut controls);
                }
                let now = start + tick * TICK_DURATION;
                controls.sample(now, now).unwrap().input
            })
            .collect();
        let mut live = s.player;
        let mut heights = Vec::new();
        for (tick, input) in inputs.into_iter().enumerate() {
            assert_eq!(input.jump, tick == 0 || tick < held_ticks as usize);
            input.step_player(&mut s.world, &mut s.player, &s.explorer);
            for _ in 0..3 {
                s.explorer
                    .move_player(&mut s.world, &mut live, [0., 0.], input.jump, false, false)
                    .apply(&mut s.explorer);
            }
            assert_eq!(s.player.feet, live.feet);
            heights.push(live.feet[1]);
        }
        assert!(heights[0] > 116. && live.grounded());
        assert_eq!(s.explorer.journal.jumps, 1);
        let cost = serde_json::json!(s.explorer.vitals)["exhaustion"]
            .as_f64()
            .unwrap();
        assert!((cost - 0.05).abs() < 1e-6);
        assert_eq!(*baseline.get_or_insert_with(|| heights.clone()), heights);
    }
}

#[test]
fn held_bundle_repeats_only_until_release_empty_or_slot_change() {
    for offhand in [false, true] {
        let mut s = Session::with_stack(780, 1);
        let bundle = Stack::checked(783, 4 << 6, 1).unwrap();
        s.explorer.pack.items.belt[0] = (!offhand).then_some(bundle);
        s.explorer.gear.offhand = offhand.then_some(bundle);
        s.frame(vec![secondary(true)]);
        assert!(matches!(s.input.next_command(), Some(Command::Use)));
        s.frame(vec![]);
        assert!(matches!(s.input.next_command(), Some(Command::RepeatUse)));
        s.frame(vec![secondary(false)]);
        assert!(matches!(
            s.input.next_command(),
            Some(Command::ReleaseWeapon)
        ));
        assert!(s.input.next_command().is_none());
        s.frame(vec![secondary(true)]);
        assert!(matches!(s.input.next_command(), Some(Command::Use)));
        s.frame(vec![key(Key::Num2, true)]);
        assert!(!s.input.repeating_use());
    }
    let mut s = Session::with_stack(780, 1);
    s.frame(vec![secondary(true)]);
    assert!(matches!(s.input.next_command(), Some(Command::Use)));
    s.frame(vec![]);
    assert!(s.input.next_command().is_none());
}

#[test]
fn held_bundle_keeps_the_pressed_hand_before_the_host_replies() {
    let bundle = Stack::checked(783, (4 << 6) | 1, 1).unwrap();
    for hand in Hand::BOTH {
        let mut s = Session::with_stack(679, 1);
        match hand {
            Hand::Main => {
                // The host still reports the previous offhand brush stroke.
                s.explorer.interaction.hand = Hand::Off;
                s.explorer.gear.offhand = s.explorer.pack.items.belt[0].replace(bundle);
            }
            Hand::Off => {
                s.explorer.pack.items.belt[0] = None;
                s.explorer.gear.offhand = Some(bundle);
            }
        }
        s.frame(vec![secondary(true)]);
        if hand == Hand::Off {
            // A pickup fills the slot before the offhand use is acknowledged.
            s.explorer.pack.items.belt[0] = Some(Stack::one(4));
        }
        s.frame(vec![]);
        assert!(matches!(s.input.next_command(), Some(Command::Use)));
        s.frame(vec![]);
        assert!(matches!(s.input.next_command(), Some(Command::RepeatUse)));

        // One withdrawal rotates the ticket. The next empties the bundle.
        s.explorer.interaction.hand = hand;
        for meta in [8 << 6, 0] {
            let updated = Some(Stack::checked(783, meta, 1).unwrap());
            match hand {
                Hand::Main => s.explorer.pack.items.belt[0] = updated,
                Hand::Off => s.explorer.gear.offhand = updated,
            }
            s.frame(vec![]);
            if meta == 0 {
                assert!(s.input.next_command().is_none());
            } else {
                assert!(matches!(s.input.next_command(), Some(Command::RepeatUse)));
            }
        }
    }
}

#[test]
fn offhand_brushing_continues_only_when_bread_did_not_start_a_meal() {
    for full in [true, false] {
        let mut s = Session::with_stack(297, 1);
        s.explorer.vitals.food = if full { 20 } else { 10 };
        s.explorer.gear.offhand = Some(Stack::one(679));
        s.world.set(0, 114, 0, Block::Stone);
        s.world.set(0, 115, 0, Block::SuspiciousSand);
        s.player.pitch = -1.55;
        s.frame(vec![secondary(true)]);
        for _ in 0..6 {
            s.tick();
        }
        assert_eq!(s.world.get(0, 115, 0).dusted(), Some(u8::from(full)));
        assert_eq!(s.explorer.interaction.eating(), !full);
        s.frame(vec![secondary(false)]);
        s.tick();
        assert!(!s.explorer.interaction.eating());
        assert!(s.input.next_command().is_none());
        assert_eq!(s.explorer.pack.items.belt[0], Some(Stack::one(297)));
    }
}

#[test]
fn offhand_brushing_survives_a_block_pickup_but_stops_on_release() {
    let mut s = Session::with_stack(679, 1);
    s.explorer.gear.offhand = s.explorer.pack.items.belt[0].take();
    s.world.set(0, 114, 0, Block::Stone);
    s.world.set(0, 115, 0, Block::SuspiciousSand);
    s.player.pitch = -1.55;
    s.frame(vec![secondary(true)]);
    s.tick();
    assert_eq!(
        s.explorer.interaction.hand,
        rustcraft_survival::life::Hand::Off
    );
    s.explorer.pack.items.belt[0] = Some(Stack::one(4));
    for _ in 1..6 {
        s.frame(vec![]);
        s.tick();
    }
    assert_eq!(s.world.get(0, 115, 0).dusted(), Some(1));
    assert_eq!(s.explorer.pack.items.belt[0], Some(Stack::one(4)));
    s.frame(vec![secondary(false)]);
    assert!(s.input.next_command().is_none());
}

#[test]
fn archaeology_brush_follows_ticks_underfoot_and_cancels_on_release() {
    for block in [Block::SuspiciousSand, Block::SuspiciousGravel] {
        let mut s = Session::with_stack(679, 1);
        s.world.set(0, 114, 0, Block::Stone);
        s.world.set(0, 115, 0, block);
        s.player.pitch = -1.55;
        let target =
            placement::target(&mut s.world, &s.player, s.explorer.pack.items.belt[0]).unwrap();
        assert_eq!(target.hit.0, [0, 115, 0]);
        assert!(!target.clear_of(&s.player));

        s.frame(vec![secondary(true)]);
        for _ in 0..6 {
            s.tick();
        }
        assert_eq!(s.world.get(0, 115, 0).dusted(), Some(1));
        s.frame(vec![secondary(false)]);
        assert!(s.input.next_command().is_none());
        for _ in 0..41 {
            s.tick();
        }
        assert_eq!(s.world.get(0, 115, 0), block);

        s.frame(vec![secondary(true)]);
        for t in 1..=96 {
            if t % 3 == 0 {
                s.frame(vec![]);
            }
            s.tick();
            let now = s.life.time;
            let sound = s
                .explorer
                .interaction
                .gesture(now)
                .audible(now - 1, now, 0.);
            assert_eq!(
                sound,
                (t % 10 == 6).then_some((rustcraft_survival::life::ActionSound::Brush, 1.))
            );
            let stage = match t {
                1..=5 => Some(0),
                6..=25 => Some(1),
                26..=55 => Some(2),
                56..=95 => Some(3),
                _ => None,
            };
            assert_eq!(s.world.get(0, 115, 0).dusted(), stage, "{block:?} tick {t}");
        }
        assert_eq!(s.world.get(0, 115, 0), block.brush_host().unwrap());
        s.input.cancel_use();
        assert!(matches!(
            s.input.next_command(),
            Some(Command::CancelWeapon)
        ));
        assert!(s.input.next_command().is_none());
    }
}

#[test]
fn a_food_press_must_follow_the_slot_change_to_use_a_different_meal() {
    for press in [f_key(true), secondary(true)] {
        for switch_first in [false, true] {
            let mut s = Session::with_stack(260, 1);
            s.explorer.pack.items.belt[1] = Some(Stack::one(366));
            s.player.pitch = 0.6;
            let switch = egui::Event::Key {
                key: Key::Num2,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            };
            let mut events = vec![press.clone(), switch];
            if switch_first {
                events.reverse();
            }
            s.frame(events);
            assert_eq!(s.player.slot, 1);
            for _ in 0..=MEAL_TICKS {
                s.tick();
            }
            assert_eq!(s.explorer.pack.items.belt[0], Some(Stack::one(260)));
            assert_eq!(
                s.explorer.pack.items.belt[1],
                (!switch_first).then_some(Stack::one(366))
            );
            assert_eq!(s.explorer.vitals.food, if switch_first { 6 } else { 0 });
            assert_eq!(s.explorer.journal.used.contains_key(&366), switch_first);
        }
    }
}

#[test]
fn one_frame_can_contain_both_halves_of_a_meal_slot_round_trip() {
    let switch = |key| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    };
    let wheel = egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0., -1.),
        modifiers: egui::Modifiers::NONE,
    };
    for first in [switch(Key::Num2), wheel.clone()] {
        let mut s = Session::with_stack(366, 1);
        s.frame(vec![f_key(true)]);
        for _ in 0..MEAL_TICKS - 1 {
            s.tick();
        }
        s.frame(vec![first, switch(Key::Num1)]);
        assert_eq!(s.player.slot, 0);
        for _ in 0..5 {
            s.tick();
        }
        assert_eq!(s.explorer.pack.items.belt[0], Some(Stack::one(366)));
        assert_eq!(s.explorer.vitals.food, 0);
        assert!(!s.explorer.interaction.eating());
        assert!(!s.explorer.journal.used.contains_key(&366));
    }

    // The press belongs to slot 2, even if a number key selects slot 1
    // before the input is sampled.
    for after in [false, true] {
        let mut s = Session::with_stack(366, 1);
        let mut events = vec![wheel.clone(), f_key(true), switch(Key::Num1)];
        if after {
            events.swap(1, 2);
        }
        s.frame(events);
        assert_eq!(s.player.slot, 0);
        for _ in 0..=MEAL_TICKS {
            s.tick();
        }
        assert_eq!(s.explorer.vitals.food, if after { 6 } else { 0 });
        assert_eq!(s.explorer.pack.items.belt[0].is_none(), after);
        assert_eq!(s.explorer.journal.used.contains_key(&366), after);
    }
}

fn carrot_frame(
    s: &mut Session,
    prefs: &Preferences,
    events: Vec<egui::Event>,
    modifiers: egui::Modifiers,
) {
    s.ctx.begin_pass(egui::RawInput {
        events,
        modifiers,
        ..Default::default()
    });
    let _ = s
        .ctx
        .input(|i| s.input.sample(i, prefs, &mut s.explorer, 0));
    let _ = s.ctx.end_pass();
}

#[test]
fn carrot_use_keeps_the_click_modifier_when_shift_changes_in_the_same_draw() {
    for at_press in [false, true] {
        let mut s = Session::with_stack(585, 1);
        let shift = |held| egui::Modifiers {
            shift: held,
            ..Default::default()
        };
        let mut click = secondary(true);
        if let egui::Event::PointerButton { modifiers, .. } = &mut click {
            *modifiers = shift(at_press);
        }
        carrot_frame(
            &mut s,
            &Preferences::default(),
            vec![click],
            shift(!at_press),
        );
        let (command, sneak) = s.input.next_action();
        assert!(matches!(command, Some(Command::Use)));
        assert_eq!(sneak, at_press);
        assert_eq!(s.input.descend, !at_press);
        assert!(s.input.next_command().is_none());
    }
}

#[test]
fn carrot_use_keeps_each_rebound_sneak_state_through_a_queued_release() {
    let prefs = serde_json::from_str(r#"{"bindings":{"sneak":"Z"}}"#).unwrap();
    let sneak = |pressed| egui::Event::Key {
        key: Key::Z,
        physical_key: Some(Key::Z),
        pressed,
        repeat: false,
        modifiers: Default::default(),
    };
    for initial in [false, true] {
        let mut s = Session::with_stack(585, 2);
        if initial {
            carrot_frame(&mut s, &prefs, vec![sneak(true)], egui::Modifiers::NONE);
        }
        carrot_frame(
            &mut s,
            &prefs,
            vec![
                secondary(true),
                secondary(false),
                sneak(!initial),
                secondary(true),
            ],
            egui::Modifiers::NONE,
        );
        let (press, first) = s.input.next_action();
        assert!(matches!(press, Some(Command::Use)));
        assert_eq!(first, initial);
        assert_eq!(s.input.descend, !initial);
        // A new draw reverts the live stance before the second Use drains.
        carrot_frame(&mut s, &prefs, vec![sneak(initial)], egui::Modifiers::NONE);
        let (release, live) = s.input.next_action();
        assert!(matches!(release, Some(Command::EndMeal)));
        assert_eq!(live, initial);
        let (press, second) = s.input.next_action();
        assert!(matches!(press, Some(Command::Use)));
        assert_eq!(second, !initial);
        assert_eq!(s.input.descend, initial);
        assert!(s.input.next_command().is_none());
    }
}

#[test]
fn touch_use_keeps_the_stance_at_the_press() {
    for sneak_first in [false, true] {
        let mut s = Session::with_stack(585, 1);
        let mut touches = [(Binding::Use, true), (Binding::Sneak, true)];
        if sneak_first {
            touches.reverse();
        }
        s.input.touch.extend(touches);
        carrot_frame(
            &mut s,
            &Preferences::default(),
            vec![],
            egui::Modifiers::NONE,
        );
        let (press, sneak) = s.input.next_action();
        assert!(matches!(press, Some(Command::Use)));
        assert_eq!(sneak, sneak_first);
        assert!(s.input.descend);
        assert!(s.input.next_command().is_none());
    }
}

#[test]
fn armorer_click_and_touch_choose_by_press_stance_with_or_without_offhand() {
    for at_press in [false, true] {
        for touch in [false, true] {
            for offhand in [false, true] {
                let mut s = Session::with_stack(388, 30);
                s.explorer.pack.items.belt.swap(0, 8);
                s.explorer.gear.offhand = offhand.then_some(Stack::one(536));
                let shift = |held| egui::Modifiers {
                    shift: held,
                    ..Default::default()
                };
                let mut frame = egui::RawInput::default();
                if touch {
                    let mut touches = [(Binding::Use, true), (Binding::Sneak, true)];
                    if at_press {
                        touches.reverse();
                    }
                    s.input.touch.extend(touches);
                    s.input.touch.push((Binding::Use, false));
                } else {
                    let mut click = secondary(true);
                    if let egui::Event::PointerButton { modifiers, .. } = &mut click {
                        *modifiers = shift(at_press);
                    }
                    frame.modifiers = shift(!at_press);
                    frame.events = vec![click, secondary(false)];
                }
                s.ctx.begin_pass(frame);
                let _ = s.ctx.input(|i| {
                    s.input
                        .sample(i, &Preferences::default(), &mut s.explorer, 8)
                });
                let _ = s.ctx.end_pass();
                let (command, sneak) = s.input.next_action();
                assert!(matches!(command, Some(Command::Use)));
                assert_eq!(sneak, at_press);
                if offhand {
                    assert!(matches!(
                        s.input.next_command(),
                        Some(Command::ReleaseWeapon)
                    ));
                }
                assert!(s.input.next_command().is_none());
            }
        }
    }
}

#[test]
fn spyglass_press_and_release_reach_the_equipped_hand_once() {
    for (left, food) in [(false, false), (true, false), (true, true)] {
        let mut s = Session::with_stack(combat::SPYGLASS, 1);
        if left {
            s.explorer.gear.offhand = s.explorer.pack.items.belt[0].take();
        }
        if food {
            s.explorer.pack.items.belt[0] = Some(Stack::one(297));
            s.explorer.vitals.food = 20;
        }
        s.frame(vec![secondary(true)]);
        for _ in 0..4 {
            s.tick();
            assert!(s.input.scoping && s.explorer.using_spyglass(0));
            assert_eq!(s.explorer.main_pose(), (!left).then_some(0));
            assert_eq!(
                s.explorer.offhand_view().and_then(|s| s.pose),
                left.then_some(0)
            );
            assert!(!s.explorer.blocking());
            s.frame(vec![]);
        }
        s.frame(vec![secondary(false)]);
        assert!(!s.input.scoping);
        s.tick();
        assert!(s.explorer.weapon_pose.is_none());
        assert_eq!(s.explorer.journal.used[&combat::SPYGLASS], 1);
        assert!(s.input.next_command().is_none());
    }
}

#[test]
fn offhand_mouse_use_is_one_press_and_one_release_even_after_a_pickup() {
    for id in ITEMS
        .iter()
        .map(|d| d.id)
        .filter(|&id| combat::holdable(id) || consumable(id))
    {
        let mut a = Explorer::default();
        a.gear.offhand = Some(Stack::one(id));
        let (mut input, _) = sample(vec![secondary(true), secondary(false)], &mut a);
        assert!(matches!(input.next_command(), Some(Command::Use)), "{id}");
        if combat::holdable(id) {
            assert!(
                matches!(input.next_command(), Some(Command::ReleaseWeapon)),
                "{id}"
            );
        } else {
            assert!(
                matches!(input.next_command(), Some(Command::EndMeal)),
                "{id}"
            );
        }
        assert!(input.next_command().is_none());
    }
    let mut s = Session::with_stack(260, 2);
    s.explorer.gear.offhand = s.explorer.pack.items.belt[0].take();
    assert_eq!(PlayInput::touch_meal_label(&s.explorer, 0), "Eat");
    s.frame(vec![secondary(true)]);
    s.tick();
    assert!(s.explorer.interaction.eating());
    s.explorer.pack.items.belt[0] = Some(Stack::one(267));
    s.frame(vec![secondary(false)]);
    s.tick();
    assert!(!s.explorer.interaction.eating());
    assert_eq!(s.explorer.gear.offhand.unwrap().count, 2);
    s.explorer.pack.items.belt[0] = Some(Stack::one(278));
    s.input.touch_meal(&s.explorer, 0, true);
    s.frame(vec![]);
    for _ in 0..=MEAL_TICKS {
        s.tick();
    }
    assert_eq!(s.explorer.vitals.food, 4);
    assert_eq!(s.explorer.gear.offhand, Some(Stack::one(260)));
    assert_eq!(s.explorer.pack.items.belt[0], Some(Stack::one(278)));
}

#[test]
fn offhand_swap_binding_cancels_guard_and_does_not_replay_use() {
    let mut s = Session::with_stack(278, 1);
    let shield = Some(Stack::one(combat::SHIELD));
    s.explorer.gear.offhand = shield;
    s.frame(vec![secondary(true)]);
    s.tick();
    assert!(s.explorer.offhand_view().unwrap().pose.is_some());
    let mut swap = f_key(true);
    if let egui::Event::Key { key, .. } = &mut swap {
        *key = Key::X;
    }
    s.frame(vec![swap]);
    s.tick();
    assert_eq!(s.explorer.pack.items.belt[0], shield);
    assert_eq!(s.explorer.gear.offhand, Some(Stack::one(278)));
    assert!(s.explorer.main_pose().is_none());
    assert!(s.explorer.offhand_view().unwrap().pose.is_none());
    s.frame(vec![secondary(false)]);
    assert!(s.input.next_command().is_none());
}
