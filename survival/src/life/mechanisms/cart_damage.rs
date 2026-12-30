use super::*;

impl Life {
    /// Melee and arrows share the same damage counter. The carrier is the
    /// last drop, so a Creative removal still releases the stored stacks.
    pub(super) fn damage_cart(&mut self, id: u64, damage: u8, creative: bool) -> bool {
        let Some(view) = self.fleet.views().find(|v| v.id == id && !v.kind.boat()) else {
            return false;
        };
        if !creative
            && (!self.fleet.strike_cart(id, damage)
                || (view.kind == VehicleKind::TntCart && self.fleet.hit_tnt(id, self.time)))
        {
            return true;
        }
        let mut drops = self.fleet.break_vehicle(id);
        self.logic.forget_cart(id);
        if creative {
            drops.pop();
        }
        for (id, meta, count) in drops {
            self.drop_stack(view.at, Stack { id, meta, count });
        }
        true
    }

    pub(super) fn blast_carts(&mut self, mut impact: impl FnMut(Point) -> (u8, f32)) {
        // TNT caught by a blast has already started its own fuse. Never
        // consume a second charge or produce an item from the same cart.
        let hits: Vec<_> = self
            .fleet
            .views()
            .filter(|v| !v.kind.boat() && v.kind != VehicleKind::TntCart)
            .filter_map(|v| {
                let (damage, _) = impact(v.at);
                (damage != 0).then_some((v.id, damage))
            })
            .collect();
        for (id, damage) in hits {
            self.damage_cart(id, damage, false);
        }
    }
}
