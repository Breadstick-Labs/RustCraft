//! Station power is derived from live blocks. Only a conduit's selected
//! victim needs to survive a save, and is revalidated before every hit.
use super::*;
use crate::{
    alchemy::{Dose, Effect},
    channel,
    environment::Precipitation,
};
use std::collections::BTreeSet;

// Bound the cost even when a player fills a region with inactive stations.
const BUDGET: usize = 128;

// Creature drops use a lower origin. Spherical power and combat ranges
// measure from the geometric center of the conduit instead.
fn origin(p: Cell) -> Point {
    p.map(|v| v as f32 + 0.5)
}

fn grant(a: &mut Explorer, effect: Effect, ticks: u16, amplifier: u8) {
    // Player effects age later in this tick.
    a.apply(Dose {
        effect,
        ticks: ticks + 1,
        amplifier,
        splash: false,
    });
}

impl Life {
    pub(super) fn channel_effects(&self, w: &mut World, a: &mut Explorer, feet: Point) {
        if !self.time.is_multiple_of(20)
            || a.item_set != crate::ItemSet::Current
            || a.vitals.health == 0
        {
            return;
        }
        let [x, y, z] = cell(feet);
        let mut conduit = false;
        for (p, b) in w.channels_near(feet).take(BUDGET) {
            if b == Block::WetConduit {
                let d = dist(feet, origin(p));
                if !conduit && d <= 96. * 96. {
                    let count = channel::conduit(w, p);
                    conduit = count >= 16 && d <= f32::from(count / 7 * 16).powi(2);
                }
                continue;
            }
            if !self.time.is_multiple_of(80) || matches!(b, Block::Conduit | Block::Beacon) {
                continue;
            }
            let info = channel::beacon(w, p);
            let radius = 10 * (1 + u32::from(info.tier));
            if !info.permits(info.primary, 0)
                || x.abs_diff(p[0]) > radius
                || z.abs_diff(p[2]) > radius
                || y < p[1] - radius as i32
            {
                continue;
            }
            let primary = match info.primary {
                1 => Effect::Speed,
                2 => Effect::Haste,
                3 => Effect::Resistance,
                4 => Effect::JumpBoost,
                5 => Effect::Strength,
                _ => continue,
            };
            let ticks = 180 + 40 * u16::from(info.tier);
            grant(
                a,
                primary,
                ticks,
                u8::from(info.tier == 4 && info.secondary == 1),
            );
            if info.tier == 4 && info.secondary == 2 {
                grant(a, Effect::Regeneration, ticks, 0);
            }
        }
        if conduit
            && (rustcraft_voxel::player::contact(w, feet).water
                || self.environment.weather.precipitation(w, feet) == Some(Precipitation::Rain))
        {
            grant(a, Effect::ConduitPower, 260, 0);
        }
    }

    pub(super) fn attack_conduits(&mut self, w: &mut World, players: &[Point]) {
        if !self.time.is_multiple_of(40) {
            return;
        }
        let old = std::mem::take(&mut self.conduit_targets);
        let sites: BTreeSet<_> = players
            .iter()
            .flat_map(|&feet| {
                w.channels_near(feet)
                    .take(BUDGET)
                    .filter_map(move |(p, b)| {
                        (b == Block::WetConduit && dist(feet, origin(p)) <= 96. * 96.).then_some(p)
                    })
            })
            .collect();
        for p in sites {
            if channel::conduit(w, p) != 42 {
                continue;
            }
            let victim = self
                .entities
                .iter()
                .enumerate()
                .filter(|(_, e)| {
                    e.health > 0
                        && (matches!(e.body,Body::Creature(k)|Body::Young(k) if k.monster())
                            || matches!(e.body, Body::ChargedCreeper))
                        && dist(e.at, origin(p)) <= 64.
                        && w.loaded_block(cell(e.at)).is_some_and(|b| {
                            b.water_material().is_water()
                                || self.environment.weather.precipitation(w, e.at)
                                    == Some(Precipitation::Rain)
                        })
                })
                .min_by_key(|(_, e)| (old.get(&p) != Some(&e.id), e.id));
            let Some((i, e)) = victim else { continue };
            let hp = e.health.saturating_sub(self.alchemy.damage(e, 4));
            self.entities[i].health = hp;
            if hp == 0 {
                let e = self.entities.swap_remove(i);
                self.finish_creature(w, e, 0);
            } else {
                self.conduit_targets.insert(p, self.entities[i].id);
            }
        }
    }
}

#[cfg(test)]
mod tests;
