//! Type-level traits shared by the simulation, replication clients and Studio.
//! Legacy discriminants retain their append-only order in `Creature`.
//! The dragon uses its own fight state. Infection and metamorphosis remain
//! states of a zombie and a young frog, respectively, in saved worlds.
use super::Creature;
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
    ($( $id:ident $key:literal $name:literal $pop:ident $gait:ident
        $size:expr, $small:expr, $hp:literal $range:literal $hit:literal $yaw:literal $pitch:literal; )+) => {
        impl Creature {
            pub const ALL: &'static [Self] = &[$(Self::$id),+];

            pub const fn symbol(self) -> &'static str {
                match self { $(Self::$id => stringify!($id),)+ }
            }

            pub const fn species(self) -> &'static Species {
                match self {
                    $(Self::$id => &Species {
                        kind: Self::$id, key: $key, name: $name,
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
    // Name, population, movement, adult and juvenile bounds, then
    // normal health, follow range, contact damage and head travel (degrees).
    Allay "allay" "Allay" Animal Fly
        [0.35, 0.6, 0.36], None, 20 16 2 75 40;
    Armadillo "armadillo" "Armadillo" Animal Walk
        [0.7, 0.65, 0.26], Some([0.42, 0.39, 0.21875]), 12 16 0 32 40;
    Axolotl "axolotl" "Axolotl" Axolotl Amphibious
        [0.75, 0.42, 0.2751], Some([0.375, 0.21, 0.09375]), 14 16 2 1 1;
    Bat "bat" "Bat" Ambient Fly
        [0.5, 0.9, 0.45], None, 6 16 0 75 40;
    Bee "bee" "Bee" Animal Fly
        [0.55, 0.5, 0.3], Some([0.275, 0.25, 0.15]), 10 16 2 75 40;
    Blaze "blaze" "Blaze" Monster Fly
        [0.6, 1.8, 1.53], None, 20 48 6 75 40;
    Bogged "bogged" "Bogged" Monster Walk
        [0.6, 1.99, 1.74], None, 16 16 2 75 40;
    Breeze "breeze" "Breeze" Monster Hop
        [0.6, 1.77, 1.3452], None, 30 24 3 30 40;
    Camel "camel" "Camel" Animal Walk
        [1.7, 2.375, 2.275], Some([0.95, 1.4, 1.38]), 32 16 0 30 40;
    CamelHusk "camel_husk" "Camel Husk" Monster Walk
        [1.7, 2.375, 2.275], None, 32 16 0 30 40;
    Cat "cat" "Cat" Animal Walk
        [0.6, 0.7, 0.35], Some([0.3, 0.35, 0.34375]), 10 16 3 75 40;
    CaveSpider "cave_spider" "Cave Spider" Monster Walk
        [0.7, 0.5, 0.45], None, 12 16 2 75 40;
    Chicken "chicken" "Chicken" Animal Walk
        [0.4, 0.7, 0.644], Some([0.3, 0.4, 0.28125]), 4 16 0 75 40;
    Cod "cod" "Cod" Fish Swim
        [0.5, 0.3, 0.195], None, 3 16 0 75 40;
    CopperGolem "copper_golem" "Copper Golem" Other Walk
        [0.49, 0.98, 0.8125], None, 12 16 0 75 40;
    Cow "cow" "Cow" Animal Walk
        [0.9, 1.4, 1.3], Some([0.45, 0.7, 0.69]), 10 16 0 75 40;
    Creaking "creaking" "Creaking" Monster Walk
        [0.9, 2.7, 2.3], None, 1 32 3 75 40;
    Creeper "creeper" "Creeper" Monster Walk
        [0.6, 1.7, 1.445], None, 20 16 2 75 40;
    Dolphin "dolphin" "Dolphin" Water Swim
        [0.9, 0.6, 0.3], Some([0.585, 0.39, 0.09375]), 10 16 3 1 1;
    Donkey "donkey" "Donkey" Animal Walk
        [1.39648, 1.5, 1.425], Some([0.69824, 0.75, 0.7125]), 30 16 0 75 40;
    Drowned "drowned" "Drowned" Monster Amphibious
        [0.6, 1.95, 1.74], Some([0.49, 0.98, 0.775]), 20 35 3 75 40;
    ElderGuardian "elder_guardian" "Elder Guardian" Monster Swim
        [1.9975, 1.9975, 0.99875], None, 80 16 8 75 180;
    Enderman "enderman" "Enderman" Monster Walk
        [0.6, 2.9, 2.55], None, 40 64 7 75 40;
    Endermite "endermite" "Endermite" Monster Walk
        [0.4, 0.3, 0.13], None, 8 16 2 75 40;
    Evoker "evoker" "Evoker" Monster Walk
        [0.6, 1.95, 1.6575], None, 24 12 2 75 40;
    Fox "fox" "Fox" Animal Walk
        [0.6, 0.7, 0.4], Some([0.36, 0.42, 0.34375]), 10 32 2 75 40;
    Frog "frog" "Frog" Animal Amphibious
        [0.5, 0.5, 0.425], Some([0.4, 0.3, 0.195]), 10 16 10 5 40;
    Frostbite "frostbite" "Frostbite" Monster Walk
        [0.6, 1.95, 1.74], Some([0.49, 0.98, 0.775]), 24 35 3 75 40;
    Ghast "ghast" "Ghast" Monster Fly
        [4.0, 4.0, 2.6], None, 10 100 0 75 40;
    Giant "giant" "Giant" Monster Walk
        [3.6, 12.0, 10.44], None, 100 16 50 75 40;
    GlowSquid "glow_squid" "Glow Squid" CaveWater Swim
        [0.8, 0.8, 0.4], Some([0.5, 0.5, 0.37]), 10 16 0 75 40;
    Goat "goat" "Goat" Animal Walk
        [0.9, 1.3, 1.105], Some([0.45, 0.65, 0.59375]), 10 16 2 15 40;
    Guardian "guardian" "Guardian" Monster Swim
        [0.85, 0.85, 0.425], None, 30 16 6 75 180;
    HappyGhast "happy_ghast" "Happy Ghast" Animal Fly
        [4.0, 4.0, 2.6], Some([0.95, 0.95, 0.46875]), 20 16 0 75 40;
    Hoglin "hoglin" "Hoglin" Monster Walk
        [1.39648, 1.4, 1.19], Some([0.75, 0.85, 0.625]), 40 16 6 75 40;
    Horse "horse" "Horse" Animal Walk
        [1.39648, 1.6, 1.52], Some([0.97754, 1.12, 1.064]), 30 16 0 75 40;
    Husk "husk" "Husk" Monster Walk
        [0.6, 1.95, 1.74], Some([0.49, 0.98, 0.825]), 20 35 3 75 40;
    Illusioner "illusioner" "Illusioner" Monster Walk
        [0.6, 1.95, 1.6575], None, 32 18 2 75 40;
    IronGolem "iron_golem" "Iron Golem" Other Walk
        [1.4, 2.7, 2.295], None, 100 16 15 75 40;
    Llama "llama" "Llama" Animal Walk
        [0.9, 1.87, 1.7765], Some([0.45, 0.935, 0.88825]), 30 16 0 75 40;
    MagmaCube "magma_cube" "Magma Cube" Monster Hop
        [1.04, 1.04, 0.65], Some([0.52, 0.52, 0.325]), 16 16 2 75 0;
    Mooshroom "mooshroom" "Mooshroom" Animal Walk
        [0.9, 1.4, 1.3], Some([0.45, 0.7, 0.69]), 10 16 0 75 40;
    Mule "mule" "Mule" Animal Walk
        [1.39648, 1.6, 1.52], Some([0.69824, 0.8, 0.76]), 30 16 0 75 40;
    Nautilus "nautilus" "Nautilus" Water Swim
        [0.875, 0.95, 0.2751], Some([0.4375, 0.475, 0.13755]), 15 16 3 75 40;
    Ocelot "ocelot" "Ocelot" Animal Walk
        [0.6, 0.7, 0.595], Some([0.3, 0.35, 0.34375]), 10 16 3 75 40;
    Panda "panda" "Panda" Animal Walk
        [1.3, 1.25, 1.0625], Some([0.65, 0.625, 0.28125]), 20 16 6 75 40;
    Parched "parched" "Parched" Monster Walk
        [0.6, 1.99, 1.74], None, 16 16 2 75 40;
    Parrot "parrot" "Parrot" Animal Fly
        [0.5, 0.9, 0.54], None, 6 16 3 75 40;
    Phantom "phantom" "Phantom" Monster Fly
        [0.9, 0.5, 0.175], None, 20 16 2 75 40;
    Pig "pig" "Pig" Animal Walk
        [0.9, 0.9, 0.765], Some([0.45, 0.45, 0.40625]), 10 16 0 75 40;
    Piglin "piglin" "Piglin" Monster Walk
        [0.6, 1.95, 1.79], Some([0.49, 0.98, 0.78]), 16 16 5 75 40;
    PiglinBrute "piglin_brute" "Piglin Brute" Monster Walk
        [0.6, 1.95, 1.79], None, 50 12 7 75 40;
    Pigman "zombified_piglin" "Zombified Piglin" Monster Walk
        [0.6, 1.95, 1.79], Some([0.49, 0.98, 0.78]), 20 35 5 75 40;
    Pillager "pillager" "Pillager" Monster Walk
        [0.6, 1.95, 1.6575], None, 24 32 5 75 40;
    PolarBear "polar_bear" "Polar Bear" Animal Walk
        [1.4, 1.4, 1.19], Some([0.7, 0.7, 0.34375]), 30 20 6 75 40;
    Pufferfish "pufferfish" "Pufferfish" Fish Swim
        [0.35, 0.35, 0.2275], None, 3 16 0 75 40;
    Rabbit "rabbit" "Rabbit" Animal Hop
        [0.49, 0.6, 0.59], Some([0.24, 0.4, 0.39]), 3 16 3 75 40;
    Ravager "ravager" "Ravager" Monster Walk
        [1.95, 2.2, 1.87], None, 100 32 12 45 40;
    Salmon "salmon" "Salmon" Fish Swim
        [0.7, 0.4, 0.26], None, 3 16 0 75 40;
    Sheep "sheep" "Sheep" Animal Walk
        [0.9, 1.3, 1.235], Some([0.45, 0.65, 0.65625]), 8 16 0 75 40;
    Shulker "shulker" "Shulker" Monster Fixed
        [1.0, 1.0, 0.5], None, 30 16 0 180 180;
    Silverfish "silverfish" "Silverfish" Monster Walk
        [0.4, 0.3, 0.13], None, 8 16 1 75 40;
    Skeleton "skeleton" "Skeleton" Monster Walk
        [0.6, 1.99, 1.74], None, 20 16 2 75 40;
    SkeletonHorse "skeleton_horse" "Skeleton Horse" Animal Walk
        [1.39648, 1.6, 1.52], Some([0.97754, 1.12, 1.064]), 15 16 0 75 40;
    Slime "slime" "Slime" Monster Hop
        [1.04, 1.04, 0.65], Some([0.52, 0.52, 0.325]), 16 16 2 75 0;
    Sniffer "sniffer" "Sniffer" Animal Walk
        [1.9, 1.75, 1.05], Some([0.95, 0.875, 0.525]), 14 16 0 50 40;
    SnowGolem "snow_golem" "Snow Golem" Other Walk
        [0.7, 1.9, 1.7], None, 4 16 0 75 40;
    Spider "spider" "Spider" Monster Walk
        [1.4, 0.9, 0.65], None, 16 16 2 75 40;
    Squid "squid" "Squid" Water Swim
        [0.8, 0.8, 0.4], Some([0.5, 0.5, 0.37]), 10 16 0 75 40;
    Stray "stray" "Stray" Monster Walk
        [0.6, 1.99, 1.74], None, 20 16 2 75 40;
    Strider "strider" "Strider" Animal Skim
        [0.9, 1.7, 1.445], Some([0.45, 0.85, 0.4375]), 20 16 0 75 40;
    SulfurCube "sulfur_cube" "Sulfur Cube" Monster Hop
        [0.98, 0.98, 0.35], Some([0.49, 0.49, 0.175]), 20 16 0 75 0;
    TraderLlama "trader_llama" "Trader Llama" Animal Walk
        [0.9, 1.87, 1.7765], Some([0.45, 0.935, 0.88825]), 30 16 0 75 40;
    TropicalFish "tropical_fish" "Tropical Fish" Fish Swim
        [0.5, 0.4, 0.26], None, 3 16 0 75 40;
    Turtle "turtle" "Turtle" Animal Amphibious
        [1.2, 0.4, 0.34], Some([0.36, 0.12, 0.102]), 30 16 0 75 40;
    Vex "vex" "Vex" Monster Fly
        [0.4, 0.8, 0.51875], None, 14 16 4 75 40;
    Villager "villager" "Villager" Other Walk
        [0.6, 1.95, 1.62], Some([0.49, 0.98, 0.63]), 20 16 0 75 40;
    Vindicator "vindicator" "Vindicator" Monster Walk
        [0.6, 1.95, 1.6575], None, 24 12 5 75 40;
    WanderingTrader "wandering_trader" "Wandering Trader" Animal Walk
        [0.6, 1.95, 1.62], Some([0.3, 0.975, 0.81]), 20 16 0 75 40;
    Warden "warden" "Warden" Monster Walk
        [0.9, 2.9, 2.465], None, 500 24 30 75 40;
    Witch "witch" "Witch" Monster Walk
        [0.6, 1.95, 1.62], None, 26 16 2 75 40;
    Wither "wither" "Wither" Monster Fly
        [0.9, 3.5, 2.975], None, 300 40 2 75 40;
    WitherSkeleton "wither_skeleton" "Wither Skeleton" Monster Walk
        [0.7, 2.4, 2.1], None, 20 16 2 75 40;
    Wolf "wolf" "Wolf" Animal Walk
        [0.6, 0.85, 0.68], Some([0.3, 0.425, 0.34375]), 8 16 4 75 40;
    Zoglin "zoglin" "Zoglin" Monster Walk
        [1.39648, 1.4, 1.19], Some([0.75, 0.85, 0.625]), 40 16 6 75 40;
    Zombie "zombie" "Zombie" Monster Walk
        [0.6, 1.95, 1.74], Some([0.49, 0.98, 0.775]), 20 35 3 75 40;
    ZombieHorse "zombie_horse" "Zombie Horse" Monster Walk
        [1.39648, 1.6, 1.52], Some([0.97754, 1.12, 1.064]), 25 16 0 75 40;
    ZombieNautilus "zombie_nautilus" "Zombie Nautilus" Monster Swim
        [0.875, 0.95, 0.2751], None, 15 16 3 75 40;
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
        assert_eq!(Creature::ALL.len(), 88);
        assert_eq!(Creature::from_key("missing"), None);
        assert_eq!(Creature::Pigman.species().key, "zombified_piglin");
        assert_ne!(
            Creature::Frog.species().dimensions(true),
            Creature::Frog.species().adult
        );
    }
}
