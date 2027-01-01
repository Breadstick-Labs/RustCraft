//! Type-level traits shared by the simulation, replication clients and Studio.
//! Legacy discriminants retain their append-only order in `Creature`.
//! The dragon uses its own fight state. Infection and metamorphosis remain
//! states of a zombie and a young frog, respectively, in saved worlds.
use crate::eggs::Access;
use serde::{Deserialize, Serialize};
mod forms;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Population {
    Animal,
    Monster,
    Ambient,
    Axolotl,
    Water,
    CaveWater,
    Fish,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Movement {
    Walk,
    Fly,
    Swim,
    Amphibious,
    Hop,
    Skim,
    Fixed,
}

#[derive(Clone, Copy, Debug)]
pub struct Species {
    pub kind: Creature,
    pub key: &'static str,
    pub egg: Access,
    pub name: &'static str,
    pub population: Population,
    pub movement: Movement,
    /// Width, height and eye above feet. Individual states such as an
    /// inflated fish or a peeking shulker can override these bounds.
    pub adult: [f32; 3],
    pub young: Option<[f32; 3]>,
    pub health: u16,
    pub follow_range: u8,
    pub hit: u8,
    pub head_yaw: u8,
    pub head_pitch: u8,
}

impl Species {
    pub fn dimensions(&self, young: bool) -> [f32; 3] {
        match self.young {
            Some(size) if young => size,
            _ => self.adult,
        }
    }
}

macro_rules! bestiary {
    ($( $id:ident $code:literal $egg:expr, $key:literal $name:literal $pop:ident $gait:ident
        $size:expr, $small:expr, $hp:literal $range:literal $hit:literal $yaw:literal $pitch:literal; )+) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[repr(u8)]
        pub enum Creature { $($id = $code,)+ }

        // The editor uses alphabetical order. Packet IDs are explicitly
        // assigned and the historical JSON spelling is a separate contract.
        impl Serialize for Creature {
            fn serialize<S: serde::Serializer>(&self, out: S) -> Result<S::Ok, S::Error> {
                if out.is_human_readable() {
                    out.serialize_str(self.symbol())
                } else {
                    out.serialize_u8(*self as u8)
                }
            }
        }

        impl<'de> Deserialize<'de> for Creature {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                if d.is_human_readable() {
                    match String::deserialize(d)?.as_str() {
                        $(stringify!($id) => Ok(Self::$id),)+
                        _ => Err(serde::de::Error::custom("Unknown saved species")),
                    }
                } else {
                    match u8::deserialize(d)? {
                        $($code => Ok(Self::$id),)+
                        _ => Err(serde::de::Error::custom("Unknown creature ID")),
                    }
                }
            }
        }

        impl Creature {
            pub const ALL: &'static [Self] = &[$(Self::$id),+];

            pub fn ambient_flyer(self) -> bool {
                let def = self.species();
                def.population == Population::Ambient && def.movement == Movement::Fly
            }

            pub const fn symbol(self) -> &'static str {
                match self { $(Self::$id => stringify!($id),)+ }
            }

            pub const fn species(self) -> &'static Species {
                match self {
                    $(Self::$id => &Species {
                        kind: Self::$id, key: $key, name: $name, egg: $egg,
                        population: Population::$pop, movement: Movement::$gait,
                        adult: $size, young: $small, health: $hp, follow_range: $range,
                        hit: $hit, head_yaw: $yaw, head_pitch: $pitch,
                    },)+
                }
            }

            pub fn from_key(key: &str) -> Option<Self> {
                match key {
                    $($key => Some(Self::$id),)+
                    _ => None,
                }
            }
        }
    }
}

bestiary! {
    // Symbol, stable byte, egg availability (item code and Creative slot),
    // key, name, population, movement, adult and juvenile bounds, then
    // normal health, follow range, contact damage and head travel (degrees).
    Allay 37 Access::Creative(166, 63), "allay" "Allay" Animal Fly
        [0.35, 0.6, 0.36], None, 20 16 2 75 40;
    Armadillo 38 Access::Creative(132, 29), "armadillo" "Armadillo" Animal Walk
        [0.7, 0.65, 0.26], Some([0.42, 0.39, 0.21875]), 12 16 0 32 40;
    ArmorStand 90 Access::None, "armor_stand" "Armor Stand" Other Fixed
        [0.5, 1.975, 1.7775], None, 20 0 0 0 0;
    Axolotl 39 Access::Creative(174, 71), "axolotl" "Axolotl" Axolotl Amphibious
        [0.75, 0.42, 0.2751], Some([0.375, 0.21, 0.09375]), 14 16 2 1 1;
    Bat 40 Access::Creative(139, 36), "bat" "Bat" Ambient Fly
        [0.5, 0.9, 0.45], None, 6 16 0 75 40;
    Bee 27 Access::Creative(127, 28), "bee" "Bee" Animal Fly
        [0.55, 0.5, 0.3], Some([0.275, 0.25, 0.15]), 10 16 2 75 40;
    Blaze 17 Access::Creative(61, 17), "blaze" "Blaze" Monster Fly
        [0.6, 1.8, 1.53], None, 20 48 6 75 40;
    Bogged 30 Access::Creative(150, 47), "bogged" "Bogged" Monster Walk
        [0.6, 1.99, 1.74], None, 16 16 2 75 40;
    Breeze 31 Access::Creative(161, 58), "breeze" "Breeze" Monster Hop
        [0.6, 1.77, 1.3452], None, 30 24 3 30 40;
    Camel 41 Access::Creative(185, 82), "camel" "Camel" Animal Walk
        [1.7, 2.375, 2.275], Some([0.95, 1.4, 1.38]), 32 16 0 30 40;
    CamelHusk 42 Access::Creative(186, 83), "camel_husk" "Camel Husk" Monster Walk
        [1.7, 2.375, 2.275], None, 32 16 0 30 40;
    Cat 43 Access::Creative(136, 33), "cat" "Cat" Animal Walk
        [0.6, 0.7, 0.35], Some([0.3, 0.35, 0.34375]), 10 16 3 75 40;
    CaveSpider 13 Access::Creative(59, 13), "cave_spider" "Cave Spider" Monster Walk
        [0.7, 0.5, 0.45], None, 12 16 2 75 40;
    Chicken 4 Access::Creative(93, 3), "chicken" "Chicken" Animal Walk
        [0.4, 0.7, 0.644], Some([0.3, 0.4, 0.28125]), 4 16 0 75 40;
    Cod 23 Access::Creative(122, 24), "cod" "Cod" Fish Swim
        [0.5, 0.3, 0.195], None, 3 16 0 75 40;
    CopperGolem 44 Access::Creative(162, 59), "copper_golem" "Copper Golem" Other Walk
        [0.49, 0.98, 0.8125], None, 12 16 0 75 40;
    Cow 2 Access::Creative(92, 2), "cow" "Cow" Animal Walk
        [0.9, 1.4, 1.3], Some([0.45, 0.7, 0.69]), 10 16 0 75 40;
    Creaking 45 Access::Creative(164, 61), "creaking" "Creaking" Monster Walk
        [0.9, 2.7, 2.3], None, 1 32 3 75 40;
    Creeper 7 Access::Creative(50, 11), "creeper" "Creeper" Monster Walk
        [0.6, 1.7, 1.445], None, 20 16 2 75 40;
    Dolphin 46 Access::Creative(175, 72), "dolphin" "Dolphin" Water Swim
        [0.9, 0.6, 0.3], Some([0.585, 0.39, 0.09375]), 10 16 3 1 1;
    Donkey 47 Access::Creative(180, 77), "donkey" "Donkey" Animal Walk
        [1.39648, 1.5, 1.425], Some([0.69824, 0.75, 0.7125]), 30 16 0 75 40;
    Drowned 48 Access::Creative(153, 50), "drowned" "Drowned" Monster Amphibious
        [0.6, 1.95, 1.74], Some([0.49, 0.98, 0.775]), 20 35 3 75 40;
    ElderGuardian 49 Access::Creative(179, 76), "elder_guardian" "Elder Guardian" Monster Swim
        [1.9975, 1.9975, 0.99875], None, 80 16 8 75 180;
    Enderman 16 Access::Creative(58, 16), "enderman" "Enderman" Monster Walk
        [0.6, 2.9, 2.55], None, 40 64 7 75 40;
    Endermite 50 Access::Creative(169, 66), "endermite" "Endermite" Monster Walk
        [0.4, 0.3, 0.13], None, 8 16 2 75 40;
    Evoker 51 Access::Creative(157, 54), "evoker" "Evoker" Monster Walk
        [0.6, 1.95, 1.6575], None, 24 12 2 75 40;
    Fox 52 Access::Creative(140, 37), "fox" "Fox" Animal Walk
        [0.6, 0.7, 0.4], Some([0.36, 0.42, 0.34375]), 10 32 2 75 40;
    Frog 33 Access::Creative(171, 68), "frog" "Frog" Animal Amphibious
        [0.5, 0.5, 0.425], Some([0.4, 0.3, 0.195]), 10 16 10 5 40;
    Frostbite 53 Access::Creative(152, 49), "frostbite" "Frostbite" Monster Walk
        [0.6, 1.95, 1.74], Some([0.49, 0.98, 0.775]), 24 35 3 75 40;
    Ghast 18 Access::Creative(56, 18), "ghast" "Ghast" Monster Fly
        [4.0, 4.0, 2.6], None, 10 100 0 75 40;
    Giant 54 Access::None, "giant" "Giant" Monster Walk
        [3.6, 12.0, 10.44], None, 100 16 50 75 40;
    GlowSquid 26 Access::Creative(125, 27), "glow_squid" "Glow Squid" CaveWater Swim
        [0.8, 0.8, 0.4], Some([0.5, 0.5, 0.37]), 10 16 0 75 40;
    Goat 55 Access::Creative(138, 35), "goat" "Goat" Animal Walk
        [0.9, 1.3, 1.105], Some([0.45, 0.65, 0.59375]), 10 16 2 15 40;
    Guardian 56 Access::Creative(178, 75), "guardian" "Guardian" Monster Swim
        [0.85, 0.85, 0.425], None, 30 16 6 75 180;
    HappyGhast 32 Access::Creative(189, 86), "happy_ghast" "Happy Ghast" Animal Fly
        [4.0, 4.0, 2.6], Some([0.95, 0.95, 0.46875]), 20 16 0 75 40;
    Hoglin 57 Access::Creative(144, 41), "hoglin" "Hoglin" Monster Walk
        [1.39648, 1.4, 1.19], Some([0.75, 0.85, 0.625]), 40 16 6 75 40;
    Horse 21 Access::Creative(100, 22), "horse" "Horse" Animal Walk
        [1.39648, 1.6, 1.52], Some([0.97754, 1.12, 1.064]), 30 16 0 75 40;
    Husk 28 Access::Creative(148, 45), "husk" "Husk" Monster Walk
        [0.6, 1.95, 1.74], Some([0.49, 0.98, 0.825]), 20 35 3 75 40;
    Illusioner 58 Access::None, "illusioner" "Illusioner" Monster Walk
        [0.6, 1.95, 1.6575], None, 32 18 2 75 40;
    IronGolem 59 Access::Creative(163, 60), "iron_golem" "Iron Golem" Other Walk
        [1.4, 2.7, 2.295], None, 100 16 15 75 40;
    LanternMoth 88 Access::Command(192), "lantern_moth" "Lantern Moth" Ambient Fly
        [0.5, 0.9, 0.45], None, 6 16 0 60 30;
    Llama 60 Access::Creative(182, 79), "llama" "Llama" Animal Walk
        [0.9, 1.87, 1.7765], Some([0.45, 0.935, 0.88825]), 30 16 0 75 40;
    MagmaCube 20 Access::Creative(62, 20), "magma_cube" "Magma Cube" Monster Hop
        [1.04, 1.04, 0.65], Some([0.52, 0.52, 0.325]), 16 16 2 75 0;
    Mannequin 89 Access::None, "mannequin" "Mannequin" Other Fixed
        [0.6, 1.8, 1.62], None, 20 0 0 0 0;
    Mooshroom 5 Access::Creative(96, 4), "mooshroom" "Mooshroom" Animal Walk
        [0.9, 1.4, 1.3], Some([0.45, 0.7, 0.69]), 10 16 0 75 40;
    Mule 61 Access::Creative(181, 78), "mule" "Mule" Animal Walk
        [1.39648, 1.6, 1.52], Some([0.69824, 0.8, 0.76]), 30 16 0 75 40;
    Nautilus 62 Access::Creative(176, 73), "nautilus" "Nautilus" Water Swim
        [0.875, 0.95, 0.2751], Some([0.4375, 0.475, 0.13755]), 15 16 3 75 40;
    Ocelot 63 Access::Creative(133, 30), "ocelot" "Ocelot" Animal Walk
        [0.6, 0.7, 0.595], Some([0.3, 0.35, 0.34375]), 10 16 3 75 40;
    Panda 64 Access::Creative(141, 38), "panda" "Panda" Animal Walk
        [1.3, 1.25, 1.0625], Some([0.65, 0.625, 0.28125]), 20 16 6 75 40;
    Parched 65 Access::Creative(151, 48), "parched" "Parched" Monster Walk
        [0.6, 1.99, 1.74], None, 16 16 2 75 40;
    Parrot 66 Access::Creative(137, 34), "parrot" "Parrot" Animal Fly
        [0.5, 0.9, 0.54], None, 6 16 3 75 40;
    Phantom 67 Access::Creative(154, 51), "phantom" "Phantom" Monster Fly
        [0.9, 0.5, 0.175], None, 20 16 2 75 40;
    Pig 3 Access::Creative(90, 0), "pig" "Pig" Animal Walk
        [0.9, 0.9, 0.765], Some([0.45, 0.45, 0.40625]), 10 16 0 75 40;
    Piglin 68 Access::Creative(142, 39), "piglin" "Piglin" Monster Walk
        [0.6, 1.95, 1.79], Some([0.49, 0.98, 0.78]), 16 16 5 75 40;
    PiglinBrute 69 Access::Creative(143, 40), "piglin_brute" "Piglin Brute" Monster Walk
        [0.6, 1.95, 1.79], None, 50 12 7 75 40;
    Pigman 19 Access::Creative(57, 19), "zombified_piglin" "Zombified Piglin" Monster Walk
        [0.6, 1.95, 1.79], Some([0.49, 0.98, 0.78]), 20 35 5 75 40;
    Pillager 70 Access::Creative(155, 52), "pillager" "Pillager" Monster Walk
        [0.6, 1.95, 1.6575], None, 24 32 5 75 40;
    PolarBear 71 Access::Creative(134, 31), "polar_bear" "Polar Bear" Animal Walk
        [1.4, 1.4, 1.19], Some([0.7, 0.7, 0.34375]), 30 20 6 75 40;
    Pufferfish 25 Access::Creative(124, 26), "pufferfish" "Pufferfish" Fish Swim
        [0.35, 0.35, 0.2275], None, 3 16 0 75 40;
    Rabbit 72 Access::Creative(135, 32), "rabbit" "Rabbit" Animal Hop
        [0.49, 0.6, 0.59], Some([0.24, 0.4, 0.39]), 3 16 3 75 40;
    Ravager 73 Access::Creative(158, 55), "ravager" "Ravager" Monster Walk
        [1.95, 2.2, 1.87], None, 100 32 12 45 40;
    Salmon 24 Access::Creative(123, 25), "salmon" "Salmon" Fish Swim
        [0.7, 0.4, 0.26], None, 3 16 0 75 40;
    Sheep 1 Access::Creative(91, 1), "sheep" "Sheep" Animal Walk
        [0.9, 1.3, 1.235], Some([0.45, 0.65, 0.65625]), 8 16 0 75 40;
    Shulker 36 Access::Creative(170, 67), "shulker" "Shulker" Monster Fixed
        [1.0, 1.0, 0.5], None, 30 16 0 180 180;
    Silverfish 14 Access::Creative(60, 14), "silverfish" "Silverfish" Monster Walk
        [0.4, 0.3, 0.13], None, 8 16 1 75 40;
    Skeleton 12 Access::Creative(51, 10), "skeleton" "Skeleton" Monster Walk
        [0.6, 1.99, 1.74], None, 20 16 2 75 40;
    SkeletonHorse 74 Access::Creative(187, 84), "skeleton_horse" "Skeleton Horse" Animal Walk
        [1.39648, 1.6, 1.52], Some([0.97754, 1.12, 1.064]), 15 16 0 75 40;
    Slime 15 Access::Creative(55, 15), "slime" "Slime" Monster Hop
        [1.04, 1.04, 0.65], Some([0.52, 0.52, 0.325]), 16 16 2 75 0;
    Sniffer 34 Access::Creative(167, 64), "sniffer" "Sniffer" Animal Walk
        [1.9, 1.75, 1.05], Some([0.95, 0.875, 0.525]), 14 16 0 50 40;
    SnowGolem 11 Access::Creative(97, 7), "snow_golem" "Snow Golem" Other Walk
        [0.7, 1.9, 1.7], None, 4 16 0 75 40;
    Spider 6 Access::Creative(52, 12), "spider" "Spider" Monster Walk
        [1.4, 0.9, 0.65], None, 16 16 2 75 40;
    Squid 9 Access::Creative(94, 6), "squid" "Squid" Water Swim
        [0.8, 0.8, 0.4], Some([0.5, 0.5, 0.37]), 10 16 0 75 40;
    Stray 29 Access::Creative(149, 46), "stray" "Stray" Monster Walk
        [0.6, 1.99, 1.74], None, 20 16 2 75 40;
    Strider 75 Access::Creative(147, 44), "strider" "Strider" Animal Skim
        [0.9, 1.7, 1.445], Some([0.45, 0.85, 0.4375]), 20 16 0 75 40;
    SulfurCube 76 Access::Creative(165, 62), "sulfur_cube" "Sulfur Cube" Monster Hop
        [0.98, 0.98, 0.35], Some([0.49, 0.49, 0.175]), 8 16 0 75 0;
    TraderLlama 77 Access::Creative(183, 80), "trader_llama" "Trader Llama" Animal Walk
        [0.9, 1.87, 1.7765], Some([0.45, 0.935, 0.88825]), 30 16 0 75 40;
    TropicalFish 22 Access::Creative(121, 23), "tropical_fish" "Tropical Fish" Fish Swim
        [0.5, 0.4, 0.26], None, 3 16 0 75 40;
    Turtle 35 Access::Creative(173, 70), "turtle" "Turtle" Animal Amphibious
        [1.2, 0.4, 0.34], Some([0.36, 0.12, 0.102]), 30 16 0 75 40;
    Vex 78 Access::Creative(160, 57), "vex" "Vex" Monster Fly
        [0.4, 0.8, 0.51875], None, 14 16 4 75 40;
    Villager 10 Access::Creative(120, 8), "villager" "Villager" Other Walk
        [0.6, 1.95, 1.62], Some([0.49, 0.98, 0.63]), 20 16 0 75 40;
    Vindicator 79 Access::Creative(156, 53), "vindicator" "Vindicator" Monster Walk
        [0.6, 1.95, 1.6575], None, 24 12 5 75 40;
    WanderingTrader 80 Access::Creative(184, 81), "wandering_trader" "Wandering Trader" Animal Walk
        [0.6, 1.95, 1.62], Some([0.3, 0.975, 0.81]), 20 16 0 75 40;
    Warden 81 Access::Creative(168, 65), "warden" "Warden" Monster Walk
        [0.9, 2.9, 2.465], None, 500 24 30 75 40;
    Witch 82 Access::Creative(159, 56), "witch" "Witch" Monster Walk
        [0.6, 1.95, 1.62], None, 26 16 2 75 40;
    Wither 83 Access::Command(190), "wither" "Wither" Monster Fly
        [0.9, 3.5, 2.975], None, 300 40 2 75 40;
    WitherSkeleton 84 Access::Creative(146, 43), "wither_skeleton" "Wither Skeleton" Monster Walk
        [0.7, 2.4, 2.1], None, 20 16 4 75 40;
    Wolf 8 Access::Creative(95, 5), "wolf" "Wolf" Animal Walk
        [0.6, 0.85, 0.68], Some([0.3, 0.425, 0.34375]), 8 16 4 75 40;
    Zoglin 85 Access::Creative(145, 42), "zoglin" "Zoglin" Monster Walk
        [1.39648, 1.4, 1.19], Some([0.75, 0.85, 0.625]), 40 16 6 75 40;
    Zombie 0 Access::Creative(54, 9), "zombie" "Zombie" Monster Walk
        [0.6, 1.95, 1.74], Some([0.49, 0.98, 0.775]), 20 35 3 75 40;
    ZombieHorse 86 Access::Creative(188, 85), "zombie_horse" "Zombie Horse" Monster Walk
        [1.39648, 1.6, 1.52], Some([0.97754, 1.12, 1.064]), 25 16 0 75 40;
    ZombieNautilus 87 Access::Creative(177, 74), "zombie_nautilus" "Zombie Nautilus" Monster Swim
        [0.875, 0.95, 0.2751], None, 15 16 3 75 40;
}

impl Creature {
    /// Displays have a resident identity and a targetable body, but no AI,
    /// natural spawn cycle, eggs, or vehicle seats.
    pub fn is_display(self) -> bool {
        matches!(self, Self::Mannequin | Self::ArmorStand)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn creature_keys_are_unique_and_dimensions_are_physical() {
        for (index, &kind) in Creature::ALL.iter().enumerate() {
            let s = kind.species();
            assert_eq!(Creature::from_key(s.key), Some(kind));
            assert_eq!(kind, s.kind);
            assert!(s.health > 0);
            for [w, h, eye] in [s.adult, s.dimensions(true)] {
                assert!(
                    // A lamb looks just above the top of its collision box.
                    w > 0.
                        && h > 0.
                        && eye > 0.
                        && (eye <= h || (kind == Creature::Sheep && h == 0.65 && eye == 0.65625)),
                    "{kind:?} {w} {h} {eye}"
                );
            }
            assert!(!Creature::ALL[..index].contains(&kind));
        }
        assert_eq!(Creature::ALL.len(), 91);
        assert_eq!(Creature::from_key("missing"), None);
        assert_eq!(Creature::Pigman.species().key, "zombified_piglin");
        assert_ne!(
            Creature::Frog.species().dimensions(true),
            Creature::Frog.species().adult
        );
    }
}
