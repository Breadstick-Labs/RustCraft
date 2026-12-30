//! Assign a kit once, independently of subsequent AI decisions or observers.
use super::*;

#[cfg(test)]
mod piglins;

impl Life {
    /// Called after natural placement and for ordinary undead or piglin eggs.
    /// Fixed encounters and converted residents retain their own equipment.
    pub fn equip_raider(&mut self, seed: u64, kind: Creature) {
        let Some(e) = self.entities.last_mut() else {
            return;
        };
        if !matches!(e.body, Body::Creature(k) | Body::Young(k) if k == kind)
            || e.zombie_villager().is_some()
        {
            return;
        }
        self.recovery
            .roll_scavenger(e.id, kind, seed, self.rules.difficulty, self.time);
        let outfit = outfit(kind, seed, self.rules.difficulty, self.time);
        if let Some((kit, young)) = outfit {
            e.kit = kit;
            if young {
                e.body = Body::Young(kind);
            }
        }
        self.recovery
            .enchant_spawn(e, kind, seed, self.rules.difficulty, self.time);
        if outfit.is_some() {
            self.roll_horde(seed);
        }
    }
}

pub(super) fn young_undead(seed: u64) -> bool {
    mix(seed ^ 0xa61) % 10000 < 500
}

// Use the same local difficulty approximation for armor and scavenging.
pub(super) fn regional_chance(difficulty: Difficulty, age: u64, maximum: u64) -> u64 {
    let age = age.min(3_600_000);
    let initial = match difficulty {
        Difficulty::Normal => 0,
        Difficulty::Hard => maximum * 12 / 100,
        _ => return 0,
    };
    initial + age * (maximum - initial) / 3_600_000
}

/// Treasure guards keep their assigned weapons. Handedness and each
/// gold piece use the same independent draws as natural Piglins.
pub(super) fn piglin_kit(seed: u64, weapon: Weapon) -> MobKit {
    let roll = |salt: u64| mix(seed ^ salt) % 10000;
    let mut kit = MobKit::default()
        .with_left_handed(roll(0x4400) < 500)
        .with_weapon(weapon);
    if !matches!(weapon, Weapon::Bare | Weapon::GoldenAxe) {
        for slot in 0..4 {
            if roll(0x305 + slot as u64) < 1000 {
                kit = kit.with_armor(slot, ArmorMaterial::Gold);
            }
        }
    }
    kit
}

/// A uniform starting tier (0..=2) plus three independent 10.87% upgrades,
/// rounded to the nearest of 10,000 draws. Keep gold before copper in the
/// seeded intervals so existing patient rolls change as little as possible.
pub(super) fn armor_material(draw: u64) -> ArmorMaterial {
    match draw {
        0..=2359 => ArmorMaterial::Leather,
        2360..=5688 => ArmorMaterial::Gold,
        5689..=8912 => ArmorMaterial::Copper,
        8913..=9885 => ArmorMaterial::Chain,
        9886..=9995 => ArmorMaterial::Iron,
        _ => ArmorMaterial::Diamond,
    }
}

/// Natural arrivals and lightning conversions share a one-in-twenty
/// chance for a spear. An unmodified Pigman kit already carries a sword.
pub(super) fn pigman_kit(seed: u64) -> MobKit {
    let kit = MobKit::default();
    if mix(seed ^ 0x51d) % 10_000 < 500 {
        kit.with_weapon(Weapon::GoldenSpear)
    } else {
        kit
    }
}

pub(super) fn outfit(
    kind: Creature,
    seed: u64,
    difficulty: Difficulty,
    age: u64,
) -> Option<(MobKit, bool)> {
    use Creature::*;
    use Weapon::*;
    let roll = |salt: u64| mix(seed ^ salt) % 10000;
    if kind == Piglin {
        if roll(0xa61) < 2000 {
            // The default hand inherits an adult crossbow on old saves.
            return Some((piglin_kit(seed, Bare), true));
        }
        let weapon = match roll(0x51d) {
            0..=4999 => Crossbow,
            5000..=9499 => GoldenSword,
            _ => GoldenSpear,
        };
        return Some((piglin_kit(seed, weapon), false));
    }
    let undead = matches!(kind, Zombie | Husk | Pigman | Frostbite | Drowned);
    if !undead && !matches!(kind, Skeleton | Stray | Bogged | Parched) {
        return None;
    }
    let hard = difficulty == Difficulty::Hard;
    let young = undead && young_undead(seed);
    let left_handed = roll(0x4400) < 500;
    if kind == Pigman {
        return Some((pigman_kit(seed).with_left_handed(left_handed), young));
    }
    let mut kit = MobKit::default().with_left_handed(left_handed);
    if kind == Drowned {
        kit = kit.with_shell(roll(0x5e11) < 300);
    }
    let hand = roll(0x51d);
    let weapon = match kind {
        Frostbite if hand < 2500 => Some(IceBall),
        Drowned if hand < 625 => Some(Trident),
        Drowned if hand < 1000 => Some(FishingRod),
        // A natural mounted Husk receives its guaranteed spear only after
        // both camel seats fit. Pedestrians use the ordinary zombie roll.
        Husk | Zombie if hand < if hard { 500 } else { 100 } => Some(match mix(seed ^ 0x345) % 6 {
            0 => IronSword,
            1 => IronSpear,
            _ => IronShovel,
        }),
        _ => None,
    };
    if let Some(weapon) = weapon {
        kit = kit.with_weapon(weapon);
    }
    if !matches!(kind, Frostbite | Drowned) {
        // Time in this dimension approximates regional inhabitance. Do not
        // let skipping the night with the world clock reroll fresh arrivals.
        let chance = regional_chance(difficulty, age, 1500);
        if roll(0xd345) < chance {
            let material = armor_material(roll(0xc161));
            for i in 0..4 {
                kit = kit.with_armor(i, material);
                if roll(0x305 + i as u64) >= if hard { 9000 } else { 7500 } {
                    break;
                }
            }
        }
    }
    Some((kit, young))
}

impl Entity {
    pub(in crate::life) fn armor_stats(&self, kit: MobKit) -> (u8, u8) {
        let mut armor = if self.zombie_family()
            || matches!(
                self.body,
                Body::Creature(Creature::Pigman) | Body::Young(Creature::Pigman)
            ) {
            2
        } else if self.closed_shell() {
            20
        } else if self.killer_rabbit() {
            8
        } else if matches!(self.body, Body::Creature(Creature::Wither)) {
            4
        } else if matches!(
            self.body,
            Body::Creature(Creature::MagmaCube) | Body::Young(Creature::MagmaCube)
        ) {
            self.cube_size().unwrap() * 3
        } else {
            0
        };
        let mut toughness = 0;
        for i in 0..4 {
            let (points, hard) = match kit.armor(i) {
                ArmorMaterial::None => continue,
                ArmorMaterial::Leather => ([1, 3, 2, 1], 0),
                ArmorMaterial::Gold => ([2, 5, 3, 1], 0),
                ArmorMaterial::Copper => ([2, 4, 3, 1], 0),
                ArmorMaterial::Chain => ([2, 5, 4, 1], 0),
                ArmorMaterial::Iron => ([2, 6, 5, 2], 0),
                ArmorMaterial::Diamond => ([3, 8, 6, 3], 2),
                ArmorMaterial::Netherite => ([3, 8, 6, 3], 3),
            };
            armor += points[i];
            toughness += hard;
        }
        (armor, toughness)
    }
}
