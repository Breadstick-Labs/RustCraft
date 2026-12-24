//! The end-of-tick footprint, including any overhang, decides contact.
//! Read after redstone propagation and before this tick's item transfers.
use super::{
    CART_HALF_WIDTH, Fleet, Point, PressureBody, Vehicle, VehicleKind, World, cell, d2,
    occupied_cells,
};
use crate::player::standing_on;

pub(super) fn contact(w: &World, [x, y, z]: Point) -> Option<bool> {
    let mut power = None;
    for u in occupied_cells(x, -CART_HALF_WIDTH..CART_HALF_WIDTH) {
        for v in occupied_cells(z, -CART_HALF_WIDTH..CART_HALF_WIDTH) {
            let level = y.floor() as i32;
            for h in [level, level.saturating_sub(1)] {
                let Some(track) = w.loaded_block([u, h, v]) else {
                    continue;
                };
                if track.launch_id() != 211 {
                    continue;
                }
                // Project the cart footprint onto the ramp's high axis. A
                // lower rail beneath a bridge may overlap in X/Z only.
                let (low, high) = match track.activator_rise() {
                    Some([dx, dz]) => {
                        let t = 0.5
                            + dx as f32 * (x - u as f32 - 0.5)
                            + dz as f32 * (z - v as f32 - 0.5);
                        ((t - CART_HALF_WIDTH).max(0.), (t + CART_HALF_WIDTH).min(1.))
                    }
                    None => (0., 0.),
                };
                let foot = y - h as f32 - 0.14;
                if foot < low - 0.001 || foot > high + 0.001 {
                    continue;
                }
                if track.activator_powered() {
                    return Some(true);
                }
                power = Some(false);
            }
        }
    }
    power
}

impl Fleet {
    pub fn activators(&mut self, w: &World, players: &[Point]) {
        for cart in &mut self.crafts {
            if !matches!(
                cart.view.kind,
                VehicleKind::Cart | VehicleKind::HopperCart { .. }
            ) || !players.iter().any(|&p| d2(p, cart.view.at) < 128. * 128.)
            {
                continue;
            }
            if let Some(powered) = contact(w, cart.view.at) {
                if let VehicleKind::HopperCart { enabled } = &mut cart.view.kind {
                    *enabled = !powered;
                } else if powered && cart.rider.is_some() {
                    cart.eject = true;
                }
            }
        }
    }

    /// A pending ejection is consumed exactly once, by this seat's ticket.
    pub fn eject_cart(&mut self, w: &mut World, ticket: u64) -> Option<Point> {
        let i = self
            .crafts
            .iter()
            .position(|v| v.rider == Some(ticket) && v.eject)?;
        let cart = &self.crafts[i];
        let exit = self.cart_exit(w, cart).unwrap_or(cart.view.at);
        let cart = &mut self.crafts[i];
        cart.eject = false;
        cart.release_driver();
        Some(exit)
    }

    pub fn rider_exit(&self, w: &mut World, ticket: u64, look: Point) -> Option<Point> {
        let v = self.crafts.iter().find(|v| v.index(ticket).is_some())?;
        if v.view.kind.boat() {
            self.boat_exit(w, ticket, look)
        } else {
            self.cart_exit(w, v)
        }
    }

    fn cart_exit(&self, w: &mut World, cart: &Vehicle) -> Option<Point> {
        let [x, y, z] = cell(cart.view.at);
        let [dx, dz] = cart.dir;
        let [dx, dz] = if dx.abs() > dz.abs() {
            [dx.signum() as i32, 0]
        } else {
            [0, dz.signum() as i32]
        };
        // Right, left, rear diagonals, front diagonals, rear, front.
        let sides = [
            [1, 0],
            [-1, 0],
            [1, -1],
            [-1, -1],
            [1, 1],
            [-1, 1],
            [0, -1],
            [0, 1],
        ];
        // Prefer a clear landing. In a confined station keep the first
        // safe floor as a fallback, even if another cart overlaps it.
        let mut fallback = None;
        for floor in [y - 1, y, y - 2] {
            for [right, front] in sides {
                let u = x + front * dx - right * dz;
                let v = z + front * dz + right * dx;
                if let Some(feet) = standing_on(w, [u, floor, v])
                    && (feet[1] - cart.view.at[1]).abs() <= 1.25
                {
                    if !self.views().any(|v| {
                        let body = if v.kind.boat() {
                            PressureBody::Boat
                        } else {
                            PressureBody::Cart
                        };
                        PressureBody::Player.overlaps(feet, body, v.at)
                    }) {
                        return Some(feet);
                    }
                    fallback.get_or_insert(feet);
                }
            }
        }
        fallback
    }

    /// Each damage point adds ten units. Damage decays by one unit per
    /// tick and the cart breaks when the total exceeds forty.
    pub fn strike_cart(&mut self, id: u64, damage: u8) -> bool {
        let Some(v) = self
            .crafts
            .iter_mut()
            .find(|v| v.view.id == id && !v.view.kind.boat())
        else {
            return false;
        };
        v.hurt = v.hurt.saturating_add(damage.saturating_mul(10));
        v.hurt > 40
    }
}

impl Vehicle {
    /// Standard (non-experimental) cart drag at 20 Hz. Container mass is
    /// the same 0..15 fullness used by a comparator, including stack limits.
    pub(super) fn coast(&mut self, water: bool, limit: impl Fn(u16) -> u8) {
        if self.speed == 0. {
            return;
        }
        let drag = match self.view.kind {
            VehicleKind::ChestCart | VehicleKind::HopperCart { .. } => {
                let load = self
                    .cargo
                    .iter()
                    .filter(|s| s.2 != 0)
                    .map(|s| f32::from(s.2) / f32::from(limit(s.0).max(1)))
                    .sum::<f32>();
                let signal = if load == 0. {
                    0.
                } else {
                    // Compact chest saves still have a capacity of 27.
                    let capacity = if self.view.kind.hopper() {
                        5
                    } else {
                        super::cargo::CHEST_CART_SLOTS
                    };
                    1. + (14. * load / capacity as f32).floor().min(14.)
                };
                0.98 + (15. - signal) * 0.001
            }
            VehicleKind::FurnaceCart => 0.98 * 0.96,
            _ if self.rider.is_some() => 0.997,
            _ => 0.96,
        };
        self.speed *= drag * if water { 0.95 } else { 1. };
        if self.speed < 0.001 {
            self.speed = 0.;
        }
    }
}

#[cfg(test)]
mod tests;
