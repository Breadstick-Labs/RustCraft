//! Contact damage and ignition are separate. A hot floor can hurt a
//! creature, or light a carried fuse, without setting the creature on fire.
use super::*;
use rustcraft_voxel::player::{Contact, body_cells, body_contact};

pub(super) struct Heat {
    pub touch: Option<Contact>,
    pub damage: u8,
    pub ignition: u64,
}

impl Mob {
    pub(super) fn heat_contact(self, w: &World, insulated: bool) -> Heat {
        // Air and open water cannot ignite a body. Leave the fluid surface
        // calculation to quench if the creature is actually burning. For
        // mixed cells resolve the full contact once, including open basins.
        let read = |p| w.loaded_block(p).unwrap_or(Block::Air);
        let touch = body_cells(self.at, self.radius(), self.height())
            .any(|p| {
                let b = read(p);
                b != Block::Air && !b.is_water()
            })
            .then(|| body_contact(self.at, self.radius(), self.height(), read));
        let body = touch.unwrap_or_default();
        if body.lava {
            return Heat {
                touch,
                damage: 4,
                ignition: 300,
            };
        }
        if body.fire {
            return Heat {
                touch,
                damage: body.campfire_damage.max(1 + u8::from(body.soul_fire)),
                ignition: 160,
            };
        }
        // Sample the support immediately beneath the feet. The step-up
        // clearance would also count a body still falling onto the floor.
        let magma =
            !insulated && w.loaded_block(cell(above(self.at, -0.01))) == Some(Block::MagmaBlock);
        Heat {
            touch,
            damage: body.campfire_damage.max(u8::from(magma)),
            ignition: 0,
        }
    }

    pub(super) fn touches_heat(self, w: &World) -> bool {
        self.heat_contact(w, false).damage != 0
    }
}
