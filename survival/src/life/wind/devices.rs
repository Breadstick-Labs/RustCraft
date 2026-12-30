//! Charge bursts send short pulses in all directions. A pulse may pass
//! through ordinary masonry, but a barrier, bedrock or unloaded cell stops it.
use super::*;
use crate::environment::mix;
use std::{collections::BTreeSet, sync::OnceLock};

const EDGE: usize = 13;

fn rays() -> &'static [Point] {
    static RAYS: OnceLock<Vec<Point>> = OnceLock::new();
    RAYS.get_or_init(|| {
        let mut rays = Vec::new();
        for x in (0..16).map(|i| i * 2 - 15) {
            for y in (0..16).map(|i| i * 2 - 15) {
                for z in (0..16).map(|i| i * 2 - 15) {
                    let v = [x, y, z].map(|d| d as f32);
                    if v.iter().any(|d| d.abs() == 15.) {
                        let scale = 0.3 / dist(v, [0.; 3]).sqrt();
                        rays.push(v.map(|d| d * scale));
                    }
                }
            }
        }
        rays
    })
}

impl Burst {
    fn contacts(self, w: &World) -> BTreeSet<Cell> {
        let origin = cell(self.at);
        // The longest pulse travels 17 steps of 0.3, or at most six
        // cells per axis. Classify each touched cell only once.
        let mut seen = [None; EDGE * EDGE * EDGE];
        let mut affected = BTreeSet::new();
        for (ray, delta) in rays().iter().enumerate() {
            let roll = (mix(self.seed.wrapping_add(ray as u64)) >> 40) as f32 / 16_777_216.;
            let mut energy = self.radius() * 0.5 * (0.7 + 0.6 * roll);
            let mut offset = self.at.map(|v| v - v.floor());
            while energy > 0. {
                let d = offset.map(|v| v.floor() as i32);
                let [a, b, c] = d.map(|v| (v + 6) as usize);
                let open = seen[(a * EDGE + b) * EDGE + c].get_or_insert_with(|| {
                    let p = std::array::from_fn(|i| origin[i] + d[i]);
                    let Some(block) = w.loaded_block(p) else {
                        return false;
                    };
                    if matches!(block, Block::Bedrock | Block::Barrier | Block::WetBarrier) {
                        return false;
                    }
                    let responsive = matches!(
                        block.circuit_id(),
                        64 | 69 | 77 | 96 | 107 | 228 | 229 | 4288
                    ) || block.candle().is_some()
                        || block.cake_candle().is_some();
                    // Only a direct lower-half contact can operate a door.
                    if responsive
                        && !block.is_upper_door()
                        && block
                            .door_partner(p)
                            .is_none_or(|(top, expected)| w.loaded_block(top) == Some(expected))
                    {
                        affected.insert(p);
                    }
                    true
                });
                if !*open {
                    break;
                }
                offset = std::array::from_fn(|i| offset[i] + delta[i]);
                energy -= 0.225;
            }
        }
        affected
    }
}

impl Life {
    pub(super) fn wind_devices(&mut self, w: &mut World, burst: Burst) {
        for p in burst.contacts(w) {
            let Some(block) = w.loaded_block(p) else {
                continue;
            };
            match block.circuit_id() {
                4288 => village::ring(&mut self.bells, &mut self.notes, self.time, p),
                // A powered leaf is held open. Switches can still change
                // their own output, which is settled by the circuit tick.
                64 | 96 | 107 | 228 | 229 if self.machines.signal(p) > 0 => {}
                64 | 69 | 77 | 96 | 107 | 228 | 229 => {
                    self.machines.interact(w, p, self.time);
                }
                _ => {
                    if let Some(dry) = splash::extinguished(block) {
                        self.change(w, p, dry);
                    }
                }
            }
        }
    }
}
