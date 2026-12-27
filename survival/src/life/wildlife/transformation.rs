//! Water and powder snow conversions. Both exposure clocks run only on
//! simulated ticks. Losing contact cancels even the final shaking phase.
use super::*;
use Creature::*;

// Infected villagers use valid outfit codes (1..=105). This one lies
// outside the outfit range and only has meaning on ordinary undead.
const SHAKING: u8 = 128;

impl crate::life::Actor {
    pub fn undead_shaking(&self) -> bool {
        self.zombie_family() && self.fleece == SHAKING
    }
}

impl Mob {
    pub(super) fn eyes_underwater(self, w: &World) -> bool {
        let [x, _, z] = cell(self.at);
        let eye = self.at[1] + self.kind.species().dimensions(self.young)[2];
        let y = eye.floor() as i32;
        let read = |p| {
            w.loaded_block(p)
                .or_else(|| w.edited_block(p))
                .unwrap_or(Block::Air)
        };
        let Some(level) = read([x, y, z]).water_level() else {
            return false;
        };
        let above = read([x, y.saturating_add(1), z]);
        // Eye immersion uses this cell's fluid amount, independent of the
        // neighboring slopes drawn at its corners.
        if above.water_level().is_some()
            || (level == 0 && rustcraft_voxel::shape::full_face(above, [0, 1, 0]))
        {
            return true;
        }
        let amount = 8 - (level & 7);
        eye - y as f32 <= f32::from(amount) / 9.
    }
}

impl Brain {
    pub(super) fn transform_undead(&mut self, w: &World, e: &mut Entity, me: &mut Mob, now: u64) {
        if self.kind != me.kind {
            *self = Self::new(*me, now);
        }
        let wet = me.kind != Drowned && me.eyes_underwater(w);
        let snow = me.kind != Frostbite
            && (0..4).all(|slot| e.kit.armor(slot) != ArmorMaterial::Leather)
            && me.touches_powder(w);
        let drowned = brain::exposure(&mut self.drown_ticks, wet, 902);
        let frozen = brain::exposure(&mut self.freeze_ticks, snow, 442);
        if !drowned && !frozen {
            let shaking = self.drown_ticks.is_some_and(|t| t >= 601)
                || self.freeze_ticks.is_some_and(|t| t >= 141);
            if shaking {
                e.fleece = SHAKING;
            } else if e.undead_shaking() {
                e.fleece = 0;
            }
            me.appearance = e.fleece;
            return;
        }

        // Specialized variants first return to the ordinary form.
        // Keep ID, equipment, tags and passenger links, but discard the old
        // species' attack plan and begin a fresh exposure cycle.
        let next = match me.kind {
            Zombie if drowned => Drowned,
            Zombie => Frostbite,
            _ => Zombie,
        };
        e.body = if me.young {
            Body::Young(next)
        } else {
            Body::Creature(next)
        };
        e.age = 0;
        e.fleece = 0;
        e.health = next.max_hp();
        me.kind = next;
        me.appearance = 0;
        *self = Self::new(*me, now);
    }
}
