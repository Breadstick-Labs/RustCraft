//! Pose information belongs to the visible copy only. On the wire the age
//! word is used by projectiles, but has no client-side clock semantics for
//! creatures. Tag those views so old snapshots read as neutral. Never alter
//! growth, saved ages, coats, or the schema of a scene.
use super::*;

/// Host-timed poses carried on the visible copy. A roll has sixteen
/// two-tick samples and a sneeze has six successive poses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PandaPose {
    OnBack,
    Hiding,
    Sneezing(u8),
    Rolling(u8),
}

impl PandaPose {
    fn bits(self) -> u32 {
        match self {
            Self::OnBack => 1,
            Self::Hiding => 2,
            Self::Sneezing(n) => 3 + u32::from(n.min(5)),
            Self::Rolling(n) => 9 + u32::from(n.min(15)),
        }
    }
}

/// A parrot can mimic some creatures, the dragon, and an infected villager.
/// The latter two do not have independent creature IDs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParrotCall {
    Mob(Creature),
    EnderDragon,
    ZombieVillager,
}

impl ParrotCall {
    /// Stable one-based indices on the presentation copy. Zero means quiet.
    pub const ALL: [Self; 42] = [
        Self::Mob(Creature::Blaze),
        Self::Mob(Creature::Bogged),
        Self::Mob(Creature::Breeze),
        Self::Mob(Creature::CamelHusk),
        Self::Mob(Creature::CaveSpider),
        Self::Mob(Creature::Creaking),
        Self::Mob(Creature::Creeper),
        Self::Mob(Creature::Drowned),
        Self::Mob(Creature::ElderGuardian),
        Self::EnderDragon,
        Self::Mob(Creature::Endermite),
        Self::Mob(Creature::Evoker),
        Self::Mob(Creature::Frostbite),
        Self::Mob(Creature::Ghast),
        Self::Mob(Creature::Guardian),
        Self::Mob(Creature::Hoglin),
        Self::Mob(Creature::Husk),
        Self::Mob(Creature::Illusioner),
        Self::Mob(Creature::MagmaCube),
        Self::Mob(Creature::Parched),
        Self::Mob(Creature::Phantom),
        Self::Mob(Creature::Piglin),
        Self::Mob(Creature::PiglinBrute),
        Self::Mob(Creature::Pillager),
        Self::Mob(Creature::Ravager),
        Self::Mob(Creature::Shulker),
        Self::Mob(Creature::Silverfish),
        Self::Mob(Creature::Skeleton),
        Self::Mob(Creature::Slime),
        Self::Mob(Creature::Spider),
        Self::Mob(Creature::Stray),
        Self::Mob(Creature::Vex),
        Self::Mob(Creature::Vindicator),
        Self::Mob(Creature::Warden),
        Self::Mob(Creature::Witch),
        Self::Mob(Creature::Wither),
        Self::Mob(Creature::WitherSkeleton),
        Self::Mob(Creature::Zoglin),
        Self::Mob(Creature::Zombie),
        Self::Mob(Creature::ZombieHorse),
        Self::Mob(Creature::ZombieNautilus),
        Self::ZombieVillager,
    ];

    pub(super) fn index(self) -> Option<u8> {
        Self::ALL
            .into_iter()
            .position(|c| c == self)
            .map(|i| i as u8 + 1)
    }

    pub(super) fn decode(index: u8) -> Option<Self> {
        Self::ALL.get(index.checked_sub(1)? as usize).copied()
    }
}

impl Entity {
    /// Number of sixths through a polar bear's rise onto its hind legs.
    pub fn bear_stance(&self) -> u8 {
        if self.health > 0 && matches!(self.body, Body::Creature(Creature::PolarBear)) {
            (self.fleece & 7).min(6)
        } else {
            0
        }
    }

    /// The warning is a six-tick pulse with a forty-tick cooldown.
    pub fn bear_warning(&self) -> bool {
        self.health > 0
            && matches!(self.body, Body::Creature(Creature::PolarBear))
            && self.fleece & 8 != 0
    }
    // The armor fields are free for parrots. These bits carry only an
    // attachment side and momentary activity, never an owner's identity.
    fn parrot_pose(&self) -> u32 {
        if self.health != 0 && self.bond_kind() == Some(Creature::Parrot) {
            (u32::from(self.kit) >> 6) & 511
        } else {
            0
        }
    }

    pub fn parrot_dancing(&self) -> bool {
        self.parrot_pose() & 1 != 0
    }

    /// Both side bits together denote a free, airborne bird. This lets a
    /// horizontal glide remain distinct from walking or riding a shoulder.
    pub fn parrot_flying(&self) -> bool {
        self.parrot_pose() & 6 == 6
    }

    #[must_use]
    pub fn with_parrot_flight(mut self) -> Self {
        self.project_flight();
        self
    }

    fn project_flight(&mut self) {
        if self.bond_kind() == Some(Creature::Parrot) && self.parrot_shoulder().is_none() {
            self.kit =
                MobKit::try_from(u32::from(self.kit) | (6 << 6)).expect("flight fits parrot pose");
        }
    }

    /// True for the wearer's left shoulder, false for the right.
    pub fn parrot_shoulder(&self) -> Option<bool> {
        match (self.parrot_pose() >> 1) & 3 {
            1 => Some(true),
            2 => Some(false),
            _ => None,
        }
    }

    /// The call is held for eight ticks. Observe the onset once.
    pub fn parrot_imitation(&self) -> Option<ParrotCall> {
        ParrotCall::decode((self.parrot_pose() >> 3) as u8)
    }

    pub fn with_parrot_pose(
        mut self,
        dancing: bool,
        left: Option<bool>,
        mimic: Option<ParrotCall>,
    ) -> Self {
        self.project_parrot(dancing, left, mimic);
        self
    }

    fn project_parrot(&mut self, dancing: bool, left: Option<bool>, mimic: Option<ParrotCall>) {
        if self.bond_kind() != Some(Creature::Parrot) {
            return;
        }
        let state = match left {
            Some(true) => 2,
            Some(false) => 4,
            None => u32::from(dancing),
        };
        let call = u32::from(mimic.and_then(ParrotCall::index).unwrap_or(0));
        let bits = (u32::from(self.kit) & !(511 << 6)) | ((state | (call << 3)) << 6);
        self.kit = MobKit::try_from(bits).expect("parrot pose fits unused armor bits");
    }
}

/// Body posture independent of head direction, orders and attack phase.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FelinePose {
    #[default]
    Idle,
    Stalk,
    Sprint,
    Lying,
    Relax,
    Hiss,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MobSignal {
    #[default]
    Rest,
    Fuse(u8),
    Strike(u8),
    Draw(u8),
    Follow,
    Flee,
    Defeat(u8),
    Affection,
    Drink(u8),
}

/// Read the jump and landing edges from the host. A short age window
/// covers skipped snapshots without replaying a hop on joining or loading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CubePulse {
    Jump(u8),
    Land(u8),
}

impl CubePulse {
    pub fn age(self) -> u8 {
        match self {
            Self::Jump(age) | Self::Land(age) => age,
        }
    }
}

impl MobSignal {
    pub fn sulfur_fuse(ticks: u8) -> Self {
        Self::Fuse(1 + (u16::from(120u8.saturating_sub(ticks)) * 29 / 120) as u8)
    }
}

impl Entity {
    fn hopping_cube(&self) -> bool {
        use Creature::*;
        matches!(
            self.body,
            Body::Creature(Slime | MagmaCube | SulfurCube)
                | Body::Young(Slime | MagmaCube | SulfurCube)
        ) && self.health > 0
            && !(matches!(self.body, Body::Creature(SulfurCube))
                && SulfurCube.swallowed(self.fleece).is_some())
    }

    fn rigid_cube(&self) -> bool {
        self.health > 0
            && matches!(self.body, Body::Creature(Creature::SulfurCube))
            && Creature::SulfurCube.swallowed(self.fleece).is_some()
    }

    pub fn cube_pulse(&self) -> Option<CubePulse> {
        if self.rigid_cube() {
            return match self.fleece >> 5 {
                n @ 4..=6 => Some(CubePulse::Land(n - 4)),
                _ => None,
            };
        }
        if !self.hopping_cube() {
            return None;
        }
        match self.fleece >> 5 {
            n @ 1..=3 => Some(CubePulse::Jump(n - 1)),
            n @ 4..=6 => Some(CubePulse::Land(n - 4)),
            _ => None,
        }
    }

    fn set_cube_pulse(&mut self, pulse: Option<CubePulse>) {
        let code = match pulse {
            Some(CubePulse::Jump(age @ 0..=2)) => 1 + age,
            Some(CubePulse::Land(age @ 0..=2)) => 4 + age,
            _ => 0,
        };
        // The low bits retain the exact size or mineral appearance.
        self.fleece = (self.fleece & 31) | (code << 5);
    }

    /// Stage the same brief cue in a preview. Full cubes stay rigid.
    #[must_use]
    pub fn with_cube_pulse(mut self, pulse: CubePulse) -> Self {
        if self.hopping_cube() || (self.rigid_cube() && matches!(pulse, CubePulse::Land(_))) {
            self.set_cube_pulse(Some(pulse));
        }
        self
    }
}

impl Creature {
    pub(super) fn strike_ticks(self) -> u8 {
        if matches!(self, Self::Hoglin | Self::Zoglin | Self::IronGolem) {
            10
        } else {
            8
        }
    }
}

/// What a spectator can identify from the hands and particles of a caster.
/// Only present during preparation and its short follow-through.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spell {
    Summon = 1,
    Fangs,
    Dye,
    Mirror,
    Blind,
}

pub const DEATH_TICKS: u8 = 20;
pub const BOW_DRAW_TICKS: u8 = 20;
const TAG: u32 = 0xc700_0000;

// The high bit of the view-only pose byte is independent of the pose.
// Keep the tag, yaw and countdown intact even for a burning archer.
const ON_FIRE: u32 = 1 << 15;

// Signed pitch normally spans -63..63. Reserve the unused -64 for a
// fuse or ridden pig with no heading (for example after explicit ignition).
const NO_HEADING: u32 = 64;

// The timer is otherwise unused on Rest and Affection. Preserve the
// separate "watching" state and the full signed pitch of a seated pet.
const VILLAGER_ASLEEP: u32 = 26;
const FOX_ASLEEP: u32 = 27;
const FOX_SITTING: u32 = 28;
const SEATED: u32 = 29;
const SEATED_WATCH: u32 = 30;

impl Creature {
    pub(super) fn companion(self) -> bool {
        matches!(self, Self::Wolf | Self::Cat | Self::Parrot)
    }
}

impl Entity {
    /// Only a named sheep's visible copy carries this one-based clock.
    /// Keep its dyed coat, shorn bit and saved growth separate.
    pub fn rainbow_wool_tick(&self) -> Option<u32> {
        if !matches!(
            self.body,
            Body::Creature(Creature::Sheep) | Body::Young(Creature::Sheep)
        ) {
            return None;
        }
        ((u32::from(self.kit) >> 6) & 511)
            .checked_sub(1)
            .filter(|&t| t < 400)
    }

    pub fn set_rainbow_wool(&mut self, tick: Option<u32>) {
        if !matches!(
            self.body,
            Body::Creature(Creature::Sheep) | Body::Young(Creature::Sheep)
        ) {
            return;
        }
        // The view's age field carries its pose. Sheep have no armor,
        // leaving nine display bits free for the 16 x 25 tick cycle.
        let code = tick.map_or(0, |t| 1 + t % 400);
        let bits = (u32::from(self.kit) & !(511 << 6)) | (code << 6);
        self.kit = MobKit::try_from(bits).expect("wool clock fits unused armor bits");
    }

    /// A projecting host marks only the live view, never the saved coat.
    pub fn playing_dead(&self) -> bool {
        self.health > 0
            && self.fleece & 16 != 0
            && matches!(
                self.body,
                Body::Creature(Creature::Axolotl) | Body::Young(Creature::Axolotl)
            )
    }

    /// Project the defensive pose onto an outgoing view or a Studio actor.
    /// Both ages keep their coat and bucket origin throughout the animation.
    pub fn set_playing_dead(&mut self, resting: bool) {
        if matches!(
            self.body,
            Body::Creature(Creature::Axolotl) | Body::Young(Creature::Axolotl)
        ) {
            self.fleece = (self.fleece & !16) | (u8::from(resting && self.health > 0) << 4);
        }
    }

    fn bond_kind(&self) -> Option<Creature> {
        use Creature::*;
        match self.body {
            Body::Creature(k) | Body::Young(k)
                if k.companion() || matches!(k, Fox | Ocelot | Nautilus | ZombieNautilus) =>
            {
                Some(k)
            }
            _ => None,
        }
    }

    /// The public appearance never includes the identity of a trusted
    /// player. For a fox or ocelot this denotes trust, not command rights.
    pub fn bonded(&self) -> bool {
        self.fleece & 16 != 0 && self.bond_kind().is_some()
    }

    /// Only the visible copy carries a food request or a recent bite.
    /// The offer's player and the courtship timer remain host-only.
    pub fn cat_begging(&self) -> bool {
        self.health != 0
            && self.bond_kind() == Some(Creature::Cat)
            && u32::from(self.kit) & (1 << 9) != 0
    }

    pub fn cat_courting(&self) -> bool {
        self.health != 0
            && self.bond_kind() == Some(Creature::Cat)
            && u32::from(self.kit) & (1 << 10) != 0
    }

    pub fn pet_meal_age(&self) -> Option<u8> {
        if self.health == 0 {
            return None;
        }
        let shift = match self.bond_kind()? {
            Creature::Cat => 11,
            Creature::Parrot => 15,
            _ => return None,
        };
        (((u32::from(self.kit) >> shift) & 7) as u8).checked_sub(1)
    }

    /// On a defeated parrot only, the meal counter times the cookie's
    /// poison particles. A prior seed offering never produces this effect.
    pub fn parrot_poison_age(&self) -> Option<u8> {
        if self.health != 0 || self.bond_kind() != Some(Creature::Parrot) {
            return None;
        }
        (((u32::from(self.kit) >> 15) & 7) as u8).checked_sub(1)
    }

    fn project_meal(&mut self, shift: u32, age: Option<u64>) {
        let bite = age.filter(|&t| t < 7).map_or(0, |t| t as u32 + 1);
        let bits = (u32::from(self.kit) & !(7 << shift)) | (bite << shift);
        self.kit = MobKit::try_from(bits).expect("meal fits unused armor bits");
    }

    /// Felines use bits 6..9 of the view's unused armor area.
    pub fn feline_pose(&self) -> FelinePose {
        use FelinePose::*;
        if self.health == 0 || !matches!(self.bond_kind(), Some(Creature::Cat | Creature::Ocelot)) {
            return Idle;
        }
        match u32::from(self.kit) >> 6 & 7 {
            1 => Stalk,
            2 => Sprint,
            3 => Lying,
            4 => Relax,
            5 => Hiss,
            _ => Idle,
        }
    }

    pub fn with_feline_pose(mut self, pose: FelinePose) -> Self {
        self.project_feline(pose);
        self
    }

    fn project_feline(&mut self, pose: FelinePose) {
        if matches!(self.bond_kind(), Some(Creature::Cat | Creature::Ocelot)) {
            let bits = (u32::from(self.kit) & !(7 << 6)) | (pose as u32) << 6;
            self.kit = MobKit::try_from(bits).expect("feline pose fits unused armor bits");
        }
    }

    // Wolves use a separate body-armor item. On their presentation copy,
    // the two unused armor slots and two low leg bits carry the pose.
    // The collar remains in bits 14..18 and the coat and voice in fleece.
    fn wolf_pose(&self) -> u8 {
        if self.health > 0 && self.bond_kind() == Some(Creature::Wolf) {
            (u32::from(self.kit) >> 6) as u8
        } else {
            0
        }
    }

    pub fn wolf_wet(&self) -> bool {
        self.wolf_pose() & 63 != 0
    }

    /// Elapsed shake ticks, from 0 through 40. The fur stays wet throughout.
    pub fn wolf_shake(&self) -> Option<u8> {
        (self.wolf_pose() & 63).checked_sub(2).filter(|n| *n <= 40)
    }

    pub fn wolf_angry(&self) -> bool {
        self.wolf_pose() & 64 != 0
    }

    pub fn wolf_begging(&self) -> bool {
        self.wolf_pose() & 128 != 0
    }

    /// For staging a public view. Do not apply to authoritative inventory.
    #[must_use]
    pub fn with_wolf_pose(
        mut self,
        wet: bool,
        shake: Option<u8>,
        angry: bool,
        begging: bool,
    ) -> Self {
        self.project_wolf(wet, shake, angry, begging);
        self
    }

    fn project_wolf(&mut self, wet: bool, shake: Option<u8>, angry: bool, begging: bool) {
        if self.bond_kind() != Some(Creature::Wolf) {
            return;
        }
        let damp = shake.map_or(u8::from(wet), |n| 2 + n.min(40));
        let pose = damp | (u8::from(angry) << 6) | (u8::from(begging) << 7);
        let bits = (u32::from(self.kit) & !(255 << 6)) | (u32::from(pose) << 6);
        self.kit = MobKit::try_from(bits).expect("wolf pose fits unused armor bits");
    }

    /// The view reserves the four highest legal kit bits for a collar
    /// where leg and foot armor are impossible. Empty means red (dye 1).
    pub fn collar_dye(&self) -> Option<u8> {
        (self.bonded() && matches!(self.bond_kind(), Some(Creature::Cat | Creature::Wolf)))
            .then(|| ((u32::from(self.kit) >> 14) as u8) ^ 1)
    }

    /// Stage only on a presentation copy. The host keeps genuine equipment
    /// separate from the saved, per-pet dye.
    #[must_use]
    pub fn with_collar_dye(mut self, dye: u8) -> Self {
        if dye < 16 && self.collar_dye().is_some() {
            self.project_collar(dye);
        }
        self
    }

    fn project_collar(&mut self, dye: u8) {
        let bits = (u32::from(self.kit) & !(15 << 14)) | (u32::from((dye & 15) ^ 1) << 14);
        self.kit = MobKit::try_from(bits).expect("collar changes only valid armor bits");
    }

    pub fn panda_pose(&self) -> Option<PandaPose> {
        if self.health == 0
            || self.age & 0xff00_0700 != TAG
            || !matches!(
                self.body,
                Body::Creature(Creature::Panda) | Body::Young(Creature::Panda)
            )
        {
            return None;
        }
        match self.age as u8 & 31 {
            1 => Some(PandaPose::OnBack),
            2 => Some(PandaPose::Hiding),
            n @ 3..=8 => Some(PandaPose::Sneezing(n - 3)),
            n @ 9..=24 => Some(PandaPose::Rolling(n - 9)),
            _ => None,
        }
    }

    /// Only the visible copy carries the sleep pose. Using the bed can
    /// wake a villager without moving them off the pillow.
    pub fn villager_sleeping(&self) -> bool {
        self.health > 0 && self.age & !ON_FIRE == TAG | VILLAGER_ASLEEP && self.villager().is_some()
    }

    fn fox_rest(&self, pose: u32) -> bool {
        self.health > 0
            && matches!(
                self.body,
                Body::Young(Creature::Fox) | Body::Creature(Creature::Fox)
            )
            && self.age & 0xff00_071f == TAG | pose
    }

    pub fn fox_sleeping(&self) -> bool {
        self.fox_rest(FOX_ASLEEP)
    }

    pub fn fox_sitting(&self) -> bool {
        self.fox_rest(FOX_SITTING)
    }

    pub fn seated(&self) -> bool {
        self.health > 0
            && self.age >> 24 == TAG >> 24
            && self.bonded()
            && self.bond_kind().is_some_and(Creature::companion)
            && matches!(self.mob_signal(), MobSignal::Rest | MobSignal::Affection)
            && matches!(self.age & 31, SEATED | SEATED_WATCH)
    }

    /// Stage a view after setting the underlying mob pose.
    #[must_use]
    pub fn with_companion_pose(mut self, bonded: bool, seated: bool) -> Self {
        if let Some(k) = self.bond_kind() {
            let watching = self.watching();
            self.fleece = (self.fleece & !16) | (u8::from(bonded) << 4);
            if k.companion() && matches!(self.mob_signal(), MobSignal::Rest | MobSignal::Affection)
            {
                if self.age >> 24 != TAG >> 24 {
                    self.set_pose(MobSignal::Rest, None, false);
                }
                let n = match (bonded && seated, watching) {
                    (true, true) => SEATED_WATCH,
                    (true, false) => SEATED,
                    (false, true) => 31,
                    (false, false) => 0,
                };
                self.age = (self.age & !31) | n;
            }
        }
        self
    }

    /// Illusioners use the same pose clock to draw a real bow. An arrow
    /// must not appear between their fingers during a spell.
    pub fn spell(&self) -> Option<Spell> {
        if !matches!(self.mob_signal(), MobSignal::Draw(_) | MobSignal::Strike(_)) {
            return None;
        }
        use Creature::*;
        match (&self.body, self.fleece) {
            (Body::Creature(Evoker), 1) => Some(Spell::Summon),
            (Body::Creature(Evoker), 2) => Some(Spell::Fangs),
            (Body::Creature(Evoker), 3) => Some(Spell::Dye),
            (Body::Creature(Illusioner), 4) => Some(Spell::Mirror),
            (Body::Creature(Illusioner), 5) => Some(Spell::Blind),
            _ => None,
        }
    }

    pub fn on_fire(&self) -> bool {
        self.age >> 24 == TAG >> 24
            && self.age & ON_FIRE != 0
            && self.health > 0
            && matches!(
                self.body,
                Body::Creature(_) | Body::Young(_) | Body::ChargedCreeper | Body::SaddledPig
            )
    }

    pub fn trader_milk(&self) -> bool {
        self.health > 0
            && matches!(self.body, Body::Creature(Creature::WanderingTrader))
            && matches!(self.mob_signal(), MobSignal::Drink(_))
            && self.fleece == 1
    }

    pub fn mob_signal(&self) -> MobSignal {
        if self.age >> 24 != TAG >> 24
            || !matches!(
                self.body,
                Body::Creature(_) | Body::Young(_) | Body::ChargedCreeper | Body::SaddledPig
            )
        {
            return MobSignal::Rest;
        }
        let n = self.age as u8 & 31;
        match (self.age >> 8) as u8 & 7 {
            1 if n <= 30 => MobSignal::Fuse(n),
            2 if n < match self.body {
                Body::Creature(kind) | Body::Young(kind) => kind.strike_ticks(),
                _ => 8,
            } =>
            {
                MobSignal::Strike(n)
            }
            3 if n <= BOW_DRAW_TICKS => MobSignal::Draw(n),
            4 => MobSignal::Follow,
            5 => MobSignal::Flee,
            6 if n < DEATH_TICKS => MobSignal::Defeat(n),
            7 if matches!(
                self.body,
                Body::Creature(Creature::Witch | Creature::WanderingTrader)
                    | Body::Young(Creature::Witch)
            ) =>
            {
                MobSignal::Drink(n)
            }
            7 => MobSignal::Affection,
            _ => MobSignal::Rest,
        }
    }

    fn optional_heading(&self, signal: MobSignal) -> bool {
        matches!(
            (signal, &self.body),
            (
                MobSignal::Fuse(_),
                Body::Creature(Creature::Creeper) | Body::ChargedCreeper
            ) | (MobSignal::Follow | MobSignal::Flee, Body::SaddledPig)
                | (
                    MobSignal::Drink(_),
                    Body::Creature(Creature::Witch | Creature::WanderingTrader)
                        | Body::Young(Creature::Witch)
                )
        )
    }

    fn pitch_bits(&self) -> u32 {
        (self.age >> 11 & 15) << 3 | (self.age >> 5 & 7)
    }

    fn watching(&self) -> bool {
        let signal = self.mob_signal();
        if self.optional_heading(signal) {
            return self.pitch_bits() != NO_HEADING;
        }
        // Resting actors can watch someone without following or attacking.
        matches!(
            signal,
            MobSignal::Strike(_) | MobSignal::Draw(_) | MobSignal::Follow
        ) || matches!(
            (signal, &self.body),
            (
                MobSignal::Flee,
                Body::Creature(Creature::Pig | Creature::Phantom) | Body::Young(Creature::Pig)
            )
        ) || (self.seated() && self.age & 31 == SEATED_WATCH)
            || (self.age & 0xff00_071f == TAG | 31
                && matches!(
                    self.body,
                    Body::Creature(_) | Body::Young(_) | Body::ChargedCreeper | Body::SaddledPig
                ))
    }

    pub fn aim_yaw(&self) -> Option<f32> {
        self.watching()
            .then(|| f32::from((self.age >> 16) as u8) * std::f32::consts::TAU / 256.)
    }

    /// Radians above the horizon. Split the signed seven-bit angle across
    /// spare bits in the pose and timer so existing level poses still work.
    pub fn aim_pitch(&self) -> Option<f32> {
        self.watching().then(|| {
            let bits = self.pitch_bits() as i8;
            f32::from((bits << 1) >> 1) * std::f32::consts::FRAC_PI_2 / 63.
        })
    }

    /// The visible copy of a guardian or warden uses its otherwise unused
    /// coat byte for the length of the current cast, in eighths of a block.
    /// Clients get an endpoint without identifying the defender or testing
    /// obstruction again. The actual damage path stays on the host.
    pub fn beam_line(&self) -> Option<(Point, Point)> {
        if self.fleece == 0
            || !matches!(
                self.body,
                Body::Creature(Creature::Guardian | Creature::ElderGuardian | Creature::Warden)
            )
            || !matches!(self.mob_signal(), MobSignal::Draw(_) | MobSignal::Strike(_))
        {
            return None;
        }
        let yaw = self.aim_yaw()?;
        let pitch = self.aim_pitch()?;
        let length = f32::from(self.fleece) / 8.;
        let flat = length * pitch.cos();
        let [x, y, z] = self.at;
        let eye = y + self.gaze_height();
        let start = if matches!(self.body, Body::Creature(Creature::Warden)) {
            y + 1.6
        } else {
            eye
        };
        Some((
            [x, start, z],
            [
                x + flat * yaw.sin(),
                eye + length * pitch.sin(),
                z - flat * yaw.cos(),
            ],
        ))
    }

    /// Stage the same view data as the host without running a second clock.
    #[must_use]
    pub fn with_mob_pose(mut self, signal: MobSignal, yaw: f32, pitch: f32, burning: bool) -> Self {
        if matches!(
            self.body,
            Body::Creature(_) | Body::Young(_) | Body::ChargedCreeper | Body::SaddledPig
        ) {
            self.set_pose(signal, Some((yaw, pitch)), burning);
        }
        self
    }

    fn set_pose(&mut self, signal: MobSignal, aim: Option<(f32, f32)>, burning: bool) {
        let code: u16 = match signal {
            MobSignal::Fuse(n) => 0x100 + u16::from(n.min(31)),
            MobSignal::Strike(n) => 0x200 + u16::from(n.min(31)),
            MobSignal::Draw(n) => 0x300 + u16::from(n.min(31)),
            MobSignal::Follow => 0x400,
            MobSignal::Flee => 0x500,
            MobSignal::Defeat(n) => 0x600 + u16::from(n.min(31)),
            MobSignal::Affection => 0x700,
            MobSignal::Drink(n) => 0x700 + u16::from(n.min(31)),
            MobSignal::Rest if aim.is_some() => 31,
            MobSignal::Rest => 0,
        };
        let (yaw, pitch) = aim.unwrap_or_default();
        let angle = (yaw * 256. / std::f32::consts::TAU).round() as i32 as u8;
        let pitch = if aim.is_none() && self.optional_heading(signal) {
            NO_HEADING
        } else {
            ((pitch * 63. / std::f32::consts::FRAC_PI_2)
                .round()
                .clamp(-63., 63.) as i8) as u32
                & 127
        };
        self.age = TAG
            | (if burning { ON_FIRE } else { 0 })
            | (u32::from(angle) << 16)
            | ((pitch >> 3) << 11)
            | ((pitch & 7) << 5)
            | u32::from(code);
    }
}

impl Life {
    pub(super) fn signal_view(&self, e: &mut Entity, defeated_until: Option<u64>) {
        if !matches!(
            e.body,
            Body::Creature(_) | Body::Young(_) | Body::ChargedCreeper | Body::SaddledPig
        ) {
            return;
        }
        if matches!(
            e.body,
            Body::Creature(Creature::Goat) | Body::Young(Creature::Goat)
        ) {
            e.fleece &= !24;
            if e.health > 0
                && let Some(brain) = self.brains.get(&e.id)
            {
                e.fleece |= brain.goat_pose();
            }
        }
        if matches!(
            e.body,
            Body::Creature(Creature::PolarBear) | Body::Young(Creature::PolarBear)
        ) {
            e.fleece = self
                .brains
                .get(&e.id)
                .filter(|_| e.health > 0 && matches!(e.body, Body::Creature(_)))
                .map_or(0, |b| b.bear_pose(self.time));
        }
        if matches!(e.body, Body::Creature(Creature::IronGolem)) {
            // Construction provenance is private. Recompute visible cracks
            // at the time of the snapshot, including repairs between ticks.
            e.fleece = match e.health {
                75.. => 0,
                50.. => 1,
                25.. => 2,
                _ => 3,
            };
            if e.health > 0 && self.offering_flower(e.id) {
                e.fleece |= 4;
            }
        }
        if matches!(
            e.body,
            Body::Creature(Creature::Squid) | Body::Young(Creature::Squid)
        ) {
            e.fleece = self
                .brains
                .get(&e.id)
                .map_or(0, |brain| brain.squid_ink(self.time));
        }
        if matches!(
            e.body,
            Body::Creature(Creature::Sheep) | Body::Young(Creature::Sheep)
        ) {
            let age = if self.flowers.locked(e.id) {
                self.time as u32
            } else {
                e.age
            };
            e.set_rainbow_wool((self.name_for(e.id) == Some("jeb_")).then_some(age));
        }
        if matches!(
            e.body,
            Body::Creature(Creature::Rabbit) | Body::Young(Creature::Rabbit)
        ) && self.name_for(e.id) == Some("Toast")
        {
            // Only the visible copy wears Toast. Breeding and AI use the underlying coat.
            e.fleece = (e.fleece & !15) | 6;
        }
        if e.zombie_villager().is_some() {
            e.kit = self.recovery.patient_kit(e.id, e.kit);
        }
        let burning = e.health > 0 && self.burning.get(&e.id).is_some_and(|&end| end > self.time);
        // Only a live drink projects a carried bucket, never a saved coat byte.
        if matches!(e.body, Body::Creature(Creature::WanderingTrader)) {
            e.fleece = 0;
        }
        let brain = self.brains.get(&e.id);
        if e.health > 0 && e.villager().is_some() {
            if brain.is_some_and(|b| b.sleeping_at_pillow(e.at)) {
                e.set_pose(MobSignal::Rest, None, burning);
                e.age |= VILLAGER_ASLEEP;
                return;
            }
            // An old age counter might itself match the reserved view code.
            if e.villager_sleeping() {
                e.set_pose(MobSignal::Rest, None, burning);
            }
        }
        if e.health > 0
            && defeated_until.is_none()
            && matches!(
                e.body,
                Body::Creature(Creature::Piglin) | Body::Young(Creature::Piglin | Creature::Pigman)
            )
            && let Some(b) = brain
        {
            b.show_barter(e);
        }
        if e.hopping_cube() {
            e.set_cube_pulse(brain.and_then(|b| b.cube_pulse(self.time)));
        } else if e.rigid_cube() {
            let impact = self
                .families
                .rebounds
                .get(&e.id)
                .and_then(|t| self.time.checked_sub(*t))
                .filter(|age| *age < 3)
                .map(|age| CubePulse::Land(age as u8));
            e.set_cube_pulse(impact);
        } else {
            e.set_playing_dead(brain.is_some_and(wildlife::Brain::feigning));
        }
        let gaze = brain.and_then(|b| b.gaze(self.time));
        let seated = if let Some(kind) = e.bond_kind() {
            let bonded = if matches!(kind, Creature::Fox | Creature::Ocelot) {
                self.families.trust.contains_key(&e.id)
            } else {
                self.environment.owner.contains_key(&e.id)
            };
            e.fleece = (e.fleece & !16) | (u8::from(bonded) << 4);
            if kind == Creature::Wolf {
                let (wet, shake, angry, begging) =
                    brain.map(|b| b.wolf_pose(self.time)).unwrap_or_default();
                e.project_wolf(wet, shake, angry, begging);
            } else if kind == Creature::Fox {
                let find = self
                    .carried(e)
                    .and_then(Entity::fox_find_index)
                    .unwrap_or(0);
                e.fleece = (e.fleece & 31) | (find << 5);
            } else if kind == Creature::Parrot {
                let (dancing, left, call) =
                    brain.map(|b| b.parrot_pose(self.time)).unwrap_or_default();
                e.project_parrot(dancing, left, call);
                if brain.is_some_and(wildlife::Brain::in_flight) {
                    e.project_flight();
                }
            } else if matches!(kind, Creature::Cat | Creature::Ocelot) {
                e.project_feline(brain.map(|b| b.feline_pose(self.time)).unwrap_or_default());
            }
            if matches!(kind, Creature::Cat | Creature::Parrot) {
                let age = self
                    .pet_meals
                    .get(&e.id)
                    .and_then(|t| self.time.checked_sub(*t));
                if kind == Creature::Cat {
                    let begging = !bonded && brain.is_some_and(wildlife::Brain::following_fish);
                    let courting = self
                        .environment
                        .love
                        .get(&e.id)
                        .is_some_and(|t| *t > self.time);
                    let bits = (u32::from(e.kit) & !(3 << 9))
                        | (u32::from(begging) << 9)
                        | (u32::from(courting) << 10);
                    e.kit = MobKit::try_from(bits).expect("cat vocal state fits unused armor bits");
                    e.project_meal(11, age);
                } else if e.health == 0 {
                    let poison = self
                        .parrot_losses
                        .get(&e.id)
                        .map(|(t, _)| self.time.wrapping_sub(*t));
                    e.project_meal(15, poison);
                } else {
                    e.project_meal(15, age);
                }
            }
            if bonded && matches!(kind, Creature::Wolf | Creature::Cat) {
                e.project_collar(self.families.collars.get(&e.id).copied().unwrap_or(1));
            }
            bonded
                && kind.companion()
                && (self.environment.sitting.contains(&e.id)
                    || brain.is_some_and(wildlife::Brain::on_perch))
                && !brain.is_some_and(wildlife::Brain::fleeing_danger)
        } else {
            false
        };
        let (signal, target) = if e.health == 0 {
            let Some(until) = defeated_until else {
                return;
            };
            (
                MobSignal::Defeat(
                    u64::from(DEATH_TICKS).saturating_sub(until.saturating_sub(self.time)) as u8,
                ),
                e.at,
            )
        } else if matches!(e.body, Body::Creature(Creature::SulfurCube))
            && let Some(&ticks) = self.families.primer.get(&e.id)
        {
            // Project the independent 120-tick sulfur charge onto the
            // existing fuse animation. A blast can start partway through.
            (MobSignal::sulfur_fuse(ticks), e.at)
        } else if e.playing_dead() {
            (MobSignal::Rest, e.at)
        } else if let Some(&ticks) = self.creeper_fuses.get(&e.id).filter(|&&n| n > 0) {
            (MobSignal::Fuse(ticks), e.at)
        } else if brain.is_some_and(|b| b.priming(self.time)) {
            (MobSignal::Fuse(0), e.at)
        } else if self.affection.contains_key(&e.id) {
            (MobSignal::Affection, e.at)
        } else if seated || brain.and_then(wildlife::Brain::panda_pose).is_some() {
            (MobSignal::Rest, e.at)
        } else if let Some(action) = brain.and_then(|b| b.signal(self.time)) {
            action
        } else if burning || gaze.is_some() {
            (MobSignal::Rest, e.at)
        } else {
            return;
        };
        if matches!(
            e.body,
            Body::Creature(Creature::Evoker | Creature::Illusioner)
        ) {
            e.fleece = brain
                .and_then(|b| b.spell(self.time, signal))
                .map_or(0, |s| s as u8);
        }
        if matches!(e.body, Body::Creature(Creature::WanderingTrader)) {
            e.fleece = u8::from(
                matches!(signal, MobSignal::Drink(_))
                    && brain
                        .and_then(wildlife::Brain::trader_hand)
                        .is_some_and(|item| item.id == 335),
            );
        }
        let projection = matches!(
            e.body,
            Body::Creature(Creature::Guardian | Creature::ElderGuardian | Creature::Warden)
        );
        let casting = projection
            && match signal {
                MobSignal::Draw(_) => true,
                MobSignal::Strike(n) => self
                    .time
                    .checked_sub(u64::from(n))
                    .is_some_and(|t| brain.is_some_and(|b| b.released_at(t))),
                _ => false,
            };
        if projection {
            e.fleece = 0;
        }
        let aim = (target != e.at).then(|| {
            let dx = target[0] - e.at[0];
            let dz = target[2] - e.at[2];
            let dy = (target[1] - e.at[1]) + 1.62 - e.gaze_height();
            if casting {
                e.fleece = (dx.hypot(dz).hypot(dy) * 8.).round().clamp(1., 255.) as u8;
            }
            (dx.atan2(-dz), dy.atan2(dx.hypot(dz)))
        });
        let aim = if matches!(signal, MobSignal::Defeat(_) | MobSignal::Affection) {
            None
        } else if casting {
            aim
        } else {
            gaze.or(aim)
        };
        e.set_pose(signal, aim, burning);
        if signal == MobSignal::Rest
            && let Some(pose) = brain.and_then(wildlife::Brain::panda_pose)
        {
            e.age = (e.age & !31) | pose.bits();
        } else if signal == MobSignal::Rest
            && let Some(asleep) = brain.and_then(wildlife::Brain::fox_rest)
        {
            e.age = (e.age & !31) | if asleep { FOX_ASLEEP } else { FOX_SITTING };
        } else if seated && matches!(signal, MobSignal::Rest | MobSignal::Affection) {
            e.age = (e.age & !31) | if aim.is_some() { SEATED_WATCH } else { SEATED };
        }
    }
}

// A fox has no voice variants. Its visible copy can show the find in
// the three voice bits. Only the host's saved stack can pay a drop.
const FOX_FINDS: [u16; 7] = [388, 344, 586, 415, 296, 334, 288];

impl Entity {
    pub(in crate::life) fn fox_find_index(item: Stack) -> Option<u8> {
        FOX_FINDS
            .iter()
            .position(|&id| Stack::one(id) == item)
            .map(|i| i as u8 + 1)
    }
    pub fn fox_find(&self) -> Option<u16> {
        if !matches!(self.body, Body::Creature(Creature::Fox)) {
            return None;
        }
        let i = (self.fleece >> 5).checked_sub(1)?;
        FOX_FINDS.get(i as usize).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::{FRAC_PI_2, TAU};

    #[test]
    fn sleeping_is_not_a_saved_age_or_a_pet_pose() {
        for body in [
            Body::Creature(Creature::Villager),
            Body::Young(Creature::Villager),
        ] {
            let mut life = Life::default();
            life.entity([0.; 3], body, 20);
            for bits in [0, ON_FIRE] {
                let timer = TAG | VILLAGER_ASLEEP | bits;
                life.entities[0].age = timer;
                let mut e = life.entities[0].clone();
                assert!(e.villager_sleeping());
                assert_eq!(e.on_fire(), bits != 0);
                assert_eq!(e.mob_signal(), MobSignal::Rest);
                assert_eq!(e.aim_yaw(), None);
                assert_eq!(e.aim_pitch(), None);
                assert!(!e.seated() && !e.fox_sleeping());
                let mut awake = e.clone();
                life.signal_view(&mut awake, None);
                assert!(!awake.villager_sleeping());
                assert_eq!(life.entities[0].age, timer);
                e.body = Body::Creature(Creature::Fox);
                assert!(!e.villager_sleeping() && !e.fox_sleeping());
                e.body = body;
                e.health = 0;
                assert!(!e.villager_sleeping());
                life.signal_view(&mut e, Some(DEATH_TICKS.into()));
                assert_eq!(e.mob_signal(), MobSignal::Defeat(0));
            }
        }
    }

    #[test]
    fn companion_poses_keep_old_clocks_coats_voices_and_headings() {
        use Creature::*;
        let mut life = Life::default();
        for kind in [
            Wolf,
            Cat,
            Parrot,
            Fox,
            Ocelot,
            ZombieNautilus,
            Nautilus,
            Pig,
        ] {
            life.entity([0.; 3], Body::Creature(kind), kind.max_hp());
            let mut pet = life.entities.last().unwrap().clone();
            pet.fleece = 0b1110_0101;
            for signal in [
                MobSignal::Rest,
                MobSignal::Affection,
                MobSignal::Fuse(29),
                MobSignal::Fuse(30),
                MobSignal::Draw(20),
                MobSignal::Defeat(19),
                MobSignal::Strike(7),
                MobSignal::Follow,
                MobSignal::Flee,
            ] {
                let view = pet.clone().with_mob_pose(signal, -0.6, 0.5, true);
                assert!(!view.seated());
                let seated = view.clone().with_companion_pose(true, true);
                assert_eq!(seated.mob_signal(), signal);
                assert_eq!(seated.aim_yaw(), view.aim_yaw());
                assert_eq!(seated.aim_pitch(), view.aim_pitch());
                assert!(seated.on_fire());
                assert_eq!(seated.fleece & !16, pet.fleece);
                assert_eq!(seated.bonded(), kind != Pig);
                let can_sit = matches!(kind, Wolf | Cat | Parrot)
                    && matches!(signal, MobSignal::Rest | MobSignal::Affection);
                assert_eq!(seated.seated(), can_sit);
                assert_eq!(seated.with_companion_pose(false, false).age, view.age);
            }
            let blank = pet.with_companion_pose(true, true);
            assert!(blank.aim_yaw().is_none() && blank.aim_pitch().is_none());
            assert_eq!(blank.seated(), kind.companion());
        }
    }

    #[test]
    fn piles_of_loot_cannot_hide_archers_or_incoming_shots() {
        for drops in [510, 511, 512, Life::VIEW_LIMIT * 3] {
            let mut life = Life::default();
            for _ in 0..drops {
                life.entity([2., 0., 0.], Body::Drop(Stack::one(1)), 1);
            }
            let velocity = [-1.6, 0.03, 0.];
            let bodies = [
                Body::Creature(Creature::Skeleton),
                Body::Missile {
                    velocity,
                    arrow: true,
                },
                Body::Thrown {
                    velocity,
                    item: 262,
                },
                Body::ShulkerBullet { velocity },
            ];
            for body in bodies {
                life.entity([14., 1., 0.], body, 1);
            }
            let view = life.visible([0.; 3]);
            assert_eq!(view.len(), Life::VIEW_LIMIT);
            for body in bodies {
                assert!(
                    view.iter()
                        .any(|e| std::mem::discriminant(&e.body) == std::mem::discriminant(&body)),
                    "{drops} drops hid {body:?}"
                );
            }
        }
    }

    #[test]
    fn a_missing_heading_does_not_steal_a_valid_angle_or_a_fuse_tick() {
        let mut l = Life::default();
        l.entity([0.; 3], Body::Creature(Creature::Creeper), 20);
        let mut e = l.entities[0].clone();
        for (body, signal) in (0..32)
            .map(|age| (Body::Creature(Creature::Witch), MobSignal::Drink(age)))
            .chain([
                (Body::Creature(Creature::Creeper), MobSignal::Fuse(0)),
                (Body::ChargedCreeper, MobSignal::Fuse(29)),
                (Body::SaddledPig, MobSignal::Follow),
                (Body::SaddledPig, MobSignal::Flee),
            ])
        {
            e.body = body;
            for burning in [false, true] {
                e.set_pose(signal, None, burning);
                assert_eq!(e.mob_signal(), signal);
                assert_eq!(e.on_fire(), burning);
                assert_eq!((e.aim_pitch(), e.aim_yaw()), (None, None));
                for y in 0..=u8::MAX {
                    let yaw = f32::from(y) * TAU / 256.;
                    for p in -63..=63 {
                        let pitch = p as f32 * FRAC_PI_2 / 63.;
                        e.set_pose(signal, Some((yaw, pitch)), burning);
                        assert_eq!(e.mob_signal(), signal);
                        assert_eq!(e.on_fire(), burning);
                        assert_eq!(e.aim_yaw(), Some(yaw));
                        assert!((e.aim_pitch().unwrap() - pitch).abs() < 0.0001);
                    }
                }
            }
        }
        e.body = Body::ChargedCreeper;
        for t in 0..=30 {
            e.set_pose(MobSignal::Fuse(t), None, true);
            assert_eq!(e.mob_signal(), MobSignal::Fuse(t));
            assert_eq!(e.aim_yaw(), None);
            // Older fuse packets have zeroes in the pitch and yaw fields.
            e.age = 0xc700_8100 | u32::from(t);
            assert_eq!(e.mob_signal(), MobSignal::Fuse(t));
            assert_eq!(e.aim_yaw(), Some(0.));
            assert_eq!(e.aim_pitch(), Some(0.));
            assert!(e.on_fire());
        }
        e.age = 0;
        assert_eq!(e.mob_signal(), MobSignal::Rest);
        assert_eq!(e.aim_yaw(), None);
    }

    #[test]
    fn tusks_and_iron_arms_follow_through_for_ten_samples_without_lengthening_other_attacks() {
        for (kind, ticks) in [
            (Creature::Hoglin, 10),
            (Creature::Zoglin, 10),
            (Creature::IronGolem, 10),
            (Creature::Zombie, 8),
            (Creature::Phantom, 8),
        ] {
            for body in [Body::Creature(kind), Body::Young(kind)] {
                let mut l = Life::default();
                l.entity([0.; 3], body, 20);
                let e = l.entities.last_mut().unwrap();
                e.fleece = 1;
                let flight = e.clone().with_mob_pose(MobSignal::Flee, 0.4, -0.8, false);
                assert_eq!(
                    flight.aim_yaw().is_some(),
                    matches!(e.body, Body::Creature(Creature::Phantom))
                );
                for age in 0..32 {
                    let view = e
                        .clone()
                        .with_mob_pose(MobSignal::Strike(age), 0.4, -0.8, true);
                    assert!(view.on_fire());
                    assert_eq!(view.fleece, 1);
                    assert_eq!(
                        view.mob_signal(),
                        if age < ticks {
                            MobSignal::Strike(age)
                        } else {
                            MobSignal::Rest
                        }
                    );
                }
            }
        }
    }

    #[test]
    fn poses_round_trip_without_stealing_fire_timer_or_velocity_bits() {
        let mut l = Life::default();
        l.entity([0.; 3], Body::Creature(Creature::Skeleton), 20);
        let original = &l.entities[0];
        for pitch in -63..=63 {
            let p = pitch as f32 * FRAC_PI_2 / 63.;
            for burning in [false, true] {
                for signal in (0..=20).map(MobSignal::Draw).chain([
                    MobSignal::Rest,
                    MobSignal::Strike(7),
                    MobSignal::Follow,
                    MobSignal::Fuse(30),
                    MobSignal::Defeat(19),
                ]) {
                    let e = original.clone().with_mob_pose(signal, -0.7, p, burning);
                    assert_eq!(e.on_fire(), burning);
                    assert_eq!(e.mob_signal(), signal);
                    if matches!(signal, MobSignal::Fuse(_) | MobSignal::Defeat(_)) {
                        assert_eq!(e.aim_pitch(), None);
                    } else {
                        assert!((e.aim_yaw().unwrap() - (TAU - 0.7)).abs() <= TAU / 512.);
                        assert!((e.aim_pitch().unwrap() - p).abs() < 0.0001);
                    }
                }
            }
        }
        assert_eq!(original.age, 0);
        let mut legacy = original.clone();
        legacy.age = 0xc700_8304;
        assert_eq!(legacy.aim_pitch(), Some(0.));
        assert_eq!(legacy.mob_signal(), MobSignal::Draw(4));
        legacy.set_pose(MobSignal::Rest, None, true);
        assert!(legacy.on_fire());
        assert_eq!(legacy.aim_yaw(), None);
        legacy.body = Body::Thrown {
            item: 262,
            velocity: [1., 0., 0.],
        };
        legacy.age = 8;
        assert_eq!(
            legacy
                .with_mob_pose(MobSignal::Draw(20), 0., 0., false)
                .arrow_sample(),
            Some(([1., 0., 0.], 8))
        );
    }
}
