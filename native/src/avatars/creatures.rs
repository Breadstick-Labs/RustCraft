//! Everything needed to build a shared model is part of its cache key.
use super::{Vertex, animals, folk, wild};
use rustcraft_survival::{
    Stack,
    fish::{Fish, PRESETS, Pattern},
    life::{
        Body, Creature, Entity, Point,
        horses::{Appearance, Armor, Coat, Tack},
    },
};

/// Creature shape and base colors are shared across positions, light levels,
/// and damage flashes. Vehicles and projectiles have per-instance orientations.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum CreatureModel {
    Adult(Creature, u8),
    Fish(Fish),
    Young(Creature, u8),
    Helmeted { outfit: u8, young: bool },
    Equipment { id: u16, young: bool },
    HorseSaddle { ridden: bool },
    HorseArmor { kind: Armor, dye: Option<[u8; 3]> },
    SaddledPig(u8),
    ChargedCreeper,
}

impl CreatureModel {
    pub(crate) fn hinged(kind: Creature) -> bool {
        // Entries following the original roster use mesh-local hinges.
        (kind as usize) > (Creature::Shulker as usize)
    }

    // Share wearable meshes across all origins and professions. Keep the
    // generic parcel to one model, regardless of its inventory contents.
    pub fn equipment(id: u16, young: bool) -> Self {
        let id = match id {
            256..=258 | 267..=279 | 283..=286 | 298..=317 => id,
            _ => 0,
        };
        Self::Equipment { id, young }
    }

    pub fn tack(view: &Appearance) -> impl Iterator<Item = Self> {
        let gear = view.tack;
        let armor = gear.material().map(|kind| Self::HorseArmor {
            kind,
            dye: gear.armor.and_then(Armor::tint),
        });
        let saddle = gear.saddle.map(|_| Self::HorseSaddle {
            ridden: view.rider.is_some(),
        });
        armor.into_iter().chain(saddle)
    }

    // Release these after a frame of disuse. The leather colors are
    // player-generated, so retaining every historical dye is unbounded.
    pub fn custom_dye(self) -> bool {
        matches!(
            self,
            Self::HorseArmor { dye: Some(_), .. } | Self::Fish(Fish::Tropical(_))
        )
    }

    pub fn of(entity: &Entity) -> Option<Self> {
        let fleece = |kind| match kind {
            Creature::Horse if Coat::from_code(entity.fleece).is_some() => entity.fleece,
            k if k.fish() => entity.fleece,
            Creature::Sheep => entity.fleece & 31,
            Creature::Shulker => entity.fleece & 15,
            // Voice and bonding metadata never create extra mesh keys.
            Creature::Pig => match entity.fleece & 15 {
                coat @ 0..=2 => coat,
                _ => 0,
            },
            Creature::Bee => entity.fleece & 7,
            Creature::Frog if matches!(entity.body, Body::Creature(_)) && entity.fleece <= 2 => {
                entity.fleece
            }
            Creature::Zombie => entity.zombie_villager().map_or(0, |look| look.code()),
            Creature::Villager => entity.villager().expect("villager body").code(),
            k if k.bondable() || !k.coats().is_empty() => {
                k.appearance(entity.fleece, matches!(entity.body, Body::Young(_)))
            }
            _ => 0,
        };
        Some(match entity.body {
            Body::Creature(kind) => Self::Adult(kind, fleece(kind)),
            Body::Young(kind) => Self::Young(kind, fleece(kind)),
            Body::SaddledPig => Self::SaddledPig(fleece(Creature::Pig)),
            Body::ChargedCreeper => Self::ChargedCreeper,
            _ => return None,
        })
    }

    #[cfg(test)]
    pub fn append(self, vertices: &mut Vec<Vertex>, at: Point) {
        self.append_with_style(vertices, at, false);
    }

    pub fn append_with_style(self, vertices: &mut Vec<Vertex>, at: Point, ornate: bool) {
        use Creature::*;
        let (kind, fleece, young) = match self {
            Self::Fish(fish) => return super::fish::draw(vertices, at, fish, ornate),
            Self::Adult(kind, fleece) => (kind, fleece, false),
            Self::Young(kind, fleece) => (kind, fleece, true),
            Self::Helmeted { outfit, young } => (Zombie, outfit, young),
            Self::Equipment { id, young } => {
                return folk::equipment(vertices, at, id, young, ornate);
            }
            Self::HorseArmor { kind, dye } => {
                let plain = Stack::one(kind as u16);
                let armor = dye
                    .and_then(|rgb| Armor::dye(plain, &[rgb]))
                    .unwrap_or(plain);
                let gear = Tack {
                    armor: Some(armor),
                    saddle: None,
                };
                return super::horse::equipment(vertices, at, gear, false, ornate);
            }
            Self::HorseSaddle { ridden } => {
                let gear = Tack {
                    saddle: Some(Stack::one(329)),
                    armor: None,
                };
                return super::horse::equipment(vertices, at, gear, ridden, ornate);
            }
            Self::ChargedCreeper => (Creeper, 0, false),
            Self::SaddledPig(coat) => return animals::saddled_pig(vertices, at, ornate, coat),
        };
        let start = vertices.len();
        match kind {
            Allay | Armadillo | Axolotl | Bat | Camel | CamelHusk | Cat | CopperGolem
            | Creaking | Dolphin | Donkey | Drowned | ElderGuardian | Endermite | Evoker | Fox
            | Frostbite | Giant | Goat | Guardian | Hoglin | Illusioner | IronGolem | Llama
            | Mule | Nautilus | Ocelot | Panda | Parched | Parrot | Phantom | Piglin
            | PiglinBrute | Pillager | PolarBear | Rabbit | Ravager | SkeletonHorse | Strider
            | SulfurCube | TraderLlama | Vex | Vindicator | WanderingTrader | Warden | Witch
            | Wither | WitherSkeleton | Zoglin | ZombieHorse | ZombieNautilus => {
                return super::bestiary::draw(vertices, at, kind, fleece, young, ornate);
            }
            HappyGhast | Frog | Turtle | Sniffer => {
                return wild::hatchlings::draw(vertices, at, kind, young, fleece, ornate);
            }
            Shulker => return super::shulker::draw(vertices, at, fleece, ornate),
            Bee => return wild::bee(vertices, at, young, fleece, ornate),
            // Squid hatchlings have shorter arms, not a scaled adult pose.
            GlowSquid => return wild::glow_squid(vertices, at, young, ornate),
            TropicalFish | Salmon | Cod | Pufferfish => {
                // Static cage and inspector fallbacks are species-specific.
                // Runtime tropical markings come from the fish side channel.
                let fish = if kind == TropicalFish && fleece == 0 {
                    Fish::Tropical(PRESETS[0].1)
                } else {
                    Fish::from_parts(kind, fleece, Pattern::Kob)
                        .or_else(|| Fish::draw(kind, 1))
                        .expect("fish species")
                };
                return super::fish::draw(vertices, at, fish, ornate);
            }
            Horse => {
                let coat = Coat::from_code(fleece).unwrap_or_else(|| Coat::from_code(0).unwrap());
                return super::horse::draw(vertices, at, coat, young, ornate);
            }
            Chicken | Cow | Mooshroom | Pig | Sheep | Wolf => {
                animals::draw(vertices, at, kind, fleece, young, ornate);
            }
            Bogged | Enderman | Husk | Pigman | Skeleton | Stray | SnowGolem | Villager
            | Zombie => {
                folk::draw(
                    vertices,
                    at,
                    kind,
                    ornate,
                    fleece,
                    young,
                    matches!(self, Self::Helmeted { .. }),
                );
            }
            Blaze | Breeze | CaveSpider | Creeper | Ghast | MagmaCube | Silverfish | Slime
            | Spider | Squid => {
                wild::draw(vertices, at, kind, self == Self::ChargedCreeper, ornate);
            }
        }
        if young {
            // Keep the feet at their anchor, including on the smaller
            // split bodies. Scale after applying the calf/chick markings.
            let scale = match kind {
                Slime | MagmaCube | Villager | Pig => 0.5,
                Zombie if fleece != 0 => 0.5,
                _ => 0.58,
            };
            for vertex in &mut vertices[start..] {
                for (value, origin) in vertex.pos.iter_mut().zip(at) {
                    *value = origin + (*value - origin) * scale;
                }
            }
        }
    }
}

#[test]
fn trial_creatures_have_distinct_shapes_and_colors_in_both_styles() {
    use Creature::*;
    use rustcraft_survival::life::Life;

    for ornate in [false, true] {
        let mesh = |body| {
            let mut life = Life::default();
            life.entity([0.; 3], body, 20);
            let mut vertices = vec![];
            CreatureModel::of(&life.entities[0])
                .unwrap()
                .append_with_style(&mut vertices, [0.; 3], ornate);
            vertices
        };
        for (kind, peer) in [
            (Husk, Zombie),
            (Bogged, Skeleton),
            (Stray, Skeleton),
            (Bogged, Stray),
            (Breeze, Blaze),
        ] {
            let v = mesh(Body::Creature(kind));
            let other = mesh(Body::Creature(peer));
            assert!(!v.is_empty());
            assert!(
                v.iter().all(
                    |p| p.pos.into_iter().all(f32::is_finite) && (0. ..=2.).contains(&p.pos[1])
                )
            );
            assert!(v.iter().map(|p| p.pos).ne(other.iter().map(|p| p.pos)));
            assert!(v.iter().any(|p| !other.iter().any(|q| q.color == p.color)));
        }
        let adult = mesh(Body::Creature(Zombie));
        let baby = mesh(Body::Young(Zombie));
        assert_eq!(adult.len(), baby.len());
        for (a, b) in adult.iter().zip(baby) {
            assert_eq!(a.color, b.color);
            assert_eq!(a.pos.map(|x| x * 0.58), b.pos);
        }
    }
}
