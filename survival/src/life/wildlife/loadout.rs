//! Assign a kit once, independently of subsequent AI decisions or observers.
use super::*;

impl Life {
    /// Called after natural placement. Eggs, commands and converted residents
    /// retain their explicit body and equipment.
    pub fn equip_raider(&mut self, seed: u64, kind: Creature) {
        let Some(e) = self.entities.last_mut() else {
            return;
        };
        if !matches!(e.body, Body::Creature(k) | Body::Young(k) if k == kind)
            || e.zombie_villager().is_some()
        {
            return;
        }
        let Some((kit, young)) = outfit(kind, seed, self.rules.difficulty, self.time) else {
            return;
        };
        e.kit = kit;
        if young {
            e.body = Body::Young(kind);
        }
    }
}

fn outfit(kind: Creature, seed: u64, difficulty: Difficulty, age: u64) -> Option<(MobKit, bool)> {
    use Creature::*;
    use Weapon::*;
    let undead = matches!(kind, Zombie | Husk | Pigman | Frostbite | Drowned);
    if !undead && !matches!(kind, Skeleton | Stray | Bogged | Parched) {
        return None;
    }
    let roll = |salt: u64| mix(seed ^ salt) % 10000;
    let hard = difficulty == Difficulty::Hard;
    let young = undead && roll(0xa61) < 500;
    let mut kit = MobKit::default().with_left_handed(roll(0x4400) < 500);
    let hand = roll(0x51d);
    let weapon = match kind {
        Frostbite if hand < 2500 => Some(IceBall),
        Drowned if hand < 625 => Some(Trident),
        Drowned if hand < 1000 => Some(FishingRod),
        Pigman if hand < 500 => Some(GoldenSpear),
        Husk if roll(0x562) < 1000 => Some(IronSpear),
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
    if !matches!(kind, Frostbite | Drowned | Pigman) {
        // Time in this dimension approximates regional inhabitance. Do not
        // let skipping the night with the world clock reroll fresh arrivals.
        let age = age.min(3_600_000);
        let chance = match difficulty {
            Difficulty::Normal => age * 1500 / 3_600_000,
            Difficulty::Hard => 180 + age * 1320 / 3_600_000,
            _ => 0,
        };
        if roll(0xd345) < chance {
            let material = match roll(0xc161) {
                0..=2449 => ArmorMaterial::Leather,
                2450..=5699 => ArmorMaterial::Gold,
                5700..=8799 => ArmorMaterial::Copper,
                8800..=9799 => ArmorMaterial::Chain,
                9800..=9989 => ArmorMaterial::Iron,
                _ => ArmorMaterial::Diamond,
            };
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
    /// The infection inventory has its own armor, enchantments and wear.
    /// Its projected kit must not give a second layer of protection.
    pub(in crate::life) fn physical_damage(&self, damage: u8) -> u8 {
        if self.closed_shell() {
            return self.shell_damage(damage);
        }
        if matches!(self.body, Body::Creature(Creature::SulfurCube)) && self.fleece & 16 != 0 {
            return 0;
        }
        if damage == 0 || self.zombie_villager().is_some() {
            return damage;
        }
        let mut armor = if matches!(self.body, Body::Creature(Creature::Wither)) {
            4
        } else if matches!(
            self.body,
            Body::Creature(Creature::MagmaCube) | Body::Young(Creature::MagmaCube)
        ) {
            i32::from(self.cube_size().unwrap()) * 3
        } else {
            0
        };
        let mut toughness = 0;
        for i in 0..4 {
            let (points, hard) = match self.kit.armor(i) {
                ArmorMaterial::None => continue,
                ArmorMaterial::Leather => ([1, 3, 2, 1], 0),
                ArmorMaterial::Gold => ([2, 5, 3, 1], 0),
                ArmorMaterial::Copper | ArmorMaterial::Chain => ([2, 5, 4, 1], 0),
                ArmorMaterial::Iron => ([2, 6, 5, 2], 0),
                ArmorMaterial::Diamond => ([3, 8, 6, 3], 2),
                ArmorMaterial::Netherite => ([3, 8, 6, 3], 3),
            };
            armor += points[i];
            toughness += hard;
        }
        if armor == 0 {
            return damage;
        }
        let raw = f32::from(damage);
        let armor = armor as f32;
        let protection = (armor - 4. * raw / (8. + toughness as f32)).clamp(armor * 0.2, 20.);
        (raw * (1. - protection / 25.)).round().max(1.) as u8
    }
}
