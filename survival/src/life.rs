//! World and player state shared by solo and network play. Advance the world
//! once per tick, then apply each player's movement, contacts and actions.
use crate::{Difficulty, Furnace, Pack, Slot, Stack, Vitals, wear_tool};
#[cfg(test)]
use rustcraft_voxel::HEIGHT;
use rustcraft_voxel::{
    Block, World,
    player::{Descent, Player},
};
use serde::{Deserialize, Serialize};

mod achievements;
use achievements::Combatant;
pub use achievements::{AchievementEdit, Selection as AchievementSelection};
mod activity;
mod actor;
pub mod form;
pub use form::Form;
mod creepers;
pub use actor::{Actor, ActorView};
mod identity;
pub use identity::ActorKey;
mod apiary;
mod rescue;
pub use apiary::MovingHomes;
mod archaeology;
pub use archaeology::brush_loot;
mod arrows;
mod mob_kit;
pub use mob_kit::{ArmorMaterial, MobKit, Weapon};
mod brewing;
mod bundles;
pub use brewing::{BrewingView, StandSound};
pub use bundles::BundleView;
mod cages;
mod campfires;
pub use cages::{CageView, SpawnSpec};
mod cargo;
mod channels;
mod chorus;
mod collection;
pub use collection::{Collected, Collection};
mod gesture;
mod rest;
pub use activity::{
    Activity, Feedback, Interaction, MEAL_TICKS, REST_TICKS, can_eat_full, consumable,
    consumable_stack, meal_ticks,
};
pub use gesture::{ActionSound, Gesture, GoatHorn};
pub mod combat;
mod sensors;
mod shell;
pub use shell::ShulkerShell;
mod shulkers;
mod signals;
pub mod species;
pub use signals::{
    AllayPose, BOW_DRAW_TICKS, CubePulse, DEATH_TICKS, FelinePose, GoatPose, MobSignal, PandaPose,
    ParrotCall, Spell,
};
pub mod equipment;
mod farming;
pub(crate) use farming::FarmOccupants;
pub use farming::Swallowed;
mod afflictions;
mod automation;
mod displays;
mod earthen;
mod fieldcraft;
mod flowers;
mod frog_gates;
pub use frog_gates::MovingFrogs;
mod food;
mod hoppers;
mod ignition;
pub(crate) mod incubation;
pub use automation::crafter_result;
mod inscriptions;
mod interactions;
mod leads;
pub mod logic;
pub use leads::LeadView;
mod legacy;
mod loot;
mod maps;
mod offhand;
pub use offhand::{Hand, Offhand};
mod mechanisms;
mod names;
mod passage;
mod passengers;
mod refight;
pub use names::{TagName, TagOffer};
mod village;
pub(crate) use village::BONE_MEAL;
pub use village::{BookView, Manuscript, Reading, Signature};
pub mod mill;
mod mining;
mod movement;
#[cfg(test)]
mod orchard;
pub use movement::{Effort, PHYSICS_HZ};
mod pickups;
mod player;
mod smelting;
mod splash;
pub use splash::view::{ElixirView, Mist, Status};
mod stonecutting;
mod storage;
pub mod trail;
mod transfers;
#[cfg(test)]
mod validation;
mod wildlife;
mod wind;
pub use wind::WindPassage;
mod wither;
mod workshop;
pub use wildlife::{
    DisplayGear, GateGuests, Jockey, OminousLoad, horses, recovery, schools, villagers,
};

pub use legacy::{LegacyExplorer, LegacyLife};
pub use transfers::Spread;

pub type Cell = [i32; 3];
pub type CampfireView = Vec<(Cell, [Option<Stack>; 4])>;
pub type Point = [f32; 3];
pub const DAY: u64 = 24_000;

/// Public lid state, independent of the private inventory contents.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum OpenChest {
    Block(Cell),
    Vehicle(u64),
}

#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Station {
    #[default]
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
    /// Live sheet level and lock state for the private preview.
    Cartography(Cell, Option<(u8, bool)>),
    Workshop(Cell, crate::workshop::Kind),
    Dropper(Cell),
    /// Live disabled-slot mask, bit zero at the upper left.
    Crafter(Cell, u16),
    Beacon(Cell),
    ChestCart(u64),
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Command {
    Inventory,
    Close,
    Click(Slot, bool),
    Use,
    Attack,
    Respawn,
    /// Synchronous shortcut for scripted Life::act calls. Player commands
    /// must include the exact offer and item visible when they clicked.
    Enchant(u8),
    DismissEnding,
    /// Immediate, scripted sign line. Interactive editors use EditSign.
    WriteSign(u8, [char; 15]),
    Toss,
    PickBlock,
    CreativeSlot(u16),
    ToggleFlight,
    ReleaseWeapon,
    CancelWeapon,
    QuickMove(Slot),
    MoveStack(Slot, Slot),
    SwapBelt(Slot, u8),
    TakeOutput(Slot),
    CreativePick(u16, bool),
    CreativeAssign(u16, u8),
    Spread(Spread),
    Eat,
    EndMeal,
    /// Continuation of a placement press, never a new interaction.
    RepeatUse,
    EnchantOffer {
        index: u8,
        nonce: u64,
        prices: [u8; 3],
        target: Option<Stack>,
    },
    /// Update only the line the editor actually saw. Unrelated rows can
    /// still change while this command travels to the host.
    EditSign {
        row: u8,
        expected: [char; 15],
        text: [char; 15],
    },
    /// A graphical catalog gesture can replace a slot or return its contents.
    /// Never discard a different stack that arrived before the gesture.
    CatalogSlot {
        slot: Slot,
        expected: Option<Stack>,
        index: Option<u16>,
    },
    Dismount,
    HorseSlot {
        id: u64,
        slot: horses::TackSlot,
        expected: Option<Stack>,
    },
    Cut(crate::stonecutting::Cut),
    /// A zero-padded page in the selected book and quill. Appending
    /// requires exactly the current page count and revision.
    WriteBook {
        slot: u8,
        expected: u64,
        revision: u32,
        page: u8,
        text: [char; 32],
    },
    /// A title is supplied by the caller. The host supplies the author.
    SignBook {
        slot: u8,
        expected: u64,
        revision: u32,
        title: [char; 15],
    },
    TurnPage {
        at: Cell,
        expected: u64,
        from: u8,
        to: u8,
    },
    TakeBook {
        at: Cell,
        expected: u64,
    },
    Finish(crate::stations::Finish),
    Workshop(crate::workshop::Offer, crate::stonecutting::Target),
    Beacon {
        at: Cell,
        expected: Stack,
        primary: u8,
        secondary: u8,
    },
    NameTag(TagOffer, crate::stonecutting::Target),
    /// A personal pack gesture cannot be replayed against a shared window.
    PackClick {
        slot: Slot,
        right: bool,
        expected: Option<Stack>,
        cursor: Option<Stack>,
    },
    /// Swap the selected hotbar stack with the offhand during play.
    SwapHands,
}

// Only active simulation time charges a weapon. World clocks can be
// arbitrarily far apart, including a destination still at tick zero.
#[derive(Clone, Copy, Debug, Default)]
enum AttackClock {
    #[default]
    Ready,
    Rejoining,
    Active {
        start: u64,
        carried: u64,
    },
    Crossing(u64),
}

fn rejoining() -> AttackClock {
    AttackClock::Rejoining
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct Explorer {
    #[serde(skip)]
    acting: Hand,
    /// Set only for the duration of one authenticated host action.
    #[serde(skip)]
    logic_access: bool,
    /// Suppress repeated selections from holding the mining button.
    #[serde(skip)]
    debug_press: bool,
    /// Derived from the owner's spell timer before movement. Life owns expiry.
    #[serde(skip)]
    spell_blind: bool,
    #[serde(skip)]
    pub books: BookView,
    /// Window-specific hints are rebuilt from the live inventory on demand.
    #[serde(skip)]
    pub bundle_preview: BundleView,
    #[serde(skip)]
    byline: String,
    // Checkpoints include the slots here. A network frame supplies them
    // separately and only to the owner.
    #[serde(default, with = "rustcraft_voxel::player::checkpoint")]
    ender: [Option<Stack>; 27],
    #[serde(skip)]
    personal: bool,
    #[serde(skip)]
    trap: [Option<Cell>; 2],
    #[serde(skip)]
    pub interaction: Interaction,
    // Capture the specific stack on press. Like the held button, it is
    // private to the simulation and never restored from a checkpoint.
    #[serde(skip)]
    serving: Option<(usize, Stack)>,
    // Only between a host contact step and its matching action.
    #[serde(skip)]
    food_due: bool,
    #[serde(
        default,
        with = "rustcraft_voxel::player::checkpoint",
        skip_serializing_if = "gesture::HornCooldown::ready"
    )]
    horn_cooldown: gesture::HornCooldown,
    #[serde(
        default,
        with = "rustcraft_voxel::player::checkpoint",
        skip_serializing_if = "gesture::FruitCooldown::ready"
    )]
    fruit_cooldown: gesture::FruitCooldown,
    #[serde(
        default,
        with = "rustcraft_voxel::player::checkpoint",
        skip_serializing_if = "gesture::WindCooldown::ready"
    )]
    wind_cooldown: gesture::WindCooldown,
    #[serde(
        default,
        with = "rustcraft_voxel::player::checkpoint",
        skip_serializing_if = "gesture::PearlCooldown::ready"
    )]
    pearl_cooldown: gesture::PearlCooldown,
    #[serde(skip)]
    placing: Option<(Hand, usize, u16, u64)>,
    // Only an armed press may repeat, from the next toss until the hold expires.
    #[serde(skip)]
    bundle_toss: std::ops::Range<u64>,
    #[serde(default)]
    pub trail: trail::Trail,
    #[serde(default)]
    pub mode: crate::progress::Mode,
    #[serde(default)]
    pub journal: crate::progress::Progress,
    #[serde(default)]
    pub flying: bool,
    /// Remaining physics steps of a rocket attached to open wings.
    #[serde(default)]
    pub rocket_boost: u8,
    #[serde(skip)]
    last_position: Option<Point>,
    #[serde(skip)]
    sprint_swim: bool,
    #[serde(skip)]
    sprinting_now: bool,
    // Joining or landing retriggers the effect, standing through a thaw does not.
    #[serde(skip)]
    frost_step: Option<(Cell, u16, u8)>,
    #[serde(default)]
    rail_origin: Option<Point>,
    #[serde(default)]
    pig_peak: Option<f32>,
    #[serde(default, with = "rustcraft_voxel::player::checkpoint")]
    marks: achievements::JourneyMarks,

    #[serde(default)]
    pub owner: u64,
    /// In a shared slot, reserve an unused number until the first tame.
    /// Recompute it from the guest roster on load. It is never a player ID
    /// for current actions, riding tickets or projectiles.
    #[serde(skip)]
    pub reserved_owner: Option<u64>,
    #[serde(default)]
    pub poison: u16,
    pub pack: Pack,
    pub vitals: Vitals,
    pub station: Station,
    #[serde(skip)]
    window: Option<[u64; 2]>,
    // Bound once when an editor opens. An actor crossing the board or
    // reloading cannot silently redirect a pending line to the other face.
    #[serde(skip)]
    sign_back: bool,
    #[serde(default)]
    pub mount: Option<Ride>,
    #[serde(default)]
    pub chart: Vec<u8>,
    #[serde(skip)]
    chart_key: Option<(crate::travel::Dimension, u64)>,
    /// Rate limit unsuccessful searches while a player holds Use.
    #[serde(skip)]
    last_search: Option<u64>,
    #[serde(skip)]
    moving: bool,
    // Sleep debt travels with the player. Only the host schedules encounters.
    #[serde(default, with = "rustcraft_voxel::player::checkpoint")]
    awake_ticks: u32,
    pub bed: Option<Cell>,
    /// Authoritative save only. A frame keeps the original bed layout.
    #[serde(default, with = "rustcraft_voxel::player::checkpoint")]
    pub anchor: Option<Cell>,
    #[serde(default)]
    bed_other_side: bool,
    #[serde(skip)]
    wake_position: Option<Point>,
    #[serde(skip)]
    mining: Option<mining::Mining>,
    #[serde(skip)]
    break_delay: u8,
    #[serde(skip)]
    pub swing: u8,
    #[serde(skip, default = "rejoining")]
    attack_clock: AttackClock,
    #[serde(skip)]
    last_hand: Option<u16>,
    // Derived from the authoritative player before impacts and actions.
    #[serde(skip)]
    selected: usize,
    #[serde(skip)]
    pending_rescue: Option<rescue::PendingRescue>,
    #[serde(default)]
    pub journey: crate::travel::Journey,
    #[serde(default)]
    pub gear: equipment::Gear,
    pub progress: f32,
    #[serde(default, with = "rustcraft_voxel::player::checkpoint")]
    last_height: Option<f32>,
    // Portable wind charges forgive only the height gained since impact.
    #[serde(default, with = "rustcraft_voxel::player::checkpoint")]
    wind_height: Option<f32>,
    /// A landing after the start of a rest settles on the first awake
    /// tick. Keep it in saves even though the rest itself is transient.
    #[serde(default, with = "rustcraft_voxel::player::checkpoint")]
    pending_fall: u8,
    #[serde(skip)]
    weapon: Option<combat::WeaponUse>,
    #[serde(skip)]
    falling: bool,
    #[serde(skip)]
    guard_facing: [f32; 2],
    /// Zero is a guard or raised spyglass, 1–21 a draw, 22–26 a rising shield, then spear
    /// fatigue. Use main_pose and offhand_view to select the active hand.
    #[serde(default)]
    pub weapon_pose: Option<u8>,
}
pub use species::Creature;
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Body {
    Drop(Stack),
    Creature(Creature),
    Young(Creature),
    Missile {
        velocity: Point,
        arrow: bool,
    },
    Vehicle(rustcraft_voxel::vehicles::VehicleKind, f32),
    Thrown {
        velocity: Point,
        item: u16,
    },
    /// Render-only views. The simulation keeps these out of the creature,
    /// pickup, and projectile lists.
    FallingBlock {
        id: u16,
        descent: u16,
    },
    PrimedTnt(u8),
    /// Position is the projectile center. Only the authority keeps the target.
    ShulkerBullet {
        velocity: Point,
    },
    /// The shooter and the pending impact stay on the authority.
    Shot {
        kind: ShotKind,
        velocity: Point,
    },
    /// A suspended trial warning. The encounter alone owns its countdown.
    OminousItem {
        load: OminousLoad,
        age: u8,
        delay: u8,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ShotKind {
    IceBall,
    Trident,
    WindCharge,
    SmallFireball,
    Fireball,
    Potion,
    Skull,
    BlueSkull,
    Fangs,
    DragonFireball,
    Spit,
}
/// A resident's growth clock and birth key belong only to the simulation.
#[derive(Clone, Debug, Serialize)]
pub struct Entity {
    #[serde(flatten)]
    actor: Actor,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    birth: Option<ActorKey>,
    // Health already held at import, never a healing or attack bonus.
    // Carry it with the resident, including across a change of local ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    carried_hp: Option<u16>,
    // Cart tickets already issued when this item joined. Zero means
    // the fleet was new. Older saves have no record of this order.
    #[serde(skip_serializing_if = "Option::is_none")]
    fleet_at_drop: Option<u64>,
    age: u32,
}

impl Entity {
    fn restore_nested<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let entity = Self::deserialize(d)?;
        entity.check_saved_pose()?;
        Ok(entity)
    }

    fn check_saved_pose<E: serde::de::Error>(&self) -> Result<(), E> {
        if !self.valid_enderman_hand() {
            return Err(E::custom("invalid carried Enderman block"));
        }
        if self.kit.shows_gold() {
            return Err(E::custom("saved Piglin hand pose"));
        }
        Ok(())
    }
}

impl Actor {
    pub fn valid_egg_color(&self) -> bool {
        !matches!(self.body, Body::Thrown { item: 344, .. }) || self.form.egg_color() <= 2
    }
}

fn restore_entities<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Entity>, D::Error> {
    let entities = Vec::<Entity>::deserialize(d)?;
    for e in &entities {
        e.check_saved_pose()?;
        if !e.valid_egg_color() {
            return Err(serde::de::Error::custom("invalid thrown egg color"));
        }
    }
    Ok(entities)
}

#[derive(Clone, Debug)]
struct Defeated {
    until: u64,
    resident: Entity,
    recoil: Option<Point>,
    powered: bool,
}

#[derive(Clone, Copy, Debug)]
struct BodySlot {
    owner: u64,
    index: Option<usize>,
    height: f32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Life {
    #[serde(skip)]
    gusts: Vec<wind::Gust>,
    // Only this tick's right to claim an existing loose item is transient.
    #[serde(skip)]
    dispensed_armor: Vec<(u64, u64)>,
    #[serde(skip)]
    wind_departures: Vec<wind::Departure>,
    // Produced by active dolphins and consumed by this tick's owner updates.
    #[serde(skip)]
    swimmers_in_tow: std::collections::BTreeSet<u64>,
    #[serde(default, skip_serializing_if = "logic::Logic::empty")]
    logic: logic::Logic,
    #[serde(
        default,
        skip_serializing_if = "std::collections::BTreeMap::is_empty",
        with = "crate::environment::entries"
    )]
    conduit_targets: std::collections::BTreeMap<Cell, u64>,
    // First active pulse. All observers on the activation tick
    // can qualify, including those processed after a more distant player.
    #[serde(
        default,
        with = "crate::environment::entries",
        skip_serializing_if = "std::collections::BTreeMap::is_empty"
    )]
    beacon_pulses: std::collections::BTreeMap<Cell, u64>,
    #[serde(
        default,
        skip_serializing_if = "std::collections::BTreeMap::is_empty",
        serialize_with = "crate::environment::entries::serialize",
        deserialize_with = "campfires::restore"
    )]
    campfires: std::collections::BTreeMap<Cell, campfires::Rack>,
    #[serde(default, skip_serializing_if = "village::Library::is_empty")]
    library: village::Library,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    names: std::collections::BTreeMap<u64, String>,
    #[serde(
        default,
        skip_serializing_if = "std::collections::BTreeMap::is_empty",
        serialize_with = "crate::environment::entries::serialize",
        deserialize_with = "wildlife::display::restore"
    )]
    displays: std::collections::BTreeMap<u64, wildlife::display::DisplayState>,
    #[serde(default)]
    compost_roll: u64,
    #[serde(default, skip_serializing_if = "wildlife::Relics::empty")]
    relics: wildlife::Relics,
    #[serde(default, skip_serializing_if = "wildlife::Raids::empty")]
    raids: wildlife::Raids,
    #[serde(skip)]
    captain_impacts: loot::CaptainImpacts,
    #[serde(default, skip_serializing_if = "shulkers::Shulkers::unused")]
    shulkers: shulkers::Shulkers,
    #[serde(default, skip_serializing_if = "bundles::Bundles::unused")]
    bundles: bundles::Bundles,
    #[serde(default, skip_serializing_if = "wildlife::sentries::Sentries::empty")]
    sentries: wildlife::sentries::Sentries,
    #[serde(default, skip_serializing_if = "flowers::Flowers::empty")]
    flowers: flowers::Flowers,
    #[serde(default, skip_serializing_if = "afflictions::Afflictions::empty")]
    afflictions: afflictions::Afflictions,
    #[serde(skip)]
    listeners: Vec<afflictions::Listener>,
    #[serde(default, skip_serializing_if = "wildlife::Waves::empty")]
    waves: wildlife::Waves,
    #[serde(default, skip_serializing_if = "apiary::Apiary::unused")]
    apiary: apiary::Apiary,
    #[serde(skip)]
    occupied: Option<std::collections::BTreeSet<Cell>>,
    #[serde(skip)]
    straw_beds: std::collections::BTreeMap<Cell, rest::StrawRest>,
    // Active bodies in this dimension, refreshed before growth and after pushes.
    #[serde(skip)]
    growth_players: Vec<Point>,
    // Map each observed player to a body. A dead observer can regain a
    // body on this tick without displacing someone at the old position.
    #[serde(skip)]
    growth_slots: Vec<BodySlot>,
    // An action can run between world ticks or without a preceding tick.
    #[serde(skip)]
    acting_player: Option<(u64, Point, f32)>,
    #[serde(default)]
    pub mill: Option<mill::Mill>,
    #[serde(default)]
    pub encounter: crate::encounter::Encounter,
    #[serde(default)]
    pub(crate) gateway_birth: Option<u64>,
    #[serde(default)]
    gateway_ready: [u64; 2],
    #[serde(
        default,
        deserialize_with = "passage::routes",
        skip_serializing_if = "std::collections::BTreeMap::is_empty"
    )]
    extra_gateways: std::collections::BTreeMap<u8, passage::Route>,
    #[serde(skip)]
    action_blasts: usize,
    #[serde(default)]
    pub furnishings: crate::furnishings::Furnishings,
    /// Angler to local actor handle. Only the two line endpoints go to viewers.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    fishing_hooks: std::collections::BTreeMap<u64, u64>,
    /// Jukebox positions and the last slot taken from the chest above.
    /// Keep the cursor on the host, independent of the listeners in range.
    #[serde(
        default,
        skip_serializing_if = "std::collections::BTreeMap::is_empty",
        with = "crate::environment::entries"
    )]
    playlists: std::collections::BTreeMap<Cell, Option<u8>>,
    #[serde(default)]
    arrow_starts: std::collections::BTreeMap<u64, Point>,
    #[serde(default, skip_serializing_if = "achievements::Pending::is_empty")]
    achievements: achievements::Pending,
    #[serde(skip)]
    combat_roster: achievements::CombatRoster,
    #[serde(default)]
    ranged_kills: std::collections::BTreeMap<u64, (u32, bool, bool)>,
    /// Victim to Looting rank until this turn's wildlife cleanup.
    #[serde(skip)]
    ranged_looting: std::collections::BTreeMap<u64, u8>,
    #[serde(default)]
    drawn_arrows: std::collections::BTreeMap<u64, (bool, bool)>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    tridents: std::collections::BTreeMap<u64, arrows::Trident>,
    #[serde(default)]
    creature_recovery: std::collections::BTreeMap<u64, (u64, u8)>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    gate_delay: std::collections::BTreeMap<u64, u16>,
    #[serde(skip)]
    gate_contacts: Vec<u64>,
    #[serde(skip)]
    spear_contacts: combat::spear::Contacts,
    #[serde(default, skip_serializing_if = "loot::RecentHits::is_empty")]
    recent_hits: loot::RecentHits,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    helmet_wear: std::collections::BTreeMap<u64, u16>,
    #[serde(default, skip_serializing_if = "wildlife::NightWatch::empty")]
    night_watch: wildlife::NightWatch,
    pub time: u64,
    #[serde(default)]
    day_offset: u64,
    #[serde(default)]
    pub rules: crate::rules::ServerRules,
    #[serde(deserialize_with = "restore_entities")]
    pub entities: Vec<Entity>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    jockeys: Vec<Jockey>,
    // Only naturally admitted, distance-sensitive residents get an idle clock.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    wild_since: std::collections::BTreeMap<u64, u64>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    populated: std::collections::BTreeSet<[i32; 2]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    lodged_arrows: Vec<arrows::Lodged>,
    #[serde(
        default,
        alias = "mob_arrows",
        skip_serializing_if = "std::collections::BTreeMap::is_empty"
    )]
    arrow_flights: std::collections::BTreeMap<u64, arrows::flight::Flight>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    leads: Vec<leads::Link>,
    // Only the host advances loose items. Clients see their ordinary positions.
    #[serde(default)]
    pickups: pickups::Motions,
    #[serde(skip)]
    pub(crate) receipts: collection::Receipts,
    // Private, authoritative state. Only ActorView travels on the wire.
    #[serde(default)]
    brains: std::collections::BTreeMap<u64, wildlife::Brain>,
    #[serde(default, skip_serializing_if = "wildlife::Horde::empty")]
    horde: wildlife::Horde,
    #[serde(default)]
    families: wildlife::Families,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    careers: std::collections::BTreeMap<u64, villagers::Career>,
    #[serde(
        default,
        deserialize_with = "wildlife::glow::load",
        skip_serializing_if = "std::collections::BTreeMap::is_empty"
    )]
    glow_squids: std::collections::BTreeMap<u64, wildlife::glow::Swimmer>,
    #[serde(default, skip_serializing_if = "recovery::Recovery::is_empty")]
    recovery: recovery::Recovery,
    #[serde(skip)]
    defeated: Vec<Defeated>,
    #[serde(skip)]
    defeated_patterns: std::collections::BTreeMap<u64, (u64, crate::fish::Pattern)>,
    #[serde(deserialize_with = "station_table")]
    furnaces: Vec<(Cell, Furnace)>,
    #[serde(skip)]
    windows: storage::Windows,
    #[serde(skip)]
    checked_storage: bool,
    torches: std::collections::BTreeSet<Cell>,
    next_id: u64,
    #[serde(default = "crate::environment::Environment::legacy")]
    pub environment: crate::environment::Environment,
    #[serde(default, with = "cargo")]
    pub machines: rustcraft_voxel::machines::Machines,
    #[serde(
        default,
        serialize_with = "cargo::serialize_fleet",
        deserialize_with = "cargo::deserialize_fleet"
    )]
    pub fleet: rustcraft_voxel::vehicles::Fleet,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    passengers: std::collections::BTreeMap<u64, u64>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    cart_ejections: std::collections::BTreeMap<u64, u64>,
    #[serde(default)]
    atlas: rustcraft_voxel::maps::Atlas,
    #[serde(skip)]
    pub notes: Vec<rustcraft_voxel::machines::Note>,
    #[serde(skip)]
    bells: wildlife::Bells,
    #[serde(default)]
    saddles: std::collections::BTreeMap<u64, Option<(u64, u64)>>,
    // A pig struck by lightning can keep its passenger but never its saddle.
    // Only that rider can renew this seat. It cannot be boarded or steered.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pigman_riders: std::collections::BTreeMap<u64, (u64, u64)>,
    #[serde(default)]
    throwers: std::collections::BTreeMap<u64, u64>,
    #[serde(default)]
    arrivals: std::collections::BTreeMap<u64, Point>,
    #[serde(skip)]
    pub impacts: Vec<Impact>,
    #[serde(skip)]
    affection: std::collections::BTreeMap<u64, u64>,
    // A consumed offering can fail to tame. Distinguish that sound
    // from the hearts without persisting audio across checkpoints.
    #[serde(skip)]
    pet_meals: std::collections::BTreeMap<u64, u64>,
    // The view lasts seven ticks. Only the owner can claim the notice,
    // even when someone else fed the cookie after the owner's turn.
    #[serde(skip)]
    parrot_losses: std::collections::BTreeMap<u64, (u64, Option<u64>)>,
    #[serde(skip)]
    blasts: Vec<rustcraft_voxel::machines::Blast>,
    // The direct skull impact is resolved through the normal guard path.
    // Exclude only its own blast, never another simultaneous explosion.
    #[serde(skip)]
    blast_attacks: std::collections::BTreeMap<usize, mechanisms::BlastAttack>,
    // The simulation resolves damage once. Keep a short window of locations
    // for spectators whose next network frame skips the exact tick.
    #[serde(skip)]
    recent_blasts: std::collections::VecDeque<(u64, Cell)>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    creepers: std::collections::BTreeMap<u64, creepers::Charge>,
    #[serde(
        rename = "charged_creepers",
        default,
        skip_serializing_if = "std::collections::BTreeSet::is_empty"
    )]
    legacy_charged: std::collections::BTreeSet<u64>,
    #[serde(
        rename = "creeper_fuses",
        default,
        skip_serializing_if = "std::collections::BTreeMap::is_empty"
    )]
    legacy_fuses: std::collections::BTreeMap<u64, u8>,
    #[serde(default)]
    pub gates: Vec<Cell>,
    #[serde(default)]
    pigman_anger: u64,
    #[serde(default)]
    burning: std::collections::BTreeMap<u64, u64>,
    #[serde(default, with = "splash::save")]
    alchemy: splash::Alchemy,
    #[serde(default, deserialize_with = "station_table")]
    pub brewing: Vec<(Cell, crate::alchemy::BrewingStand)>,
    #[serde(default, skip_serializing_if = "hoppers::Network::is_empty")]
    hoppers: hoppers::Network,
    #[serde(
        default,
        skip_serializing_if = "std::collections::BTreeMap::is_empty",
        serialize_with = "crate::environment::entries::serialize",
        deserialize_with = "automation::restore"
    )]
    automation: std::collections::BTreeMap<Cell, automation::Device>,
    #[serde(default, skip_serializing_if = "earthen::Stores::is_empty")]
    earthen: earthen::Stores,
    #[serde(skip)]
    bubbles: std::collections::VecDeque<(u64, Cell, StandSound)>,
    // Private to the simulation. The shared furnace view and old positional
    // records keep their original fields.
    #[serde(
        default,
        with = "crate::environment::entries",
        skip_serializing_if = "std::collections::BTreeMap::is_empty"
    )]
    furnace_xp: std::collections::BTreeMap<Cell, u16>,
    #[serde(
        default,
        with = "crate::environment::entries",
        skip_serializing_if = "std::collections::BTreeMap::is_empty"
    )]
    cages: std::collections::BTreeMap<Cell, cages::Cage>,
    // Only populated while reading the pre-1.6 cage vocabulary.
    #[serde(
        default,
        with = "crate::environment::entries",
        skip_serializing_if = "std::collections::BTreeMap::is_empty"
    )]
    spawner_ticks: std::collections::BTreeMap<Cell, cages::Countdown>,
    #[serde(
        default,
        with = "crate::environment::entries",
        skip_serializing_if = "std::collections::BTreeMap::is_empty"
    )]
    excavations: std::collections::BTreeMap<Cell, archaeology::Excavation>,
    #[serde(
        default,
        skip_serializing_if = "std::collections::BTreeMap::is_empty",
        deserialize_with = "horses::load"
    )]
    horses: std::collections::BTreeMap<u64, horses::Horse>,
    #[serde(
        default,
        skip_serializing_if = "std::collections::BTreeMap::is_empty",
        deserialize_with = "schools::load"
    )]
    swimmers: std::collections::BTreeMap<u64, schools::Swimmer>,
    #[serde(skip)]
    horse_steps: std::collections::BTreeMap<(u64, u64), horses::RideStep>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    shell_breath: std::collections::BTreeMap<u64, u64>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    copper_cargo: std::collections::BTreeMap<u64, Stack>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    copper_weather: std::collections::BTreeMap<u64, wildlife::Patina>,
    #[serde(
        default,
        with = "crate::environment::entries",
        skip_serializing_if = "std::collections::BTreeMap::is_empty"
    )]
    statue_names: std::collections::BTreeMap<Cell, TagName>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ride {
    Craft(u64),
    Pig(u64),
    Horse(u64),
    Cushion(Cell),
}
#[derive(Clone, Copy, Debug)]
pub struct Impact {
    pub projectile: u64,
    pub item: u16,
    pub at: Point,
    pub owner: Option<u64>,
}
#[derive(Clone, Copy, Debug)]
pub struct Aim {
    pub feet: Point,
    pub direction: Point,
    pub slot: usize,
    pub hit: Option<(Cell, Cell)>,
    pub can_place: bool,
}
/// An accepted action whose feedback cannot be inferred from a terrain edit.
/// Ice can leave water behind, and stem growth can leave the block unchanged.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum FieldAction {
    BreakIce(Cell),
    Till,
    Grow,
    Strip,
    PickBerries,
    ClipVine,
    Flatten,
    Ink { glow: bool },
    Scrape,
    RemoveWax,
    Wax,
}

#[derive(Default)]
pub struct Outcome {
    /// The material actually mined, including paired blocks where the
    /// authoritative removal can be at a different cell from the hit.
    pub mined: Option<(Cell, Block)>,
    pub thrust: Option<combat::spear::Thrust>,
    pub field_action: Option<FieldAction>,
    pub changed: Option<Cell>,
    pub teleport: Option<Point>,
    pub travel: Option<crate::travel::Travel>,
    pub impulses: Vec<BlastImpulse>,
}

/// The host may be processing a different player when a burst lands.
pub struct BlastImpulse {
    origin: Point,
    strength: f32,
}

impl BlastImpulse {
    pub fn apply(self, player: &mut Player) {
        player.blast_impulse(self.origin, self.strength);
    }
}

fn at(w: &mut World, p: Cell) -> Block {
    w.get(p[0], p[1], p[2])
}
fn cell(p: Point) -> Cell {
    p.map(|v| v.floor() as i32)
}
fn center(p: Cell) -> Point {
    [p[0] as f32 + 0.5, p[1] as f32 + 0.3, p[2] as f32 + 0.5]
}
/// The host and the receiving peer agree on the reach of a moving container.
pub fn cart_in_reach(feet: Point, at: Point) -> bool {
    dist(feet, at) <= interactions::STATION_REACH_SQUARED
}

fn dist(a: Point, b: Point) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum()
}
impl Explorer {
    fn craft_ticket(&self) -> Option<u64> {
        if let Some(Ride::Craft(ticket)) = self.mount {
            Some(ticket)
        } else {
            None
        }
    }

    fn can_interact(&self) -> bool {
        self.mount.is_none() || self.uses_seated_eye()
    }

    fn uses_seated_eye(&self) -> bool {
        matches!(self.mount, Some(Ride::Craft(_) | Ride::Cushion(_)))
    }

    fn prone(&self) -> bool {
        self.mount.is_none() && (self.interaction.gliding || self.interaction.crawling)
    }

    fn body_height(&self) -> f32 {
        if self.prone() {
            rustcraft_voxel::player::PRONE_HEIGHT
        } else {
            rustcraft_voxel::player::HEIGHT
        }
    }

    fn eye_height(&self, sneaking: bool) -> f32 {
        if self.craft_ticket().is_some() {
            // The hull origin is 0.45 below the simulation anchor.
            rustcraft_voxel::vehicles::SEATED_EYE
        } else if matches!(self.mount, Some(Ride::Cushion(_))) {
            crate::furnishings::Cushion::EYE_HEIGHT
        } else if self.prone() {
            rustcraft_voxel::player::PRONE_EYE
        } else if sneaking {
            1.50
        } else {
            1.62
        }
    }

    fn aim_anchor(&self, mut feet: Point) -> Point {
        // A prone player's own eye is already low. Shifting their feet
        // here would make a current projectile sample look stale.
        if self.uses_seated_eye() {
            feet[1] -= 1.62 - self.eye_height(false);
        }
        feet
    }

    /// A Use can wait behind other inputs. For picking and interaction, copy
    /// its pressed stance without rewinding movement or changing the rider.
    pub fn action_view(&self, mut player: Player, use_sneak: Option<bool>) -> Player {
        if let Some(sneak) = use_sneak
            && self.station == Station::Closed
            && self.mount.is_none()
            && !self.flying
        {
            player.sneaking = sneak;
        }
        player
    }

    /// Raycasts use the seated eye while collision and saves keep the seat anchor.
    pub fn aiming_player(&self, player: &Player) -> Player {
        let mut view = *player;
        if self.uses_seated_eye() {
            view.sneaking = false;
            view.feet = self.aim_anchor(player.feet);
        }
        view
    }

    /// Only for the owning player's snapshot.
    pub fn ender_slots(&self) -> &[Option<Stack>; 27] {
        &self.ender
    }

    pub fn restore_ender_slots(&mut self, slots: [Option<Stack>; 27]) {
        self.ender = slots;
    }

    pub fn editing_back(&self) -> bool {
        matches!(self.station, Station::Sign(_)) && self.sign_back
    }

    /// Restore only the visible editor side. This cannot recreate an
    /// authoritative writing session or resurrect a closed window.
    pub fn receive_inscriptions(
        &mut self,
        signs: &mut crate::furnishings::Signs,
        (rows, editing_back, dyes): crate::furnishings::InscriptionView,
    ) -> bool {
        if editing_back && !matches!(self.station, Station::Sign(_)) || !signs.receive(rows, dyes) {
            return false;
        }
        self.sign_back = editing_back;
        true
    }

    pub fn mining_cell(&self) -> Option<[i32; 3]> {
        self.mining.map(|m| m.cell)
    }
}

// A station has one inventory at a given cell. Preserve row order for
// simulation, but never let a lookup hide a second row at the same cell.
fn station_table<'de, T: Deserialize<'de>, D: serde::Deserializer<'de>>(
    de: D,
) -> Result<Vec<(Cell, T)>, D::Error> {
    let rows = Vec::<(Cell, T)>::deserialize(de)?;
    let mut cells = std::collections::BTreeSet::new();
    if rows
        .iter()
        .any(|(p, _)| !saved_cell(p[1]) || !cells.insert(*p))
    {
        return Err(serde::de::Error::custom(
            "invalid or duplicate station position",
        ));
    }
    Ok(rows)
}

// Standalone save records and view snapshots have no dimension attached.
// Check the union of supported heights here. World edits use the active bounds.
fn saved_cell(y: i32) -> bool {
    rustcraft_voxel::Generator::Tall.contains_y(y)
}

fn consume(slot: &mut Option<Stack>) {
    crate::inventory::take_one(slot);
}

impl Life {
    /// A seated player occupies less headroom than a standing player.
    /// Resolve the saved ticket first, including a promotion to the front
    /// seat while the player was away. A lost ticket restores on foot.
    pub fn recover_rider(&self, w: &mut World, player: &mut Player, actor: &mut Explorer) -> bool {
        if let Some(Ride::Cushion(p)) = actor.mount {
            if let Some(feet) = self.cushion_seat(p, actor.owner) {
                if player.feet == feet {
                    return false;
                }
                player.relocate(feet);
                actor.reset_fall();
                return true;
            }
            actor.mount = None;
        }
        let ticket = actor.craft_ticket();
        if let Some(feet) = ticket.and_then(|t| self.fleet.rider_position(t)) {
            if player.feet == feet {
                return false;
            }
            player.relocate(feet);
        } else if ticket.is_some() {
            actor.mount = None;
            player.recover_ejection(w);
        } else if !self.recover_player(w, player) {
            return false;
        }
        actor.reset_fall();
        true
    }

    /// Restore a saved pose after other visitors or a previous simulation
    /// changed its surroundings. Never remove terrain to clear the player.
    pub fn recover_player(&self, w: &mut World, player: &mut Player) -> bool {
        self.machines.recover_pushed_player(w, player)
            || crate::environment::Environment::clear_landing(w, player)
            || player.recover_obstruction(w)
    }

    /// Explosions resolved during the last simulation tick, including chained TNT.
    pub fn blasts(&self) -> &[rustcraft_voxel::machines::Blast] {
        &self.blasts
    }
    pub fn blast_effects(&self, feet: Point) -> Vec<(u64, Cell)> {
        self.recent_blasts
            .iter()
            .copied()
            .filter(|&(_, cell)| dist(feet, center(cell)) < 48. * 48.)
            .collect()
    }

    pub fn wake(&mut self, p: Cell) {
        self.environment.wake(self.time, p)
    }
    pub fn change(&mut self, w: &mut World, p: Cell, b: Block) -> bool {
        let old = at(w, p);
        let b = crate::environment::Environment::beside_water(w, p, b).unwrap_or(b);
        if old == b {
            return false;
        }
        // An original wall sign can face any of four ways. Filling it
        // preserves the saved support, text and corresponding wet pose.
        let (old, b) = if old == Block::WallSign && b == Block::WetOakWallSign {
            let dry = self
                .furnishings
                .board(p, old)
                .and_then(|board| board.block())
                .unwrap_or(old);
            (dry, dry.with_waterlogged(true))
        } else {
            (old, b)
        };
        if old.launch_id() == 4328 {
            self.prepare_pot(w, p);
        }
        if (old.is_chest() || old.is_barrel())
            && let Some(source) = w.chest_source(p)
        {
            // Capture generated loot before joining or replacing the block.
            // A newly placed half stays uninitialized until its first access.
            self.prepare_chest(w.seed(), w.generator(), p, Some(source));
        }
        let broken = !self.gates.is_empty() && matches!(old, Block::Obsidian | Block::NetherPortal);
        let wild = old == Block::BeeNestSouth && w.edited_block(p).is_none();
        let warning = if old.launch_id() == 4333 {
            self.machines.retain_shrieker(w, p)
        } else {
            None
        };
        if !self.environment.set(w, self.time, p, b) {
            return false;
        }
        if old.copper_statue().is_none() || b.copper_statue().is_none() {
            self.statue_names.remove(&p);
        }
        if matches!(old.launch_id(), 64 | 228) {
            self.horde.door_changed(p);
        }
        if old.heart().is_some() && b.heart().is_none() {
            self.sever_heart(p);
        }
        if Block::is_logic_item(old.launch_id()) {
            self.logic.forget(p);
            self.forget_test(w, p);
        }
        if old == Block::WetConduit {
            self.conduit_targets.remove(&p);
        }
        if old.launch_id() == Block::Beacon.launch_id() && old.launch_id() != b.launch_id() {
            self.beacon_pulses.remove(&p);
        }
        self.machines.sensor_change(p, b);
        // Rebuilding a bed before its sleeper wakes must not consume the replacement.
        if b.is_straw_bed() && b.is_bed_head() {
            self.straw_beds.remove(&p);
        }
        if old.launch_id() != b.launch_id() {
            if matches!(old.launch_id(), 4329 | 4331..=4333) {
                self.machines.edit(w, p, [0., 0., 1.], [0, -1, 0]);
                if old.sculk_active()
                    && let Some(rank @ 1..=4) = warning
                {
                    self.finish_warning(w, p, rank);
                }
            }
            self.split_chest(w, p, old);
            if old.is_campfire() || b.is_campfire() {
                self.release_campfire(p);
            }
        }
        if old.bee_home() && old.launch_id() != b.launch_id() {
            self.release_lost_home(w, p, wild);
        }
        if b.bee_home() {
            // A honey-only edit on a generated nest can be the first action
            // in the column. Preserve its origin after the successful write.
            self.register_colony(w, p, b, wild);
        }
        if matches!(old.launch_id(), 4318 | 4319) {
            self.relics.forget(p);
        }
        if old.brush_host().is_some() || b.brush_host().is_some() {
            self.excavations.remove(&p);
        }
        if matches!(old.launch_id(), 52 | 4318) {
            self.cages.remove(&p);
        }
        if old.launch_id() == 120 || b.launch_id() == 120 {
            self.forget_frame(p);
        }
        // Finish a direct pour now. A second player can place and use a
        // new controller here before the next world step.
        self.release_detached(w);
        // Retire the previous owner, including stale records under empty
        // terrain in older saves. Relighting or rotating preserves ownership.
        if (storage::has_station_data(old) || storage::has_station_data(b))
            && (old.launch_id() != b.launch_id()
                || old.is_sign() && old.with_waterlogged(false) != b.with_waterlogged(false))
            && !(matches!(old.launch_id(), 61 | 62) && matches!(b.launch_id(), 61 | 62))
            && !(old.is_anvil() && b.is_anvil())
        {
            self.reconcile_station(p, Block::Air);
        }
        if b.is_shulker_box() {
            self.register_shulker(w, p, b);
        }
        if old.launch_id() == 4288 && b.launch_id() != 4288 {
            self.bells.remove(p);
        }
        if b == Block::Jukebox {
            self.playlists.entry(p).or_default();
        }
        if b.launch_id() == 210 {
            self.hoppers.register(p);
        } else if b.automation().is_some() {
            self.register_automation(p, b);
        }
        if let Some((other, expected)) = old.bed_partner(p)
            && at(w, other) == expected
        {
            self.environment.set(w, self.time, other, Block::Air);
        }
        // Replacing either half detaches its matching partner immediately.
        // Each cell owns its own water, but the plant yields at most one item.
        if old.launch_id() == 200 && b.launch_id() != 200 {
            let dy = if old.small_upper() { -1 } else { 1 };
            let other = [p[0], p[1] + dy, p[2]];
            let half = at(w, other);
            if half.launch_id() == 200
                && half.small_upper() != old.small_upper()
                && half.plant_turn() == old.plant_turn()
            {
                self.environment.set(
                    w,
                    self.time,
                    other,
                    if half.is_waterlogged() {
                        Block::Water
                    } else {
                        Block::Air
                    },
                );
            }
        }
        if broken {
            self.gates.retain(|&origin| {
                if (0..3).any(|axis| origin[axis].abs_diff(p[axis]) > 3) {
                    return true;
                }
                if rustcraft_voxel::portals::active_field(w, origin).is_some() {
                    return true;
                }
                for cell in rustcraft_voxel::portals::extinguish(w, origin) {
                    self.environment.mark(cell);
                    self.environment.wake_in(w.generator(), self.time, cell);
                }
                false
            });
        }
        true
    }
    pub fn take_changes(&mut self) -> Vec<Cell> {
        let mut changed = self.environment.take_changes();
        for &p in &changed {
            self.machines.neighbor_change(p);
        }
        for p in self.machines.take_changes() {
            // Wire and hook poses change neither support nor fluid access.
            // Publish them without scheduling distant terrain for generation.
            if !self.machines.is_tripwire(p) {
                self.environment.wake(self.time, p);
            }
            changed.push(p);
        }
        changed.sort_unstable();
        changed.dedup();
        changed
    }
    pub fn chest(&self, p: Cell) -> Option<&crate::environment::Chest> {
        self.environment.chests.get(&p)
    }
    pub fn world_time(&self) -> u64 {
        self.time.wrapping_add(self.day_offset)
    }
    pub fn set_world_time(&mut self, time: u64) {
        self.day_offset = time.wrapping_sub(self.time);
    }
    pub fn night(&self) -> bool {
        Self::night_at(self.world_time())
    }
    fn night_at(time: u64) -> bool {
        (12500..23500).contains(&(time % DAY))
    }
    pub fn daylight(&self) -> f32 {
        self.environment.weather.daylight(self.world_time())
    }
    pub fn entity(&mut self, at: Point, body: Body, health: u16) {
        if matches!(body, Body::Creature(Creature::Bat)) {
            self.append_entity(at, body, health.min(Creature::Bat.max_hp()));
            self.entities.last_mut().unwrap().form = Form::Hanging;
            return;
        }
        if matches!(
            body,
            Body::Creature(Creature::Bee) | Body::Young(Creature::Bee)
        ) {
            let health = health.min(10);
            self.append_entity(at, body, health);
            self.apiary
                .flight
                .insert(self.next_id, wildlife::bees::Forager::new(health));
            return;
        }
        if matches!(
            body,
            Body::Creature(Creature::GlowSquid) | Body::Young(Creature::GlowSquid)
        ) {
            self.glow_arrival(at, body, health.min(10), false);
            return;
        }
        if let Body::Creature(kind) | Body::Young(kind) = body
            && let Some(fish) =
                crate::fish::Fish::draw(kind, crate::environment::mix(self.next_id ^ self.time))
        {
            self.fish_arrival(at, fish, health.min(3) as u8, false);
            return;
        }
        if matches!(
            body,
            Body::Creature(Creature::Horse) | Body::Young(Creature::Horse)
        ) {
            // Scripted creatures need the same stable birth record as wild
            // ones. A requested health value never raises the species cap.
            let roll = self.next_id.rotate_left(31) ^ self.time;
            let mut traits = horses::Traits::wild(roll);
            traits.health = traits.health.max(health.min(horses::Traits::MAX_HEALTH));
            self.horse_arrival(
                at,
                matches!(body, Body::Young(_)),
                horses::Coat::wild(roll),
                traits,
            );
            self.entities.last_mut().unwrap().health = health.min(traits.health);
            return;
        }
        self.append_entity(at, body, health)
    }

    fn append_entity(&mut self, at: Point, body: Body, health: u16) {
        self.next_id = self.next_handle().expect("validated actor counter");
        // Apply carried goods or genes only after the animal receives
        // its ID. Ignore records left for unallocated IDs in older saves.
        match body {
            Body::Creature(Creature::Villager | Creature::Zombie)
            | Body::Young(Creature::Villager | Creature::Zombie) => {
                self.recovery.forget_customer_history(self.next_id);
            }
            Body::Creature(Creature::Fox | Creature::SulfurCube | Creature::CopperGolem)
            | Body::Young(Creature::Fox | Creature::SulfurCube) => {
                self.families.eject(self.next_id);
            }
            Body::Creature(Creature::Panda) | Body::Young(Creature::Panda) => {
                self.families.forget_panda(self.next_id);
                self.brains.remove(&self.next_id);
            }
            _ => {}
        }
        if matches!(body, Body::Creature(Creature::Warden)) {
            self.recovery.reset_emergence(self.next_id);
        }
        if matches!(body, Body::Creature(_) | Body::Young(_)) {
            // A restored clock for an unallocated ID cannot belong to this birth.
            self.alchemy.clear_powder(self.next_id);
            self.alchemy.armor_wounds.remove(&self.next_id);
            self.gate_delay.remove(&self.next_id);
        }
        if matches!(
            body,
            Body::Creature(Creature::Piglin) | Body::Young(Creature::Piglin)
        ) {
            // A new trader cannot inherit someone else's inspection or payment.
            self.brains.remove(&self.next_id);
        }
        if matches!(body, Body::Creature(Creature::Witch)) {
            self.alchemy.clear_witch(self.next_id);
        }
        self.entities.push(Entity {
            actor: Actor::new(self.next_id, at, body, health),
            birth: None,
            carried_hp: None,
            fleet_at_drop: matches!(body, Body::Drop(_)).then_some(self.fleet.last_issued_ticket()),
            age: 0,
        });
    }
    pub fn drop_stack(&mut self, at: Point, s: Stack) {
        self.entity(at, Body::Drop(s), 1)
    }
    pub const VIEW_LIMIT: usize = 512;
    const VIEW_RADIUS_SQUARED: f32 = 96. * 96.;

    fn view_candidates(&self, feet: Point) -> impl Iterator<Item = ActorView> + '_ {
        // A removed block must not vanish mid-fall or mid-countdown when
        // a busy farm has already filled the snapshot with loose items.
        let moving = self
            .machines
            .primed(self.time)
            .map(|(p, ticks)| (p.map(|v| v as f32 + 0.5), Body::PrimedTnt(ticks), 0))
            .chain(
                self.environment
                    .falling_blocks()
                    .map(|(at, stack, descent)| {
                        (
                            at,
                            Body::FallingBlock {
                                id: stack.id,
                                descent,
                            },
                            stack.meta as u8,
                        )
                    }),
            )
            .chain(self.relics.item_views())
            .filter(move |(at, _, _)| dist(*at, feet) < Self::VIEW_RADIUS_SQUARED)
            .enumerate()
            .map(|(index, (at, body, variant))| {
                let mut view = ActorView::staged(u64::MAX - index as u64, at, body, Form::Natural);
                if matches!(view.body, Body::FallingBlock { .. }) {
                    view.set_falling_variant(variant);
                }
                view.health = 1;
                view
            });
        let residents = self
            .entities
            .iter()
            .filter(move |e| {
                (e.projectile_sample().is_none() && !matches!(e.body, Body::ShulkerBullet { .. }))
                    || (e.health > 0
                        && !self
                            .arrow_flights
                            .get(&e.id)
                            .is_some_and(|f| f.pending.is_some()))
            })
            .map(|e| (None, e))
            .chain(
                self.defeated
                    .iter()
                    .map(|fallen| (Some(fallen), &fallen.resident)),
            )
            .filter(move |(_, e)| dist(e.at, feet) < Self::VIEW_RADIUS_SQUARED)
            .map(move |(until, resident)| {
                let mut e = resident.as_view();
                self.signal_view(&mut e, resident.age, until.map(|dead| dead.until));
                if until.is_some_and(|dead| dead.powered) {
                    e.set_powered(true);
                }
                e
            })
            .chain(self.shoulder_views(feet))
            .chain(
                self.lodged_arrows
                    .iter()
                    .filter(move |shot| dist(shot.arrow.at, feet) < Self::VIEW_RADIUS_SQUARED)
                    .map(arrows::Lodged::view),
            )
            .map(|mut e| {
                if let Body::Thrown {
                    velocity,
                    item: 262,
                } = e.body
                    && self.tridents.contains_key(&e.id)
                {
                    e.body = Body::Shot {
                        velocity,
                        kind: ShotKind::Trident,
                    };
                }
                e
            })
            .chain(
                self.fleet
                    .occupied_views()
                    .filter(move |(v, _)| dist(v.at, feet) < Self::VIEW_RADIUS_SQUARED)
                    .map(|(v, occupied)| {
                        let mut view = ActorView::staged(
                            v.id,
                            v.at,
                            Body::Vehicle(v.kind, v.yaw),
                            Form::Natural,
                        );
                        view.set_ride(occupied);
                        view.health = 1;
                        view
                    }),
            );
        moving.chain(residents)
    }

    fn view_priority(&self, feet: Point, e: &ActorView) -> (u8, u32, u64, bool) {
        let d = dist(e.at, feet);
        let class = match e.body {
            // A mount and its rider travel in the same snapshot.
            // A busy farm must never evict the seat beneath the viewer.
            Body::Creature(kind)
                if kind.tack_mount()
                    && e.health > 0
                    && self.horses.get(&e.id).is_some_and(|h| h.rider().is_some()) =>
            {
                0
            }
            Body::Creature(Creature::Parrot) if e.parrot_shoulder().is_some() => 0,
            Body::Vehicle(..) if e.ride().seats.count() != 0 => 0,
            Body::Creature(_) | Body::Young(_) if self.passengers.contains_key(&e.id) => 0,
            Body::PrimedTnt(_) | Body::FallingBlock { .. } | Body::OminousItem { .. } => 1,
            Body::Creature(Creature::SkeletonHorse)
                if e.health > 0 && self.horses.get(&e.id).is_some_and(|h| h.jockey.is_some()) =>
            {
                1
            }
            Body::Creature(
                Creature::Chicken
                | Creature::Villager
                | Creature::Drowned
                | Creature::Zombie
                | Creature::ZombieHorse
                | Creature::ZombieNautilus
                | Creature::Husk
                | Creature::Parched
                | Creature::CamelHusk,
            )
            | Body::Young(_)
                if e.health > 0 && self.in_jockey_pair(e.id) =>
            {
                1
            }
            Body::Creature(Creature::Skeleton)
                if e.health > 0 && self.jockey_vehicle(e).is_some() =>
            {
                1
            }
            Body::Missile { velocity, .. }
            | Body::Thrown { velocity, .. }
            | Body::Shot { velocity, .. }
            | Body::ShulkerBullet { velocity }
                if velocity != [0.; 3] =>
            {
                2
            }
            Body::Drop(_) => 4,
            _ if d <= 6. * 6. && e.health > 0 => 2,
            _ if matches!(
                e.mob_signal(),
                MobSignal::Strike(_) | MobSignal::Draw(_) | MobSignal::Fuse(_)
            ) =>
            {
                2
            }
            Body::Creature(_) | Body::Young(_) if e.health > 0 => 3,
            _ => 4,
        };
        (
            class,
            d.to_bits(),
            e.id,
            matches!(e.body, Body::Vehicle(..)),
        )
    }

    pub fn visible(&self, feet: Point) -> Vec<ActorView> {
        self.visible_for(feet, &Station::Closed)
    }

    pub fn visible_for(&self, feet: Point, station: &Station) -> Vec<ActorView> {
        // Keep the ordinary frame in insertion order. On overflow, protect
        // moving blocks, attacks in progress and bodies within reach.
        // Prefer living actors to excess loot even outside interaction
        // range. Vehicle and resident IDs come from separate counters.
        const LIMIT: usize = Life::VIEW_LIMIT;
        // Keep the inventory's vehicle or mount visible to its viewer.
        // Vehicle and creature IDs are separate namespaces.
        let priority = |e: &ActorView| {
            let selected = matches!(station, Station::HopperCart(id) | Station::ChestCart(id) if *id == e.id)
                && matches!(e.body, Body::Vehicle(k, _) if k.fixed_slots())
                || matches!(station, Station::Horse(id) if *id == e.id)
                    && matches!(e.body, Body::Creature(k) if k.tack_mount());
            (!selected, self.view_priority(feet, e))
        };
        let mut stream = self.view_candidates(feet);
        let mut frame: Vec<_> = stream.by_ref().take(LIMIT).collect();
        // Bound scratch space even when a farm has thousands of drops.
        let mut overflow = false;
        for e in stream {
            overflow = true;
            frame.push(e);
            if frame.len() == 2 * LIMIT {
                frame.select_nth_unstable_by_key(LIMIT, priority);
                frame.truncate(LIMIT);
            }
        }
        if overflow {
            frame.sort_unstable_by_key(priority);
            frame.truncate(LIMIT);
        }
        frame
    }

    pub fn depart(&mut self, actor: &mut Explorer, feet: Point) {
        self.release_shoulders(actor.owner, feet);
        actor.chart.clear();
        actor.chart_key = None;
        self.stop_fishing(actor.owner);
        actor.weapon = None;
        if let Some(id) = actor.mount.take() {
            self.release_ride(id, actor.owner);
        }
        self.close(actor, feet);
    }
    pub fn close(&mut self, actor: &mut Explorer, feet: Point) {
        self.leave_trader(actor.owner);
        self.close_shulker(actor);
        for p in std::mem::take(&mut actor.trap).into_iter().flatten() {
            self.machines.chest_viewer(p, false)
        }
        if matches!(actor.station, Station::Cartography(..)) {
            actor.chart.clear();
            actor.chart_key = None;
        }
        actor.personal = false;
        actor.window = None;
        actor.sign_back = false;
        actor.gear.stand = None;
        actor.reset_mining();
        actor.break_delay = 0;
        // Combat can close the interaction without a mutable world.
        if let Activity::Resting { head, .. } = actor.interaction.activity
            && let Some(rest) = self.straw_beds.get_mut(&head)
        {
            rest.abandoned = true;
        }
        actor.serving = None;
        actor.interaction = Interaction::default();
        actor.wake_position = None;
        actor.placing = None;
        actor.weapon = None;
        actor.weapon_pose = None;
        // A broken station or a disconnect can close the menu between
        // commands. Only items successfully reclaimed can complete a set.
        let before = (actor.pack.cursor.is_some()
            || actor.pack.grid.slots.iter().any(Option::is_some))
        .then(|| actor.holdings())
        .or_else(|| actor.passive_holdings());
        for s in actor.pack.close() {
            self.drop_stack(feet, s)
        }
        actor.station = Station::Closed;
        if let Some(before) = before {
            before.changed(actor, None);
        }
    }
    pub fn nearest_light(&self, feet: Point) -> Option<Cell> {
        let p = cell(feet);
        self.torches
            .range([p[0] - 15, i32::MIN, i32::MIN]..=[p[0] + 15, i32::MAX, i32::MAX])
            .filter(|q| dist(center(**q), feet) <= 15. * 15.)
            .min_by_key(|q| dist(center(**q), feet) as u32)
            .copied()
    }
    fn illuminated(&self, w: &mut World, p: Cell) -> bool {
        w.light_at(p, (self.daylight() * 15.).round() as u8) > 7
    }
    /// Step a world whose players have positions only, as in headless simulations.
    pub fn tick(&mut self, w: &mut World, players: &[Point]) {
        let observers: Vec<_> = players
            .iter()
            .copied()
            .inspect(|&feet| self.environment.step_on_ore(w, self.time, feet))
            .map(wildlife::Observer::at)
            .collect();
        self.step_world(w, players, &observers);
    }

    /// Capture player cues once, before any creature or player takes its turn.
    /// For placement, return each participant's own height and their
    /// position after any pushes, in the same order as the input.
    pub fn tick_players<'a>(
        &mut self,
        w: &mut World,
        players: impl IntoIterator<Item = (&'a Explorer, &'a rustcraft_voxel::player::Player)>,
    ) -> Vec<rustcraft_voxel::player::PlayerBody> {
        let mut charging = false;
        let mut fields = false;
        let observers: Vec<_> = players
            .into_iter()
            .map(|(actor, player)| {
                charging |= actor
                    .weapon
                    .is_some_and(|h| combat::spear::profile(h.item).is_some());
                if actor.vitals.health > 0
                    && actor.mount.is_none()
                    && player.grounded()
                    && !player.sneaking
                {
                    self.environment.step_on_ore(w, self.time, player.feet);
                }
                if actor.station != Station::Closed || !actor.can_interact() {
                    self.leave_trader(actor.owner);
                }
                let mut observer = wildlife::Observer::new(actor, player);
                fields |= observer.active && actor.journey.fields_rules(w.generator());
                // Sample every driver before wildlife movement. A dolphin
                // sees the same wake whichever animal takes its turn first.
                observer.piloting = actor.craft_ticket().is_some_and(|t| self.fleet.rowing(t))
                    || matches!(actor.mount, Some(Ride::Horse(id))
                        if self.horses.get(&id).is_some_and(|h| h.moving_nautilus(actor.owner, self.time)));
                if observer.active && actor.mount.is_none() {
                    self.fleet.cart_obstacle(player.feet);
                    if player.grounded()
                        && !actor.flying
                        && let Some(from) = actor.last_position
                    {
                        self.nudge_cart_mobs(w, from, player.feet);
                    }
                }
                observer
            })
            .collect();
        let positions: Vec<_> = observers.iter().map(|o| o.feet).collect();
        if fields
            && w.generator() == rustcraft_voxel::Generator::RegionalNether
            && self.time.is_multiple_of(20)
        {
            self.fortress_supplies(w, &positions, &observers);
        }
        self.relics.pause_absent_omens(self.time, &observers);
        self.track_spears(charging);
        self.step_world(w, &positions, &observers);
        observers.iter().map(|o| o.pushed_body(w)).collect()
    }

    fn observe_bodies(&mut self, observers: &[wildlife::Observer]) {
        self.growth_players.clear();
        self.growth_slots.clear();
        for o in observers {
            if !o.position_only {
                self.growth_slots.push(BodySlot {
                    owner: o.owner,
                    index: o.active.then_some(self.growth_players.len()),
                    height: o.height,
                });
            }
            if o.active {
                self.growth_players.push(o.feet);
            }
        }
    }

    fn step_world(&mut self, w: &mut World, players: &[Point], observers: &[wildlife::Observer]) {
        self.gusts.clear();
        self.wind_departures.clear();
        self.clear_abandoned_beds(w);
        // A hand-operated door may have opened after the last machine step.
        self.release_mounts(w);
        self.time = self.time.wrapping_add(1);
        self.alchemy.begin_step(self.time);
        self.listeners.clear();
        self.listeners.extend(
            observers
                .iter()
                .filter_map(afflictions::Listener::from_observer),
        );
        self.afflictions.expire(self.time, &self.listeners);
        for crate::environment::PlayerDeath(at, xp, killer) in
            std::mem::take(&mut self.environment.player_deaths)
        {
            if self.sculk_death(w, at, None, xp)
                && let Some(owner) = killer
            {
                self.achievements
                    .award(owner, crate::progress::Goal::SculkKill);
            }
        }
        self.receipts.expire(self.time);
        self.decay_excavations(w);
        if !self.rules.advance_time {
            self.day_offset = self.day_offset.wrapping_sub(1);
        }
        self.blast_attacks.clear();
        self.blasts.clear();
        self.action_blasts = 0;
        self.recent_blasts
            .retain(|(tick, _)| self.time.saturating_sub(*tick) < 10);
        self.affection.retain(|_, until| *until > self.time);
        self.pet_meals
            .retain(|_, tick| self.time.saturating_sub(*tick) < 7);
        self.parrot_losses
            .retain(|_, (tick, _)| self.time.wrapping_sub(*tick) < 7);
        self.advance_defeated(w);
        self.defeated_patterns
            .retain(|_, (until, _)| *until > self.time);
        let targets;
        let vulnerable = if w.generator().is_end() && observers.iter().any(|o| !o.vulnerable) {
            targets = observers
                .iter()
                .filter(|o| o.vulnerable)
                .map(|o| o.feet)
                .collect::<Vec<_>>();
            targets.as_slice()
        } else {
            players
        };
        self.observe_bodies(observers);
        if w.generator().is_end() && observers.iter().any(|o| !o.position_only) {
            let owners: Vec<_> = observers
                .iter()
                .filter(|o| o.vulnerable)
                .map(|o| o.owner)
                .collect();
            self.encounter_players(w, players, vulnerable, &owners);
        } else {
            self.encounter_tick(w, players, vulnerable);
        }
        self.prepare_hearts();
        self.families.flash = None;
        let mut trap = None;
        let time = self.world_time();
        self.environment.tick_weather(
            w,
            self.time,
            self.world_time() % DAY,
            players,
            FarmOccupants {
                players: &self.growth_players,
                entities: &self.entities,
                user: None,
            },
            self.rules,
            |world, at| {
                let difficulty = self
                    .night_watch
                    .strength_at(at, self.rules.difficulty, time);
                trap = horses::trap_site(world, at, difficulty, self.time);
                trap.is_some()
            },
        );
        for p in self.environment.ignited_tnt.drain(..) {
            self.machines.prime_removed_tnt(w, p, self.time);
        }
        for p in self.environment.falling_landings.drain(..) {
            self.machines.vibrate(w, p, self.time, 2, false);
        }
        if let Some(at) = trap {
            self.storm_arrival(at);
        }
        self.awaken_hearts(w, observers);
        self.advance_incubation(w);
        if !self.environment.anvil_impacts.is_empty() {
            self.strike_anvils();
        }
        if self.families.flash != Some(self.time)
            && let Some(strike) = self.environment.lightning.filter(|s| s.tick == self.time)
        {
            let [x, y, z] = strike.at;
            let rod = [x, y - 1, z];
            if w.loaded_block(rod).and_then(Block::rod_facing).is_some() {
                self.machines.charge_rod(w, rod, self.time);
                if matches!(self.rules.difficulty, Difficulty::Normal | Difficulty::Hard) {
                    self.environment.spark_rod(w, self.time, rod);
                }
            }
            self.machines.vibrate(w, strike.at, self.time, 14, false);
            if !self.environment.lightning_fire {
                self.lightning_witnesses(w, strike);
            }
            self.strike_creatures(w, strike);
        }
        self.reconcile_saddles();
        self.release_detached(w);
        self.tick_lodged(w);
        let fittings = self.step_observed_machines(w, players, observers);
        self.ride_passengers(w, players);
        self.reactions(w, observers);
        for (feet, observer) in self
            .growth_players
            .iter_mut()
            .zip(observers.iter().filter(|o| o.active))
        {
            *feet = observer.pushed_body(w).feet;
        }
        self.environment.wake_shifted(w, self.time, &self.machines);
        self.release_detached(w);
        self.check_storage(w);
        self.tick_furnishings(w, players);
        self.tick_campfires(w);
        self.tick_hoppers(w, players);
        let current = |id: &u64, cast: u64| {
            self.furnishings
                .lines
                .get(id)
                .is_some_and(|line| line.cast == cast)
        };
        // A missed bite starts a new wait on the same cast. Forget any
        // obstruction from the previous approach, even for an absent owner.
        let idle = &mut self.alchemy.approaches;
        idle.retain(|id, start| {
            self.time < *start
                && self
                    .furnishings
                    .lines
                    .get(id)
                    .is_some_and(|line| line.cast < *start && *start <= line.nibble)
        });
        self.alchemy
            .closed_water
            .retain(|id, cast| current(id, *cast) && !idle.contains_key(id));
        self.alchemy.rods.retain(|id, rod| current(id, rod.time));
        // A cast keeps advancing across a disconnect or hot restart.
        // Check it here even if its owner gets no actor tick. The owner
        // also checks for changes made later in this turn.
        for (&owner, &line) in &self.furnishings.lines {
            if !self.alchemy.approaches.contains_key(&owner) {
                self.alchemy.observe_line(w, owner, line);
            }
        }
        self.tick_stands(w);
        self.tick_homes(w, players);
        if self.rules.difficulty == Difficulty::Peaceful {
            self.retire_monsters();
        }
        self.step_spells(w, observers);
        self.release_bottles(w);
        self.recent_hits.expire(self.time);
        let kills = self.apply_bottles();
        if !self.alchemy.player_hits.is_empty() && !self.horde.empty() {
            for e in &self.entities {
                if let Some(&owner) = self.alchemy.player_hits.get(&e.id)
                    && let Some(o) = observers.iter().find(|o| o.active && o.owner == owner)
                {
                    self.horde
                        .struck(e, self.brains.get(&e.id), owner, o.feet, self.rules);
                }
            }
        }
        for kill in kills {
            self.flowers.rose_mobs.remove(&kill.victim.id);
            self.recent_hits
                .credit(kill.victim.id, self.time, kill.owner, true, true);
            self.raids.killed(&kill.victim, kill.owner);
            self.achievements.defeated(kill.owner, w, &kill.victim);
            self.families
                .assist(&self.brains, &kill.victim, kill.owner, self.time);
            // Young undead still yield experience and equipment even
            // when they don't advance the ranged kill counter.
            self.recovery
                .reward(&mut self.encounter, &kill.victim, self.time);
            self.ranged_loot(&kill.victim, kill.owner, observers);
            if kill.counted_kind.is_some_and(Creature::monster) {
                self.ranged_kills.entry(kill.owner).or_default().0 += 1;
            }
        }
        self.nether_impacts(w);
        for (p, f) in &mut self.furnaces {
            // Freeze fuel, cooking and credit together. A distant fire
            // must not load its own column when the fuel would run out.
            let Some(old) = w.loaded_block(*p) else {
                continue;
            };
            let burning = f.burn_left > 0;
            let previous = f.output;
            f.tick_at(old);
            if f.output != previous
                && let Some(product) = f.output
            {
                let added = product.count - previous.map_or(0, |s| s.count);
                let credit = self.furnace_xp.entry(*p).or_default();
                *credit = credit.saturating_add(smelting::value(product, added));
            }
            let lit = f.burn_left > 0;
            // Also resync the lit state of old saves once a second.
            if burning != lit || self.time.is_multiple_of(20) {
                let new = old.furnace_state(lit);
                if old != new {
                    self.environment.set(w, self.time, *p, new);
                }
            }
        }
        if !self.growth_players.is_empty() && (self.time == 1 || self.time.is_multiple_of(20)) {
            let active = std::mem::take(&mut self.growth_players);
            self.spawn_near(w, &active);
            self.growth_players = active;
        }
        self.sleepless(w, observers);
        self.tick_spawners(w, observers);
        self.tick_mill(w, players);
        self.attack_conduits(w, players);
        self.wildlife_step(w, observers);
        self.retire_tridents();
        self.alchemy.finish_step(&self.entities, self.time);
        self.tick_bells(w);
        self.prune_names();
        self.stage_armor(fittings);
        self.follow_hooks();
    }
    fn release_mounts(&mut self, w: &mut World) {
        for p in self.machines.take_lost_supports() {
            let block = at(w, p);
            // A piston can refill the riser during the same stroke. Only
            // settle the neighboring grade once its support is gone.
            if !block.is_solid() {
                rustcraft_voxel::vehicles::RailPath::settle_ramps(w, p, |q| {
                    self.environment.mark(q)
                });
            }
            self.environment
                .machine_support_changed(w, self.time, p, block);
        }
        // A post can itself hold another sign. Process the next row
        // iteratively, so removing a long run never recurses.
        while !self.environment.lost_supports.is_empty() {
            for p in std::mem::take(&mut self.environment.lost_supports) {
                let block = at(w, p);
                // Fire can remove a shelf or lectern without a player edit.
                // A queued support loss may already have a replacement.
                self.release_shelf(p, block);
                self.release_book(p, block);
                if self.torches.contains(&p) && block.circuit_id() != 50 {
                    self.torches.remove(&p);
                }
                // Lava destroys mounted torches without a portable drop.
                // Retire their saved output even if no frame is consumed.
                if block.is_lava() {
                    self.machines.edit(w, p, [0.; 3], [0, -1, 0]);
                }
                self.machines.check_tripwire(p);
                self.release_signs(w, p, false);
                for q in self.machines.mounted_controls(w, p) {
                    let part = at(w, q);
                    let face = std::array::from_fn(|i| p[i] - q[i]);
                    if !crate::placement::supports(w, p, part, face)
                        && let Some(stack) = crate::placement::pick(part)
                        && self.environment.set(w, self.time, q, Block::Air)
                    {
                        self.machines.edit(w, q, [0.; 3], [0, -1, 0]);
                        self.drop_stack(center(q), stack);
                    }
                }
            }
        }
    }
    fn release_detached(&mut self, w: &mut World) {
        self.nest_removals(w);
        self.release_mounts(w);
        for (p, stack) in std::mem::take(&mut self.environment.detached) {
            // Older saves can have a pickup pending at an already rebuilt
            // cell. Keep the new orientation, timer, contents and light.
            if matches!(stack.id, 50 | 223 | 4176) && at(w, p).circuit_id() != 50 {
                self.torches.remove(&p);
            }
            if matches!(
                stack.id,
                27 | 28 | 69 | 70 | 72 | 76 | 77 | 96 | 178 | 179 | 206
                    ..=208 | 211 | 228 | 229 | 287 | 324 | 330 | 331 | 356 | 642 | 4284
            ) && matches!(at(w, p).launch_id(), 0 | 8..=11 | 4229)
            {
                self.machines.edit(w, p, [0.; 3], [0, -1, 0]);
            }
            let stack = self.furnishings.unmount(p, stack);
            self.drop_stack(center(p), stack);
            if stack.id == 81 {
                self.pickups.deflect_cactus(w, self.next_id, p);
            }
        }
    }
    /// For a host that immediately calls act_from or operator_action,
    /// including on idle input. A finishing serving precedes this tick's
    /// food balance, but never precedes contact damage or hand validation.
    pub fn tick_avatar_for_action(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        player: &mut Player,
        moving: bool,
    ) {
        a.food_due = a.mode != crate::progress::Mode::Creative
            && a.vitals.health > 0
            && a.station == Station::Closed
            && a.journey.ending != crate::encounter::Ending::Reading
            && matches!(a.interaction.activity, Activity::Eating { started, slot, item }
                if usize::from(slot) == player.slot
                    && self.time.wrapping_sub(started) >= meal_ticks(item));
        self.tick_avatar(w, a, player, moving);
    }

    /// Host and solo controllers can touch a surface and jump away again
    /// between actor ticks. Consume their substeps exactly once.
    pub fn tick_avatar(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        player: &mut Player,
        moving: bool,
    ) {
        let inventory = a.passive_holdings();
        self.equip_dispensed_armor(a);
        a.visible_blindness(self.blindness(a.owner));
        a.horn_cooldown.tick();
        let before = player.feet;
        a.select_hand(player.slot);
        if moving
            && a.mount.is_none()
            && !a.flying
            && a.vitals.health > 0
            && player.grounded()
            && let Some(from) = a.last_position
        {
            self.fleet.limit_cart_step(w, from, &mut player.feet);
        }
        // A submerged or destroyed hull can leave a standing player
        // intersecting a roof that cleared their seated head.
        if let Some(ticket) = a.craft_ticket()
            && self.fleet.rider_kind(ticket).is_none()
        {
            a.mount = None;
            a.reset_fall();
            player.recover_ejection(w);
        }
        if before != player.feet {
            self.track_relocation(a, before, Some(player.feet), player.height());
        }
        // A selection that no longer holds the rod ends its cast here,
        // before drops can land a fresh rod in the empty slot this tick.
        self.reel_in_if_not_holding_rod(a, player.slot);
        // The host resolves impacts before processing the next action. A
        // guard from the previous slot must not survive that first contact.
        if a.weapon.is_some_and(|held| {
            (matches!(held.item, combat::SHIELD | 532)
                || combat::spear::profile(held.item).is_some())
                && !held.matches(a, player.slot)
        }) {
            a.weapon = None;
            a.weapon_pose = None;
        }
        self.ice_damage(w, a, player.feet, Some(player));
        let descent = player.take_descent();
        let impact = a.field_impact(player.feet, descent);
        self.tick_motion(w, a, player.feet, moving, descent, Some(player));
        // Apply the gust at the original 15/16 landing height. Trampling
        // can lift the player onto dirt after the fall damage is resolved.
        self.take_wind(w, a, player);
        if let Some((soil, distance)) = impact {
            self.trample_field(w, a, player, soil, distance);
        }
        self.finish_rescue(a);
        if let Some(before) = inventory {
            before.changed(a, None);
        }
    }

    /// Position-only callers have no intermediate motion to report.
    pub fn tick_actor(&mut self, w: &mut World, a: &mut Explorer, feet: Point, moving: bool) {
        let inventory = a.passive_holdings();
        self.ice_damage(w, a, feet, None);
        self.tick_motion(w, a, feet, moving, Descent::default(), None);
        self.finish_rescue(a);
        if let Some(before) = inventory {
            before.changed(a, None);
        }
    }

    fn tick_motion(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        feet: Point,
        moving: bool,
        motion: Descent,
        player: Option<&mut Player>,
    ) {
        a.fruit_cooldown.tick();
        a.wind_cooldown.tick();
        a.pearl_cooldown.tick();
        self.finish_rescue(a);
        if a.vitals.health == 0 || a.interaction.resting() {
            a.awake_ticks = 0;
        } else {
            a.awake_ticks = a.awake_ticks.saturating_add(1).min(i32::MAX as u32);
        }
        a.check_lodestones(w);
        self.alchemy.avatar(a, feet, false);
        self.validate_station(w, a, feet);
        self.rider_landing(a);
        self.validate_ride(a);
        self.occupy_oars(a);
        if let Some(line) = self.furnishings.lines.get_mut(&a.owner) {
            line.hand = [feet[0], feet[1] + 1.25, feet[2]];
            if !crate::furnishings::FishingLine::reachable(feet, line.float) || a.vitals.health == 0
            {
                self.stop_fishing(a.owner);
            } else if self
                .alchemy
                .approaches
                .get(&a.owner)
                .is_none_or(|&start| self.time >= start)
            {
                self.alchemy.observe_line(w, a.owner, *line);
            }
        }
        self.notify_parrot_loss(a);
        if self.families.take_birth(a.owner) {
            a.interaction.tell(Feedback::Born, self.time);
        }
        a.moving = moving;
        if a.weapon.is_some_and(|held| held.item == combat::SHIELD)
            && let Some(view) = player.as_deref()
        {
            a.guard_facing = [view.yaw.sin(), -view.yaw.cos()];
        }
        self.finish_loading(a);
        a.weapon_pose = a.weapon_progress(self.time);
        let previous = a.last_position;
        self.frost_walk(w, a, feet, player.as_deref());
        if a.mount.is_none() && a.vitals.health > 0 {
            let step = cell([feet[0], feet[1] - 0.01, feet[2]]);
            if let Some(surface) = w.loaded_block(step) {
                if surface.turtle_eggs().is_some()
                    && (motion.touchdown.is_some()
                        || player.as_ref().is_none_or(|p| !p.sneaking && p.grounded()))
                {
                    self.environment.trample(
                        w,
                        self.time,
                        feet,
                        motion.touchdown.is_some(),
                        a.owner,
                    );
                }
                if surface.launch_id() == 4333 && (feet[1] - step[1] as f32 - 0.5).abs() < 0.02 {
                    self.try_warning(w, step, a.owner);
                }
                // A grounded foot can rest on a slab beside a lower center cell.
                let surface = if moving
                    && !surface.is_water()
                    && player.as_ref().is_some_and(|p| p.grounded())
                {
                    rustcraft_voxel::player::support(w, feet).unwrap_or(surface)
                } else {
                    surface
                };
                if moving
                    && !surface.dampens_vibrations()
                    && a.last_position.is_some_and(|last| cell(last) != cell(feet))
                {
                    let step = surface.is_solid() && player.as_ref().is_none_or(|p| p.grounded());
                    if player.as_ref().is_some_and(|p| p.sneaking) && (step || surface.is_water()) {
                        self.avoided_vibration(w, a, cell(feet));
                    } else if step {
                        self.machines
                            .vibrate_from(w, cell(feet), self.time, 1, Some(a.owner));
                    }
                }
            }
        }
        self.record_progress(a, feet);
        self.channel_effects(w, a, feet);
        self.explore(w, a, feet, motion, player.as_deref());
        a.sprint_swim = false;
        a.sprinting_now = false;
        if self.swimmers_in_tow.remove(&a.owner) && a.vitals.health > 0 {
            // Both survival and Creative advance effects below.
            a.apply(crate::alchemy::Dose {
                effect: crate::alchemy::Effect::DolphinsGrace,
                ticks: 101,
                amplifier: 0,
                splash: false,
            });
        }
        if a.mode == crate::progress::Mode::Creative {
            a.vitals = Vitals::default();
            a.poison = 0;
            a.creative_fall(player.as_deref(), motion);
            a.pending_fall = 0;
            a.falling = false;
            self.alchemy
                .live_actor(a, feet, self.rules.pvp, &self.combat_roster);
            self.tick_effects(a, feet);
            self.collect_experience(a, feet);
            if w.sulfur_gas(feet, 0.3, a.body_height()) {
                a.apply(crate::alchemy::SULFUR_GAS);
            }
            self.collect_drops(a, feet);
            return;
        }
        if a.vitals.health == 0 || a.journey.ending == crate::encounter::Ending::Reading {
            return;
        }
        if !a.interaction.resting() && a.pending_fall > 0 {
            let pending = std::mem::take(&mut a.pending_fall);
            a.hurt(pending, 2, false);
            a.vitals.fatal(crate::vitals::FatalHit::Fall);
        }
        if a.vitals.health > 0 {
            self.tick_contacts(w, a, feet, previous, motion, player);
        }
        if a.vitals.health == 0 {
            let rose = self.flowers.rose_players.remove(&a.owner);
            self.rose_for(w, feet, rose);
            self.leave_bed(w, a);
            self.drop_on_death(a, feet);
        } else {
            self.collect_drops(a, feet);
        }
    }

    fn tick_contacts(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        feet: Point,
        previous: Option<Point>,
        motion: Descent,
        mut player: Option<&mut Player>,
    ) {
        use crate::vitals::FatalHit;
        for &(p, damage) in &self.environment.anvil_impacts {
            if rustcraft_voxel::player::occupied_cells(feet).any(|q| q == p) {
                let helmet = a.gear.armor[0].is_some();
                let hit = if helmet {
                    (damage * 3).div_ceil(4)
                } else {
                    damage
                };
                if a.apply_hit(hit, 0, true) && helmet {
                    a.wear_helmet(damage);
                }
                if a.vitals.health == 0 {
                    a.vitals.fatal(FatalHit::Anvil);
                    return;
                }
            }
        }
        if self.rocket_hit(w, a, feet) {
            a.vitals.fatal(FatalHit::Blast);
            if a.vitals.health == 0 {
                return;
            }
        }
        let owner = a.owner;
        if let Some((damage, attacker)) = self
            .blasts
            .iter()
            .take(self.blasts.len().saturating_sub(self.action_blasts))
            .enumerate()
            .filter_map(|(i, burst)| {
                let attacker = self.blast_attacks.get(&i).copied();
                if attacker.is_some_and(|a| a.hit_directly(owner)) {
                    return None;
                }
                let damage = a.blast_hit(
                    self.time,
                    self.rules.difficulty,
                    w,
                    feet,
                    (burst, attacker),
                    |impulse| {
                        if let Some(body) = player.as_deref_mut() {
                            impulse.apply(body);
                        }
                    },
                );
                Some((damage, attacker))
            })
            .max_by_key(|(damage, _)| *damage)
            && damage > 0
            && a.apply_hit(damage, 3, true)
        {
            if let Some(hit) = attacker {
                a.attacked_by(hit.source());
                hit.record(&mut self.flowers.rose_players, owner, self.time);
            }
            a.vitals.fatal(FatalHit::Blast);
        }
        if a.vitals.health == 0 {
            return;
        }
        self.visit_mill(w, a, feet);
        self.encounter_actor(a, feet);
        if self.time.is_multiple_of(10)
            && self.rules.difficulty != Difficulty::Peaceful
            && a.vitals.health > 0
            && let Some((damage, push)) = self.encounter.dragons().find_map(|d| d.contact(feet))
        {
            if a.apply_hit(
                arrows::flight::scaled(damage, self.rules.difficulty),
                0,
                true,
            ) {
                a.attacked_by(Combatant::UnidentifiedMob);
            }
            if let Some(body) = player.as_deref_mut() {
                body.knockback(w, push.into());
            }
        }
        if a.vitals.health == 0 {
            return;
        }
        if self.environment.lightning.is_some_and(|s| {
            s.tick == self.time && self.families.flash != Some(self.time) && s.hits(w, feet)
        }) {
            a.hurt(5, 0, true);
            a.vitals.fire_ticks = a.vitals.fire_ticks.max(60);
        }
        let descending = previous.is_some_and(|old| feet[1] < old[1] - 0.001);
        let thorns = self.tick_survival(w, a, feet, motion, descending);
        if thorns
            && a.mount.is_none()
            && previous.is_some_and(|old| {
                (feet[0] - old[0]).abs() >= 0.003 || (feet[2] - old[2]).abs() >= 0.003
            })
        {
            a.hurt(1, 0, true);
        }
        if let Some(push) = self.waves.touch(a, feet, self.time, self.rules.difficulty)
            && let Some(body) = player.as_deref_mut()
            && a.mount.is_none()
            && a.vitals.health > 0
        {
            body.reconcile_launch(Some(push));
        }
        let mut skull_kill = None;
        let mut attacker = None;
        let mut player_attacker = None;
        let mut unseated = None;
        for e in &mut self.entities {
            if a.vitals.health == 0 {
                break;
            }
            if matches!(e.body, Body::ShulkerBullet { .. }) {
                let Some(flight) = self.arrow_flights.get_mut(&e.id) else {
                    continue;
                };
                if !flight.ready || flight.pending != Some((self.time, a.owner)) {
                    continue;
                }
                let source = flight
                    .source
                    .map_or(Combatant::UnidentifiedMob, |(id, _)| Combatant::Mob(id));
                self.arrow_flights.remove(&e.id);
                e.bullet_contact(a, self.time, self.rules.difficulty, source);
                if e.health == 0 {
                    self.sentries.discard(e.id);
                }
                continue;
            }
            if let Some((velocity, _)) = e.projectile_sample() {
                if matches!(e.body, Body::Missile { arrow: false, .. }) {
                    // A golem's snowball can be intercepted, but cannot injure a player.
                    continue;
                }
                let Some(flight) = self.arrow_flights.get_mut(&e.id) else {
                    continue;
                };
                let Some(velocity) = flight
                    .claim(
                        self.time,
                        a.owner,
                        player.is_none().then_some(feet),
                        e.at,
                        velocity,
                    )
                    .filter(|_| e.health > 0)
                else {
                    continue;
                };
                let damage = match e.body {
                    Body::Shot {
                        kind: ShotKind::WindCharge,
                        ..
                    } if flight.wind.is_some() => 1,
                    Body::Shot { kind, .. } => {
                        arrows::flight::scaled(kind.damage(velocity), self.rules.difficulty)
                    }
                    Body::Thrown { .. } if self.tridents.contains_key(&e.id) => 8,
                    Body::Thrown { .. } => flight.bow.damage(
                        velocity,
                        self.drawn_arrows.get(&e.id).is_some_and(|d| d.0),
                        self.time ^ e.id,
                    ),
                    _ => arrows::flight::scaled(
                        flight.bow.damage(velocity, false, 0),
                        self.rules.difficulty,
                    ),
                };
                let ember = matches!(
                    e.body,
                    Body::Shot {
                        kind: ShotKind::SmallFireball,
                        ..
                    }
                );
                let fireball = ember
                    || matches!(
                        e.body,
                        Body::Shot {
                            kind: ShotKind::Fireball,
                            ..
                        }
                    );
                if fireball
                    && a.gear
                        .active(crate::alchemy::Effect::FireResistance)
                        .is_some()
                {
                    e.health = 0;
                    self.arrow_flights.remove(&e.id);
                    continue;
                }
                // A shield bounce skips the defender on the return path.
                // Only redirected spells change their actual owner.
                let shooter = match e.body {
                    Body::Shot { kind, .. } => flight.spell_owner(Some(kind)),
                    _ => self.throwers.get(&e.id).copied(),
                };
                let source = self.combat_roster.resolve(shooter);
                let incoming = if shooter.is_some() {
                    source.map(Combatant::Player)
                } else if let Some((id, _)) = flight.source {
                    Some(Combatant::Mob(id))
                } else if matches!(e.body, Body::Thrown { .. })
                    || flight.mechanical_fire
                    || flight.unclaimed_charge()
                {
                    None
                } else {
                    Some(Combatant::UnidentifiedMob)
                };
                if a.guard_hit(self.time, velocity, damage) {
                    a.record_block(incoming, true);
                    if matches!(
                        e.body,
                        Body::Shot {
                            kind: ShotKind::IceBall
                                | ShotKind::Spit
                                | ShotKind::Skull
                                | ShotKind::BlueSkull
                                | ShotKind::WindCharge
                                | ShotKind::Fireball
                                | ShotKind::SmallFireball,
                            ..
                        }
                    ) {
                        self.arrow_flights.remove(&e.id);
                        e.health = 0;
                        continue;
                    }
                    flight.deflected = Some(a.owner);
                    if let Body::Missile {
                        velocity: outgoing, ..
                    }
                    | Body::Shot {
                        velocity: outgoing, ..
                    }
                    | Body::Thrown {
                        velocity: outgoing, ..
                    } = &mut e.body
                    {
                        *outgoing = velocity.map(|v| -0.1 * v);
                    }
                    continue;
                }
                let coating = self.alchemy.payloads.remove(&e.id);
                if damage > 0 && a.vitals.health > 0 {
                    let landed = if fireball {
                        a.fireball_hit(damage)
                    } else {
                        a.arrow_hit(damage, coating)
                    };
                    if landed {
                        if let Some(attacker) = incoming {
                            self.flowers.rose_players.remove(&owner);
                            a.attacked_by(attacker);
                        }
                        if matches!(
                            e.body,
                            Body::Shot {
                                kind: ShotKind::Skull | ShotKind::BlueSkull,
                                ..
                            }
                        ) {
                            self.flowers.skull_players.skull(
                                a.owner,
                                self.time,
                                self.rules.difficulty,
                            );
                            if let Some((source, Creature::Wither)) = flight.source {
                                self.flowers.rose_players.insert(owner, (source, self.time));
                                if a.vitals.health == 0 {
                                    skull_kill = Some(source);
                                }
                            }
                        }
                        let lit = e.form.fire_ticks() != 0
                            && matches!(
                                e.body,
                                Body::Missile { arrow: true, .. } | Body::Thrown { item: 262, .. }
                            )
                            && !self.tridents.contains_key(&e.id);
                        if ember || lit {
                            a.vitals.fire_ticks = a.vitals.fire_ticks.max(100);
                        }
                        let punch = flight.bow.punch() * a.gear.knockback_scale();
                        if punch > 0.
                            && a.mount.is_none()
                            && let Some(body) = player.as_deref_mut()
                        {
                            let [x, _, z] = velocity;
                            let length = x.hypot(z);
                            if length > 0.001 {
                                body.arrow_impulse([x / length * punch, 0.1, z / length * punch]);
                            }
                        }
                        if let Some(dose) = flight.coating() {
                            a.apply(dose);
                        }
                        if let Some(player) = source {
                            player_attacker = Some(player);
                            if matches!(
                                e.body,
                                Body::Thrown { item: 262, .. } | Body::Missile { arrow: true, .. }
                            ) {
                                self.achievements
                                    .shaft_hit(player, self.tridents.contains_key(&e.id));
                            }
                        } else if let Some(Combatant::Mob(id)) = incoming {
                            attacker = Some(id);
                        }
                    }
                    a.vitals.fatal(match (e.body, flight.source) {
                        (Body::Shot { .. }, Some((_, kind))) => FatalHit::Mob(kind),
                        (
                            Body::Shot {
                                kind: ShotKind::WindCharge,
                                ..
                            },
                            None,
                        ) if flight.crossed.is_some() && flight.wind.is_none() => {
                            FatalHit::Mob(Creature::Breeze)
                        }
                        _ => FatalHit::Arrow,
                    });
                }
                self.arrow_flights.remove(&e.id);
                self.apiary.shooters.remove(&e.id);
                self.throwers.remove(&e.id);
                self.arrow_starts.remove(&e.id);
                self.drawn_arrows.remove(&e.id);
                if let Some(cast) = self.tridents.get_mut(&e.id) {
                    cast.rebound(e);
                } else {
                    e.health = 0;
                }
                continue;
            }
            let before = a.vitals.exact_health();
            let mut landed = false;
            if e.bee() {
                if let Some(f) = self.apiary.flight.get_mut(&e.id) {
                    f.touch(w, e, a, feet, self.rules.difficulty, &self.alchemy);
                }
            } else if matches!(e.body, Body::Creature(Creature::SulfurCube))
                && self.families.carried.get(&e.id) == Some(&Stack::one(4230))
                && [0, 2].into_iter().all(|i| (e.at[i] - feet[i]).abs() < 0.79)
                && feet[1] < e.at[1] + 0.98
                && e.at[1] < feet[1] + a.body_height()
                && a.frost_walker().is_none()
                && a.gear
                    .active(crate::alchemy::Effect::FireResistance)
                    .is_none()
            {
                landed = a.apply_hit(1, 1, true);
            } else if matches!(
                e.body,
                Body::Creature(Creature::Goat) | Body::Young(Creature::Goat)
            ) {
                if let Some(push) = self.brains.get_mut(&e.id).and_then(|brain| {
                    brain.ram_contact(e, a, feet, self.time, self.rules.difficulty)
                }) && a.vitals.health > 0
                    && a.mount.is_none()
                    && let Some(body) = player.as_deref_mut()
                {
                    body.reconcile_launch(Some(push));
                }
            } else if matches!(e.body, Body::Creature(Creature::Pufferfish)) {
                schools::touch(w, e, a, feet, self.rules.difficulty);
            } else if matches!(e.body, Body::Creature(_) | Body::Young(_))
                && let Some(brain) = self.brains.get_mut(&e.id)
                && (brain.magic_impact(
                    a,
                    e,
                    feet,
                    self.time,
                    self.rules.difficulty,
                    &mut self.afflictions,
                ) || brain.contact_range(e, feet, self.time)
                    || brain.player_spear(a.owner, feet, self.time).is_some()
                    || matches!(e.body, Body::Creature(Creature::Vindicator))
                        && self.jockeys.iter().any(|j| j.rider == e.id)
                        && brain.mounted_contact(e, feet, self.time))
            {
                let tossed = brain.toss(e, feet, self.time).is_some();
                let spear = brain.player_spear(a.owner, feet, self.time);
                if spear.is_some_and(|hit| hit.unseat)
                    && let Some(ride) = a.mount.take()
                {
                    unseated = Some(ride);
                    a.reset_fall();
                }
                let mouth = match e.body {
                    Body::Creature(Creature::Fox) | Body::Young(Creature::Fox) => {
                        self.families.fox_weapon(e.id)
                    }
                    _ => None,
                };
                let guard_push;
                (landed, guard_push) = brain.contact(
                    w,
                    e,
                    a,
                    feet,
                    self.time,
                    (
                        &self.alchemy,
                        &self.recovery,
                        self.rules.difficulty,
                        &mut self.afflictions,
                        mouth,
                    ),
                );
                let mut knock = 0.;
                if landed && let Some(item) = mouth {
                    let spells = item.active_spells();
                    a.vitals.fire_ticks = a.vitals.fire_ticks.max(80 * u16::from(spells.level(20)));
                    knock = f32::from(spells.level(19)) * a.gear.knockback_scale();
                }
                if landed
                    && a.vitals.health > 0
                    && matches!(
                        e.body,
                        Body::Creature(Creature::WitherSkeleton)
                            | Body::Young(Creature::WitherSkeleton)
                    )
                {
                    self.flowers.struck_players.dose(a.owner, self.time);
                }
                if !tossed
                    && a.vitals.health > 0
                    && a.mount.is_none()
                    && let Some(mut push) = guard_push.or_else(|| brain.toss(e, feet, self.time))
                    && let Some(body) = player.as_deref_mut()
                {
                    if matches!(e.body, Body::Creature(Creature::IronGolem)) {
                        push[1] *= a.gear.knockback_scale();
                    }
                    body.reconcile_launch(Some(push));
                } else if spear.map_or(landed || a.vitals.exact_health() < before, |hit| hit.push)
                    && a.vitals.health > 0
                    && a.mount.is_none()
                    && let Some(body) = player.as_deref_mut()
                {
                    let origin = brain.contact_origin(e, self.time);
                    let dx = feet[0] - origin[0];
                    let dz = feet[2] - origin[2];
                    let scale = (0.35 + knock) / dx.hypot(dz).max(0.001);
                    body.knockback(w, [dx * scale, 0., dz * scale].into());
                }
            }
            if landed || a.vitals.exact_health() < before {
                self.flowers.rose_players.remove(&owner);
                attacker = Some(e.id);
            }
            if landed {
                a.attacked_by(Combatant::Mob(e.id));
            }
            if before > 0.
                && a.vitals.health == 0
                && let Body::Creature(kind) | Body::Young(kind) = e.body
            {
                a.vitals.fatal(FatalHit::Mob(kind));
            }
        }
        if let Some(ride) = unseated {
            self.release_ride_in(w, ride, a.owner);
        }
        if let Some(source) = skull_kill {
            self.heal_crown(source);
        }
        if let Some(id) = attacker {
            self.protect_owner(a.owner, id, feet);
        } else if let Some(source) = player_attacker {
            self.defend_player(a.owner, source, feet);
        }
        // Spines sting for the first four ticks only, even though the
        // fallen body remains visible for the rest of the animation.
        for Defeated {
            until, resident: e, ..
        } in &self.defeated
        {
            if until.saturating_sub(self.time) > u64::from(DEATH_TICKS - 4)
                && a.vitals.health != 0
                && matches!(e.body, Body::Creature(Creature::Pufferfish))
            {
                schools::touch(w, e, a, feet, self.rules.difficulty);
                a.vitals.fatal(FatalHit::Mob(Creature::Pufferfish));
            }
        }
    }

    fn collect_drops(&mut self, a: &mut Explorer, feet: Point) {
        self.collect_arrows(a, feet);
        let mut couriers = std::collections::BTreeSet::new();
        self.entities.retain_mut(|e| {
            if e.health == 0 {
                // Settle dead carriers and damaged containers once during
                // the world step, even when an avatar updates first.
                return matches!(e.body, Body::Creature(_) | Body::Young(_))
                    || matches!(e.body, Body::Drop(s) if s.has_payload());
            }
            let Body::Drop(stack) = e.body else {
                return true;
            };
            if !self.pickups.can_collect(e, feet) {
                return true;
            }
            let left = a.pick_up_drop(stack);
            if left != Some(stack) {
                if left.is_none()
                    && let Some(id) = self.pickups.delivering_allay(e.id)
                {
                    couriers.insert(id);
                }
                self.receipts.record(
                    self.time,
                    a.owner,
                    e.at,
                    feet,
                    Collected::Item {
                        entity: e.id,
                        stack: Stack {
                            count: stack.count - left.map_or(0, |s| s.count),
                            ..stack
                        },
                        complete: left.is_none(),
                    },
                );
            }
            if let Some(left) = left {
                e.body = Body::Drop(left);
                true
            } else {
                self.pickups.remove(e.id);
                false
            }
        });
        // The thrower must still exist when someone takes the last item.
        if !couriers.is_empty()
            && self.loaded_creatures().any(|e| {
                matches!(e.body, Body::Creature(Creature::Allay)) && couriers.contains(&e.id)
            })
        {
            a.achieve(crate::progress::Goal::AllayDelivery);
        }
    }

    fn attack(
        &mut self,
        w: &mut World,
        aim: Aim,
        held: u16,
        actor: &mut Explorer,
        i: usize,
    ) -> bool {
        self.attack_with(w, aim, held, actor, i, None)
    }

    // For a spear charge, report whether it actually affected the target.
    // Ordinary attacks still return whether the interaction was consumed.
    fn attack_with(
        &mut self,
        w: &mut World,
        aim: Aim,
        held: u16,
        actor: &mut Explorer,
        i: usize,
        charge: Option<combat::spear::Impact>,
    ) -> bool {
        if matches!(self.entities[i].body, Body::ShulkerBullet { .. }) {
            self.sentries.discard(self.entities.swap_remove(i).id);
            return charge.is_none();
        }
        if matches!(self.entities[i].body, Body::Creature(Creature::ArmorStand)) {
            self.strike_stand(w, i, actor);
            return true;
        }
        if self.entities[i].charging() || self.families.liked_by(self.entities[i].id, actor.owner) {
            return charge.is_none();
        }
        if self.entities[i].linked_creaking() {
            if let Some(p) = self
                .brains
                .get(&self.entities[i].id)
                .and_then(wildlife::Brain::heart)
            {
                self.environment
                    .linked_creaking_hit(w, self.time, self.world_time(), p);
                self.alert_wolves(actor.owner, self.entities[i].id, aim.feet);
            }
            return charge.is_none();
        }
        let spells =
            actor.pack.items.belt[aim.slot].map_or(Default::default(), Stack::active_spells);
        let bonus = match self.entities[i].body {
            Body::Creature(k) | Body::Young(k) if splash::conditions::undead(k) => {
                2 * spells.level(17)
            }
            Body::Creature(k) | Body::Young(k)
                if matches!(
                    k,
                    Creature::Spider
                        | Creature::CaveSpider
                        | Creature::Bee
                        | Creature::Endermite
                        | Creature::Silverfish
                ) =>
            {
                2 * spells.level(18)
            }
            _ => 0,
        };
        let bonus = bonus + spells.level(16);
        let eject = charge.filter(|hit| hit.unseat).map(|_| self.entities[i].id);
        let damage = if let Some(hit) = charge {
            hit.damage_with(bonus)
        } else if crate::equipment(held).kind == crate::EquipmentKind::Spear {
            // Every contact samples the same jab. Commit the clock once at the end.
            actor.contact_damage(held, self.time, bonus, false)
        } else {
            actor.strike_damage(held, self.time, bonus)
        };
        let (mut damage, fresh) = self
            .alchemy
            .accepted_impact(
                &mut self.creature_recovery,
                &self.entities[i],
                self.time,
                damage,
            )
            .unwrap_or_default();
        if damage == 0 {
            let dismounted = eject.is_some_and(|id| self.unseat_creature(id));
            if charge.is_some_and(|hit| hit.push) {
                let e = &mut self.entities[i];
                if !matches!(
                    e.body,
                    Body::Creature(Creature::Warden | Creature::Wither | Creature::IronGolem)
                ) {
                    let scale = self
                        .horses
                        .get(&e.id)
                        .map_or(1., |h| h.tack.knockback_scale());
                    let d = (0.4 + f32::from(spells.level(19))) * scale;
                    wildlife::Brain::hit_motion(
                        &mut self.brains,
                        w,
                        e,
                        self.time,
                        [aim.direction[0] * d, aim.direction[2] * d],
                        false,
                    );
                }
            }
            return dismounted || charge.is_some_and(|hit| hit.push);
        }
        if !self.entities[i].bee()
            && !self.entities[i].armadillo()
            && !self.entities[i].needs_live_alarm()
            && !matches!(
                self.entities[i].body,
                Body::Creature(Creature::Dolphin | Creature::Piglin | Creature::PiglinBrute)
                    | Body::Young(Creature::Piglin)
            )
        {
            self.alarm(self.entities[i].id, actor.owner, aim.feet);
        }
        let e = &mut self.entities[i];
        if damage > 0
            && let Body::Creature(kind @ (Creature::Guardian | Creature::ElderGuardian)) = e.body
            && self.brains.get(&e.id).is_none_or(wildlife::Brain::spines)
        {
            if actor.apply_hit(arrows::flight::scaled(2, self.rules.difficulty), 0, false) {
                actor.attacked_by(Combatant::Mob(e.id));
            }
            actor.vitals.fatal(crate::vitals::FatalHit::Mob(kind));
        }
        let mut push = if matches!(
            e.body,
            Body::Creature(Creature::Warden | Creature::Wither | Creature::IronGolem)
        ) {
            0.
        } else {
            1.
        };
        let mut fractional_hit = false;
        if let Some(h) = self.horses.get_mut(&e.id) {
            let incoming = damage;
            damage = h.physical_damage(damage);
            // A hit carried entirely in the mount's fractional wound
            // still applies its impulse without costing a whole HP.
            fractional_hit = incoming > 0 && damage == 0;
            push = h.tack.knockback_scale();
        }
        if fresh && matches!(e.body, Body::Creature(Creature::SulfurCube)) {
            let distance = (aim.feet[0] - e.at[0]).hypot(aim.feet[2] - e.at[2]);
            let height = aim.feet[1] + 1.62 - e.at[1]
                + aim.direction[1] * distance / aim.direction[0].hypot(aim.direction[2]).max(0.001);
            if self.families.launch_cube(
                e,
                aim.direction,
                f32::from(damage) + f32::from(spells.level(19)),
                height,
            ) && spells.level(20) > 0
            {
                self.families.prime_cube(e.id, 120);
            }
        }
        let (damage, landed) = self.alchemy.physical_hit(e, damage, &mut self.recovery);
        if wildlife::Brain::axolotl_impact(&mut self.brains, w, e, self.time, damage) {
            self.alchemy.grant_regeneration(e.id, 200);
        }
        if e.glow_squid() && damage > 0 {
            e.squirt();
        }
        let knock = spells.level(19);
        let before_push = e.at;
        let impact = landed || fractional_hit;
        if charge.map_or(impact && fresh, |hit| hit.push) {
            let distance = (0.4 + f32::from(knock)) * push;
            wildlife::Brain::hit_motion(
                &mut self.brains,
                w,
                e,
                self.time,
                [aim.direction[0] * distance, aim.direction[2] * distance],
                damage >= e.health,
            );
        } else if charge.is_none() && impact && knock > 0 {
            let extra = f32::from(knock) * push;
            e.actor.knockback(
                w,
                [
                    e.actor.at[0] + aim.direction[0] * extra,
                    e.actor.at[1],
                    e.actor.at[2] + aim.direction[2] * extra,
                ],
                damage >= e.actor.health,
            );
        }
        if spells.level(20) > 0
            && !self.alchemy.fireproof(e.id)
            && !matches!(
                e.body,
                Body::Creature(
                    Creature::Blaze
                        | Creature::MagmaCube
                        | Creature::Ghast
                        | Creature::Pigman
                        | Creature::Shulker
                        | Creature::Vex
                        | Creature::Wither
                        | Creature::WitherSkeleton
                )
            )
        {
            self.burning
                .insert(e.id, self.time + u64::from(spells.level(20)) * 80);
        }
        if landed && damage >= 18 {
            actor.achieve(crate::progress::Goal::HeavyHit);
        }
        rescue::hands!(self).injure(e, damage, &mut self.alchemy);
        self.captain_impacts.record(e, before_push);
        if landed {
            self.horde
                .struck(e, self.brains.get(&e.id), actor.owner, aim.feet, self.rules);
            self.flowers.rose_mobs.remove(&e.id);
            self.recent_hits
                .credit(e.id, self.time, actor.owner, true, e.health == 0);
            // A killing Fire Aspect strike smelts drops even if the victim
            // could not catch fire. Removal consumes this heat immediately.
            if e.health == 0 && spells.level(20) > 0 {
                self.burning.insert(e.id, self.time + 1);
            }
            self.machines.vibrate_from(
                w,
                cell(e.at),
                self.time,
                if e.health == 0 { 15 } else { 7 },
                Some(actor.owner),
            );
        }
        let sync_seat = landed
            && e.health != 0
            && (self.jockeys.iter().any(|pair| pair.contains(e.id))
                || (!self.horses.is_empty()
                    && matches!(
                        e.body,
                        Body::Creature(Creature::Skeleton | Creature::SkeletonHorse)
                    )));
        if e.health == 0 {
            self.raids.killed(e, actor.owner);
            self.recovery.reward(&mut self.encounter, e, self.time);
            self.families
                .assist(&self.brains, e, actor.owner, self.time);
            if !matches!(e.body, Body::Creature(k) if k.is_display()) {
                actor.journal.kills = actor.journal.kills.saturating_add(1);
                actor.defeated(w, e);
            }
            if matches!(
                e.body,
                Body::Creature(Creature::Piglin | Creature::PiglinBrute)
                    | Body::Young(Creature::Piglin)
            ) {
                let id = e.id;
                self.alarm_at(Some(w), id, actor.owner, aim.feet);
            } else if landed && e.villager().is_some() {
                let id = e.id;
                self.resident_harmed(w, id, actor.owner, before_push);
            }
            let e = self.entities.swap_remove(i);
            self.player_loot(&e, spells.level(21));
            self.finish_creature(w, e, spells.level(21));
            self.achievements.deliver(actor);
        } else if landed && e.villager().is_some() {
            let id = e.id;
            self.resident_harmed(w, id, actor.owner, before_push);
        } else if e.bee() && landed {
            let point = e.at;
            self.bee_alarm(point, actor.owner);
        } else if e.armadillo()
            || (e.needs_live_alarm()
                || matches!(
                    e.body,
                    Body::Creature(Creature::Dolphin | Creature::Piglin | Creature::PiglinBrute)
                        | Body::Young(Creature::Piglin)
                ))
                && landed
        {
            let id = e.id;
            self.alarm_at(Some(w), id, actor.owner, aim.feet);
        }
        // A fatal charge settles the rider's original seat before dismount.
        let dismounted = eject.is_some_and(|id| self.unseat_creature(id));
        if sync_seat {
            // A checkpoint can be written between consecutive inputs.
            // A punch may displace the mount, never its passenger alone.
            self.sync_jockeys();
        }
        charge.is_none_or(|hit| impact || hit.push || dismounted)
    }

    pub fn act(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        aim: Aim,
        mining: bool,
        cmd: Option<Command>,
    ) -> Outcome {
        // Bind the displayed price before live station validation refreshes it.
        let cmd = match cmd {
            Some(Command::Enchant(index)) => Some(a.gear.enchant_command(index, a.pack.cursor)),
            other => other,
        };
        self.act_from(w, a, aim, mining, cmd, None)
    }

    /// Real players supply their physics state. Scripted actions and fixtures
    /// without a controller use a standing, grounded player.
    pub fn act_from(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        aim: Aim,
        mining: bool,
        cmd: Option<Command>,
        player: Option<&rustcraft_voxel::player::Player>,
    ) -> Outcome {
        // Reject a late personal gesture before it can interrupt an activity
        // or refresh a shared station. The ordinary tick still runs.
        let cmd = cmd.filter(|&c| {
            !matches!(c, Command::PackClick { .. })
                || (a.station == Station::Pack
                    && a.window.is_none()
                    && a.mode != crate::progress::Mode::Creative
                    && a.vitals.health > 0
                    && a.journey.ending != crate::encounter::Ending::Reading
                    && a.mount.is_none()
                    && !a.interaction.resting()
                    && !mining
                    && !self.arrivals.contains_key(&a.owner)
                    && a.pack.matches_click(c))
        });
        // An interruption cannot spend items or change stations before
        // a lethal starvation pulse. The valid serving settles in place.
        if mining || !matches!(cmd, None | Some(Command::EndMeal | Command::RepeatUse)) {
            // Book and mounted actions can return before advance_activity.
            a.interrupt_meal();
            self.finish_food_if_due(a, aim.feet);
        }
        // Direct act()/act_from() callers skip the actor-tick guard; recheck
        // the hand so a selection that moved off the rod cannot keep or
        // regain a cast, while a rod-for-rod swap keeps the same cast.
        a.select_hand(aim.slot);
        self.reel_in_if_not_holding_rod(a, aim.slot);
        if let Some(Ride::Craft(ticket)) = a.mount
            && let Some(exit) = self.fleet.eject_cart(w, ticket)
        {
            a.interrupt_meal();
            a.mount = None;
            a.last_height = None;
            self.finish_food_if_due(a, aim.feet);
            let teleport = (a.vitals.health > 0).then_some(exit);
            self.track_relocation(a, aim.feet, teleport, rustcraft_voxel::player::HEIGHT);
            a.sync_weapon(self.time, aim.slot);
            return Outcome {
                teleport,
                ..Default::default()
            };
        }
        let old_signal = if cmd.is_some() {
            a.gear
                .stand
                .as_ref()
                .map(crate::alchemy::BrewingStand::signal)
        } else {
            None
        };
        let view = player.map(|p| a.aiming_player(p));
        let before = cmd.map(|_| a.holdings()).or_else(|| a.passive_holdings());
        let quiet_use = view
            .as_ref()
            .filter(|p| {
                p.sneaking
                    && a.vitals.health > 0
                    && !a.journal.has(crate::progress::Goal::AvoidVibration)
            })
            .map(|_| self.quiet_use(a));
        self.acting_player = (a.vitals.health > 0).then_some((a.owner, aim.feet, a.body_height()));
        let mut result = self.resolve_action(w, a, aim, mining, cmd, view.as_ref());
        self.acting_player = None;
        self.achievements.deliver(a);
        if let Some(quiet) = quiet_use
            && self.used_quietly(a, quiet)
        {
            self.avoided_vibration(w, a, cell(aim.feet));
        }
        if let Some(before) = before {
            before.changed(a, cmd);
        }
        // A rejected serving (for example, a stack swap) still owes the tick.
        self.finish_food_if_due(a, aim.feet);
        // A toss or transfer during the action can empty the selected slot;
        // reel in within the same tick so no stale frame keeps the line.
        self.reel_in_if_not_holding_rod(a, aim.slot);
        if cmd.is_some()
            && let Station::Brew(pos) = a.station
            && let Some(stand) = &a.gear.stand
        {
            self.refresh_stand(
                w,
                pos,
                stand.occupancy(),
                old_signal.is_some_and(|s| s != stand.signal()),
            );
        }
        self.check_pig_ride(a);
        // Even an early return (a slot transfer, blocked Use, etc.) needs
        // this tick's seat, including the very first tick after boarding.
        if result.teleport.is_none()
            && result.travel.is_none()
            && a.vitals.health > 0
            && let Some(ride) = a.mount
        {
            result.teleport = self.follow_ride(ride, a);
            if result.teleport.is_none() {
                a.mount = None;
            }
        }
        if result.teleport.is_none()
            && a.mount.is_none()
            && a.vitals.health > 0
            && result.travel.is_none()
            && let Some(exit) = self.enter_gateway(w, aim.feet)
        {
            a.achieve(crate::progress::Goal::Gateway);
            a.reset_fall();
            a.pending_fall = 0;
            a.falling = false;
            // This action's blast hit the body at the entrance. The
            // gateway resets its motion before physics can apply it.
            result.impulses.clear();
            result.teleport = Some(exit);
        }
        // A driver may take the helm from a mob, leave or destroy
        // the hull between the fleet tick and the first rendered frame.
        self.sync_passengers();
        self.effect_goals(a);
        // Player::relocate folds the wings and clears crawling. A second
        // actor's ray must see a standing body at this destination already.
        self.track_relocation(
            a,
            aim.feet,
            result.teleport,
            rustcraft_voxel::player::HEIGHT,
        );
        self.finish_rescue(a);
        a.sync_weapon(self.time, aim.slot);
        // Resolve the press, release, hand changes and expiry before testing
        // this tick's view. Holding a scope needs no extra client input.
        if a.using_spyglass(aim.slot) {
            self.observe_spyglass(w, a, aim, view.as_ref());
        }
        result
    }

    // A later actor can trample or grow a block under the new arrival.
    fn track_relocation(&mut self, a: &Explorer, from: Point, to: Option<Point>, height: f32) {
        let Some(to) = to else { return };
        if a.vitals.health == 0 || a.journey.ending == crate::encounter::Ending::Reading {
            return;
        }
        if let Some(slot) = self
            .growth_slots
            .iter_mut()
            .find(|slot| slot.owner == a.owner)
        {
            slot.height = height;
            if let Some(i) = slot.index {
                self.growth_players[i] = to;
            } else {
                slot.index = Some(self.growth_players.len());
                self.growth_players.push(to);
            }
        } else if self.growth_slots.is_empty()
            && let Some(feet) = self.growth_players.iter_mut().find(|p| **p == from)
        {
            // A position-only simulation has no player IDs.
            *feet = to;
        }
    }

    /// Remove this angler's cast line when the selected slot is not holding
    /// a rod, so unequipping, tossing or transferring the rod ends the cast
    /// with no wear or reward while a rod-for-rod swap keeps it. The actor
    /// tick runs this before drops can refill the empty slot; the early
    /// return keeps the common no-line path free of keyed map lookups.
    fn reel_in_if_not_holding_rod(&mut self, a: &Explorer, slot: usize) {
        if self.furnishings.lines.is_empty() {
            return;
        }
        let held = a.pack.items.belt.get(slot).copied().flatten();
        if held.is_none_or(|s| s.id != 346) && a.gear.offhand.is_none_or(|s| s.id != 346) {
            self.stop_fishing(a.owner);
        }
    }

    fn stop_fishing(&mut self, owner: u64) {
        self.furnishings.lines.remove(&owner);
        self.fishing_hooks.remove(&owner);
        self.alchemy.rods.remove(&owner);
        self.alchemy.closed_water.remove(&owner);
        self.alchemy.approaches.remove(&owner);
    }

    fn resolve_action(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        aim: Aim,
        mining: bool,
        cmd: Option<Command>,
        player: Option<&rustcraft_voxel::player::Player>,
    ) -> Outcome {
        if a.vitals.health == 0 {
            return self.dead_action(w, a, aim.feet, cmd);
        }
        if !self.validate_station(w, a, aim.feet) {
            return Outcome::default();
        }
        if a.mode == crate::progress::Mode::Creative
            && matches!(a.station, Station::Pack)
            && cmd.is_some_and(|c| !transfers::on_palette(c))
        {
            return Outcome::default();
        }
        if aim.slot >= a.pack.items.belt.len() {
            a.interrupt_meal();
            a.reset_mining();
            return Outcome::default();
        }
        let invalid_use = matches!(cmd, Some(Command::Use | Command::RepeatUse))
            && a.pack.items.belt[aim.slot].is_some_and(|s| !s.valid());
        if !invalid_use && let Some(out) = self.horse_action(w, a, aim, player, cmd) {
            return out;
        }
        // Active paddles occupy the driver's hands. Coasting and a rear
        // seat do not. Dismount must still reach the vehicle controller.
        let rowing = self.occupy_oars(a);
        let mining = mining && !rowing;
        let cmd = if rowing
            && matches!(
                cmd,
                Some(
                    Command::Use
                        | Command::RepeatUse
                        | Command::Eat
                        | Command::Attack
                        | Command::WriteBook { .. }
                        | Command::SignBook { .. }
                        | Command::TurnPage { .. }
                        | Command::TakeBook { .. }
                )
            ) {
            a.placing = None;
            None
        } else {
            cmd
        };
        let pressed = matches!(cmd, Some(Command::Attack));
        let active = matches!(a.station, Station::Closed)
            && a.journey.ending != crate::encounter::Ending::Reading;
        // Opening foreground freight is independent of the hand. A bad
        // stack can never feed a mob, place a block or open a block behind it.
        if invalid_use {
            a.placing = None;
            if active && matches!(cmd, Some(Command::Use)) && !self.arrivals.contains_key(&a.owner)
            {
                return self.vehicle_use(w, a, aim, player).unwrap_or_default();
            }
            return Outcome::default();
        }
        if let Some(
            command @ (Command::WriteBook { .. }
            | Command::SignBook { .. }
            | Command::TurnPage { .. }
            | Command::TakeBook { .. }),
        ) = cmd
        {
            a.reset_mining();
            return Outcome {
                changed: if active {
                    self.book_command(w, a, aim, command)
                } else {
                    None
                },
                ..Default::default()
            };
        }
        if matches!(cmd, Some(Command::SwapHands)) {
            if active
                && !rowing
                && !a.interaction.resting()
                && a.pack.items.belt[aim.slot].is_none_or(Stack::valid)
                && a.gear.offhand.is_none_or(Stack::valid)
            {
                a.weapon = None;
                a.placing = None;
                a.reset_mining();
                a.interaction.hand = Hand::Main;
                a.swing = 0;
                std::mem::swap(&mut a.pack.items.belt[aim.slot], &mut a.gear.offhand);
            }
            return Outcome::default();
        }
        // Bind before Creative snapshots the hand for Use or Attack.
        if active {
            self.survey_map(w, a, aim.slot, aim.feet);
        }
        // A placement, brush or bundle can arm repeats. An ignored repeat acts like
        // an idle tick so holding Use cannot interrupt a meal or a rest.
        let original = a.pack.items.belt.get(aim.slot).copied().flatten();
        if active {
            a.track_hand(original.map_or(0, |s| s.id), self.time);
        }
        let placing = a.stack_in(a.interaction.hand, aim.slot);
        if !active
            || mining
            || !matches!(cmd, None | Some(Command::RepeatUse))
            || a.placing != placing.map(|s| (a.interaction.hand, aim.slot, s.id, s.meta))
        {
            a.placing = None;
        }
        let cmd = cmd.filter(|c| !matches!(c, Command::RepeatUse) || a.placing.is_some());
        let using = matches!(cmd, Some(Command::Use | Command::RepeatUse));
        if !mining || !active || aim.hit.is_none() || using {
            a.reset_mining();
        }
        a.break_delay = if pressed || !mining {
            0
        } else {
            a.break_delay.saturating_sub(1)
        };
        a.swing = a.swing.saturating_sub(1);
        if active
            && ((pressed || using) && a.swing <= 3 || mining && aim.hit.is_some() && a.swing == 0)
        {
            a.swing = 6;
        }
        // With food selected, the client releases Use as EndMeal. A full
        // player can have passed that same press to the offhand bow instead.
        // Only the host knows which action actually started.
        let cmd = if matches!(cmd, Some(Command::EndMeal))
            && active
            && !mining
            && !a.holding_meal()
            && original.is_some_and(consumable_stack)
            && a.weapon
                .is_some_and(|held| held.hand == Hand::Off && held.matches(a, aim.slot))
        {
            Some(Command::ReleaseWeapon)
        } else {
            cmd
        };
        if a.weapon.is_some_and(|held| {
            !held.matches(a, aim.slot)
                || (held.item == combat::SPYGLASS
                    && (mining || pressed || matches!(cmd, Some(Command::Eat))))
                || (held.hand == Hand::Off && matches!(cmd, Some(Command::EndMeal)))
        }) || !matches!(a.station, Station::Closed)
            || matches!(
                cmd,
                Some(
                    Command::Inventory | Command::Close | Command::CancelWeapon | Command::Dismount
                )
            )
        {
            a.weapon = None;
        }
        let stick = active && original.is_some_and(|stack| stack.id == 837);
        let select = pressed || mining && !a.debug_press;
        a.debug_press = stick && mining;
        let hand = if a.holding_meal() {
            a.interaction.hand
        } else {
            Hand::Main
        };
        let activity = a.with_hand(hand, |actor| {
            self.advance_activity(w, actor, aim, mining, cmd, active)
        });
        if let Some(outcome) = activity {
            // A finished drink can be fatal. Settle after the bottle
            // changes hands and before the next checkpoint or frame.
            if a.vitals.health == 0 {
                self.drop_on_death(a, aim.feet);
            }
            a.reset_mining();
            return outcome;
        }
        if stick
            && (pressed || matches!(cmd, Some(Command::Use)) || mining && cmd.is_none())
            && !self.arrivals.contains_key(&a.owner)
        {
            a.reset_mining();
            a.interaction.hand = Hand::Main;
            let changed = player
                .filter(|_| select || using)
                .and_then(|p| self.use_stick(w, a, aim, p, using));
            return Outcome {
                changed,
                ..Default::default()
            };
        }
        if active
            && matches!(cmd, Some(Command::Dismount))
            && let Some(ride @ Ride::Pig(id)) = a.mount
            && a.station == Station::Closed
        {
            if let Some(mount) = self.pig_mount(id, a.owner) {
                let at = mount.at;
                let yaw = aim.direction[0].atan2(-aim.direction[2]);
                if let Some(exit) = horses::exit(w, at, yaw) {
                    self.release_ride(ride, a.owner);
                    a.mount = None;
                    a.pig_peak = None;
                    a.reset_fall();
                    return Outcome {
                        teleport: Some(exit),
                        ..Default::default()
                    };
                }
            }
            return Outcome::default();
        }
        if active
            && matches!(cmd, Some(Command::Dismount))
            && let Some(ticket) = a.craft_ticket()
        {
            let exit = self.fleet.rider_exit(w, ticket, aim.direction);
            if exit.is_some() {
                self.fleet.dismount(ticket);
                self.machines
                    .vibrate_from(w, cell(aim.feet), self.time, 5, Some(a.owner));
                a.mount = None;
                a.reset_fall();
            }
            return Outcome {
                teleport: exit,
                ..Default::default()
            };
        }
        if active
            && a.station == Station::Closed
            && matches!(cmd, Some(Command::Dismount))
            && let Some(ride @ Ride::Cushion(p)) = a.mount
        {
            self.release_ride(ride, a.owner);
            a.mount = None;
            a.reset_fall();
            let floor = [p[0], p[1] - 1, p[2]];
            let yaw = aim.direction[0].atan2(-aim.direction[2]);
            let exit = horses::exit(w, aim.feet, yaw)
                .or_else(|| rustcraft_voxel::player::standing_on(w, floor));
            return Outcome {
                teleport: exit,
                ..Default::default()
            };
        }
        // Run clocks, interruptions, movement and mining exactly once. Only an
        // unclaimed press may try a second stack. Held actions stay on the
        // original hand, even if a pickup fills an empty hotbar slot.
        let continuing = match cmd {
            Some(Command::RepeatUse) => Some(a.interaction.hand),
            Some(Command::ReleaseWeapon) => a.weapon.map(|held| held.hand),
            _ => None,
        };
        if let Some(hand) = continuing {
            return a.with_hand(hand, |actor| {
                self.dispatch_hand(w, actor, aim, mining, cmd, player)
                    .unwrap_or_default()
            });
        }
        if mining || pressed {
            a.interaction.hand = Hand::Main;
        }
        let trying_use = matches!(cmd, Some(Command::Use | Command::Eat));
        for hand in Hand::BOTH {
            if hand == Hand::Off
                && (!trying_use || a.weapon.is_some() || !a.gear.offhand.is_some_and(Stack::valid))
            {
                break;
            }
            if trying_use {
                a.interaction.hand = hand;
            }
            if let Some(out) = a.with_hand(hand, |actor| {
                self.dispatch_hand(w, actor, aim, mining, cmd, player)
            }) {
                return out;
            }
        }
        if trying_use {
            a.swing = 0;
            // An air click may arm placement without changing a block.
            a.interaction.hand = a.placing.map_or(Hand::Main, |(hand, ..)| hand);
        }
        Outcome::default()
    }

    // None means neither a target nor this item claimed Use or Eat. A
    // handled action can legitimately have no world edit (e.g. a guard).
    fn dispatch_hand(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        aim: Aim,
        mining: bool,
        cmd: Option<Command>,
        player: Option<&Player>,
    ) -> Option<Outcome> {
        let active =
            a.station == Station::Closed && a.journey.ending != crate::encounter::Ending::Reading;
        let original = a.held(aim.slot);
        let using = matches!(cmd, Some(Command::Use | Command::RepeatUse));
        let pressed = matches!(cmd, Some(Command::Attack));
        if matches!(cmd, Some(Command::RepeatUse))
            && let Some(bundle) = original.filter(|s| s.is_bundle())
        {
            // A held bundle never acts on a new block under the crosshair.
            if active && a.can_interact() && !self.arrivals.contains_key(&a.owner) {
                self.toss_bundle(w, a, aim, bundle, true);
            } else {
                a.placing = None;
            }
            return Some(Outcome::default());
        }
        if active && a.can_interact() && !self.arrivals.contains_key(&a.owner) {
            if a.acting == Hand::Off
                && matches!(cmd, Some(Command::Use))
                && original.is_some_and(|s| s.id == 837)
            {
                a.reset_mining();
                return Some(Outcome {
                    changed: player.and_then(|p| self.use_stick(w, a, aim, p, true)),
                    ..Default::default()
                });
            }
            if let Some(action @ (Command::Use | Command::Attack | Command::PickBlock)) = cmd
                && let Some(out) = self.display_action(w, a, aim, action, player)
            {
                a.reset_mining();
                return Some(out);
            }
        }
        if active && matches!(cmd, Some(Command::Eat)) {
            if !original.is_some_and(consumable_stack) {
                return None;
            }
            a.start_meal(aim.slot, self.time);
            a.reset_mining();
            return Some(Outcome::default());
        }
        if active
            && matches!(cmd, Some(Command::Use | Command::Attack))
            && a.can_interact()
            && !self.arrivals.contains_key(&a.owner)
            && self.handle_lead(w, a, aim, player, pressed)
        {
            a.reset_mining();
            return Some(Outcome::default());
        }
        if active
            && matches!(cmd, Some(Command::PickBlock))
            && a.mode == crate::progress::Mode::Creative
            && let Some(item) = self
                .pick_resident(w, a, aim, player)
                .filter(|s| s.valid_for_transfer())
        {
            if let Some(old) = a.held_mut(aim.slot).replace(item) {
                self.discard_home(old);
            }
            return Some(Outcome::default());
        }
        if active
            && matches!(cmd, Some(Command::Use))
            && a.can_interact()
            && !self.arrivals.contains_key(&a.owner)
            && let Some(index) = self.animal_target(w, aim, player)
        {
            if original.is_none()
                && a.acting == Hand::Main
                && self.secondary_offer(w, a, aim, index, player)
            {
                return None;
            }
            if let Some(out) = self.treat_copper(a, aim.slot, index) {
                return Some(out);
            }
            if self.use_tag(a, aim.slot, index)
                || self.duplicate_allay(w, a, aim.slot, index)
                || self.exchange_sample(a, aim.slot, index)
                || self.receive_copper_cargo(a, aim.slot, index)
                || self.golden_dandelion(a, aim.slot, index)
                || self.capture_pond(w, a, aim.slot, index)
                || self.capture_fish(w, a, aim.slot, index)
                || self.capture_sulfur_cube(w, a, aim.slot, index)
            {
                return Some(Outcome::default());
            }
            if self.use_display(w, a, aim, index, player) {
                return Some(Outcome::default());
            }
            if let Some(out) = self.horse_use(w, a, aim, index, player) {
                return Some(out);
            }
        }
        // An animal in front of an interactive block gets the first
        // opportunity to handle a fresh press, including a failed feed.
        if active
            && matches!(cmd, Some(Command::Use))
            && a.can_interact()
            && !self.arrivals.contains_key(&a.owner)
            && aim.slot < a.pack.items.belt.len()
            && let Some(index) = self.animal_target(w, aim, player)
            && (self.egg_on_mob(w, a, aim.slot, index)
                || self.offer_gold(a, aim.slot, index)
                || self.try_cure(w, a, aim, index, player)
                || self.villager_use(w, a, aim, index, player)
                || self.trader_use(w, a, aim, index, player)
                || self.companion_use(w, aim.feet, a, aim.slot, index)
                || self.pet_use(a, aim.slot, index, original.map_or(0, |s| s.id))
                || self.mount_pig(w, a, index))
        {
            if (original != a.held(aim.slot) || a.mount.is_some())
                && let Some(e) = self.entities.get(index)
            {
                self.machines
                    .vibrate_from(w, cell(e.at), self.time, 6, Some(a.owner));
            }
            // Repairing a seated wolf spends the scute even in Creative.
            if a.mode == crate::progress::Mode::Creative
                && !original.is_some_and(|s| s.is_named_pond() && self.retired_home(s))
                && !(original.is_some_and(|s| s.id == 702)
                    && self
                        .entities
                        .get(index)
                        .is_some_and(|e| matches!(e.body, Body::Creature(Creature::Wolf))))
            {
                *a.held_mut(aim.slot) = original;
            }
            return Some(Outcome::default());
        }
        if active
            && matches!(cmd, Some(Command::Use))
            && !self.arrivals.contains_key(&a.owner)
            && let Some(out) = self.vehicle_use(w, a, aim, player)
        {
            if a.mount.is_some() {
                self.machines
                    .vibrate_from(w, cell(aim.feet), self.time, 6, Some(a.owner));
            }
            return Some(out);
        }
        // Touching the face lights it even when a held item handles Use
        // or placement continues onto a different block. Leave the item action intact.
        if active
            && using
            && let Some((target, _)) = aim.hit
            && let Some(lit) = at(w, target).light_redstone_ore()
            && self.animal_target(w, aim, player).is_none()
        {
            self.environment.set(w, self.time, target, lit);
        }
        if active
            && using
            && !mining
            && a.can_interact()
            && original.is_some_and(|s| s.id == 679)
            && !self.arrivals.contains_key(&a.owner)
            && aim
                .hit
                .is_some_and(|(p, _)| at(w, p).brush_host().is_some())
            && self.animal_target(w, aim, player).is_none()
        {
            return Some(self.brush(w, a, aim));
        }
        let secondary_use = a.sneaking_with_item(aim.slot, player);
        if active
            && matches!(cmd, Some(Command::Use))
            && a.can_interact()
            && !self.arrivals.contains_key(&a.owner)
            && !secondary_use
            && let Some(out) = self.use_earthen(w, a, aim, player)
        {
            return Some(out);
        }
        // Sneaking with an item gives it priority over pots and village blocks.
        if active
            && matches!(cmd, Some(Command::Use))
            && !secondary_use
            && let Some((target, _)) = aim.hit
            && dist(aim.feet, center(target)) <= 36.
            && let Some(out) = self
                .use_flower_pot(w, a, aim, target)
                .or_else(|| self.use_village(w, a, aim, target, player))
        {
            return Some(out);
        }
        if active
            && matches!(cmd, Some(Command::Use))
            && !secondary_use
            && let Some((target, _)) = aim.hit
            && dist(aim.feet, center(target)) <= 36.
            && a.can_interact()
            && !self.arrivals.contains_key(&a.owner)
            && let Some(out) = self.use_passage(w, a, aim, target)
        {
            return Some(out);
        }
        // Sneaking with a sign targets the face even on usable blocks.
        // Animals and vehicles still get first use. A normal press follows
        // the workstation path in use_target before trying this same edit.
        if active
            && matches!(cmd, Some(Command::Use))
            && player.is_some_and(|p| p.sneaking)
            && original.is_some_and(|s| matches!(s.id, 323 | 600))
        {
            return Some(self.place_sign(w, a, aim, player));
        }
        if active
            && using
            && a.can_interact()
            && let Some((target, _)) = aim.hit
            && !self.arrivals.contains_key(&a.owner)
        {
            let block = at(w, target);
            let on_hopper = block.launch_id() == 210;
            let on_device = block.automation().is_some();
            // Sneak to aim the outlet at an inventory, or place a receiver
            // against a hopper, without opening either window.
            if let Some(stack) = original
                && (matches!(stack.id, 210 | 4377 | 4378) || on_hopper || on_device)
                && player.is_some_and(|p| p.sneaking)
                && crate::placement::block(stack).is_some()
            {
                let mut out = Outcome::default();
                self.try_placement(w, a, aim, original, &mut out, player);
                if a.mode == crate::progress::Mode::Creative && !self.retired_home(stack) {
                    *a.held_mut(aim.slot) = original;
                }
                return Some(out);
            }
            if on_device && !secondary_use && matches!(cmd, Some(Command::Use)) {
                self.open_automation(a, target, block);
                self.validate_station(w, a, aim.feet);
                return Some(Outcome::default());
            }
            if on_hopper && !secondary_use && matches!(cmd, Some(Command::Use)) {
                self.open_hopper(a, target);
                self.validate_station(w, a, aim.feet);
                return Some(Outcome::default());
            }
        }
        if active
            && !secondary_use
            && matches!(cmd, Some(Command::Use))
            && self.load_device(w, a, aim)
        {
            return Some(Outcome::default());
        }
        if let Some(cmd) = cmd
            && let Some(out) = self.field_action(w, a, aim, cmd, player)
        {
            a.reset_mining();
            return Some(out);
        }
        if let Some(Command::Beacon {
            at,
            expected,
            primary,
            secondary,
        }) = cmd
        {
            let mut out = Outcome::default();
            if a.station == Station::Beacon(at)
                && a.pack.grid.slots[0] == Some(expected)
                && crate::channel::payment(expected)
                && let Some(next) = crate::channel::beacon(w, at).selection(primary, secondary)
                && self.change(w, at, next)
            {
                consume(&mut a.pack.grid.slots[0]);
                self.close(a, aim.feet);
                out.changed = Some(at);
            }
            return Some(out);
        }
        if let Some(Command::NameTag(offer, target)) = cmd {
            return Some(self.take_tag(w, a, aim.feet, offer, target));
        }
        if let Some(Command::Workshop(offer, target)) = cmd {
            return Some(self.take_workshop(w, a, aim.feet, offer, target));
        }
        if let Some(cmd) = cmd
            && self.transfer_action(w, a, aim.feet, cmd)
        {
            self.refresh_chart(w, a);
            return Some(Outcome::default());
        }
        if a.mode == crate::progress::Mode::Creative {
            match cmd {
                Some(Command::CreativeSlot(i)) if matches!(a.station, Station::Pack) => {
                    if let Some(stack) = crate::creative::stack(i as usize)
                        && let Some(slot) = a.pack.items.belt.get_mut(aim.slot)
                        && let Some(old) = slot.replace(stack)
                    {
                        self.discard_home(old);
                    }
                    return Some(Outcome::default());
                }
                Some(Command::ToggleFlight)
                    if matches!(a.station, Station::Closed) && a.mount.is_none() =>
                {
                    a.flying = !a.flying;
                    return Some(Outcome::default());
                }
                _ => {}
            }
        }
        let chest = if let Station::Chest(p) = a.station {
            Some(p)
        } else {
            None
        };
        let result = self.act_survival(w, a, aim, mining, cmd, player)?;
        if matches!(cmd, Some(Command::Click(..) | Command::Use)) {
            self.refresh_chart(w, a);
        }
        if let Some(p) = chest
            && !matches!(a.station, Station::Chest(_))
        {
            self.machines
                .vibrate_from(w, p, self.time, 9, Some(a.owner));
        }
        // Settle after the action so a consumed bottle leaves glass and a
        // lethal teleport drops the inventory at the arrival point.
        if a.vitals.health == 0 {
            self.drop_on_death(a, result.teleport.unwrap_or(aim.feet));
        }
        if active && !matches!(a.station, Station::Closed) {
            self.validate_station(w, a, aim.feet);
        }
        if a.mode == crate::progress::Mode::Creative
            && matches!(
                cmd,
                Some(Command::Use | Command::RepeatUse | Command::Attack)
            )
            && let Some(s) = original
            && !self.retired_home(s)
            // Equipping armor transfers ownership even in Creative.
            && crate::equipment(s.id).armor_slot().is_none()
            // Equipping wings swaps the physical chest piece, even in Creative.
            && !(s.id == 842 && a.gear.armor[1] == Some(s))
            // Marking a destination edits the original map.
            && s.explorer_landmark().is_none()
            // Configuring a cage spends one egg even in Creative. Hatching
            // on terrain and a rejected reassignment keep the original stack.
            && !(s.id == 383 && result.changed.is_some_and(|p| at(w, p).launch_id() == 52))
            // Harvesting a full hive exchanges one glass bottle in both modes.
            && !(s.id == 374 && result.changed.is_some_and(|p| at(w, p).bee_home()))
            // Firing spends the charge even when ammo and durability are free.
            && !(s.loaded_arrow().is_some() && a.held(aim.slot)
                .is_some_and(|now| now.id == 532 && now.loaded_arrow().is_none()))
            // Washing modifies the selected item itself. Replacing it with
            // the snapshot would restore the dye after spending water.
            && !equipment::washed(s).is_some_and(|clean| a.held(aim.slot) == Some(clean))
        {
            *a.held_mut(aim.slot) = Some(s);
        }
        Some(result)
    }
    fn act_survival(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        aim: Aim,
        mining: bool,
        cmd: Option<Command>,
        player: Option<&rustcraft_voxel::player::Player>,
    ) -> Option<Outcome> {
        let mut out = Outcome::default();
        if a.journey.ending == crate::encounter::Ending::Reading {
            if matches!(cmd, Some(Command::DismissEnding)) {
                a.journey.ending = crate::encounter::Ending::Seen;
            }
            return Some(out);
        }
        let held = a.held(aim.slot);
        let id = held.map_or(0, |s| s.id);
        if self.equipment(w, a, aim, cmd, &mut out, player) {
            return Some(out);
        }
        if matches!(a.station, Station::Closed)
            && let Some(tier) = combat::spear::profile(a.weapon.map_or(id, |u| u.item))
            && ((a.weapon.is_some()
                && matches!(
                    cmd,
                    None | Some(Command::Attack | Command::RepeatUse | Command::Use)
                ))
                || matches!(cmd, Some(Command::Attack))
                || (mining && cmd.is_none()))
        {
            // Holding a spear cannot mine the block behind a missed jab.
            if a.weapon.is_some() || matches!(cmd, Some(Command::Attack)) {
                out.thrust = self.thrust(w, a, aim, player, tier);
            } else {
                a.reset_mining();
            }
            return Some(out);
        }
        // Opening a workstation must not fire a loaded crossbow, start a
        // draw or raise a guard. Attacks never enter this Use path.
        if matches!(a.station, Station::Closed)
            && matches!(cmd, Some(Command::Use))
            && aim.hit.is_some()
            && combat::holdable(id)
            && self.use_target(w, a, aim, held, &mut out, player)
        {
            return Some(out);
        }
        // A sword has its own guard, but the equipped shield takes precedence
        // after an interactive target has had its usual first refusal.
        if a.station == Station::Closed
            && matches!(cmd, Some(Command::Use))
            && a.acting == Hand::Main
            && crate::equipment(id).kind == crate::EquipmentKind::Sword
            && a.gear
                .offhand
                .is_some_and(|s| s.id == combat::SHIELD && s.valid())
        {
            return None;
        }
        let eye = player.map_or([aim.feet[0], aim.feet[1] + 1.62, aim.feet[2]], |p| {
            p.eye().to_array()
        });
        if matches!(a.station, Station::Closed)
            && (self.wield(
                a,
                aim,
                cmd,
                player.map_or([0.; 3], rustcraft_voxel::player::Player::throw_motion),
            ) || self.encounter_act(w, a, aim, cmd, eye))
        {
            return Some(out);
        }
        if matches!(a.station, Station::Closed) && self.travel(w, a, aim, cmd, &mut out, player) {
            return Some(out);
        }
        match cmd {
            Some(Command::Inventory) => {
                a.journal.award(crate::progress::Goal::Pack);
                self.close(a, aim.feet);
                if let Some(v) = a.craft_ticket().and_then(|t| self.fleet.rider_view(t))
                    && matches!(v.kind, rustcraft_voxel::vehicles::VehicleKind::ChestBoat(_))
                {
                    a.station = Station::HopperCart(v.id);
                    a.window = Some([v.id, 0]);
                    self.anger_piglins(w, a, aim.feet, player, true);
                } else {
                    a.station = Station::Pack;
                }
            }
            Some(Command::Close) => self.close(a, aim.feet),
            Some(Command::Click(slot, right)) => {
                self.click_station(a, aim.feet, slot, right);
            }
            Some(click @ Command::PackClick { .. }) if a.station == Station::Pack => {
                a.pack.apply_guarded_click(click);
            }
            Some(Command::RepeatUse) if matches!(a.station, Station::Closed) => {
                if self.animal_target(w, aim, player).is_none() {
                    self.try_placement(w, a, aim, held, &mut out, player);
                }
                return Some(out);
            }
            Some(Command::Use) if matches!(a.station, Station::Closed) => {
                let rocket = held.filter(|s| s.id == crate::fireworks::ROCKET && s.valid());
                if let Some(s) = rocket
                    && a.has_wings()
                    && player.map_or(a.interaction.gliding, Player::gliding)
                {
                    self.use_rocket(w, a, aim, s, true);
                    return Some(out);
                }
                if self.use_target(w, a, aim, held, &mut out, player) {
                    return Some(out);
                }
                if held.is_some_and(|stack| self.use_throwable(a, aim, stack, player)) {
                    return Some(out);
                }
                if let Some(s) = rocket {
                    // In the air a grounded player has no launch face. A
                    // crossbow in the other hand can draw this rocket instead.
                    aim.hit?;
                    self.use_rocket(w, a, aim, s, false);
                } else if let Some(piece) = held
                    && let Some(index) = crate::equipment(piece.id)
                        .armor_slot()
                        .or((piece.id == 842).then_some(1))
                    && piece.valid_for_transfer()
                {
                    let mut source = held;
                    if !crate::Pack::deposit(
                        Slot::Armor(index),
                        &mut source,
                        &mut a.gear.armor[usize::from(index)],
                        false,
                    ) {
                        return None;
                    }
                    *a.held_mut(aim.slot) = source;
                    self.machines
                        .vibrate_from(w, cell(aim.feet), self.time, 5, Some(a.owner));
                    a.journal.use_item(piece.id);
                } else if a.acting == Hand::Off
                    && held.is_some_and(|s| {
                        s.is_bundle() || s.explorer_landmark().is_some() || s.lessons().is_some()
                    })
                    && a.targeting_stack(aim.slot) != held
                {
                    // The client can still repeat a missed placement. Do not
                    // spend a book, bind a route or empty a bundle instead.
                    return None;
                } else if let Some(lessons) = held.and_then(Stack::lessons) {
                    a.journal.study(lessons);
                    consume(a.held_mut(aim.slot));
                } else if held.is_some_and(|s| s.explorer_landmark().is_some()) {
                    self.mark_route(w, a, aim);
                } else if let Some(bundle) = held.filter(|s| s.is_bundle()) {
                    self.toss_bundle(w, a, aim, bundle, false);
                } else if let Some(horn) = held.and_then(GoatHorn::from_stack) {
                    if !a.horn_cooldown.start() {
                        return None;
                    }
                    a.interaction.last_sound = Some((self.time, ActionSound::GoatHorn(horn)));
                } else {
                    a.start_meal(aim.slot, self.time);
                    if !a.holding_meal()
                        && !self.boost_pig(a, aim.slot)
                        && !self.boost_strider(a, aim.slot)
                    {
                        return None;
                    }
                }
                return Some(out);
            }
            _ => {}
        }
        let attack = matches!(cmd, Some(Command::Attack));
        if (attack || mining) && matches!(a.station, Station::Closed) {
            let limit = aim
                .hit
                .and_then(|(cell, _)| {
                    rustcraft_voxel::player::surface_distance(w, cell, eye, aim.direction)
                })
                .unwrap_or(4.);
            let mount = if let Some(Ride::Horse(id)) = a.mount {
                Some(id)
            } else {
                None
            };
            if let Some((target, _)) = self.creature_target_except(eye, aim.direction, limit, mount)
            {
                a.reset_mining();
                if attack
                    && self.attack(w, aim, id, a, target)
                    && a.mode != crate::progress::Mode::Creative
                {
                    crate::wear_on_hit(a.held_mut(aim.slot), self.time);
                    a.vitals.exhaust(0.1);
                }
                return Some(out);
            }
            // Attack pops the displayed item once. While the same face is
            // still covered, holding the button cannot mine its backing.
            if mining && aim.hit.and_then(|hit| self.frame_on_face(hit)).is_some() {
                a.reset_mining();
                return Some(out);
            }
            if attack && aim.hit.is_none() {
                a.record_attack(self.time);
            }
            // A held swing can reach a new block without a fresh press.
            // Trigger its attack once, after nearer creatures and frames.
            if let Some((p, _)) = aim.hit
                && (attack || a.mining_cell() != Some(p))
                && a.break_delay == 0
                && a.mode != crate::progress::Mode::Creative
            {
                let block = at(w, p);
                if block == Block::DragonEgg && self.teleport_dragon_egg(w, p) {
                    a.reset_mining();
                    return Some(out);
                } else if block == Block::NoteBlock {
                    self.play_note(w, p, self.machines.note_pitch(p));
                } else if attack
                    && !mining
                    && let Some(lit) = block.light_redstone_ore()
                {
                    self.environment.set(w, self.time, p, lit);
                }
            }
        }
        if mining && a.break_delay == 0 && matches!(a.station, Station::Closed) {
            self.mine(w, a, aim, player, held, &mut out);
        } else {
            a.reset_mining();
        }
        Some(out)
    }
}
