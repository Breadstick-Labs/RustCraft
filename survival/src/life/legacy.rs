//! Positional save records for older worlds. Decode their frozen layouts before
//! filling in the fields that were added to the live simulation.
use super::{Actor, Body, Cell, Entity, Explorer, Form, Life, Point, Station};
use super::{Creature, ShotKind};
use crate::{CraftGrid, Furnace, Inventory, Pack, Stack, Vitals};
use rustcraft_voxel::Generator;
use rustcraft_voxel::vehicles::VehicleKind;
use serde::Deserialize;

#[derive(Deserialize)]
pub struct LegacyExplorer {
    pack: OldPack,
    vitals: crate::vitals::PositionalVitals,
    station: OldStation,
    bed: Option<Cell>,
    progress: f32,
}
impl From<LegacyExplorer> for Explorer {
    fn from(v: LegacyExplorer) -> Self {
        Self {
            attack_clock: super::AttackClock::Rejoining,
            pack: v.pack.into(),
            vitals: Vitals::from(v.vitals),
            station: v.station.into(),
            bed: v.bed,
            progress: v.progress,
            ..Default::default()
        }
    }
}
// Version 2 checkpoints use positional Postcard records. Keep the original entity
// layout here so fields added to the current network and JSON formats cannot shift it.
#[derive(Deserialize)]
struct LegacyEntity {
    id: u64,
    at: Point,
    body: OldBody,
    health: u8,
    age: u32,
}

impl From<LegacyEntity> for Entity {
    fn from(old: LegacyEntity) -> Self {
        Self {
            actor: super::Actor::new(old.id, old.at, old.body.into(), old.health.into()),
            birth: None,
            carried_hp: None,
            fleet_at_drop: None,
            age: old.age,
        }
    }
}

#[derive(Deserialize)]
pub struct LegacyLife {
    time: u64,
    entities: Vec<LegacyEntity>,
    #[serde(deserialize_with = "super::station_table")]
    furnaces: Vec<(Cell, OldFurnace)>,
    torches: std::collections::BTreeSet<Cell>,
    next_id: u64,
}
impl From<LegacyLife> for Life {
    fn from(v: LegacyLife) -> Self {
        // The two retired positional alternatives represented equipment
        // and power, never separate species. Keep their original handles.
        let mut life = Self::legacy();
        for old in &v.entities {
            match old.body {
                OldBody::SaddledPig => {
                    life.saddles.insert(old.id, None);
                }
                OldBody::ChargedCreeper => {
                    life.legacy_charged.insert(old.id);
                }
                _ => {}
            }
        }
        Self {
            time: v.time,
            entities: v.entities.into_iter().map(Entity::from).collect(),
            furnaces: v
                .furnaces
                .into_iter()
                .map(|(at, f)| (at, f.into()))
                .collect(),
            torches: v.torches,
            next_id: v.next_id,
            ..life
        }
    }
}

impl Life {
    pub fn legacy() -> Self {
        Self {
            environment: crate::environment::Environment::legacy(),
            ..Self::default()
        }
    }
}

// Postcard v2 has no field names, lengths for tuples, or unknown-field escape.
// Every tag below belongs to the reader, even when its live cousin has moved.
#[derive(Deserialize)]
#[serde(try_from = "(u16, u64, u8)")]
struct OldStack(Stack);

impl TryFrom<(u16, u64, u8)> for OldStack {
    type Error = &'static str;
    fn try_from((id, meta, count): (u16, u64, u8)) -> Result<Self, Self::Error> {
        let stack = Stack {
            id,
            meta: Stack::restore_wear(id, meta, count),
            count,
        };
        if !stack.valid() && !stack.opaque_legacy_bottle() {
            return Err("Invalid historical stack. Keep the original checkpoint for recovery.");
        }
        Ok(Self(stack))
    }
}

impl From<OldStack> for Stack {
    fn from(s: OldStack) -> Self {
        s.0
    }
}

#[derive(Deserialize)]
struct OldPack {
    belt: [Option<OldStack>; 9],
    bag: [Option<OldStack>; 27],
    grid: [Option<OldStack>; 9],
    cursor: Option<OldStack>,
}

impl From<OldPack> for Pack {
    fn from(p: OldPack) -> Self {
        Self {
            items: Inventory {
                belt: p.belt.map(|s| s.map(Stack::from)),
                bag: p.bag.map(|s| s.map(Stack::from)),
            },
            grid: CraftGrid {
                slots: p.grid.map(|s| s.map(Stack::from)),
            },
            cursor: p.cursor.map(Stack::from),
        }
    }
}

#[derive(Deserialize)]
struct OldFurnace {
    input: Option<OldStack>,
    #[serde(deserialize_with = "fuel")]
    fuel: Option<OldStack>,
    output: Option<OldStack>,
    burn_left: u16,
    cook_ticks: u16,
}

fn fuel<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<OldStack>, D::Error> {
    let fuel = Option::<OldStack>::deserialize(d)?;
    if fuel
        .as_ref()
        .is_some_and(|s| s.0.id == 325 && s.0.count != 1)
    {
        return Err(serde::de::Error::custom(
            "only one bucket fits in a furnace",
        ));
    }
    Ok(fuel)
}

impl From<OldFurnace> for Furnace {
    fn from(f: OldFurnace) -> Self {
        Self {
            input: f.input.map(Stack::from),
            fuel: f.fuel.map(Stack::from),
            output: f.output.map(Stack::from),
            burn_left: f.burn_left,
            burn_total: 0,
            cook_ticks: f.cook_ticks,
        }
    }
}

macro_rules! positional_tags {
    ($old:ident => $live:ident { $($tag:ident),+ $(,)? }) => {
        #[derive(Deserialize)]
        enum $old { $($tag),+ }
        impl From<$old> for $live {
            fn from(value:$old)->Self {
                match value { $($old::$tag => Self::$tag,)+ }
            }
        }
    }
}

// Positional saves and the following unversioned JSON format had the same
// roster. Check names against that roster even after a new egg is registered.
macro_rules! old_creatures {
    ($($tag:ident),+ $(,)?) => {
        positional_tags!(OldCreature => Creature { $($tag),+ });
        impl Creature {
            pub(super) fn in_old_roster(self) -> bool {
                matches!(self, $(Self::$tag)|+)
            }
        }
    }
}

old_creatures! {
    Zombie,
    Sheep,
    Cow,
    Pig,
    Chicken,
    Mooshroom,
    Spider,
    Creeper,
    Wolf,
    Squid,
    Villager,
    SnowGolem,
    Skeleton,
    CaveSpider,
    Silverfish,
    Slime,
    Enderman,
    Blaze,
    Ghast,
    Pigman,
    MagmaCube,
    Horse,
    TropicalFish,
    Cod,
    Salmon,
    Pufferfish,
    GlowSquid,
    Bee,
    Husk,
    Stray,
    Bogged,
    Breeze,
    HappyGhast,
    Frog,
    Sniffer,
    Turtle,
    Shulker,
    Allay,
    Armadillo,
    Axolotl,
    Bat,
    Camel,
    CamelHusk,
    Cat,
    CopperGolem,
    Creaking,
    Dolphin,
    Donkey,
    Drowned,
    ElderGuardian,
    Endermite,
    Evoker,
    Fox,
    Frostbite,
    Giant,
    Goat,
    Guardian,
    Hoglin,
    Illusioner,
    IronGolem,
    Llama,
    Mule,
    Nautilus,
    Ocelot,
    Panda,
    Parched,
    Parrot,
    Phantom,
    Piglin,
    PiglinBrute,
    Pillager,
    PolarBear,
    Rabbit,
    Ravager,
    SkeletonHorse,
    Strider,
    SulfurCube,
    TraderLlama,
    Vex,
    Vindicator,
    WanderingTrader,
    Warden,
    Witch,
    Wither,
    WitherSkeleton,
    Zoglin,
    ZombieHorse,
    ZombieNautilus,
}

impl Life {
    pub(crate) fn check_old_equipment<'a>(
        players: impl Iterator<Item = &'a Explorer>,
    ) -> std::io::Result<()> {
        check_eggs(players.flat_map(super::apiary::possessions))
    }

    pub(crate) fn prepare_old_residents(
        &mut self,
        terrain: Generator,
        visited_gate: bool,
    ) -> std::io::Result<()> {
        self.check_old_residents()?;
        check_eggs(self.physical_stacks())?;
        // A 1.5 writer can preserve an older animal. The generator survives
        // these intermediate upgrades even when the save envelope changes.
        let early = matches!(
            terrain,
            Generator::Preview
                | Generator::Launch
                | Generator::LaunchWilderness
                | Generator::Millwater
                | Generator::Riverbanks
                | Generator::RiverbanksWilderness
                | Generator::Uplands
                | Generator::UplandsWilderness
                | Generator::Nether
        );
        for e in &mut self.entities {
            let (Body::Creature(kind) | Body::Young(kind)) = e.body else {
                continue;
            };
            // An old gate could leave a Pigman leader's roll under a
            // different handle. Never transfer a roll by matching numbers.
            let missing_roll =
                visited_gate && kind == Creature::Pigman && !self.horde.has_member(e.id);
            if (missing_roll || early && e.early_health_limit().is_some())
                && e.health > e.base_health(kind, &self.environment.owner, &self.horses)
            {
                e.carried_hp = Some(e.health);
            }
        }
        Ok(())
    }

    pub(crate) fn check_old_residents(&self) -> std::io::Result<()> {
        for actor in self.saved_actors() {
            if actor.carried_hp.is_some() {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "Unexpected carried health in an earlier checkpoint",
                ));
            }
            if let Body::Creature(kind) | Body::Young(kind) = actor.body
                && !kind.in_old_roster()
            {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!(
                        "Actor {} has a species unknown to the original save format",
                        actor.id
                    ),
                ));
            }
        }
        Ok(())
    }
}

impl Actor {
    /// Early wild spawns used a shared default, bred chicks could grow up
    /// with eight health, and the Nether used twenty for unmarked cubes.
    pub(super) fn early_health_limit(&self) -> Option<u16> {
        use Creature::*;
        match self.body {
            Body::Creature(Sheep | Wolf | Silverfish) => Some(10),
            Body::Creature(Chicken) | Body::Young(Chicken) => Some(8),
            Body::Creature(MagmaCube) if self.form == Form::Natural => Some(20),
            _ => None,
        }
    }
}

fn check_eggs(stacks: impl Iterator<Item = Stack>) -> std::io::Result<()> {
    for s in stacks {
        if s.id == 383
            && s.meta != u64::from(crate::eggs::DRAGON)
            && !crate::eggs::from_meta(s.meta).is_some_and(|egg| egg.kind.in_old_roster())
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!(
                    "Egg {} was not issued in this save format. Restore the original world.",
                    s.meta
                ),
            ));
        }
    }
    Ok(())
}

positional_tags!(OldShot => ShotKind {
    IceBall, Trident, WindCharge, SmallFireball, Fireball, Potion, Skull,
    BlueSkull, Fangs, DragonFireball, Spit
});

use crate::workshop::Kind;
positional_tags!(OldWorkshop => Kind { Anvil, Grindstone, Smithing });

#[derive(Deserialize)]
enum OldVehicle {
    Boat,
    Cart,
    ChestCart,
    FurnaceCart,
    HopperCart { enabled: bool },
    ChestBoat(u16),
    WoodBoat(u16),
    TntCart,
}

impl From<OldVehicle> for VehicleKind {
    fn from(v: OldVehicle) -> Self {
        use OldVehicle::*;
        match v {
            Boat => Self::Boat,
            Cart => Self::Cart,
            ChestCart => Self::ChestCart,
            FurnaceCart => Self::FurnaceCart,
            HopperCart { enabled } => Self::HopperCart { enabled },
            ChestBoat(i) => Self::ChestBoat(i),
            WoodBoat(i) => Self::WoodBoat(i),
            TntCart => Self::TntCart,
        }
    }
}

#[derive(Deserialize)]
enum OldBody {
    Drop(OldStack),
    Creature(OldCreature),
    Young(OldCreature),
    Missile { velocity: Point, arrow: bool },
    Vehicle(OldVehicle, f32),
    Thrown { velocity: Point, item: u16 },
    SaddledPig,
    ChargedCreeper,
    FallingBlock { id: u16, descent: u16 },
    PrimedTnt(u8),
    ShulkerBullet { velocity: Point },
    Shot { kind: OldShot, velocity: Point },
}

impl From<OldBody> for Body {
    fn from(v: OldBody) -> Self {
        use OldBody::*;
        match v {
            Drop(s) => Self::Drop(s.into()),
            Creature(c) => Self::Creature(c.into()),
            Young(c) => Self::Young(c.into()),
            Missile { velocity, arrow } => Self::Missile { velocity, arrow },
            Vehicle(k, y) => Self::Vehicle(k.into(), y),
            Thrown { velocity, item } => Self::Thrown { velocity, item },
            SaddledPig => Self::Creature(super::Creature::Pig),
            ChargedCreeper => Self::Creature(super::Creature::Creeper),
            FallingBlock { id, descent } => Self::FallingBlock { id, descent },
            PrimedTnt(t) => Self::PrimedTnt(t),
            ShulkerBullet { velocity } => Self::ShulkerBullet { velocity },
            Shot { kind, velocity } => Self::Shot {
                kind: kind.into(),
                velocity,
            },
        }
    }
}

#[derive(Deserialize)]
enum OldStation {
    Closed,
    Pack,
    Table(Cell),
    Furnace(Cell),
    Chest(Cell),
    Brew(Cell),
    Enchant(Cell),
    Sign(Cell),
    Horse(u64),
    Stonecutter(Cell),
    Hopper(Cell),
    HopperCart(u64),
    Loom(Cell),
    Cartography(Cell, Option<(u8, bool)>),
    Workshop(Cell, OldWorkshop),
    Dropper(Cell),
    Crafter(Cell, u16),
    Beacon(Cell),
    ChestCart(u64),
}

impl From<OldStation> for Station {
    fn from(v: OldStation) -> Self {
        use OldStation::*;
        match v {
            Closed => Self::Closed,
            Pack => Self::Pack,
            Table(c) => Self::Table(c),
            Furnace(c) => Self::Furnace(c),
            Chest(c) => Self::Chest(c),
            Brew(c) => Self::Brew(c),
            Enchant(c) => Self::Enchant(c),
            Sign(c) => Self::Sign(c),
            Horse(id) => Self::Horse(id),
            Stonecutter(c) => Self::Stonecutter(c),
            Hopper(c) => Self::Hopper(c),
            HopperCart(id) => Self::HopperCart(id),
            Loom(c) => Self::Loom(c),
            Cartography(c, m) => Self::Cartography(c, m),
            Workshop(c, k) => Self::Workshop(c, k.into()),
            Dropper(c) => Self::Dropper(c),
            Crafter(c, m) => Self::Crafter(c, m),
            Beacon(c) => Self::Beacon(c),
            ChestCart(id) => Self::ChestCart(id),
        }
    }
}
