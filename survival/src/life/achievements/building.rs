//! Evaluate the final placement, including its orientation and neighbours.
//! A block change by weather, a command or a machine has no placing player.
use super::{Explorer, Goal};
use crate::{
    environment::Environment,
    life::{ActionSound, Activity, Cell},
};
use rustcraft_voxel::{Block, World};

fn completes_heart(w: &World, pos: Cell, placed: Block) -> bool {
    if let Some((axis, _, _)) = placed.heart() {
        return Environment::heart_supports(w, pos, axis) == Some(true);
    }
    if placed.is_pale_timber()
        && let Some(axis) = placed.timber_axis()
    {
        return [-1, 1].into_iter().any(|sign| {
            let mut heart = pos;
            heart[axis] += sign;
            w.loaded_block(heart)
                .and_then(Block::heart)
                .is_some_and(|(a, _, _)| a == axis)
                && Environment::heart_supports(w, heart, axis) == Some(true)
        });
    }
    false
}

fn reads_bookshelf(w: &World, [x, y, z]: Cell, placed: Block) -> bool {
    if let Some([dx, _, dz]) = placed.comparator_output_face() {
        return w
            .loaded_block([x - dx, y, z - dz])
            .and_then(Block::shelf_mask)
            .is_some();
    }
    placed.shelf_mask().is_some()
        && [[1, 0], [-1, 0], [0, 1], [0, -1]]
            .into_iter()
            .any(|[dx, dz]| {
                w.loaded_block([x + dx, y, z + dz])
                    .and_then(Block::comparator_output_face)
                    == Some([dx, 0, dz])
            })
}

impl Explorer {
    pub(in crate::life) fn placed_block(&mut self, w: &World, pos: Cell) {
        let Some(block) = w.loaded_block(pos) else {
            return;
        };
        let id = block.launch_id();
        if matches!(id, 59 | 104 | 105 | 115 | 4367 | 4368 | 4371) {
            self.achieve(Goal::Sow);
            if matches!(id, 4368 | 4371) {
                self.achieve(Goal::AncientSeeds);
            }
        }
        if let Some((_, _, true)) = block.dried_ghast_state() {
            self.achieve(Goal::DriedGhast);
        }
        if completes_heart(w, pos, block) {
            self.achieve(Goal::Heart);
        }
        if reads_bookshelf(w, pos, block) {
            self.achieve(Goal::BookshelfSignal);
        }
    }
}

use crate::{
    environment::Lightning,
    life::{Body, Creature, Life, Point, dist},
};

// Look for an actual start or finish, not an attempted Use (for example,
// eating at full hunger or trying to draw an empty bow). Instant throws
// and loaded crossbows can launch without entering a use pose.
pub(in crate::life) struct QuietUse {
    eating: Option<u64>,
    weapon: Option<u64>,
    fishing: bool,
    brushing: bool,
    horn: Option<u64>,
    entity: u64,
}

impl Life {
    pub(in crate::life) fn quiet_use(&self, a: &Explorer) -> QuietUse {
        QuietUse {
            eating: match a.interaction.activity {
                Activity::Eating { started, .. } => Some(started),
                _ => None,
            },
            // A spear charges silently, even for a standing player.
            weapon: a
                .weapon
                .filter(|u| crate::equipment(u.item).kind != crate::EquipmentKind::Spear)
                .map(|u| u.since),
            fishing: self.furnishings.lines.contains_key(&a.owner),
            brushing: matches!(a.placing, Some((_, _, 679, _))),
            horn: match a.interaction.last_sound {
                Some((tick, ActionSound::GoatHorn(_))) => Some(tick),
                _ => None,
            },
            entity: self.next_id,
        }
    }

    pub(in crate::life) fn used_quietly(&self, a: &Explorer, before: QuietUse) -> bool {
        let now = self.quiet_use(a);
        now.eating != before.eating
            || now.weapon != before.weapon
            || now.fishing != before.fishing
            || now.brushing != before.brushing
            || (now.horn.is_some() && now.horn != before.horn)
            || (now.entity != before.entity
                && (self.throwers.get(&now.entity) == Some(&a.owner)
                    || self
                        .arrow_flights
                        .get(&now.entity)
                        .and_then(|f| f.wind_owner())
                        == Some(a.owner)))
    }

    pub(in crate::life) fn avoided_vibration(&self, w: &World, actor: &mut Explorer, source: Cell) {
        if actor.journal.has(Goal::AvoidVibration) {
            return;
        }
        if self.machines.listens_for_player(w, source)
            || self.entities.iter().any(|e| {
                if e.health == 0 || !matches!(e.body, Body::Creature(Creature::Warden)) {
                    return false;
                }
                let mut eye = e.at;
                eye[1] += Creature::Warden.species().dimensions(false)[2];
                let listener = crate::life::cell(eye);
                (0..3)
                    .map(|i| source[i].abs_diff(listener[i]).min(17).pow(2))
                    .sum::<u32>()
                    <= 256
            })
        {
            actor.achieve(Goal::AvoidVibration);
        }
    }

    // These events belong to everyone in their respective trigger volumes.
    // Ignore position-only simulation inputs, which carry no authenticated ID.
    fn witnesses(&mut self, goal: Goal, inside: impl Fn(Point, f32) -> bool) {
        if let Some((owner, feet, height)) = self.acting_player
            && inside(feet, height)
        {
            self.achievements.award(owner, goal);
        }
        for slot in &self.growth_slots {
            if self.acting_player.is_some_and(|(id, ..)| id == slot.owner) {
                continue;
            }
            if let Some(i) = slot.index
                && inside(self.growth_players[i], slot.height)
            {
                self.achievements.award(slot.owner, goal);
            }
        }
    }

    pub(in crate::life) fn constructed(&mut self, kind: Creature, at: Point) {
        let (goal, reach) = match kind {
            Creature::IronGolem => (Goal::SummonGolem, 5.),
            Creature::Wither => (Goal::SummonWither, 50.),
            _ => return,
        };
        let [width, height, _] = kind.species().dimensions(false);
        self.witnesses(goal, |p, body| {
            overlaps(p, body, at, width / 2. + reach, -reach, height + reach)
        });
    }

    pub(in crate::life) fn crafted_crafter(&mut self, pos: Cell) {
        let at = pos.map(|v| v as f32 + 0.5);
        self.witnesses(Goal::CrafterCraft, |p, body| {
            overlaps(p, body, at, 8.5, -8.5, 8.5)
        });
    }

    pub(crate) fn dragon_respawned(&mut self) {
        self.witnesses(Goal::RespawnDragon, |p, _| {
            dist(p, [0., 128., 0.]) <= 192. * 192.
        });
    }

    pub(in crate::life) fn lightning_witnesses(&mut self, w: &mut World, strike: Lightning) {
        let [x, y, z] = strike.at;
        let at = [x as f32 + 0.5, y as f32, z as f32 + 0.5];
        let safe = self.entities.iter().any(|e| {
            e.health > 0
                && matches!(
                    e.body,
                    Body::Creature(Creature::Villager) | Body::Young(Creature::Villager)
                )
                && (e.at[0] - at[0]).abs() <= 15.
                && (e.at[2] - at[2]).abs() <= 15.
                && (-15.0..=21.0).contains(&(e.at[1] - at[1]))
                && !strike.hits(w, e.at)
        });
        if safe {
            self.witnesses(Goal::SafeLightning, |p, _| dist(p, at) <= 30. * 30.);
        }
    }
}

fn overlaps(feet: Point, body: f32, at: Point, radius: f32, bottom: f32, top: f32) -> bool {
    (feet[0] - at[0]).abs() < radius + 0.3
        && (feet[2] - at[2]).abs() < radius + 0.3
        && feet[1] < at[1] + top
        && feet[1] + body > at[1] + bottom
}

#[cfg(test)]
mod tests;
