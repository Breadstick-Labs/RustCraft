use super::*;

impl Life {
    pub(super) fn creature_loot(&mut self, e: &Entity, looting: u8) {
        let entropy = crate::environment::mix(self.time ^ e.id.rotate_left(21));
        let count = |id: u16, maximum: u8| {
            (crate::environment::mix(entropy ^ u64::from(id)) % u64::from(maximum + 1)) as u8
        };
        let mut drop_roll = |id, maximum| {
            let n = count(id, maximum);
            if n > 0 {
                self.drop_stack(
                    e.at,
                    Stack {
                        id,
                        meta: 0,
                        count: n,
                    },
                );
            }
        };
        match e.body {
            Body::Creature(Creature::Skeleton) => {
                drop_roll(262, 2 + looting);
                drop_roll(352, 2 + looting);
                return;
            }
            Body::Creature(Creature::Chicken) => drop_roll(288, 2 + looting),
            Body::Creature(Creature::Blaze) => {
                drop_roll(369, 1 + looting);
                return;
            }
            Body::Creature(Creature::Enderman) => {
                drop_roll(368, 1 + looting);
                return;
            }
            _ => {}
        }
        let id = match e.body {
            Body::Creature(Creature::Ghast) => 370,
            Body::Creature(Creature::Pigman) => 371,
            Body::Creature(Creature::MagmaCube) | Body::Young(Creature::MagmaCube) => 378,
            Body::Creature(Creature::Sheep) => 35,
            Body::Creature(Creature::Cow | Creature::Mooshroom) => 363,
            Body::Creature(Creature::Squid) => 351,
            Body::Creature(Creature::CaveSpider) => 375,
            Body::Creature(Creature::Slime) | Body::Young(Creature::Slime) => 341,
            Body::Creature(Creature::SnowGolem) => 332,
            Body::Creature(Creature::Wolf | Creature::Villager | Creature::Silverfish) => 0,
            Body::Creature(Creature::Pig) => 319,
            Body::Creature(Creature::Chicken) => 365,
            Body::Creature(Creature::Spider) => 287,
            Body::Creature(Creature::Creeper) => 289,
            Body::Creature(Creature::Zombie) => 367,
            _ => return,
        };
        if matches!(e.body, Body::Creature(Creature::Pig)) && self.saddles.remove(&e.id).is_some() {
            self.drop_stack(e.at, Stack::one(329));
        }
        if matches!(e.body, Body::Creature(Creature::Cow | Creature::Mooshroom)) {
            self.drop_stack(e.at, Stack::one(334));
        }
        if matches!(
            e.body,
            Body::Creature(Creature::Slime | Creature::MagmaCube)
        ) {
            for d in [-0.4, 0.4] {
                self.entity(
                    [e.at[0] + d, e.at[1], e.at[2]],
                    Body::Young(if matches!(e.body, Body::Creature(Creature::MagmaCube)) {
                        Creature::MagmaCube
                    } else {
                        Creature::Slime
                    }),
                    2,
                );
            }
        } else if id != 0 && (!self.environment.shorn.remove(&e.id) || id != 35) {
            self.drop_stack(
                e.at,
                Stack {
                    id,
                    count: 1
                        + (crate::environment::mix(self.time) % (1 + u64::from(looting))) as u8,
                    meta: if id == 35 {
                        u64::from(e.fleece & 15)
                    } else {
                        0
                    },
                },
            );
        }
    }
}
