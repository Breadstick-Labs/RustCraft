use super::*;
use crate::environment::mix;

/// Player and tamed-wolf kills only. The rare drop has three equally
/// likely choices. Reserve disjoint shares without changing old carrot rolls.
pub(super) fn vegetable_loot(
    e: &Entity,
    time: u64,
    looting: u8,
    burning: &std::collections::BTreeMap<u64, u64>,
) -> Option<(Point, Stack)> {
    let (Body::Creature(Creature::Zombie | Creature::Husk)
    | Body::Young(Creature::Zombie | Creature::Husk)) = e.body
    else {
        return None;
    };
    let ticket = mix(time ^ e.id.rotate_left(21) ^ u64::from(crate::alchemy::CARROT)) % 600;
    let share = 5 + 2 * u64::from(looting.min(3));
    let id = if ticket < share {
        crate::alchemy::CARROT
    } else if ticket >= 600 - share {
        if burning.get(&e.id).is_some_and(|until| *until > time) {
            crate::orchard::BAKED_POTATO
        } else {
            crate::orchard::POTATO
        }
    } else {
        return None;
    };
    Some((e.at, Stack::one(id)))
}

pub(super) fn player_drop(
    e: &Entity,
    time: u64,
    looting: u8,
    burning: &std::collections::BTreeMap<u64, u64>,
) -> Option<(Point, Stack)> {
    if matches!(e.body, Body::Creature(Creature::Rabbit)) {
        let chance = 10 + u64::from(looting.min(3)) * 3;
        return (mix(time ^ e.id.rotate_left(21) ^ 586) % 100 < chance)
            .then_some((e.at, Stack::one(586)));
    }
    if matches!(e.body, Body::Creature(Creature::WitherSkeleton)) {
        let ticket = mix(time ^ e.id.rotate_left(21) ^ 4325) % 200;
        return (ticket < 5 + u64::from(looting.min(3)) * 2).then_some((e.at, Stack::one(4325)));
    }
    vegetable_loot(e, time, looting, burning)
}

impl Life {
    pub(super) fn player_loot(&mut self, e: &Entity, looting: u8) {
        if let Some((at, stack)) = player_drop(e, self.time, looting, &self.burning) {
            self.drop_stack(at, stack);
        }
    }

    pub(super) fn creature_loot(&mut self, e: &Entity, looting: u8) {
        use Creature::*;
        if let Some(stack) = self.carried(e) {
            self.families.eject(e.id);
            self.drop_stack(e.at, stack);
        }
        self.families.pickup_delay.remove(&e.id);
        self.forget_attacker(e.id);
        if e.bee() {
            self.apiary.flight.remove(&e.id);
            self.alchemy.clear_creature(e.id);
        }
        let burning = self
            .burning
            .remove(&e.id)
            .is_some_and(|until| until > self.time);
        let entropy = mix(self.time ^ e.id.rotate_left(21));
        // Give each item its own draw. A second drop or a cooked variant
        // must not change how many units of another item the player gets.
        let roll = |salt: u64, choices: u8| (mix(entropy ^ salt) % u64::from(choices)) as u8;
        // Round the bonus to a whole unit. Give each interior quantity
        // two tickets and each endpoint one, preserving the mean and cap.
        let bonus = |id: u16| match looting.min(3) {
            0 => 0,
            level => roll(u64::from(id) | 1 << 32, 2 * level).div_ceil(2),
        };
        let mut give = |id: u16, count: u8| {
            if count > 0 {
                self.drop_stack(e.at, Stack { id, count, meta: 0 });
            }
        };
        match e.body {
            Body::Young(k) if k.horse_mount() => {
                self.horses.remove(&e.id);
            }
            Body::Creature(k) if k.horse_mount() => {
                match k {
                    SkeletonHorse => give(352, roll(352, 3) + bonus(352)),
                    ZombieHorse => give(367, 2 + roll(367, 2) + bonus(367)),
                    _ => give(334, roll(334, 3) + bonus(334)),
                }
                if let Some(horse) = self.horses.remove(&e.id) {
                    for stack in [horse.tack.saddle, horse.tack.armor].into_iter().flatten() {
                        self.drop_stack(e.at, stack);
                    }
                }
            }
            Body::Creature(Wither) => give(689, 1),
            Body::Creature(WitherSkeleton) => {
                give(263, (roll(263, 3) + bonus(263)).saturating_sub(1));
                give(352, roll(352, 3) + bonus(352));
            }
            Body::Creature(Skeleton) => {
                for id in [262, 352] {
                    give(id, roll(id.into(), 3) + bonus(id));
                }
            }
            Body::Creature(Parrot) => give(288, 1 + roll(288, 2) + bonus(288)),
            Body::Creature(PolarBear) => {
                let (raw, cooked) = if roll(0xb3a4, 4) == 0 {
                    (crate::fish::RAW_SALMON, crate::fish::COOKED_SALMON)
                } else {
                    (349, 350)
                };
                give(
                    if burning { cooked } else { raw },
                    roll(raw.into(), 3) + bonus(raw),
                );
            }
            Body::Creature(Chicken) => {
                give(288, roll(288, 3) + bonus(288));
                give(if burning { 366 } else { 365 }, 1 + bonus(365));
            }
            Body::Creature(Cow | Mooshroom) => {
                give(334, roll(334, 3) + bonus(334));
                give(
                    if burning { 364 } else { 363 },
                    1 + roll(363, 3) + bonus(363),
                );
            }
            Body::Creature(Pig) => {
                give(
                    if burning { 320 } else { 319 },
                    1 + roll(319, 3) + bonus(319),
                );
                if self.saddles.remove(&e.id).is_some() {
                    self.drop_stack(e.at, Stack::one(329));
                }
            }
            Body::Creature(Rabbit) => {
                give(415, roll(415, 2) + bonus(415));
                give(if burning { 412 } else { 411 }, 1 + bonus(411));
            }
            Body::Creature(Sheep) => {
                give(
                    if burning { 424 } else { 423 },
                    1 + roll(423, 2) + bonus(423),
                );
                if !self.environment.shorn.remove(&e.id) && e.fleece & 16 == 0 {
                    self.drop_stack(
                        e.at,
                        Stack {
                            meta: u64::from(e.fleece & 15),
                            ..Stack::one(35)
                        },
                    );
                }
            }
            Body::Creature(Cat) => give(287, roll(287, 3)),
            Body::Creature(Spider | CaveSpider) => {
                give(287, roll(287, 3) + bonus(287));
                give(375, roll(375, 3).saturating_sub(1) + bonus(375));
            }
            Body::Creature(Ghast) => {
                give(370, roll(370, 2) + bonus(370));
                give(289, roll(289, 3) + bonus(289));
            }
            Body::Creature(Pigman) => {
                give(367, roll(367, 2) + bonus(367));
                give(371, roll(371, 2) + bonus(371));
            }
            Body::Creature(Creeper) => give(289, roll(289, 3) + bonus(289)),
            Body::Creature(Zombie) | Body::Young(Zombie) => give(367, roll(367, 3) + bonus(367)),
            Body::Creature(Blaze) => give(369, roll(369, 2) + bonus(369)),
            Body::Creature(Enderman) => give(368, roll(368, 2) + bonus(368)),
            // Keep the existing squid draw. A sac now needs one crafting step
            // before it becomes black dye, without changing its quantity.
            Body::Creature(Squid) => give(601, 1 + roll(351, 3) + bonus(351)),
            Body::Creature(GlowSquid) => give(602, 1 + roll(602, 3) + bonus(602)),
            // Looting adds one favorable draw per level, never a second shell.
            Body::Creature(Shulker) => give(683, u8::from(roll(683, 16) < 8 + looting.min(3))),
            Body::Creature(Turtle) => give(4282, roll(4282, 3) + bonus(4282)),
            Body::Creature(Dolphin) => {
                give(if burning { 350 } else { 349 }, roll(349, 2) + bonus(349))
            }
            Body::Creature(kind @ (Cod | Salmon | TropicalFish | Pufferfish)) => {
                let item = match kind {
                    Cod if burning => 350,
                    Cod => 349,
                    Salmon if burning => crate::fish::COOKED_SALMON,
                    Salmon => crate::fish::RAW_SALMON,
                    TropicalFish => crate::fish::REEF,
                    _ => crate::fish::PUFFER,
                };
                give(item, 1);
                if roll(351, 20) == 0 {
                    self.drop_stack(
                        e.at,
                        Stack {
                            meta: 15,
                            ..Stack::one(351)
                        },
                    );
                }
                self.swimmers.remove(&e.id);
            }
            Body::Creature(IronGolem) => {
                give(265, 3 + roll(265, 3));
                let count = roll(250, 3);
                if count > 0 {
                    self.drop_stack(
                        e.at,
                        Stack {
                            count,
                            ..farming::POPPY
                        },
                    );
                }
            }
            Body::Creature(CopperGolem) => give(605, 1 + roll(605, 3) + bonus(605)),
            Body::Creature(SnowGolem) => give(332, roll(332, 16)),
            Body::Young(Slime) => give(341, roll(341, 3) + bonus(341)),
            Body::Young(MagmaCube) if e.fleece & 3 == 0 => give(378, 1 + bonus(378)),
            Body::Creature(MagmaCube) if e.fleece & 3 != 0 => {
                give(378, (roll(378, 4) + bonus(378)).saturating_sub(2))
            }
            Body::Creature(Wolf | Villager | Silverfish | Slime | MagmaCube) | Body::Young(_) => (),
            _ => (),
        }
    }
}
