//! A moving collector only pulls. Block hoppers, players and the cart's
//! own collector all edit the same five physical slots on the vehicle.
use super::*;
use rustcraft_voxel::vehicles::VehicleKind;

type Cargo = (u16, u64, u8);

fn encode(s: Option<Stack>) -> Cargo {
    s.map_or((0, 0, 0), |s| (s.id, s.meta, s.count))
}

fn decode((id, meta, count): Cargo) -> Option<Stack> {
    (count > 0).then_some(Stack { id, meta, count })
}

impl Life {
    pub(in crate::life) fn freight_view(&self, id: u64) -> Option<Vec<Option<Stack>>> {
        if let Some(slots) = self.fleet.vehicle_chest_slots(id) {
            return Some(slots.iter().copied().map(decode).collect());
        }
        self.cart_slots(id).map(|s| s.to_vec())
    }
    pub(in crate::life) fn cart_slots(&self, id: u64) -> Option<Slots> {
        Some(self.fleet.hopper_cargo(id)?.map(decode))
    }

    pub(in crate::life) fn edit_cart_slot<R>(
        &mut self,
        id: u64,
        i: u8,
        edit: impl FnOnce(&mut Option<Stack>) -> R,
    ) -> Option<R> {
        let slot = self.fleet.window_slot(id, usize::from(i))?;
        let mut value = decode(*slot);
        let result = edit(&mut value);
        *slot = encode(value);
        Some(result)
    }

    pub(super) fn gathering_carts(&self, players: &[Point]) -> Vec<(u64, Point)> {
        self.fleet
            .views()
            .filter_map(|v| {
                (matches!(v.kind, VehicleKind::HopperCart { enabled: true })
                    && players.iter().any(|&p| dist(p, v.at) < 128. * 128.))
                .then_some((v.id, v.at))
            })
            .collect()
    }

    pub(super) fn collect_freight(&mut self, w: &mut World, id: u64, at: Point, contact: &Contact) {
        let [x, y, z] = at;
        // A source with bottom face b is eligible when y+.5 < b <= y+1.5.
        // Query only loaded cells. A passing cart is never its own source.
        let source = cell([x, y + 1.5, z]);
        if w.loaded_block(cell(at)).is_none() {
            return;
        }
        let port = self.port_except(w, source, contact, Some(id));
        let loose = contact.nearby(source);
        if loose.is_empty() && matches!(port, Port::Free | Port::Covered) {
            return;
        }
        let Some(mut slots) = self.cart_slots(id) else {
            return;
        };
        if !slots.iter().any(|s| s.is_none_or(|s| s.count < limit(s))) {
            return;
        }
        let moved = self.pull_one(w, port, &mut slots)
            || loose.iter().any(|&i| {
                let [a, b, c] = self.entities[i].at;
                let radius = (a - x).abs().max((c - z).abs());
                // Item boxes are .25 wide. The pickup margin around the
                // .98-wide cart is .25. The second box reaches the top of
                // one solid cover block and follows the center on slopes.
                let beside = radius < Contact::PICKUP_RADIUS && b + 0.25 > y && b < y + 0.7;
                let above =
                    radius < 0.5 + 0.125 && b + 0.25 > y + 0.7 && b < source[1] as f32 + 1.25;
                (beside || above) && self.take_drop(i, &mut slots, Some(id))
            });
        if moved {
            // Port and pickup handlers never despawn or replace a vehicle.
            *self.fleet.hopper_cargo_mut(id).unwrap() = slots.map(encode);
        }
    }
}
