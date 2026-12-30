use super::*;

pub(super) fn igniter(id: u16) -> bool {
    matches!(id, 259 | 385)
}

impl Life {
    pub(super) fn light_gate(&mut self, w: &mut World, target: Cell) -> Option<Cell> {
        use rustcraft_voxel::portals;
        if w.generator().is_end() {
            return None;
        }
        let origin = portals::ignite(w, target)?;
        if !self.gates.contains(&origin) {
            self.gates.push(origin);
        }
        if let Some(field) = portals::active_field(w, origin) {
            for cell in field {
                self.environment.mark(cell);
                self.environment.wake_in(w.generator(), self.time, cell);
            }
        }
        Some(origin)
    }

    pub(super) fn strike_flint(&mut self, w: &mut World, target: Cell) -> bool {
        if self.prime_cube_outlet(target) {
            return true;
        }
        let block = at(w, target);
        if block.is_tnt() {
            return self.machines.prime(w, target, self.time);
        }
        if let Some(lit) = block.ignite_candle().or_else(|| {
            (block.is_campfire() && !block.campfire_lit() && !block.is_waterlogged())
                .then(|| block.with_campfire_lit(true))
        }) {
            if self.change(w, target, lit) {
                self.machines.vibrate(w, target, self.time, 11, false);
                return true;
            }
            return false;
        }
        if block != Block::Air {
            return false;
        }
        // A complete two-wide frame has a side beside every interior cell.
        let [x, y, z] = target;
        if [[x - 1, y, z], [x + 1, y, z], [x, y, z - 1], [x, y, z + 1]]
            .into_iter()
            .any(|p| at(w, p) == Block::Obsidian)
            && self.light_gate(w, target).is_some()
        {
            return true;
        }
        if crate::environment::can_light_fire(w, target) && self.change(w, target, Block::Fire) {
            self.machines.vibrate(w, target, self.time, 13, false);
            return true;
        }
        false
    }

    /// Trial chambers and dispensers share an ownerless small fireball.
    pub(super) fn launch_fire_charge(&mut self, at: Point, direction: Point) {
        let velocity = self.projectile_velocity(direction, 1., 6.666_666_5, [0.; 3]);
        self.entity(
            at,
            Body::Shot {
                kind: ShotKind::SmallFireball,
                velocity,
            },
            1,
        );
        self.arrow_flights.insert(
            self.next_id,
            arrows::flight::Flight {
                mechanical_fire: true,
                ..Default::default()
            },
        );
    }
}

impl Explorer {
    /// Settle a successful ignition once, after the target accepts the use.
    pub(super) fn finish_ignition(&mut self, slot: usize, time: u64) {
        let Some(item) = self.held(slot) else { return };
        let sound = match item.id {
            259 => ActionSound::FlintAndSteel,
            385 => ActionSound::FireCharge,
            _ => return,
        };
        if self.mode != crate::progress::Mode::Creative {
            if item.id == 259 {
                crate::use_tool(self.held_mut(slot), time);
            } else {
                consume(self.held_mut(slot));
            }
        }
        self.interaction.last_sound = Some((time, sound));
        self.journal.use_item(item.id);
    }
}

#[cfg(test)]
mod tests;
