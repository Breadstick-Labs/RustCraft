//! A resident's equipment is authoritative, even while the actor is
//! outside every observer's view. The common inherited kit encodes as zero.
use super::{Body, Creature};
use serde::{Deserialize, Serialize};

macro_rules! weapons {
    ($($name:ident),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        #[repr(u8)]
        pub enum Weapon { $($name),+ }
        impl Weapon {
            pub const ALL: &'static [Self] = &[$(Self::$name),+];
            pub fn name(self) -> &'static str {
                match self { $(Self::$name => stringify!($name)),+ }
            }
        }
    }
}

// Appended in save order. An explicit Bare still suppresses an inherited bow.
weapons! {
    Bare, Bow, Crossbow, Trident, WoodenSpear, StoneSpear, CopperSpear,
    IronSpear, GoldenSpear, DiamondSpear, NetheriteSpear, WoodenSword, StoneSword,
    IronSword, GoldenSword, DiamondSword, IronShovel, IronAxe, GoldenAxe,
    Potion, Totem, IceBall, FishingRod, FungusRod,
}

impl Weapon {
    pub fn spear(self) -> bool {
        matches!(
            self,
            Self::WoodenSpear
                | Self::StoneSpear
                | Self::CopperSpear
                | Self::IronSpear
                | Self::GoldenSpear
                | Self::DiamondSpear
                | Self::NetheriteSpear
        )
    }

    fn inherited(kind: Creature) -> Self {
        use Creature::*;
        match kind {
            Skeleton | Stray | Bogged | Parched | Illusioner => Self::Bow,
            Pigman => Self::GoldenSword,
            WitherSkeleton => Self::StoneSword,
            Piglin | Pillager => Self::Crossbow,
            PiglinBrute => Self::GoldenAxe,
            Vindicator => Self::IronAxe,
            Vex => Self::IronSword,
            Witch => Self::Potion,
            _ => Self::Bare,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum ArmorMaterial {
    None,
    Leather,
    Chain,
    Iron,
    Gold,
    Diamond,
    Netherite,
    Copper,
}

impl ArmorMaterial {
    pub const ALL: [Self; 8] = [
        Self::None,
        Self::Leather,
        Self::Chain,
        Self::Iron,
        Self::Gold,
        Self::Diamond,
        Self::Netherite,
        Self::Copper,
    ];
}

// 0..4 weapon override, 5 handedness, 6..17 armor, 18 offhand nautilus shell.
// 19..20 are transient gold hand poses on the visible copy only.
#[derive(
    Clone, Copy, Default, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
#[serde(try_from = "u32", into = "u32")]
pub struct MobKit(u32);

impl From<MobKit> for u32 {
    fn from(kit: MobKit) -> Self {
        kit.0
    }
}

impl TryFrom<u32> for MobKit {
    type Error = &'static str;
    fn try_from(bits: u32) -> Result<Self, Self::Error> {
        if bits >> 21 != 0 || (bits & 31) as usize > Weapon::ALL.len() {
            return Err("unknown equipment code");
        }
        let kit = Self(bits);
        if kit.has_shell() && kit.shows_gold() {
            return Err("incompatible offhand items");
        }
        Ok(kit)
    }
}

impl MobKit {
    pub fn inspecting_gold(self) -> bool {
        self.0 & (1 << 19) != 0
    }

    pub fn keeping_gold(self) -> bool {
        self.0 & (1 << 20) != 0
    }

    pub(super) fn shows_gold(self) -> bool {
        self.inspecting_gold() || self.keeping_gold()
    }

    pub(super) fn project_gold(&mut self, inspecting: bool, keeping: bool) {
        self.0 |= u32::from(inspecting) << 19 | u32::from(keeping) << 20;
    }

    pub fn has_shell(self) -> bool {
        self.0 & (1 << 18) != 0
    }

    #[must_use]
    pub fn with_shell(self, shell: bool) -> Self {
        Self((self.0 & !(1 << 18)) | u32::from(shell) << 18)
    }

    pub fn weapon(self, kind: Creature) -> Weapon {
        let field = (self.0 & 31) as usize;
        if field == 0 {
            Weapon::inherited(kind)
        } else {
            Weapon::ALL[field - 1]
        }
    }

    #[must_use]
    pub fn with_weapon(self, weapon: Weapon) -> Self {
        Self((self.0 & !31) | (weapon as u32 + 1))
    }

    pub fn left_handed(self) -> bool {
        self.0 & 32 != 0
    }

    #[must_use]
    pub fn with_left_handed(self, left: bool) -> Self {
        Self((self.0 & !32) | u32::from(left) << 5)
    }

    /// Slots are ordered head, chest, legs, feet, like player armor.
    pub fn armor(self, slot: usize) -> ArmorMaterial {
        assert!(slot < 4);
        ArmorMaterial::ALL[((self.0 >> (6 + slot * 3)) & 7) as usize]
    }

    #[must_use]
    pub fn with_armor(self, slot: usize, armor: ArmorMaterial) -> Self {
        assert!(slot < 4);
        let shift = 6 + slot * 3;
        Self((self.0 & !(7 << shift)) | ((armor as u32) << shift))
    }
}

impl crate::life::Actor {
    pub fn valid_gold_pose(&self) -> bool {
        if !self.kit.shows_gold() {
            return true;
        }
        self.id != 0
            && self.health > 0
            && !self.kit.has_shell()
            && match self.body {
                Body::Creature(Creature::Piglin) => !self.kit.keeping_gold(),
                Body::Young(Creature::Piglin) => self.weapon() == Weapon::Bare,
                Body::Young(Creature::Pigman) => {
                    self.kit.keeping_gold()
                        && !self.kit.inspecting_gold()
                        && self.weapon() == Weapon::Bare
                }
                _ => false,
            }
    }

    pub fn carries_shell(&self) -> bool {
        use Creature::{Drowned, Frostbite, Zombie};
        // Only Drowned spawn with one, but freezing keeps both hands
        // through the intermediate Zombie and the final Frostbite.
        self.kit.has_shell()
            && matches!(
                self.body,
                Body::Creature(Drowned | Zombie | Frostbite)
                    | Body::Young(Drowned | Zombie | Frostbite)
            )
            && self.zombie_villager().is_none()
    }

    pub fn weapon(&self) -> Weapon {
        match self.body {
            Body::Creature(kind) | Body::Young(kind) => self.kit.weapon(kind),
            _ => Weapon::Bare,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn equipment_round_trips_without_crossing_slots() {
        let plain = MobKit::default();
        assert_eq!(plain.weapon(Creature::Skeleton), Weapon::Bow);
        assert_eq!(plain.weapon(Creature::Pig), Weapon::Bare);
        assert!(MobKit::try_from(31).is_err());
        assert!(MobKit::try_from(1 << 21).is_err());
        for flags in [1 << 19, 1 << 20, 3 << 19] {
            assert!(MobKit::try_from(flags).is_ok());
            assert!(MobKit::try_from(flags | 1 << 18).is_err());
        }
        assert!(!plain.has_shell());
        for &weapon in Weapon::ALL {
            for left in [false, true] {
                for slot in 0..4 {
                    for material in ArmorMaterial::ALL {
                        let kit = plain
                            .with_weapon(weapon)
                            .with_left_handed(left)
                            .with_armor(slot, material);
                        let bytes = serde_json::to_vec(&kit).unwrap();
                        let loaded = MobKit::try_from(u32::from(kit.with_shell(true))).unwrap();
                        assert!(loaded.has_shell());
                        assert_eq!(loaded.with_shell(false), kit);
                        let restored = serde_json::from_slice::<MobKit>(&bytes).unwrap();
                        assert_eq!(restored.weapon(Creature::Skeleton), weapon);
                        assert_eq!(restored.left_handed(), left);
                        for j in 0..4 {
                            assert_eq!(
                                restored.armor(j),
                                if j == slot {
                                    material
                                } else {
                                    ArmorMaterial::None
                                }
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn residents_without_kit_keep_their_weapon_and_old_health() {
        let mut life = super::super::Life::default();
        life.entity([0.; 3], Body::Creature(Creature::Skeleton), 13);
        let mut value = serde_json::to_value(&life.entities[0]).unwrap();
        value.as_object_mut().unwrap().remove("kit");
        let actor: crate::life::Entity = serde_json::from_value(value).unwrap();
        assert_eq!(actor.health, 13);
        assert_eq!(actor.weapon(), Weapon::Bow);
    }
}
