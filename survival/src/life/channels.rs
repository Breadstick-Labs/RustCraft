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

// Rotate through adjacent pages using the saved clock. Only an overflowing
// neighborhood needs a second pass, and only one page gets a structure scan.
fn stations(w: &World, feet: Point, beacons: bool, pulse: u64) -> Vec<(Cell, Block)> {
    let [x, y, z] = cell(feet);
    let candidates = || {
        w.channel_candidates(feet).filter(move |&(p, b)| {
            if b == Block::WetConduit {
                dist(feet, origin(p)) <= 96. * 96.
            } else {
                beacons && x.abs_diff(p[0]) <= 50 && z.abs_diff(p[2]) <= 50 && y >= p[1] - 50
            }
        })
    };
    page(candidates, pulse)
}

fn page<I: Iterator<Item = (Cell, Block)>>(
    candidates: impl Fn() -> I,
    pulse: u64,
) -> Vec<(Cell, Block)> {
    let mut iter = candidates();
    let mut sites: Vec<_> = iter.by_ref().take(BUDGET).collect();
    if sites.len() == BUDGET {
        let pages = 1 + iter.count().div_ceil(BUDGET);
        let page = (pulse % pages as u64) as usize;
        if page > 0 {
            sites.clear();
            sites.extend(candidates().skip(page * BUDGET).take(BUDGET));
        }
    }
    sites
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
    fn beacon_activated(&mut self, a: &mut Explorer, feet: Point, p: Cell, tier: u8) {
        if tier == 0 {
            self.beacon_pulses.remove(&p);
        } else {
            let pulse = self.beacon_pulses.entry(p).or_insert(self.time);
            let [bx, by, bz] = p.map(|v| v as f32);
            if *pulse == self.time
                && (feet[0] - bx).abs() < 10.3
                && (feet[2] - bz).abs() < 10.3
                && feet[1] < by + 5.
                && feet[1] + a.body_height() > by - 9.
            {
                a.achieve(crate::progress::Goal::Beacon);
                if tier == 4 {
                    a.achieve(crate::progress::Goal::FullBeacon);
                }
            }
        }
    }

    pub(super) fn channel_effects(&mut self, w: &mut World, a: &mut Explorer, feet: Point) {
        if !self.time.is_multiple_of(20) || a.vitals.health == 0 {
            return;
        }
        let [x, y, z] = cell(feet);
        let mut conduit = false;
        // Use the actual beacon cadence on mixed pulses. Stepping by four
        // here could miss entire pages in a neighborhood with an even count.
        let beacons = self.time.is_multiple_of(80);
        let pulse = if beacons {
            self.time / 80
        } else {
            self.time / 20 - self.time / 80
        };
        if beacons {
            // A beam can activate before a player pays for a power. Keep
            // unconfigured stations out of the effect scan's page budget.
            let idle = || {
                w.channels_near(feet).filter(|&(p, b)| {
                    b == Block::Beacon
                        && x.abs_diff(p[0]) <= 50
                        && z.abs_diff(p[2]) <= 50
                        && w.loaded_block(p) == Some(Block::Beacon)
                })
            };
            for (p, _) in page(idle, pulse) {
                self.beacon_activated(a, feet, p, channel::beacon(w, p).tier);
            }
        }
        for (p, b) in stations(w, feet, beacons, pulse) {
            if b == Block::WetConduit {
                if !conduit {
                    let count = channel::conduit(w, p);
                    conduit =
                        count >= 16 && dist(feet, origin(p)) <= f32::from(count / 7 * 16).powi(2);
                }
                continue;
            }
            let info = channel::beacon(w, p);
            self.beacon_activated(a, feet, p, info.tier);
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
                stations(w, feet, false, self.time / 40)
                    .into_iter()
                    .map(|(p, _)| p)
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
                        && !self.families.primer.contains_key(&e.id)
                        && matches!(e.body,Body::Creature(k)|Body::Young(k) if k.monster())
                        && dist(e.at, origin(p)) <= 64.
                        && w.loaded_block(cell(e.at)).is_some_and(|b| {
                            b.water_material().is_water()
                                || self.environment.weather.precipitation(w, e.at)
                                    == Some(Precipitation::Rain)
                        })
                })
                .min_by_key(|(_, e)| (old.get(&p) != Some(&e.id), e.id));
            let Some((i, e)) = victim else { continue };
            if combat::storm_protected(&self.creature_recovery, e, self.time) {
                self.conduit_targets.insert(p, e.id);
                continue;
            }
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
