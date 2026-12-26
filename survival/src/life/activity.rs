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
}

/// Sent to the controlling client only. A loaded save has no held buttons.
#[derive(Default, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Interaction {
    pub activity: Activity,
    pub notice: Option<(Feedback, u64)>,
    /// A hint such as Hold can replace the label before the next frame.
    /// Preserve the last audible action independently until its tick expires.
    pub last_sound: Option<(u64, super::ActionSound)>,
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
    pub(super) fn start_meal(&mut self, slot: usize, now: u64) {
        let Some(stack) = self.pack.items.belt[slot].filter(|s| consumable_stack(*s)) else {
            return;
        };
        let item = stack.id;
        if item == 650 && !self.fruit_cooldown.ready() {
            return;
        }
        if self.mode != Mode::Creative && self.vitals.food >= 20 && !can_eat_full(item) {
            self.interaction.tell(Feedback::Full, now);
            return;
        }
        self.interaction.notice = None;
        self.serving = Some(stack);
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
        let serving = a.serving.take();
        let action = a.interaction.activity;
        if action == Activity::Idle {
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
                let hand = a.pack.items.belt.get(aim.slot).copied().flatten();
                if usize::from(slot) != aim.slot
                    || hand.is_none_or(|s| {
                        s.id != item
                            || !s.valid()
                            || !serving.is_some_and(|started| started.matches(s))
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

                self.machines.vibrate(w, cell(aim.feet), self.time, 8, true);
                let before = a.vitals.food;
                if item == 677 {
                    self.drink_omen(a, aim);
                } else if item == 620 {
                    self.drink_honey(a, aim);
                } else {
                    a.consume_meal(aim.slot, item, w.seed() ^ self.time.rotate_left(33));
                    if item == 335 {
                        self.flowers.clear_player(a.owner);
                        self.afflictions.clear(a.owner);
                        self.relics.clear_omen(a.owner);
                    }
                }
                if a.mode == Mode::Creative {
                    a.pack.items.belt[aim.slot] = hand;
                }
                let gain = a.vitals.food.saturating_sub(before);
                if !released
                    && item != 650
                    && a.mode != Mode::Creative
                    && (a.vitals.food < 20 || item == 620)
                    && a.pack.items.belt[aim.slot].is_some_and(|s| s.id == item)
                {
                    a.start_meal(aim.slot, self.time);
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
