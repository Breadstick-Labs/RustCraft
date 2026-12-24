//! A resident's equipment is authoritative, even while the actor is
//! outside every observer's view. The common inherited kit encodes as zero.
use super::{Body, Creature, Entity};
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
    Potion, Totem, IceBall, FishingRod,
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

// 0..4 weapon override, 5 handedness, 6..17 head, chest, legs and boots.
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
        if bits >> 18 != 0 || (bits & 31) as usize > Weapon::ALL.len() {
            return Err("unknown equipment code");
        }
        Ok(Self(bits))
    }
}

impl MobKit {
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

impl Entity {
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
        assert!(MobKit::try_from(1 << 18).is_err());
        for &weapon in Weapon::ALL {
            for left in [false, true] {
                for slot in 0..4 {
                    for material in ArmorMaterial::ALL {
                        let kit = plain
                            .with_weapon(weapon)
                            .with_left_handed(left)
                            .with_armor(slot, material);
                        let bytes = serde_json::to_vec(&kit).unwrap();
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
        let actor: Entity = serde_json::from_value(value).unwrap();
        assert_eq!(actor.health, 13);
        assert_eq!(actor.weapon(), Weapon::Bow);
    }
}
