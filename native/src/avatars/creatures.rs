//! Everything needed to build a shared model is part of its cache key.
use super::{Vertex, animals, folk, wild};
use rustcraft_survival::{
    Stack,
    fish::{Fish, PRESETS, Pattern},
    life::{
        ActorView, ArmorMaterial, Body, Creature, MobSignal, Point, Weapon,
        horses::{Appearance, Armor, Coat, Tack},
    },
    trim::{Trim, worn_piece},
};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Harness {
    Carpet(u8),
    Flight {
        color: u8,
        ridden: bool,
    },
    Chest,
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
    TraderDrink {
        milk: bool,
    },
    Fish(Fish),
    Young(Creature, u8),
    Helmeted {
        outfit: u8,
        young: bool,
    },
    Equipment {
        id: u16,
        young: bool,
        shell: Option<bool>,
        tall: bool,
    },
    Carried {
        weapon: Weapon,
        shell: Option<bool>,
        young: bool,
        tall: bool,
    },
    Worn {
        slot: u8,
        material: ArmorMaterial,
        trim: Option<Trim>,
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
    // A live passenger changes the back's silhouette, not the saved hide.
    pub(crate) const RIDDEN_SPIDER: Self = Self::Adult(Creature::Spider, 1);

    pub(crate) fn hinged(kind: Creature) -> bool {
        // A hinge is an authored motion profile, independent of save order.
        use Creature::*;
        matches!(
            kind,
            Allay
                | Armadillo
                | Axolotl
                | Bat
                | Camel
                | CamelHusk
                | Cat
                | CopperGolem
                | Creaking
                | Dolphin
                | Donkey
                | ElderGuardian
                | Endermite
                | Evoker
                | Fox
                | Giant
                | Goat
                | Guardian
                | Hoglin
                | Illusioner
                | IronGolem
                | Llama
                | Mule
                | Nautilus
                | Ocelot
                | Panda
                | Parrot
                | Phantom
                | Piglin
                | PiglinBrute
                | Pillager
                | PolarBear
                | Rabbit
                | Ravager
                | SkeletonHorse
                | Strider
                | SulfurCube
                | TraderLlama
                | Vex
                | Vindicator
                | WanderingTrader
                | Warden
                | Witch
                | Wither
                | Zoglin
                | ZombieHorse
                | ZombieNautilus
        )
    }

    // Share wearable meshes across all origins and professions. Keep the
    // generic parcel to one model, regardless of its inventory contents.
    pub fn equipment(id: u16, young: bool, shell: Option<bool>, tall: bool) -> Self {
        let id = match id {
            256..=258 | 267..=279 | 283..=286 | 298..=317 | 663..=671 | 678 | 725..=728 => id,
            _ => 0,
        };
        Self::Equipment {
            id,
            young,
            shell,
            tall,
        }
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
            .chain(gear.harness().map(|color| Harness::Flight {
                color,
                ridden: view.rider.is_some(),
            }))
            .chain(
                kind.supports_pack(view.cargo_slots)
                    .then_some(Harness::Chest),
            )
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

    /// Body meshes go first. Armor uses its four actual slots. A hand
    /// piece follows them, including when its wearer is invisible.
    pub fn attachment_layer(self) -> Option<u8> {
        const HAND: u8 = 4;
        match self {
            Self::WolfArmor { .. } => Some(0),
            Self::Worn { slot, .. } => Some(slot),
            Self::Equipment { id, .. } => {
                let (base, _) = worn_piece(id);
                Some(Stack::one(base).armor_slot().unwrap_or(HAND))
            }
            Self::Carried { .. } | Self::TraderDrink { .. } => Some(HAND),
            Self::Tack(
                _,
                Harness::Armor { .. }
                | Harness::Carpet(_)
                | Harness::Chest
                | Harness::Flight { .. },
            ) => Some(0),
            Self::Tack(_, Harness::Saddle { ridden }) => Some(1 + u8::from(ridden)),
            _ => None,
        }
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
    pub fn loadout(entity: &ActorView, legacy: [u16; 5]) -> [Option<Self>; 5] {
        let (Body::Creature(kind) | Body::Young(kind)) = entity.body else {
            return [None; 5];
        };
        // The drink is visible in the hand even after the body disappears.
        if kind == Creature::WanderingTrader
            && entity.health > 0
            && matches!(entity.mob_signal(), MobSignal::Drink(_))
        {
            return [
                Some(Self::TraderDrink {
                    milk: entity.trader_milk(),
                }),
                None,
                None,
                None,
                None,
            ];
        }
        let piglin = matches!(entity.body, Body::Creature(Creature::Piglin));
        if !Self::soldier(kind) && !piglin {
            return [None; 5];
        }
        let young = matches!(entity.body, Body::Young(_));
        let tall = kind == Creature::WitherSkeleton;
        let patient = Weapon::patient_hand(legacy[0]);
        let weapon = if patient.spear() {
            patient
        } else {
            entity.weapon()
        };
        let archer = Self::archer(kind) && weapon == Weapon::Bow;
        std::array::from_fn(|index| {
            // The projected kit has a complete spear rig. Patient slots
            // also contain its numeric item ID, which would draw a parcel.
            if legacy[index] != 0 && !(index == 0 && patient.spear()) {
                let shell =
                    (index == 0 && entity.carries_shell()).then_some(entity.kit.left_handed());
                return Some(Self::equipment(legacy[index], young, shell, tall));
            }
            if index == 0 {
                return (!archer
                    && (!piglin || weapon != Weapon::Crossbow || entity.kit.inspecting_gold())
                    && (weapon != Weapon::Bare || entity.carries_shell()))
                .then_some(Self::Carried {
                    weapon,
                    shell: entity.carries_shell().then_some(entity.kit.left_handed()),
                    young,
                    tall,
                });
            }
            let material = entity.kit.armor(index - 1);
            (material != ArmorMaterial::None).then_some(Self::Worn {
                slot: (index - 1) as u8,
                material,
                trim: None,
                young,
                archer,
                tall,
            })
        })
    }

    /// Decorate only the armor layers selected for this actor. Each
    /// material is a separate cache key, never another per-actor draw.
    pub fn dressed(entity: &ActorView, legacy: [u16; 5], trims: [u16; 4]) -> [Option<Self>; 5] {
        let mut layers = Self::loadout(entity, legacy);
        for (i, word) in trims.into_iter().enumerate() {
            let (base, Some(style)) = worn_piece(word) else {
                continue;
            };
            if Stack::one(base).armor_slot() != Some(i as u8) {
                continue;
            }
            match &mut layers[i + 1] {
                Some(Self::Worn { trim, .. }) => *trim = Some(style),
                Some(Self::Equipment { id, .. }) if legacy[i + 1] == base => *id = word,
                _ => {}
            }
        }
        layers
    }

    pub fn of(entity: &ActorView) -> Option<Self> {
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
                coat: entity.form.coat() | snarl,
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
        // Compact keys are private to the geometry cache. Audio, rules and
        // checkpoints consume the typed form, never these palette offsets.
        let appearance = |kind: Creature| {
            let young = matches!(entity.body, Body::Young(_));
            let coat = entity.form.coat();
            let skin = if usize::from(coat) < kind.coats_at(young).len() {
                coat
            } else {
                0
            };
            match entity.form {
                rustcraft_survival::life::Form::Sulfur(material) if !young => 16 | material as u8,
                rustcraft_survival::life::Form::Copper { carrying: true, .. } if !young => {
                    16 | skin
                }
                _ if entity.bonded() && kind.bondable_at(young) => 16 | skin,
                _ => skin,
            }
        };
        let mesh_key = |kind| match kind {
            Creature::WanderingTrader => {
                u8::from(matches!(entity.mob_signal(), MobSignal::Drink(_)))
            }
            Creature::Horse => entity.form.horse().map_or(0, Coat::code),
            k if k.fish() => entity.form.fish_colors(),
            Creature::Sheep => {
                (if entity.rainbow_wool_tick().is_some() {
                    32
                } else {
                    entity.form.coat()
                }) | (u8::from(entity.form.shorn()) << 4)
            }
            Creature::Illusioner => u8::from(entity.weapon() != Weapon::Bow),
            Creature::Shulker => entity.form.shell().encode(),
            // Voice and bonding metadata never create extra mesh keys.
            Creature::Pig => match entity.form.coat() {
                coat @ 0..=2 => coat,
                _ => 0,
            },
            Creature::Fox => {
                let find = entity
                    .fox_find()
                    .and_then(|item| Stack::FOX_FINDS.iter().position(|&id| id == item))
                    .map_or(0, |i| i as u8 + 1);
                appearance(Creature::Fox) | (find << 5)
            }
            Creature::Enderman if entity.enderman_block().is_some() => entity.form.block_slot(),
            Creature::Goat => entity.form.horns() as u8,
            Creature::Bee => {
                let bee = entity.form.bee();
                u8::from(bee.nectar) | (u8::from(bee.angry) << 1) | (u8::from(bee.spent) << 2)
            }
            Creature::IronGolem => entity.iron_cracks() | (u8::from(entity.offering_flower()) << 2),
            Creature::Frog
                if matches!(entity.body, Body::Creature(_)) && entity.form.coat() <= 2 =>
            {
                entity.form.coat()
            }
            Creature::Pigman
                if matches!(entity.body, Body::Young(_)) && entity.kit.keeping_gold() =>
            {
                4 | (u8::from(entity.kit.left_handed()) << 3)
            }
            Creature::Piglin => {
                // The one-handed rig leaves the other arm free to present
                // an ingot. Only visible gold needs handed mesh variants.
                let hands = (u8::from(entity.kit.inspecting_gold()) << 1)
                    | (u8::from(entity.kit.keeping_gold()) << 2);
                if hands != 0 {
                    hands | (u8::from(entity.kit.left_handed()) << 3)
                } else {
                    u8::from(
                        matches!(entity.body, Body::Creature(_))
                            && entity.weapon() != Weapon::Crossbow,
                    )
                }
            }
            k if Self::archer(k) => {
                // The bow and the Bogged's cap are independent mesh choices.
                let shorn = k == Creature::Bogged && entity.form.coat() == 1;
                u8::from(entity.weapon() != Weapon::Bow) | (u8::from(shorn) << 1)
            }
            Creature::Zombie => entity.zombie_villager().map_or(0, |look| look.code()),
            Creature::Villager => entity.villager().expect("villager body").code(),
            k if k.bondable() || !k.coats().is_empty() || k == Creature::SulfurCube => {
                appearance(k) | snarl
            }
            _ => 0,
        };
        Some(match entity.body {
            Body::Creature(Creature::Pig) if entity.saddled() => {
                Self::SaddledPig(mesh_key(Creature::Pig))
            }
            Body::Creature(Creature::Creeper) if entity.powered() => Self::ChargedCreeper,
            Body::Creature(kind) => Self::Adult(kind, mesh_key(kind)),
            Body::Young(kind) => Self::Young(kind, mesh_key(kind)),
            _ => return None,
        })
    }

    #[cfg(test)]
    pub fn append(self, vertices: &mut Vec<Vertex>, at: Point) {
        self.append_with_style(vertices, at, false);
    }

    // The Studio framer and targeting tests need the envelope only.
    pub fn append_with_style(self, vertices: &mut Vec<Vertex>, at: Point, ornate: bool) {
        let mut rig = Vec::new();
        self.build(&mut rig, at, ornate);
        vertices.extend(rig.into_iter().map(Vertex::from));
    }

    pub(crate) fn build(self, vertices: &mut Vec<super::rig::Vertex>, at: Point, ornate: bool) {
        use Creature::*;
        let mut collar = crate::item_art::DYES[14];
        let (kind, fleece, young) = match self {
            Self::TraderDrink { milk } => {
                return super::bestiary::trader_drink(vertices, at, ornate, milk);
            }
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
                shell,
                young,
                tall,
            } => {
                folk::grip(vertices, at, weapon, young, tall, ornate);
                if let Some(left_handed) = shell {
                    folk::shell(vertices, at, left_handed, young, ornate);
                }
                return;
            }
            Self::Worn {
                slot,
                material,
                trim,
                young,
                archer,
                tall,
            } => {
                return folk::guard(
                    vertices,
                    at,
                    (slot, material, trim),
                    young,
                    archer,
                    tall,
                    ornate,
                );
            }
            Self::Equipment {
                id,
                young,
                shell,
                tall,
            } => {
                folk::equipment(vertices, at, id, young, tall, ornate);
                if let Some(left_handed) = shell {
                    folk::shell(vertices, at, left_handed, young, ornate);
                }
                return;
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
            Self::Tack(HappyGhast, Harness::Flight { color, ridden }) => {
                return wild::hatchlings::harness(vertices, at, color, ridden, ornate);
            }
            Self::Tack(kind, layer) => {
                return super::bestiary::tack(vertices, at, kind, ornate, layer);
            }
            Self::ChargedCreeper => (Creeper, 0, false),
            Self::SaddledPig(coat) => return animals::saddled_pig(vertices, at, ornate, coat),
        };
        let start = vertices.len();
        match kind {
            Allay | Armadillo | Axolotl | Bat | LanternMoth | Camel | CamelHusk | Cat
            | CopperGolem | Creaking | Dolphin | Donkey | ElderGuardian | Endermite | Evoker
            | Fox | Giant | Goat | Guardian | Hoglin | Illusioner | IronGolem | Llama | Mule
            | Nautilus | Ocelot | Panda | Parrot | Phantom | Piglin | PiglinBrute | Pillager
            | PolarBear | Rabbit | Ravager | SkeletonHorse | Strider | SulfurCube | TraderLlama
            | Vex | Vindicator | WanderingTrader | Warden | Witch | Wither | Zoglin
            | ZombieHorse | ZombieNautilus => {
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
                let start = vertices.len();
                super::fish::draw(vertices, at, fish, ornate);
                if kind == TropicalFish {
                    // A static cage has no per-fish instance palette.
                    // Keep the RGB from the selected preset. The live
                    // Fish route above batches colors independently.
                    for point in &mut vertices[start..] {
                        point.pigment = super::rig::Pigment::Plain;
                    }
                }
                return;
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
                if self == Self::RIDDEN_SPIDER {
                    wild::arched_back(vertices, at, ornate);
                }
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

    for ornate in [false, true] {
        let mesh = |body| {
            let mut life = crate::avatars::Cast::default();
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
fn converted_ingot_stays_in_the_juvenile_main_hand_in_both_styles() {
    use glam::Vec3;
    use rustcraft_survival::life::MobKit;
    let mut life = crate::avatars::Cast::default();
    life.entity([2., 1., 3.], Body::Young(Creature::Pigman), 20);
    let e = &mut life.entities[0];
    let mesh = |entity: &ActorView, ornate| {
        let mut out = Vec::new();
        CreatureModel::of(entity)
            .unwrap()
            .append_with_style(&mut out, entity.at, ornate);
        out
    };
    for ornate in [false, true] {
        for left in [false, true] {
            e.kit = MobKit::default()
                .with_weapon(Weapon::Bare)
                .with_left_handed(left);
            let base = mesh(e, ornate);
            e.kit = MobKit::try_from(u32::from(e.kit) | (1 << 20)).unwrap();
            assert!(e.valid_gold_pose());
            assert!(CreatureModel::loadout(e, [0; 5])[0].is_none());
            let held = mesh(e, ornate);
            let (body, bar) = held.split_at(base.len());
            let arm = 125 + u32::from(left);
            assert!(
                bar.iter()
                    .all(|v| v.tile & 255 == arm && (v.pos[0] > e.at[0]) == left)
            );
            // Both the hand and the ingot must include the same point, even
            // after the smaller model is scaled around nonzero feet.
            let grip =
                Vec3::from(e.at) + Vec3::new(if left { 11. } else { -11. }, 18.25, -3.) / 64.;
            for part in [body, bar] {
                assert!(part.as_chunks::<36>().0.iter().any(|cube| {
                    let mut min = Vec3::splat(f32::INFINITY);
                    let mut max = -min;
                    for v in cube {
                        let p = Vec3::from(v.pos);
                        min = min.min(p);
                        max = max.max(p);
                    }
                    cube[0].tile & 255 == arm && min.cmple(grip).all() && grip.cmple(max).all()
                }));
            }
        }
    }
}

#[test]
fn piglin_barter_keeps_each_ingot_on_its_own_hand_in_both_styles() {
    use glam::Vec3;
    use rustcraft_survival::life::MobKit;

    fn check_grip(mesh: &[Vertex], young: bool, left: bool, held: bool, expected: bool) {
        let negative = left != held;
        let arm = if young {
            100 + u32::from(negative)
        } else {
            125 + u32::from(!negative)
        };
        let [width, height, _] = Creature::Piglin.species().dimensions(young);
        let unit = Vec3::new(width / 24., height / 32., width / 24.);
        // The grip enters the lower rear edge of the gold bar.
        let (y, z) = if held {
            (13., -4.)
        } else if young {
            (19., -7.)
        } else {
            (18., -9.)
        };
        let mut ingot = false;
        let mut hand = false;
        for cube in mesh
            .as_chunks::<36>()
            .0
            .iter()
            .filter(|c| c[0].tile & 255 == arm)
        {
            let mut min = Vec3::splat(f32::INFINITY);
            let mut max = -min;
            for v in cube {
                assert_eq!(v.pos[0] < 0., negative);
                let p = Vec3::from(v.pos) / unit;
                min = min.min(p);
                max = max.max(p);
            }
            if min.y <= y && max.y >= y && min.z <= z && max.z >= z {
                if max.x - min.x > 9.5 {
                    assert!(cube[0].color[0] > cube[0].color[2]);
                    ingot = true;
                } else if max.x - min.x > 6.5 {
                    hand = true;
                }
            }
        }
        assert_eq!(ingot, expected);
        assert!(!expected || hand);
    }

    let mut life = crate::avatars::Cast::default();
    for weapon in [Weapon::Bare, Weapon::Crossbow, Weapon::GoldenSword] {
        let young = weapon == Weapon::Bare;
        let body = if young {
            Body::Young(Creature::Piglin)
        } else {
            Body::Creature(Creature::Piglin)
        };
        life.entity([0.; 3], body, 16);
        let mut e = life.entities.pop().unwrap();
        for left in [false, true] {
            for ornate in [false, true] {
                for pose in 0u32..=if young { 3 } else { 1 } {
                    e.kit = MobKit::try_from(pose << 19)
                        .unwrap()
                        .with_left_handed(left)
                        .with_weapon(weapon);
                    assert!(e.valid_gold_pose());
                    let mut mesh = vec![];
                    CreatureModel::of(&e)
                        .unwrap()
                        .append_with_style(&mut mesh, e.at, ornate);
                    let stock = weapon == Weapon::Crossbow && pose == 0;
                    assert_eq!(mesh.iter().any(|v| v.tile & 255 == 132), stock);
                    let carried = CreatureModel::loadout(&e, [0; 5])[0];
                    if !young && !stock {
                        let Some(item @ CreatureModel::Carried { weapon: actual, .. }) = carried
                        else {
                            panic!("missing weapon")
                        };
                        assert_eq!(actual, weapon);
                        let mut tool = vec![];
                        item.append_with_style(&mut tool, e.at, ornate);
                        assert!(!tool.is_empty() && tool.iter().all(|v| v.tile & 255 == 127));
                    } else {
                        assert!(carried.is_none());
                    }
                    check_grip(&mesh, young, left, false, pose & 1 != 0);
                    check_grip(&mesh, young, left, true, pose & 2 != 0);
                }
            }
        }
    }
}

#[test]
fn drowned_shell_uses_the_opposite_arm_during_a_throw_in_both_styles() {
    let mut life = crate::avatars::Cast::default();
    life.entity([0.; 3], Body::Creature(Creature::Drowned), 20);
    let mut e = life.entities.pop().unwrap();
    for left in [false, true] {
        for ornate in [false, true] {
            for weapon in [Weapon::Bare, Weapon::Trident, Weapon::FishingRod] {
                e.kit = e
                    .kit
                    .with_left_handed(left)
                    .with_weapon(weapon)
                    .with_shell(true);
                let draw = |e: &ActorView| {
                    let mut out = Vec::new();
                    CreatureModel::loadout(e, [0; 5])[0]
                        .unwrap()
                        .append_with_style(&mut out, [0.; 3], ornate);
                    out
                };
                e.body = Body::Creature(Creature::Drowned);
                let adult = draw(&e);
                e.body = Body::Young(Creature::Drowned);
                let baby = draw(&e);
                assert_eq!(adult.len(), baby.len());
                let arm = if left { 125 } else { 126 };
                let mut shell = 0;
                for (v, b) in adult.iter().zip(&baby) {
                    assert_eq!(v.pos.map(|x| x * 0.5), b.pos);
                    if v.tile & 255 == 127 {
                        assert_ne!(weapon, Weapon::Bare);
                    } else {
                        assert_eq!(v.tile & 255, arm);
                        assert_eq!(v.pos[0] < 0., left);
                        shell += 1;
                    }
                }
                assert!(shell > 0);
                assert_eq!(shell == adult.len(), weapon == Weapon::Bare);
            }
        }
    }
}

#[test]
fn loadouts_follow_the_hands_in_both_styles_at_every_age() {
    use Creature::*;
    use glam::Vec3;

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
        let mut life = crate::avatars::Cast::default();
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
                legacy[0] = Some(CreatureModel::equipment(
                    267,
                    young,
                    None,
                    kind == WitherSkeleton,
                ));
                legacy[2] = Some(CreatureModel::equipment(
                    307,
                    young,
                    None,
                    kind == WitherSkeleton,
                ));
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
                    trim: None,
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
                shell: None,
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

#[test]
fn carried_tools_preserve_the_offhand_without_revealing_parcel_contents() {
    let mut life = crate::avatars::Cast::default();
    life.entity([0.; 3], Body::Creature(Creature::Drowned), 20);
    let mut e = life.entities.pop().unwrap();
    for left in [true, false] {
        e.kit = e.kit.with_shell(true).with_left_handed(left);
        for ornate in [false, true] {
            let draw = |item| {
                let mut vertices = vec![];
                CreatureModel::loadout(&e, [item, 0, 0, 0, 0])[0]
                    .unwrap()
                    .append_with_style(&mut vertices, e.at, ornate);
                let arm = 125 + u32::from(!left);
                assert!(vertices.iter().any(|v| v.tile & 255 == arm));
                assert!(vertices.iter().any(|v| v.tile & 255 == 127));
                vertices
                    .iter()
                    .map(|v| (v.pos, v.color))
                    .collect::<Vec<_>>()
            };
            assert_eq!(draw(1), draw(4));
            let mut shapes = vec![draw(1)];
            for item in [663, 664, 665, 666, 667, 678] {
                let mesh = draw(item);
                assert!(!shapes.contains(&mesh), "tool {item}");
                shapes.push(mesh);
            }
        }
    }
}

#[test]
fn a_patients_item_id_does_not_hide_the_projected_spear() {
    let mut life = crate::avatars::Cast::default();
    life.entity([0.; 3], Body::Creature(Creature::Zombie), 20);
    let mut e = life.entities.pop().unwrap();
    for (item, weapon) in (533..=539).zip([
        Weapon::WoodenSpear,
        Weapon::StoneSpear,
        Weapon::CopperSpear,
        Weapon::IronSpear,
        Weapon::GoldenSpear,
        Weapon::DiamondSpear,
        Weapon::NetheriteSpear,
    ]) {
        for projected in [Weapon::Bare, weapon] {
            e.kit = e.kit.with_weapon(projected);
            let slot = CreatureModel::loadout(&e, [item, 0, 0, 0, 0])[0];
            assert!(
                matches!(slot, Some(CreatureModel::Carried {weapon: actual, ..}) if actual == weapon)
            );
        }
    }
}

#[test]
fn fox_finds_follow_the_muzzle_only_on_adults_in_both_styles() {
    let mut life = crate::avatars::Cast::default();
    life.entity([0.; 3], Body::Creature(Creature::Fox), 10);
    let mut e = life.entities.pop().unwrap();
    for ornate in [false, true] {
        for (coat, bonded) in [(0, false), (1, false), (0, true), (1, true)] {
            let mut keys = std::collections::HashSet::new();
            let mut empty = 0;
            for find in std::iter::once(None).chain(Stack::FOX_FINDS.map(Some)) {
                e.body = Body::Creature(Creature::Fox);
                e.paint(coat);
                e = e.with_companion_pose(bonded, false);
                e.project_fox_find(find.map(Stack::one));
                assert_eq!(e.fox_find(), find);
                let model = CreatureModel::of(&e).unwrap();
                assert!(keys.insert(model));
                let mut mesh = Vec::new();
                model.append_with_style(&mut mesh, e.at, ornate);
                if find.is_none() {
                    empty = mesh.len();
                } else {
                    assert!(mesh.len() > empty);
                    assert!(mesh.iter().all(|v| v.pos.iter().all(|x| x.is_finite())));
                }
                e.body = Body::Young(Creature::Fox);
                assert!(e.fox_find().is_none());
                let mut empty_mouth = e.clone();
                empty_mouth.body = Body::Creature(Creature::Fox);
                empty_mouth.project_fox_find(None);
                empty_mouth.body = Body::Young(Creature::Fox);
                assert_eq!(e.form.coat(), coat);
                assert_eq!(e.bonded(), bonded);
                assert!(
                    CreatureModel::of(&e).is_some()
                        && CreatureModel::of(&e) == CreatureModel::of(&empty_mouth)
                );
            }
        }
    }
}

#[test]
fn trader_drinks_share_the_wrist_but_not_the_mesh_in_both_styles() {
    let mut life = crate::avatars::Cast::default();
    life.entity([0.; 3], Body::Creature(Creature::WanderingTrader), 20);
    let e = life.entities.pop().unwrap();
    assert!(CreatureModel::loadout(&e, [0; 5])[0].is_none());
    for ornate in [false, true] {
        for milk in [false, true] {
            let mut sipping = e.clone().with_mob_pose(MobSignal::Drink(12), 0., 0., false);
            sipping.set_milk(milk);
            let mut body = Vec::new();
            CreatureModel::of(&sipping)
                .unwrap()
                .append_with_style(&mut body, e.at, ornate);
            for joint in 136..=139 {
                assert!(body.iter().any(|v| v.tile & 255 == joint));
            }
            assert!(!body.iter().any(|v| v.tile & 255 == 135));
            let mut held = Vec::new();
            let item = CreatureModel::loadout(&sipping, [0; 5])[0].unwrap();
            assert!(item == CreatureModel::TraderDrink { milk });
            item.append_with_style(&mut held, e.at, ornate);
            assert!(!held.is_empty() && held.iter().all(|v| v.tile & 255 == 135));
            assert_eq!(held.iter().any(|v| v.pos[0] > 0.38), milk);
        }
    }
}

#[test]
fn worn_trim_tracks_the_existing_layer_and_joint_in_both_styles() {
    use rustcraft_survival::{
        life::{Explorer, Station},
        workshop::Kind,
    };
    let mut smith = Explorer::default();
    smith.station = Station::Workshop([0; 3], Kind::Smithing);
    let words = [725, 726, 727, 728].map(|piece| {
        smith.pack.grid.slots[..3].copy_from_slice(&[729, piece, 266].map(|x| Some(Stack::one(x))));
        smith.workshop().unwrap().result.worn_appearance()
    });
    let mut life = crate::avatars::Cast::default();
    for (body, patient) in [
        (Body::Creature(Creature::Zombie), true),
        (Body::Young(Creature::Zombie), true),
        (Body::Young(Creature::Zombie), false),
        (Body::Creature(Creature::Skeleton), false),
        (Body::Creature(Creature::WitherSkeleton), false),
    ] {
        life.entity([0.; 3], body, 20);
        let mut e = life.entities.pop().unwrap();
        e.kit = Default::default();
        let hidden = CreatureModel::dressed(&e, [0; 5], words);
        assert!(hidden[1..].iter().all(Option::is_none));
        let mut legacy = [0; 5];
        if patient {
            e.form = rustcraft_survival::life::Form::Infected(
                rustcraft_survival::life::villagers::Outfit::from_code(2, true),
            );
            legacy[1..].copy_from_slice(&[725, 726, 727, 728]);
        }
        for i in 0..4 {
            e.kit = e.kit.with_armor(i, ArmorMaterial::Copper);
        }
        let plain = CreatureModel::loadout(&e, legacy);
        let trimmed = CreatureModel::dressed(&e, legacy, words);
        assert!(trimmed[0] == plain[0]);
        assert!(CreatureModel::dressed(&e, legacy, [0; 4]) == plain);
        for (before, after) in plain[1..].iter().zip(&trimmed[1..]) {
            assert!(before != after);
            for ornate in [false, true] {
                let mut base = vec![];
                let mut decorated = vec![];
                before.unwrap().append_with_style(&mut base, e.at, ornate);
                after
                    .unwrap()
                    .append_with_style(&mut decorated, e.at, ornate);
                assert!(!base.is_empty() && decorated.len() > base.len());
                for (a, b) in base.iter().zip(&decorated) {
                    assert_eq!((a.pos, a.tile, a.color), (b.pos, b.tile, b.color));
                }
                for v in &decorated[base.len()..] {
                    assert!(v.pos.iter().all(|x| x.is_finite()));
                    assert!(base.iter().any(|b| b.tile & 255 == v.tile & 255));
                    assert!(v.color[0] > v.color[2]);
                }
            }
        }
    }
}

#[test]
fn hands_keep_their_place_after_the_body_and_worn_armor() {
    use CreatureModel::*;
    let sword = Carried {
        weapon: Weapon::GoldenSword,
        shell: None,
        young: false,
        tall: false,
    };
    let grip = sword.attachment_layer();
    assert_eq!(grip, Some(4));
    assert_eq!(Adult(Creature::Pigman, 0).attachment_layer(), None);
    assert_eq!(Adult(Creature::WitherSkeleton, 0).attachment_layer(), None);
    assert_eq!(TraderDrink { milk: true }.attachment_layer(), grip);
    assert_eq!(
        CreatureModel::equipment(267, true, None, false).attachment_layer(),
        grip
    );
    for slot in 0..4 {
        let piece = Worn {
            slot,
            material: ArmorMaterial::Diamond,
            trim: None,
            young: false,
            archer: false,
            tall: false,
        };
        assert_eq!(piece.attachment_layer(), Some(slot));
        let projected = CreatureModel::equipment(310 + u16::from(slot), false, None, false);
        assert_eq!(projected.attachment_layer(), Some(slot));
    }
}
