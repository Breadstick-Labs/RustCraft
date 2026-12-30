//! Powder snow changes an adult skeleton independently of its weapon or target.
use super::*;

// Each transition happens on the update after the full interval.
const SHAKE: u16 = 140 + 1;
const CONVERT: u16 = SHAKE + 300 + 1;

impl Brain {
    pub(in crate::life::wildlife) fn freeze_skeleton(
        &mut self,
        w: &World,
        e: &mut Entity,
        me: &mut Mob,
        now: u64,
    ) {
        if self.kind != me.kind {
            *self = Self::new(*me, now);
        }
        // Skeletons assess last tick's contact with the armor worn now.
        // Some(0) records contact before the first uninsulated tick.
        let exposed = self.freeze_ticks.is_some()
            && !(0..4).any(|slot| e.kit.armor(slot) == ArmorMaterial::Leather);
        if brain::exposure(&mut self.freeze_ticks, exposed, CONVERT) {
            me.kind = Creature::Stray;
            e.body = Body::Creature(me.kind);
            e.health = me.kind.max_hp();
            e.set_transforming(false);
            me.form = e.form;
            *self = Self::new(*me, now);
            return;
        }
        let shaking = self.freeze_ticks.is_some_and(|ticks| ticks >= SHAKE);
        e.set_transforming(shaking);
        me.form = e.form;
        self.freeze_ticks = me
            .touches_powder(w)
            .then_some(self.freeze_ticks.unwrap_or(0));
    }
}
