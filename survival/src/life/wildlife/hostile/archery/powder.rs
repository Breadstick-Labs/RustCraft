//! Powder snow changes an adult skeleton independently of its weapon or target.
use super::*;

// Each transition happens on the update after the full interval.
const SHAKE: u16 = 140 + 1;
const CONVERT: u16 = SHAKE + 300 + 1;

impl Mob {
    pub(in crate::life::wildlife) fn touches_powder(self, w: &World) -> bool {
        // Exclude touching faces. A head or a shoulder in snow counts even
        // when the center of the feet is clear. Never generate a neighbor.
        // Keep the extent until after flooring. At distant coordinates a
        // single-precision sum can round a clear shoulder onto the next cell.
        const INSET: f64 = 0.00001;
        let [x, y, z] = self.at.map(f64::from);
        let r = f64::from(self.radius()) - INSET;
        let floor = |v: f64| v.floor() as i32;
        let [x0, y0, z0] = [x - r, y + INSET, z - r].map(floor);
        let [x1, y1, z1] = [x + r, y + f64::from(self.height()) - INSET, z + r].map(floor);
        for x in x0..=x1 {
            for z in z0..=z1 {
                for y in y0..=y1 {
                    let p = [x, y, z];
                    if w.loaded_block(p).or_else(|| w.edited_block(p)) == Some(Block::PowderSnow) {
                        return true;
                    }
                }
            }
        }
        false
    }
}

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
            e.fleece &= !1;
            me.appearance = e.fleece;
            *self = Self::new(*me, now);
            return;
        }
        let shaking = self.freeze_ticks.is_some_and(|ticks| ticks >= SHAKE);
        e.fleece = (e.fleece & !1) | u8::from(shaking);
        me.appearance = e.fleece;
        self.freeze_ticks = me
            .touches_powder(w)
            .then_some(self.freeze_ticks.unwrap_or(0));
    }
}
