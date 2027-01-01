//! Long interactions use the authoritative 20 Hz clock. A render frame,
//! packet or repeated button event must never count as a simulation tick.
use super::{
    Aim, Cell, Command, DAY, Explorer, Life, Outcome, Stack, World, cell, center, dist, food,
};
use crate::progress::Mode;
use serde::{Deserialize, Serialize};

pub const MEAL_TICKS: u64 = 32;
pub const REST_TICKS: u64 = 101;

/// Simulation time stays distinct from the fixed 0..32 peer pose range.
pub const fn meal_ticks(item: u16) -> u64 {
    match item {
        620 => 40,
        656 => 16,
        _ => MEAL_TICKS,
    }
}

// A gesture carries only the latest cue. Keep one snapshot window
// between sounds, including the final bite and the finish.
pub(super) fn bite_interval(duration: u64) -> u64 {
    (duration / 4).max(rustcraft_voxel::SOUND_WINDOW)
}

pub const fn can_eat_full(id: u16) -> bool {
    matches!(id, 322 | 335 | 373 | 620 | 650 | 677 | 682 | 701)
}

pub fn consumable(id: u16) -> bool {
    matches!(id, 335 | 677) || food::nutrition(id).is_some()
}

/// Bottles share one item ID. Only the drinkable variants use a hold.
pub fn consumable_stack(stack: Stack) -> bool {
    if stack.id == 373 {
        crate::alchemy::bottle_meta(stack).is_some_and(|meta| meta & 0x4000 == 0)
    } else {
        consumable(stack.id) && stack.valid()
    }
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Activity {
    #[default]
    Idle,
    Eating {
        started: u64,
        slot: u8,
        item: u16,
    },
    Resting {
        started: u64,
        head: Cell,
        foot: Cell,
        health: u8,
        day: u64,
    },
}

impl Activity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "",
            Self::Eating { item: 335, .. } => "Drinking milk",
            Self::Eating {
                item: 373 | 620 | 677,
                ..
            } => "Drinking",
            Self::Eating { .. } => "Eating",
            Self::Resting { .. } => "Resting",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Feedback {
    Hold,
    Full,
    Ate(u16, u8),
    Drank,
    Fed,
    Ready,
    Born,
    Recovering,
    Healed,
    NightOnly,
    Unsafe,
    Interrupted,
    Morning,
    Rested,
    Grew,
    Tamed,
    Taming,
    NotOwner,
    WolfFull,
    BedBlocked,
    TooFar,
    Occupied,
    Waiting(u8, u8),
    NoSkip,
    FinishedBottle,
    Milked,
    StewReady,
    Dyed,
    Sheared,
    NeedsGrass,
    NeedsAdult,
    SameDye,
    NeedsMooshroom,
    DrewWater,
    PouredWater,
    BedSite,
    AimBed,
    SignGlow(bool),
    AnchorSet,
    AnchorMissing,
    ParrotLost,
    FedSittingWolf,
    NoLandmark,
    DebugStick(u16, u8, bool),
    DebugBlocked,
    CommandCart(super::logic::CartStatus),
}

/// Sent to the controlling client only. A loaded save has no held buttons.
#[derive(Default, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Interaction {
    /// Hand that owns the current gesture. The hotbar slot still binds cancellation.
    pub hand: super::Hand,
    pub gliding: bool,
    pub crawling: bool,
    pub activity: Activity,
    pub notice: Option<(Feedback, u64)>,
    /// A hint such as Hold can replace the label before the next frame.
    /// Preserve the last audible action independently until its tick expires.
    pub last_sound: Option<(u64, super::ActionSound)>,
    pub rescue: Option<u64>,
}

impl Interaction {
    pub fn eating(&self) -> bool {
        matches!(self.activity, Activity::Eating { .. })
    }

    pub fn resting(&self) -> bool {
        matches!(self.activity, Activity::Resting { .. })
    }

    pub fn message(&self, now: u64) -> Option<Feedback> {
        self.notice
            .filter(|(_, at)| now.wrapping_sub(*at) < 42)
            .map(|(n, _)| n)
    }

    pub(super) fn tell(&mut self, note: Feedback, time: u64) {
        if let Some(sound) = note.sound() {
            self.last_sound = Some((time, sound));
        }
        self.notice = Some((note, time));
    }
}

impl Explorer {
    /// On the host, an idle hand can still need a release during the fruit cooldown.
    pub fn holding_meal(&self) -> bool {
        self.interaction.eating()
            || (self.interaction.activity == Activity::Idle
                && self.serving.is_some_and(|(_, s)| s.id == 650))
    }

    /// Clear both a serving in progress and any pending held retry.
    /// Call this for actions resolved before the ordinary action pass.
    pub fn interrupt_meal(&mut self) {
        self.serving = None;
        if self.interaction.eating() {
            self.interaction.activity = Activity::Idle;
        }
    }

    pub(super) fn hunger_allows_meal(&self, item: u16) -> bool {
        self.mode == Mode::Creative || self.vitals.food < 20 || can_eat_full(item)
    }

    pub(super) fn start_meal(&mut self, slot: usize, now: u64) {
        let Some(stack) = self.held(slot).filter(|s| consumable_stack(*s)) else {
            return;
        };
        let item = stack.id;
        if item == 650 && !self.fruit_cooldown.ready() {
            // A fresh press during cooldown still needs a release edge.
            if self.mode != Mode::Creative {
                self.serving = Some((slot, stack));
                self.interaction.tell(Feedback::Hold, now);
            }
            return;
        }
        if !self.hunger_allows_meal(item) {
            self.interaction.tell(Feedback::Full, now);
            return;
        }
        self.interaction.notice = None;
        self.serving = Some((slot, stack));
        self.interaction.activity = Activity::Eating {
            started: now,
            slot: slot as u8,
            item,
        };
    }
}

impl Life {
    pub fn sleep_window(&self) -> bool {
        use crate::environment::Weather;
        let hour = self.world_time() % DAY;
        match self.environment.weather {
            Weather::Clear => (12523..=23477).contains(&hour),
            Weather::Rain => (12002..=23998).contains(&hour),
            Weather::Thunder => true,
        }
    }

    // Return an outcome when this action used the click. Inventory and ordinary
    // movement can interrupt an activity without losing the new input.
    pub(super) fn advance_activity(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        aim: Aim,
        mining: bool,
        cmd: Option<Command>,
        active: bool,
    ) -> Option<Outcome> {
        // Paddling allows the current serving to finish. Every retry,
        // including a delayed chorus fruit, needs free hands again.
        let can_repeat = a.holding_meal() && a.craft_ticket().is_none_or(|t| !self.fleet.rowing(t));
        let serving = a.serving.take();
        let action = a.interaction.activity;
        if action == Activity::Idle {
            // A held chorus fruit waits without showing an eating pose. A release,
            // hand change, interruption or checkpoint drops this private hold.
            if active
                && !mining
                && cmd.is_none()
                && can_repeat
                && let Some((slot, fruit)) = serving
                && slot == aim.slot
                && a.held(slot).is_some_and(|s| s.valid() && fruit.matches(s))
            {
                if a.fruit_cooldown.ready() {
                    a.start_meal(slot, self.time);
                } else {
                    a.serving = serving;
                }
                return Some(Outcome::default());
            }
            // Releasing Use after tuning with food can arrive one tick
            // after a primary press. Keep the ongoing mining stroke.
            return (!mining && matches!(cmd, Some(Command::EndMeal))).then(Outcome::default);
        }
        let cmd = cmd.filter(|c| !matches!(c, Command::RepeatUse));
        if !active {
            self.leave_bed(w, a);
            a.interaction.activity = Activity::Idle;
            return None;
        }
        match action {
            Activity::Idle => unreachable!(),
            Activity::Eating {
                started,
                slot,
                item,
            } => {
                a.interaction.activity = Activity::Idle;
                let hand = a.held(aim.slot);
                if usize::from(slot) != aim.slot
                    || hand.is_none_or(|s| {
                        s.id != item
                            || !s.valid()
                            || !serving.is_some_and(|(_, started)| started.matches(s))
                    })
                    || mining
                    || !matches!(cmd, None | Some(Command::EndMeal))
                {
                    return None;
                }
                let released = matches!(cmd, Some(Command::EndMeal));
                let elapsed = self.time.wrapping_sub(started);
                let duration = meal_ticks(item);
                if elapsed < duration {
                    if released {
                        // A held stack queues the next serving immediately.
                        // Until its first bite, keep the receipt for the
                        // serving that actually completed.
                        let just_finished = elapsed <= bite_interval(duration)
                            && matches!(a.interaction.notice,
                                Some((Feedback::Ate(..) | Feedback::FinishedBottle, at)) if at == started);
                        if !just_finished {
                            a.interaction.tell(Feedback::Hold, self.time);
                        }
                    } else {
                        a.serving = serving;
                        a.interaction.activity = action;
                        // A cancellation between snapshots must not erase
                        // a bite already earned on a previous world tick.
                        if let Some(cue) = a.interaction.gesture(self.time).sound
                            && cue.0 == self.time
                        {
                            a.interaction.last_sound = Some(cue);
                        }
                    }
                    return Some(Outcome::default());
                }

                self.machines
                    .vibrate_from(w, cell(aim.feet), self.time, 8, Some(a.owner));
                let before = a.vitals.food;
                if item == 677 {
                    self.drink_omen(a, aim);
                } else if item == 620 {
                    self.drink_honey(a, aim);
                } else {
                    a.consume_meal(aim.slot, item, w.seed() ^ self.time.rotate_left(33));
                    if item == 335 {
                        self.clear_player_effects(a);
                    }
                }
                if a.mode == Mode::Creative {
                    *a.held_mut(aim.slot) = hand;
                }
                let gain = a.vitals.food.saturating_sub(before);
                // The receipt describes the serving alone. The next hold
                // must also see any Peaceful refill and exhaustion payment.
                if a.food_due {
                    self.tick_food(a);
                }
                if !released
                    && can_repeat
                    && a.vitals.health > 0
                    && a.mode != Mode::Creative
                    && a.hunger_allows_meal(item)
                    && a.held(aim.slot).is_some_and(|s| s.id == item)
                {
                    if item == 650 {
                        a.serving = serving;
                    } else {
                        a.start_meal(aim.slot, self.time);
                    }
                }
                // Announce the serving after a held button has queued the next one.
                a.interaction.tell(
                    match item {
                        335 => Feedback::Drank,
                        373 | 620 | 677 => Feedback::FinishedBottle,
                        _ => Feedback::Ate(item, gain),
                    },
                    self.time,
                );
                let teleport = if item == 650 {
                    self.finish_chorus(w, a, aim.feet)
                } else {
                    None
                };
                Some(Outcome {
                    teleport,
                    ..Outcome::default()
                })
            }
            Activity::Resting {
                started,
                head,
                foot,
                health,
                day,
            } => {
                if mining
                    || a.moving
                    || a.vitals.damaged_since_rest
                    || a.vitals.health < health
                    || dist(aim.feet, center(head)) > 49.
                    || !self.valid_rest(w, head, foot)
                    // A sword can use the bed without starting a guard. Its
                    // corresponding button release is not a request to leave.
                    || !matches!(cmd, None | Some(Command::EndMeal | Command::RepeatUse | Command::ReleaseWeapon))
                {
                    self.leave_bed(w, a);
                    a.interaction.tell(Feedback::Interrupted, self.time);
                    return (mining || matches!(cmd, Some(Command::Use | Command::Attack)))
                        .then(Outcome::default);
                }
                // Compare damage with the previous tick, including after healing.
                a.interaction.activity = Activity::Resting {
                    started,
                    head,
                    foot,
                    health: a.vitals.health,
                    day,
                };
                if self.occupied.is_none() && self.time.wrapping_sub(started) >= REST_TICKS {
                    self.finish_sleep_tick(w, std::iter::once(&mut *a));
                }
                Some(Outcome {
                    teleport: a.take_wake_position(),
                    ..Outcome::default()
                })
            }
        }
    }
}

#[cfg(test)]
mod held_meals {
    use super::*;
    use crate::alchemy::Effect;
    use rustcraft_voxel::Generator;

    const AIM: Aim = Aim {
        feet: [0.5, 115., 0.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: None,
        can_place: false,
    };

    #[test]
    fn holding_a_stack_at_full_hunger_obeys_the_same_rule_as_a_fresh_press() {
        let mut world = World::with_generator(31, Generator::Void);
        for mode in [Mode::Survival, Mode::Hardcore] {
            for id in [260, 322, 620, 701] {
                let mut life = Life::default();
                let mut actor = Explorer {
                    mode,
                    ..Explorer::default()
                };
                actor.vitals.food = 19;
                actor.pack.items.belt[0] = Some(Stack {
                    count: 2,
                    ..Stack::one(id)
                });
                life.act(&mut world, &mut actor, AIM, false, Some(Command::Use));
                life.time += meal_ticks(id);
                life.act(&mut world, &mut actor, AIM, false, None);
                assert_eq!(actor.vitals.food, 20);
                assert_eq!(actor.journal.used[&id], 1);
                assert_eq!(actor.pack.items.belt[0], Some(Stack::one(id)));
                assert_eq!(actor.interaction.eating(), id != 260, "{mode:?} {id}");
                life.time += meal_ticks(id);
                life.act(&mut world, &mut actor, AIM, false, Some(Command::EndMeal));
                assert!(!actor.interaction.eating());
                assert_eq!(actor.journal.used[&id], if id == 260 { 1 } else { 2 });
            }
        }
    }

    #[test]
    fn a_full_player_can_finish_one_stew_without_starting_a_bowl() {
        let mut world = World::with_generator(32, Generator::Void);
        let mut actor = Explorer::default();
        let mut life = Life::default();
        actor.pack.items.belt[0] = Stack::stew_with(Effect::Blindness, 220);
        life.act(&mut world, &mut actor, AIM, false, Some(Command::Eat));
        life.time += meal_ticks(682);
        life.act(&mut world, &mut actor, AIM, false, None);
        assert_eq!(actor.vitals.food, 20);
        assert_eq!(actor.pack.items.belt[0], Some(Stack::one(281)));
        assert!(actor.gear.active(Effect::Blindness).is_some());
        assert!(!actor.interaction.eating());
        assert_eq!(actor.journal.used[&682], 1);
    }

    #[test]
    fn only_a_continuous_hold_can_restart_chorus_after_its_delay() {
        let mut world = World::with_generator(33, Generator::Void);
        for interruption in [
            "none",
            "birth",
            "release",
            "switch",
            "mine",
            "reload",
            "cancel",
            "new press",
        ] {
            let mut actor = Explorer::default();
            let mut life = Life::default();
            actor.pack.items.belt[..2].fill(Some(Stack {
                count: 2,
                ..Stack::one(650)
            }));
            life.act(&mut world, &mut actor, AIM, false, Some(Command::Eat));
            life.time += meal_ticks(650);
            life.act(&mut world, &mut actor, AIM, false, None);
            assert!(!actor.interaction.eating());
            assert!(actor.holding_meal());
            let held = matches!(interruption, "none" | "birth" | "new press");
            for tick in 1..=20 {
                life.time += 1;
                life.tick_actor(&mut world, &mut actor, AIM.feet, false);
                let mut aim = AIM;
                let mut mining = false;
                let mut cmd = None;
                if tick == 19 {
                    match interruption {
                        "birth" => actor.interaction.tell(Feedback::Born, life.time),
                        "release" => cmd = Some(Command::EndMeal),
                        "switch" => aim.slot = 1,
                        "mine" => mining = true,
                        "reload" | "new press" => {
                            actor = serde_json::from_value(serde_json::to_value(&actor).unwrap())
                                .unwrap();
                            if interruption == "new press" {
                                cmd = Some(Command::Eat);
                            }
                        }
                        "cancel" => cmd = Some(Command::CancelWeapon),
                        _ => {}
                    }
                }
                life.act(&mut world, &mut actor, aim, mining, cmd);
                assert_eq!(
                    actor.holding_meal(),
                    tick < 19 || held,
                    "{interruption}, {tick}"
                );
                let resumed = tick == 20 && held;
                assert_eq!(
                    actor.interaction.eating(),
                    resumed,
                    "{interruption}, {tick}"
                );
                assert_eq!(
                    actor.interaction.gesture(life.time).meal_tick,
                    resumed.then_some(0)
                );
                assert_eq!(actor.journal.used[&650], 1);
            }
            life.time += meal_ticks(650);
            life.act(&mut world, &mut actor, AIM, false, Some(Command::EndMeal));
            assert_eq!(actor.journal.used[&650], if held { 2 } else { 1 });
            assert_eq!(actor.pack.items.belt[1].unwrap().count, 2);
        }
    }
}
