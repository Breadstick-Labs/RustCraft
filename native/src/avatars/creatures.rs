//! Everything needed to build a shared model is part of its cache key.
use super::{Vertex, animals, folk, wild};
use rustcraft_survival::{
    Stack,
    fish::{Fish, PRESETS, Pattern},
    life::{
        ArmorMaterial, Body, Creature, Entity, Point, Weapon,
        horses::{Appearance, Armor, Coat, Tack},
    },
};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Harness {
    Carpet(u8),
    Saddle {
        ridden: bool,
    },
    Armor {
        material: Armor,
        dye: Option<[u8; 3]>,
    },
}

/// Creature shape and base colors are shared across positions, light levels,
/// and damage flashes. Vehicles and projectiles have per-instance orientations.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum CreatureModel {
    Adult(Creature, u8),
    Fish(Fish),
    Young(Creature, u8),
    Helmeted {
        outfit: u8,
        young: bool,
    },
    Equipment {
        id: u16,
        young: bool,
    },
    Carried {
        weapon: Weapon,
        young: bool,
        tall: bool,
    },
    Worn {
        slot: u8,
        material: ArmorMaterial,
        young: bool,
        archer: bool,
        tall: bool,
    },
    Companion {
        kind: Creature,
        coat: u8,
        young: bool,
        seated: bool,
        dye: u8,
    },
    WolfArmor {
        seated: bool,
        dye: Option<[u8; 3]>,
        cracks: u8,
    },
    Tack(Creature, Harness),
    SaddledPig(u8),
    ChargedCreeper,
}

impl CreatureModel {
    pub(crate) fn hinged(kind: Creature) -> bool {
        // Entries following the original roster use mesh-local hinges.
        (kind as usize) > (Creature::Shulker as usize) && !Self::soldier(kind)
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

    pub fn tack(kind: Creature, view: &Appearance) -> impl Iterator<Item = Self> {
        let gear = view.tack;
        let armor = gear.material().map(|material| Harness::Armor {
            material,
            dye: gear.armor.and_then(Armor::tint),
        });
        let saddle = gear.saddle.map(|_| Harness::Saddle {
            ridden: view.rider.is_some(),
        });
        armor
            .into_iter()
            .chain(gear.carpet().map(Harness::Carpet))
            .chain(saddle)
            .map(move |layer| Self::Tack(kind, layer))
    }

    pub fn wolf_armor(stack: Stack, seated: bool) -> Self {
        // Of 64 durability points, fewer than 95%, 69% and 32% remain.
        Self::WolfArmor {
            seated,
            dye: stack.wolf_tint(),
            cracks: match stack.damage() {
                0..4 => 0,
                4..20 => 1,
                20..44 => 2,
                _ => 3,
            },
        }
    }

    pub fn tack_layer(self) -> Option<u8> {
        match self {
            Self::Tack(_, Harness::Armor { .. } | Harness::Carpet(_)) => Some(0),
            Self::Tack(_, Harness::Saddle { ridden }) => Some(1 + u8::from(ridden)),
            _ => None,
        }
    }

    // Release these after a frame of disuse. The leather colors are
    // player-generated, so retaining every historical dye is unbounded.
    pub fn custom_dye(self) -> bool {
        matches!(
            self,
            Self::Tack(_, Harness::Armor { dye: Some(_), .. })
                | Self::WolfArmor { dye: Some(_), .. }
                | Self::Fish(Fish::Tropical(_))
        )
    }

    pub fn archer(kind: Creature) -> bool {
        use Creature::*;
        matches!(kind, Skeleton | Stray | Bogged | Parched)
    }

    pub fn soldier(kind: Creature) -> bool {
        use Creature::*;
        Self::archer(kind)
            || matches!(
                kind,
                Zombie | Husk | Frostbite | Drowned | Pigman | WitherSkeleton
            )
    }

    /// The patient view predates per-entity equipment. It takes priority
    /// per slot, so no actor ever adds more than five auxiliary meshes.
    pub fn loadout(entity: &Entity, legacy: [u16; 5]) -> [Option<Self>; 5] {
        let (Body::Creature(kind) | Body::Young(kind)) = entity.body else {
            return [None; 5];
        };
        let piglin = matches!(entity.body, Body::Creature(Creature::Piglin));
        if !Self::soldier(kind) && !piglin {
            return [None; 5];
        }
        let young = matches!(entity.body, Body::Young(_));
        let tall = kind == Creature::WitherSkeleton;
        let weapon = entity.weapon();
        let archer = Self::archer(kind) && weapon == Weapon::Bow;
        std::array::from_fn(|index| {
            if legacy[index] != 0 {
                return Some(Self::equipment(legacy[index], young));
            }
            if index == 0 {
                return (!archer
                    && !(piglin && weapon == Weapon::Crossbow)
                    && weapon != Weapon::Bare)
                    .then_some(Self::Carried {
                        weapon,
                        young,
                        tall,
                    });
            }
            let material = entity.kit.armor(index - 1);
            (material != ArmorMaterial::None).then_some(Self::Worn {
                slot: (index - 1) as u8,
                material,
                young,
                archer,
                tall,
            })
        })
    }

    pub fn of(entity: &Entity) -> Option<Self> {
        // Voice, owner and transient attention never multiply cached meshes.
        // Only the angry wolf swaps its eye patch. Keep this bit local
        // to the mesh, separate from the living animal's voice bits.
        let snarl = u8::from(entity.wolf_angry()) << 6;
        // A seated pet keeps its regional coat and the owner's chosen collar.
        if let Body::Creature(kind) | Body::Young(kind) = entity.body
            && (entity.collar_dye().is_some() || entity.seated())
        {
            let young = matches!(entity.body, Body::Young(_));
            return Some(Self::Companion {
                kind,
                coat: kind.appearance(entity.fleece, young) & 15 | snarl,
                young,
                seated: entity.seated(),
                dye: entity.collar_dye().unwrap_or(1),
            });
        }
        // The physical size wins over a legacy age marker. Use one cache
        // key per geometry, including the trial-only size-three slime.
        if let Body::Creature(kind) | Body::Young(kind) = entity.body
            && let Some(size) = entity.cube_size()
        {
            return Some(match size {
                1 => Self::Young(kind, 0),
                2 => Self::Adult(kind, 0),
                n => Self::Adult(kind, n),
            });
        }
        let fleece = |kind| match kind {
            Creature::Horse if Coat::from_code(entity.fleece).is_some() => entity.fleece,
            k if k.fish() => entity.fleece,
            Creature::Sheep => entity.fleece & 31,
            Creature::Illusioner => u8::from(entity.weapon() != Weapon::Bow),
            Creature::Shulker => entity.fleece & 15,
            // Voice and bonding metadata never create extra mesh keys.
            Creature::Pig => match entity.fleece & 15 {
                coat @ 0..=2 => coat,
                _ => 0,
            },
            Creature::Goat => entity.fleece & 3,
            Creature::Bee | Creature::IronGolem => entity.fleece & 7,
            Creature::Frog if matches!(entity.body, Body::Creature(_)) && entity.fleece <= 2 => {
                entity.fleece
            }
            Creature::Piglin if matches!(entity.body, Body::Creature(_)) => {
                u8::from(entity.weapon() != Weapon::Crossbow)
            }
            k if Self::archer(k) => {
                // The bow and the Bogged's cap are independent mesh choices.
                let shorn = k == Creature::Bogged && entity.fleece & 15 == 1;
                u8::from(entity.weapon() != Weapon::Bow) | (u8::from(shorn) << 1)
            }
            Creature::Zombie => entity.zombie_villager().map_or(0, |look| look.code()),
            Creature::Villager => entity.villager().expect("villager body").code(),
            k if k.bondable() || !k.coats().is_empty() || k == Creature::SulfurCube => {
                k.appearance(entity.fleece, matches!(entity.body, Body::Young(_))) | snarl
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
        let mut collar = crate::item_art::DYES[14];
        let (kind, fleece, young) = match self {
            Self::Companion {
                kind,
                coat,
                young,
                seated,
                dye,
            } => {
                collar = crate::item_art::DYES[usize::from(15 - (dye & 15))];
                (kind, coat | 16 | (u8::from(seated) << 5), young)
            }
            Self::WolfArmor {
                seated,
                dye,
                cracks,
            } => return animals::wolf_armor(vertices, at, ornate, seated, dye, cracks),
            Self::Fish(fish) => return super::fish::draw(vertices, at, fish, ornate),
            Self::Adult(kind, fleece) => (kind, fleece, false),
            Self::Young(kind, fleece) => (kind, fleece, true),
            Self::Helmeted { outfit, young } => (Zombie, outfit, young),
            Self::Carried {
                weapon,
                young,
                tall,
            } => return folk::grip(vertices, at, weapon, young, tall, ornate),
            Self::Worn {
                slot,
                material,
                young,
                archer,
                tall,
            } => return folk::guard(vertices, at, (slot, material), young, archer, tall, ornate),
            Self::Equipment { id, young } => {
                return folk::equipment(vertices, at, id, young, ornate);
            }
            Self::Tack(
                Horse,
                Harness::Armor {
                    material: kind,
                    dye,
                },
            ) => {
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
            Self::Tack(Horse, Harness::Saddle { ridden }) => {
                let gear = Tack {
                    saddle: Some(Stack::one(329)),
                    armor: None,
                };
                return super::horse::equipment(vertices, at, gear, ridden, ornate);
            }
            Self::Tack(kind, layer) => {
                return super::bestiary::tack(vertices, at, kind, ornate, layer);
            }
            Self::ChargedCreeper => (Creeper, 0, false),
            Self::SaddledPig(coat) => return animals::saddled_pig(vertices, at, ornate, coat),
        };
        let start = vertices.len();
        match kind {
            Allay | Armadillo | Axolotl | Bat | Camel | CamelHusk | Cat | CopperGolem
            | Creaking | Dolphin | Donkey | ElderGuardian | Endermite | Evoker | Fox | Giant
            | Goat | Guardian | Hoglin | Illusioner | IronGolem | Llama | Mule | Nautilus
            | Ocelot | Panda | Parrot | Phantom | Piglin | PiglinBrute | Pillager | PolarBear
            | Rabbit | Ravager | SkeletonHorse | Strider | SulfurCube | TraderLlama | Vex
            | Vindicator | WanderingTrader | Warden | Witch | Wither | Zoglin | ZombieHorse
            | ZombieNautilus => {
                return super::bestiary::draw(vertices, at, kind, fleece, young, ornate, collar);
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
                animals::draw(vertices, at, kind, fleece, young, ornate, collar);
            }
            Drowned | Frostbite | Parched | WitherSkeleton | Bogged | Enderman | Husk | Pigman
            | Skeleton | Stray | SnowGolem | Villager | Zombie => {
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
        if young || matches!(kind, Slime | MagmaCube) {
            // Keep the feet at their anchor, including on the smaller
            // split bodies. Scale after applying the calf/chick markings.
            let scale = match kind {
                Slime | MagmaCube if !young => match fleece {
                    3 => 1.5,
                    4 => 2.,
                    _ => 1.,
                },
                Slime | MagmaCube | Villager | Pig => 0.5,
                k if Self::soldier(k) => 0.5,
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
            assert_eq!(a.pos.map(|x| x * 0.5), b.pos);
        }
    }
}

#[test]
fn loadouts_follow_the_hands_in_both_styles_at_every_age() {
    use Creature::*;
    use glam::Vec3;
    use rustcraft_survival::life::Life;

    for kind in [
        Zombie,
        Husk,
        Drowned,
        Frostbite,
        Pigman,
        Skeleton,
        Stray,
        Bogged,
        Parched,
        WitherSkeleton,
    ] {
        let mut life = Life::default();
        for young in [false, true] {
            let body = if young {
                Body::Young(kind)
            } else {
                Body::Creature(kind)
            };
            life.entity([0.; 3], body, 20);
            let mut e = life.entities.pop().unwrap();
            let unit =
                if young { 64. } else { 32. } / if kind == WitherSkeleton { 1.25 } else { 1. };
            for ornate in [false, true] {
                let mut mesh = Vec::new();
                e.kit = Default::default();
                if CreatureModel::archer(kind) {
                    assert!(CreatureModel::loadout(&e, [0; 5])[0].is_none());
                    CreatureModel::of(&e)
                        .unwrap()
                        .append_with_style(&mut mesh, e.at, ornate);
                    assert!(mesh.iter().any(|v| v.tile & 255 == 72));
                    mesh.clear();
                }
                e.kit = e.kit.with_weapon(Weapon::IronSword);
                CreatureModel::of(&e)
                    .unwrap()
                    .append_with_style(&mut mesh, e.at, ornate);
                assert!(
                    mesh.iter().all(|v| (120..=126).contains(&(v.tile & 255))),
                    "{kind:?}"
                );
                for (tag, x) in [(125, -11.), (126, 11.)] {
                    let grip = Vec3::new(x, 20., 0.);
                    let connected = mesh.as_chunks::<36>().0.iter().any(|cube| {
                        if cube[0].tile & 255 != tag {
                            return false;
                        }
                        let mut lo = Vec3::splat(f32::INFINITY);
                        let mut hi = -lo;
                        for v in cube {
                            let p = Vec3::from(v.pos) * unit;
                            lo = lo.min(p);
                            hi = hi.max(p);
                        }
                        grip.clamp(lo, hi).distance(grip) < 0.01
                    });
                    assert!(
                        connected,
                        "{kind:?} hand {tag} ornate {ornate} young {young}"
                    );
                }
                for (slot, m) in [
                    ArmorMaterial::Copper,
                    ArmorMaterial::Leather,
                    ArmorMaterial::Netherite,
                    ArmorMaterial::Diamond,
                ]
                .into_iter()
                .enumerate()
                {
                    e.kit = e.kit.with_armor(slot, m);
                }
                let keys = CreatureModel::loadout(&e, [0; 5]);
                e.kit = e.kit.with_left_handed(true);
                assert!(keys == CreatureModel::loadout(&e, [0; 5]));
                for (i, key) in keys.into_iter().enumerate() {
                    mesh.clear();
                    key.unwrap().append_with_style(&mut mesh, e.at, ornate);
                    assert!(!mesh.is_empty());
                    for v in &mesh {
                        assert!(Vec3::from(v.pos).is_finite());
                        assert_eq!(i == 0, v.tile & 255 == 127);
                    }
                }
                let mut legacy = keys;
                legacy[0] = Some(CreatureModel::equipment(267, young));
                legacy[2] = Some(CreatureModel::equipment(307, young));
                assert!(legacy == CreatureModel::loadout(&e, [267, 0, 307, 0, 0]));
            }
        }
    }
}

#[test]
fn equipment_layers_are_finite_and_material_specific() {
    use std::collections::HashSet;
    for ornate in [false, true] {
        for slot in 0..4 {
            let mut colors = HashSet::new();
            for material in ArmorMaterial::ALL.into_iter().skip(1) {
                let mut mesh = vec![];
                CreatureModel::Worn {
                    slot,
                    material,
                    young: false,
                    archer: true,
                    tall: false,
                }
                .append_with_style(&mut mesh, [0.; 3], ornate);
                assert!(colors.insert(mesh[0].color.map(f32::to_bits)));
                assert!(mesh.iter().all(|v| (65..=79).contains(&(v.tile & 255))));
            }
        }
        for &weapon in Weapon::ALL {
            let mut mesh = vec![];
            CreatureModel::Carried {
                weapon,
                young: false,
                tall: false,
            }
            .append_with_style(&mut mesh, [0.; 3], ornate);
            assert_eq!(mesh.is_empty(), weapon == Weapon::Bare);
            assert!(
                mesh.iter()
                    .all(|v| v.tile & 255 == 127 && v.pos.iter().all(|x| x.is_finite()))
            );
        }
    }
}
