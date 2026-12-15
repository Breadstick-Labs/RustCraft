//! Long interactions use the authoritative 20 Hz clock. A render frame,
//! packet or repeated button event must never count as a simulation tick.
use super::{
    Aim, Body, Cell, Command, Creature, DAY, Explorer, Life, World, at, center, dist, food,
};
use crate::progress::Mode;
use serde::{Deserialize, Serialize};

pub const MEAL_TICKS: u64 = 32;
pub const REST_TICKS: u64 = 101;

pub fn consumable(id: u16) -> bool {
    id == 335 || food::nutrition(id).is_some()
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
        health: u8,
        day: u64,
    },
}

impl Activity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "",
            Self::Eating { item: 335, .. } => "Drinking milk",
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
}

/// Sent to the controlling client only. A loaded save has no held buttons.
#[derive(Default, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Interaction {
    pub activity: Activity,
    pub notice: Option<(Feedback, u64)>,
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
        self.notice = Some((note, time));
    }
}

impl Explorer {
    pub(super) fn start_meal(&mut self, slot: usize, item: u16, now: u64) {
        if !consumable(item) {
            return;
        }
        if self.vitals.food >= 20 && !matches!(item, 322 | 335) {
            self.interaction.tell(Feedback::Full, now);
            return;
        }
        self.interaction.notice = None;
        self.interaction.activity = Activity::Eating {
            started: now,
            slot: slot as u8,
            item,
        };
    }
}

impl Life {
    fn safe_to_rest(&self, head: Cell) -> bool {
        !self.entities.iter().any(|e| {
            e.health > 0
                && matches!(e.body, Body::Creature(Creature::Zombie))
                && dist(e.at, center(head)) < 64.
        })
    }

    pub fn sleep_window(&self) -> bool {
        use crate::environment::Weather;
        let hour = self.world_time() % DAY;
        match self.environment.weather {
            Weather::Clear => (12523..=23477).contains(&hour),
            Weather::Rain => (12002..=23998).contains(&hour),
            Weather::Thunder => true,
        }
    }

    pub(super) fn start_rest(&self, world: &mut World, actor: &mut Explorer, target: Cell) {
        let head = at(world, target)
            .bed_partner(target)
            .filter(|(_, mate)| mate.is_bed_head())
            .map_or(target, |(p, _)| p);
        if !self.sleep_window() {
            actor.interaction.tell(Feedback::NightOnly, self.time);
        } else if !self.safe_to_rest(head) {
            actor.interaction.tell(Feedback::Unsafe, self.time);
        } else {
            actor.interaction.notice = None;
            actor.interaction.activity = Activity::Resting {
                started: self.time,
                head,
                health: actor.vitals.health,
                day: self.world_time() / DAY,
            };
        }
    }

    // Return true when this action used the click. Inventory and ordinary
    // movement can interrupt an activity without losing the new input.
    pub(super) fn advance_activity(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        aim: Aim,
        mining: bool,
        cmd: Option<Command>,
        active: bool,
    ) -> bool {
        let action = a.interaction.activity;
        if action == Activity::Idle {
            return matches!(cmd, Some(Command::EndMeal));
        }
        a.interaction.activity = Activity::Idle;
        if !active {
            return false;
        }
        match action {
            Activity::Idle => unreachable!(),
            Activity::Eating {
                started,
                slot,
                item,
            } => {
                let hand = a.pack.items.belt.get(aim.slot).copied().flatten();
                if usize::from(slot) != aim.slot
                    || hand.is_none_or(|s| s.id != item)
                    || mining
                    || !matches!(cmd, None | Some(Command::EndMeal))
                {
                    return false;
                }
                let released = matches!(cmd, Some(Command::EndMeal));
                if self.time.wrapping_sub(started) < MEAL_TICKS {
                    if released {
                        a.interaction.tell(Feedback::Hold, self.time);
                    } else {
                        a.interaction.activity = action;
                    }
                    return true;
                }

                let before = a.vitals.food;
                a.consume_meal(aim.slot, item, w.seed() ^ self.time.rotate_left(33));
                if a.mode == Mode::Creative {
                    a.pack.items.belt[aim.slot] = hand;
                }
                let gain = a.vitals.food.saturating_sub(before);
                a.interaction.tell(
                    if item == 335 {
                        Feedback::Drank
                    } else {
                        Feedback::Ate(item, gain)
                    },
                    self.time,
                );
                if !released
                    && a.mode != Mode::Creative
                    && a.vitals.food < 20
                    && a.pack.items.belt[aim.slot].is_some_and(|s| s.id == item)
                {
                    a.interaction.activity = Activity::Eating {
                        started: self.time,
                        slot,
                        item,
                    };
                }
                true
            }
            Activity::Resting {
                started,
                head,
                health,
                day,
            } => {
                // Recheck both halves, even if another player broke the foot.
                let block = at(w, head);
                if mining
                    || a.moving
                    || a.vitals.health < health
                    || dist(aim.feet, center(head)) > 49.
                    || block.launch_id() != 26
                    || block.bed_partner(head).is_some_and(|(p, b)| at(w, p) != b)
                    || !self.safe_to_rest(head)
                    || !matches!(cmd, None | Some(Command::EndMeal | Command::RepeatUse))
                {
                    a.interaction.tell(Feedback::Interrupted, self.time);
                    return mining || matches!(cmd, Some(Command::Use | Command::Attack));
                }
                if self.time.wrapping_sub(started) >= REST_TICKS {
                    a.bed = Some(head);
                    if self.rules.advance_time {
                        // Neither a natural sunrise nor a second sleeper may skip another day.
                        if self.world_time() / DAY == day {
                            self.set_world_time((day + 1).saturating_mul(DAY));
                        }
                        self.environment.weather = crate::environment::Weather::Clear;
                        a.interaction.tell(Feedback::Morning, self.time);
                    } else {
                        a.interaction.tell(Feedback::Rested, self.time);
                    }
                } else {
                    a.interaction.activity = action;
                }
                true
            }
        }
    }
}
