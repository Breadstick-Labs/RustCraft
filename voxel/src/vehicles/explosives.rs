//! TNT carts use the ordinary cart solver. Consume each impact just once,
//! then remove detonated carts before applying any blast or chain ignition.
use super::{Block, Fleet, Point, Vehicle, VehicleKind, VehicleView, World, activator, cell, d2};
use crate::machines::Blast;

#[derive(Debug)]
pub struct CartBurst {
    pub(crate) at: [i32; 3],
    pub(crate) power: f32,
    pub(crate) primed: bool,
}

impl Vehicle {
    fn burst(&self, w: &World, time: u64, speed: f32) -> CartBurst {
        let roll = (entropy(self.view.id ^ w.seed(), time) >> 40) as f32 / 16777216.;
        CartBurst {
            at: cell(self.view.at),
            power: 4. + 1.5 * speed.min(5.) * roll,
            primed: self.fuel > 0,
        }
    }

    fn short_fuse(&mut self, time: u64) {
        if self.fuel == 0 {
            let bits = entropy(self.view.id, time);
            // Two independent draws in [0,20). A zero delay fires on the
            // next simulation step, never recursively during another blast.
            self.fuel = ((bits % 20 + (bits >> 32) % 20) as u16).max(1);
        }
    }
}

fn entropy(id: u64, time: u64) -> u64 {
    let mut x = id.wrapping_mul(0x9e3779b97f4a7c15).wrapping_add(time);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}

impl Fleet {
    /// First cart hull intersected along the entire projectile segment.
    /// The caller compares its entry fraction with block and actor hits.
    pub fn cart_intercept(&self, start: Point, delta: Point) -> Option<(VehicleView, f32)> {
        if self.crafts.is_empty()
            || start.iter().any(|v| !v.is_finite())
            || delta.iter().any(|v| !v.is_finite() || v.abs() > 8.)
        {
            return None;
        }
        self.crafts
            .iter()
            .filter(|v| !v.view.kind.boat())
            .filter_map(|v| {
                super::contact::cart_hit(v.view.at, start, delta, 1.).map(|t| (v.view, t))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.id.cmp(&b.0.id)))
    }

    /// A burning arrow triggers an immediate burst. A direct fire hit
    /// starts a short fuse and never restarts a fuse already running.
    pub fn ignite_cart(
        &mut self,
        id: u64,
        w: &World,
        time: u64,
        arrow_speed: Option<f32>,
    ) -> Option<CartBurst> {
        let i = self
            .crafts
            .iter()
            .position(|v| v.view.id == id && v.view.kind == VehicleKind::TntCart)?;
        if let Some(speed) = arrow_speed {
            Some(self.crafts.swap_remove(i).burst(w, time, speed))
        } else {
            self.crafts[i].short_fuse(time);
            None
        }
    }

    /// A slow, unlit cart breaks into an item. Moving or already primed
    /// carts must not also give the attacker that item.
    pub fn hit_tnt(&mut self, id: u64, time: u64) -> bool {
        let Some(v) = self
            .crafts
            .iter_mut()
            .find(|v| v.view.id == id && v.view.kind == VehicleKind::TntCart)
        else {
            return false;
        };
        if v.speed.abs() < 0.1 && v.fuel == 0 {
            return false;
        }
        v.short_fuse(time);
        true
    }

    pub fn ignite_from_blast(&mut self, w: &mut World, blast: &Blast, time: u64) {
        for v in &mut self.crafts {
            if v.view.kind == VehicleKind::TntCart && v.fuel == 0 && blast.damage(w, v.view.at) > 0
            {
                v.short_fuse(time);
            }
        }
    }

    pub fn tick_explosives(&mut self, w: &World, players: &[Point], time: u64) -> Vec<CartBurst> {
        let mut bursts = Vec::new();
        self.crafts.retain_mut(|v| {
            let at = v.view.at;
            if v.view.kind != VehicleKind::TntCart
                || !players.iter().any(|&p| d2(p, at) < 128. * 128.)
            {
                return true;
            }
            let lit = v.fuel > 0;
            let impact = v.motion.impact;
            let fall = v.motion.landed;
            let p = cell(at);
            if v.fuel == 1 || impact >= 0.1 || (v.motion.derailed && fall >= 3.) {
                let speed = if fall >= 3. {
                    fall / 10.
                } else {
                    impact.max(v.speed.abs())
                };
                bursts.push(v.burst(w, time, speed));
                return false;
            }
            if lit {
                v.fuel -= 1;
            } else if activator::contact(w, at) == Some(true) {
                v.fuel = 80;
            } else if matches!(
                w.loaded_block(p),
                Some(Block::Fire | Block::SoulFire | Block::FlowingLava | Block::Lava)
            ) {
                v.short_fuse(time);
            }
            true
        });
        bursts
    }
}

#[cfg(test)]
mod tests;
