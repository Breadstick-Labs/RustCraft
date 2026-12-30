//! Ominous trials suspend ammunition in the air. A warning belongs to the
//! dimension once armed, so removing the cage never duplicates or cancels it.
use super::*;
use crate::alchemy::{LINGERING, TIPPED};
use crate::life::wind;

/// Only trial ammunition goes on the wire. Neither an arbitrary stack nor
/// the person selected by the chamber is part of the public preview.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OminousLoad {
    WindCharged,
    Oozing,
    Weaving,
    Infested,
    Strength,
    Swiftness,
    SlowFalling,
    Arrow,
    Poison,
    StrongSlowness,
    FireCharge,
    WindCharge,
}

impl OminousLoad {
    const BOTTLES: [Self; 7] = [
        Self::WindCharged,
        Self::Oozing,
        Self::Weaving,
        Self::Infested,
        Self::Strength,
        Self::Swiftness,
        Self::SlowFalling,
    ];

    const SHOTS: [Self; 5] = [
        Self::Arrow,
        Self::Poison,
        Self::StrongSlowness,
        Self::FireCharge,
        Self::WindCharge,
    ];

    pub fn item(self) -> Stack {
        let (id, meta) = match self {
            Self::WindCharged => (LINGERING, 46),
            Self::Oozing => (LINGERING, 44),
            Self::Weaving => (LINGERING, 45),
            Self::Infested => (LINGERING, 43),
            Self::Strength => (LINGERING, 32),
            Self::Swiftness => (LINGERING, 14),
            Self::SlowFalling => (LINGERING, 41),
            Self::Arrow => (262, 0),
            Self::Poison => (TIPPED, 26),
            Self::StrongSlowness => (TIPPED, 19),
            Self::FireCharge => (385, 0),
            Self::WindCharge => (wind::CHARGE, 0),
        };
        Stack {
            meta,
            ..Stack::one(id)
        }
    }

    /// Each 30 by 20 by 30 volume gets a bottle and a second pool.
    /// Each roll chooses one weighted unit from that same local pair.
    fn choose([x, y, z]: Cell, seed: u64, roll: u64) -> Self {
        let region = [x.div_euclid(30), y.div_euclid(20), z.div_euclid(30)];
        let a = draw(region, seed, 0);
        let b = mix(a);
        let bottle = Self::BOTTLES[(a % Self::BOTTLES.len() as u64) as usize];
        let shot = Self::SHOTS[(b % Self::SHOTS.len() as u64) as usize];
        let weight = match shot {
            Self::FireCharge | Self::WindCharge => 1 + mix(b) % 3,
            _ => 1,
        };
        if roll.is_multiple_of(1 + weight) {
            bottle
        } else {
            shot
        }
    }

    fn release(self, life: &mut Life, at: Point) {
        const DOWN: Point = [0., -1., 0.];
        match self {
            Self::FireCharge => life.launch_fire_charge(at, DOWN),
            Self::WindCharge => {
                life.cast_wind(at, DOWN, None);
            }
            Self::Arrow | Self::Poison | Self::StrongSlowness => {
                let velocity = life.projectile_velocity(DOWN, 1.1, 6., [0.; 3]);
                let id = life.launch_projectile(at, velocity, 262, None);
                if self != Self::Arrow {
                    life.alchemy.payloads.insert(id, self.item());
                }
            }
            _ => life.cast_bottle(at, DOWN, self.item(), None, [0.; 3]),
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Suspended {
    cell: Cell,
    load: OminousLoad,
    age: u8,
    delay: u8,
}

pub(super) fn restore<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Suspended>, D::Error> {
    let items = Vec::<Suspended>::deserialize(d)?;
    if items
        .iter()
        .any(|s| !(60..=120).contains(&s.delay) || s.age >= s.delay)
    {
        return Err(serde::de::Error::custom("invalid ominous item countdown"));
    }
    Ok(items)
}

impl Relics {
    pub(in crate::life) fn item_views(&self) -> impl Iterator<Item = (Point, Body, u8)> + '_ {
        self.suspended.iter().map(|s| {
            (
                middle(s.cell),
                Body::OminousItem {
                    load: s.load,
                    age: s.age,
                    delay: s.delay,
                },
                0,
            )
        })
    }

    pub(in crate::life) fn item_count(&self) -> usize {
        self.suspended.len()
    }
}

/// Trace the target's column against actual block faces. Place the
/// warning in the last open cell beneath the ceiling or requested height.
fn overhead(w: &mut World, feet: Point, height: f32, extra: i32) -> Option<Cell> {
    let [x, y, z] = cell(feet);
    let top = (feet[1] + height).floor() as i32 + extra;
    let mut end = top;
    for h in y..=top {
        let p = [x, h, z];
        let block = w.loaded_block(p)?;
        if block != Block::Air
            && !block.is_fluid()
            && rustcraft_voxel::player::surface_distance(w, p, feet, [0., 1., 0.]).is_some()
        {
            end = h;
            break;
        }
    }
    let target = [x, end - 1, z];
    (!w.loaded_block(target)?.is_solid() && target[1] > y).then_some(target)
}

impl Life {
    pub(super) fn arm_trial_item(
        &mut self,
        w: &mut World,
        p: Cell,
        observers: &[Observer],
        participants: &BTreeSet<u64>,
        living: &BTreeSet<u64>,
    ) -> bool {
        let roll = draw(p, w.seed(), self.time);
        let near = |at| dist(middle(p), at) <= 14. * 14.;
        // Draw from stable identities. Reordering the observer slice or
        // resident list cannot alter a chamber after saving and reopening.
        let Some(player) = observers
            .iter()
            .filter(|o| o.active && o.vulnerable && participants.contains(&o.owner) && near(o.feet))
            .min_by_key(|o| (mix(roll ^ o.owner), o.owner))
        else {
            return false;
        };
        let (feet, height) = if mix(roll) & 1 == 0 {
            let height = if player.swimming {
                0.6
            } else if player.eye[1] - player.feet[1] < 1.4 {
                1.5
            } else {
                1.8
            };
            (player.feet, height)
        } else {
            let Some((_, mob)) = self
                .entities
                .iter()
                .filter(|e| e.health > 0 && living.contains(&e.id) && near(e.at))
                .filter_map(|e| e.collision_body().map(|body| (e.id, body)))
                .min_by_key(|&(id, _)| (mix(roll ^ id), id))
            else {
                return false;
            };
            (mob.at, mob.height())
        };
        let Some(cell) = overhead(w, feet, height, 2 + ((roll >> 16) & 3) as i32) else {
            return false;
        };
        self.relics.suspended.push(Suspended {
            cell,
            load: OminousLoad::choose(p, w.seed(), mix(roll.rotate_left(31))),
            age: 0,
            delay: 60 + (roll % 61) as u8,
        });
        true
    }

    pub(super) fn tick_trial_items(&mut self, w: &mut World, observers: &[Observer]) {
        if self.relics.suspended.is_empty() {
            return;
        }
        let mut ready = Vec::new();
        self.relics.suspended.retain_mut(|item| {
            let at = middle(item.cell);
            if w.loaded_block(item.cell).is_none()
                || !observers
                    .iter()
                    .any(|o| o.active && dist(o.feet, at) < 128. * 128.)
            {
                return true;
            }
            item.age += 1;
            if item.age < item.delay {
                return true;
            }
            ready.push((at, item.load));
            false
        });
        for (at, load) in ready {
            load.release(self, at);
            self.machines.vibrate(w, cell(at), self.time, 14, false);
        }
    }
}

#[cfg(test)]
mod tests;
