//! The host projects intent and posture into a client snapshot. The only
//! shared clock for a flying shot is its own sampled flight time.
use super::*;
mod detail;
mod packet;
use detail::Detail;
pub use detail::{AllayPose, GoatPose};

/// Host-timed poses carried on the visible copy. A roll has sixteen
/// two-tick samples and a sneeze has six successive poses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PandaPose {
    OnBack,
    Hiding,
    Sneezing(u8),
    Rolling(u8),
}

/// A parrot can mimic some creatures, the dragon, and an infected villager.
/// The latter two do not have independent creature IDs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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

impl ActorView {
    /// Number of sixths through a polar bear's rise onto its hind legs.
    pub fn bear_stance(&self) -> u8 {
        if self.health > 0 && matches!(self.body, Body::Creature(Creature::PolarBear)) {
            if let Detail::Bear { height, .. } = self.pose.detail {
                height.min(6)
            } else {
                0
            }
        } else {
            0
        }
    }

    /// The warning is a six-tick pulse with a forty-tick cooldown.
    pub fn bear_warning(&self) -> bool {
        self.health > 0
            && matches!(self.body, Body::Creature(Creature::PolarBear))
            && matches!(self.pose.detail, Detail::Bear { warning: true, .. })
    }
}

/// Body posture independent of head direction, orders and attack phase.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FelinePose {
    #[default]
    Idle,
    Stalk,
    Sprint,
    Lying,
    Relax,
    Hiss,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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

impl ActorView {
    pub fn saddled(&self) -> bool {
        matches!(self.body, Body::Creature(Creature::Pig)) && self.pose.detail == Detail::Saddle
    }

    pub fn set_saddled(&mut self, fitted: bool) {
        if matches!(self.body, Body::Creature(Creature::Pig)) {
            self.pose.detail = if fitted { Detail::Saddle } else { Detail::None };
        }
    }

    pub fn powered(&self) -> bool {
        matches!(
            self.body,
            Body::Creature(Creature::Creeper) | Body::Young(Creature::Creeper)
        ) && self.pose.detail == Detail::Powered
    }

    pub fn set_powered(&mut self, powered: bool) {
        if matches!(
            self.body,
            Body::Creature(Creature::Creeper) | Body::Young(Creature::Creeper)
        ) {
            self.pose.detail = if powered {
                Detail::Powered
            } else {
                Detail::None
            };
        }
    }

    fn hopping_cube(&self) -> bool {
        use Creature::*;
        matches!(
            self.body,
            Body::Creature(Slime | MagmaCube | SulfurCube)
                | Body::Young(Slime | MagmaCube | SulfurCube)
        ) && self.health > 0
            && !(matches!(self.body, Body::Creature(SulfurCube)) && self.form.swallowed().is_some())
    }

    fn rigid_cube(&self) -> bool {
        self.health > 0
            && matches!(self.body, Body::Creature(Creature::SulfurCube))
            && self.form.swallowed().is_some()
    }

    pub fn cube_pulse(&self) -> Option<CubePulse> {
        match self.pose.detail {
            Detail::Pulse(pulse) => Some(pulse),
            _ => None,
        }
    }

    fn set_cube_pulse(&mut self, pulse: Option<CubePulse>) {
        self.pose.detail = pulse
            .filter(|p| p.age() < 3)
            .map_or(Detail::None, Detail::Pulse);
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Spell {
    Summon = 1,
    Fangs,
    Dye,
    Mirror,
    Blind,
}

pub const DEATH_TICKS: u8 = 20;
pub const BOW_DRAW_TICKS: u8 = 20;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
enum Posture {
    #[default]
    Normal,
    Asleep,
    Sitting,
    Seated,
    Panda(PandaPose),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Pose {
    signal: MobSignal,
    posture: Posture,
    detail: Detail,
    bonded: bool,
    heading: Option<Heading>,
    burning: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Heading {
    yaw: u8,
    pitch: i8,
}

impl Heading {
    fn sample((yaw, pitch): (f32, f32)) -> Self {
        Self {
            yaw: (yaw * 256. / std::f32::consts::TAU).round() as i32 as u8,
            pitch: (pitch * 63. / std::f32::consts::FRAC_PI_2)
                .round()
                .clamp(-63., 63.) as i8,
        }
    }
}

impl Creature {
    pub(super) fn companion(self) -> bool {
        matches!(self, Self::Wolf | Self::Cat | Self::Parrot)
    }
}

impl ActorView {
    /// One 16-color cycle lasts 400 ticks, independent of the growth clock.
    pub fn rainbow_wool_tick(&self) -> Option<u32> {
        match self.pose.detail {
            Detail::Rainbow(t) => Some(u32::from(t)),
            _ => None,
        }
    }

    pub fn set_rainbow_wool(&mut self, tick: Option<u32>) {
        if matches!(
            self.body,
            Body::Creature(Creature::Sheep) | Body::Young(Creature::Sheep)
        ) {
            self.pose.detail = tick.map_or(Detail::None, |t| Detail::Rainbow((t % 400) as u16));
        }
    }

    /// A projecting host marks only the live view, never the saved coat.
    pub fn playing_dead(&self) -> bool {
        self.health > 0
            && self.pose.detail == Detail::Feint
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
            self.pose.detail = if resting && self.health > 0 {
                Detail::Feint
            } else {
                Detail::None
            };
        }
    }

    fn bond_kind(&self) -> Option<Creature> {
        match self.body {
            Body::Creature(k) if k.bondable_at(false) => Some(k),
            Body::Young(k) if k.bondable_at(true) => Some(k),
            _ => None,
        }
    }

    /// The public appearance never includes the identity of a trusted
    /// player. For a fox or ocelot this denotes trust, not command rights.
    pub fn bonded(&self) -> bool {
        self.pose.bonded && self.bond_kind().is_some()
    }

    /// The public posture discloses neither the kind nor the size of the meal.
    pub fn panda_chewing(&self) -> bool {
        self.health > 0
            && self.pose.posture == Posture::Sitting
            && self.pose.signal == MobSignal::Rest
            && matches!(self.body, Body::Creature(Creature::Panda))
    }

    pub fn panda_pose(&self) -> Option<PandaPose> {
        if self.health > 0
            && matches!(
                self.body,
                Body::Creature(Creature::Panda) | Body::Young(Creature::Panda)
            )
            && let Posture::Panda(pose) = self.pose.posture
        {
            return Some(pose);
        }
        None
    }

    pub fn villager_sleeping(&self) -> bool {
        self.health > 0 && self.pose.posture == Posture::Asleep && self.villager().is_some()
    }

    fn fox_rest(&self, pose: Posture) -> bool {
        self.health > 0
            && matches!(
                self.body,
                Body::Young(Creature::Fox) | Body::Creature(Creature::Fox)
            )
            && self.pose.posture == pose
    }

    pub fn fox_sleeping(&self) -> bool {
        self.fox_rest(Posture::Asleep)
    }

    pub fn fox_sitting(&self) -> bool {
        self.fox_rest(Posture::Sitting)
    }

    pub fn seated(&self) -> bool {
        self.health > 0
            && self.bonded()
            && self.bond_kind().is_some_and(Creature::companion)
            && matches!(self.mob_signal(), MobSignal::Rest | MobSignal::Affection)
            && self.pose.posture == Posture::Seated
    }

    #[must_use]
    pub fn with_companion_pose(mut self, bonded: bool, seated: bool) -> Self {
        if let Some(k) = self.bond_kind() {
            self.pose.bonded = bonded;
            if !bonded {
                self.clear_collar();
            }
            if k.companion() && matches!(self.mob_signal(), MobSignal::Rest | MobSignal::Affection)
            {
                self.pose.posture = if bonded && seated {
                    Posture::Seated
                } else {
                    Posture::Normal
                };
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
        let Detail::Casting(spell) = self.pose.detail else {
            return None;
        };
        match (self.body, spell) {
            (Body::Creature(Evoker), Spell::Summon | Spell::Fangs | Spell::Dye)
            | (Body::Creature(Illusioner), Spell::Mirror | Spell::Blind) => Some(spell),
            _ => None,
        }
    }

    pub fn on_fire(&self) -> bool {
        self.pose.burning
            && self.health > 0
            && matches!(self.body, Body::Creature(_) | Body::Young(_))
    }

    pub fn trader_milk(&self) -> bool {
        self.health > 0
            && matches!(self.body, Body::Creature(Creature::WanderingTrader))
            && matches!(self.mob_signal(), MobSignal::Drink(_))
            && self.pose.detail == Detail::Milk
    }

    pub fn mob_signal(&self) -> MobSignal {
        self.pose.signal
    }

    pub fn valid_pose(&self) -> bool {
        self.valid_form()
            && !matches!(self.form, Form::Arrow { .. } | Form::Constructed)
            && self.at.iter().all(|p| p.is_finite())
            && self
                .pose
                .heading
                .is_none_or(|h| h.pitch.unsigned_abs() <= 63)
            && (!self.pose.bonded || self.bond_kind().is_some())
            && self.valid_detail()
            && self.valid_signal(self.pose.signal)
            && (self.flight == 0 || self.projectile_sample().is_some())
            && match self.pose.posture {
                Posture::Normal => true,
                Posture::Panda(pose) => {
                    self.panda_pose().is_some()
                        && match pose {
                            PandaPose::Sneezing(n) => n < 6,
                            PandaPose::Rolling(n) => n < 16,
                            _ => true,
                        }
                }
                Posture::Asleep => self.fox_sleeping() || self.villager_sleeping(),
                Posture::Sitting => self.fox_sitting() || self.panda_chewing(),
                Posture::Seated => self.seated(),
            }
    }

    fn valid_signal(&self, signal: MobSignal) -> bool {
        let kind = match self.body {
            Body::Creature(k) | Body::Young(k) => k,
            _ => {
                return signal == MobSignal::Rest
                    && self.pose.heading.is_none()
                    && !self.pose.burning;
            }
        };
        match signal {
            // A young creeper can demonstrate both ignition and cancellation
            // in Studio. A sulfur cube must mature before it can be primed.
            MobSignal::Fuse(n) => {
                n <= 30
                    && (kind == Creature::Creeper
                        || matches!(self.body, Body::Creature(Creature::SulfurCube)))
            }
            MobSignal::Strike(n) => n < kind.strike_ticks(),
            MobSignal::Draw(n) => n <= BOW_DRAW_TICKS,
            MobSignal::Defeat(n) => n < DEATH_TICKS,
            MobSignal::Drink(n) => {
                n < 32
                    && matches!(
                        self.body,
                        Body::Creature(Creature::Witch | Creature::WanderingTrader)
                    )
            }
            _ => true,
        }
    }

    pub fn aim_yaw(&self) -> Option<f32> {
        self.pose
            .heading
            .map(|h| f32::from(h.yaw) * std::f32::consts::TAU / 256.)
    }

    pub fn aim_pitch(&self) -> Option<f32> {
        self.pose
            .heading
            .map(|h| f32::from(h.pitch) * std::f32::consts::FRAC_PI_2 / 63.)
    }

    /// The current cast length is sampled in eighths of a block.
    /// Clients get an endpoint without identifying the defender or testing
    /// obstruction again. The actual damage path stays on the host.
    pub fn beam_line(&self) -> Option<(Point, Point)> {
        let Detail::Beam { eighths } = self.pose.detail else {
            return None;
        };
        if eighths == 0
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
        let length = f32::from(eighths) / 8.;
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
        if matches!(self.body, Body::Creature(_) | Body::Young(_)) {
            self.set_pose(signal, Some((yaw, pitch)), burning);
        }
        self
    }

    fn set_pose(&mut self, signal: MobSignal, aim: Option<(f32, f32)>, burning: bool) {
        let signal = if self.valid_signal(signal) {
            signal
        } else {
            MobSignal::Rest
        };
        let directed = match signal {
            MobSignal::Defeat(_) | MobSignal::Affection => false,
            MobSignal::Fuse(_) => matches!(self.body, Body::Creature(Creature::Creeper)),
            MobSignal::Flee => matches!(
                self.body,
                Body::Creature(Creature::Pig | Creature::Phantom) | Body::Young(Creature::Pig)
            ),
            _ => true,
        };
        self.pose = Pose {
            signal,
            posture: Posture::Normal,
            detail: self.pose.detail,
            bonded: self.pose.bonded,
            heading: aim.filter(|_| directed).map(Heading::sample),
            burning,
        };
    }
}

impl Life {
    pub(super) fn signal_view(&self, e: &mut ActorView, age: u32, defeated_until: Option<u64>) {
        // An idle frame clears a previous rest, meal or attack even when
        // there is no active brain signal to project below.
        e.pose = Pose::default();
        if !matches!(e.body, Body::Creature(_) | Body::Young(_)) {
            return;
        }
        if matches!(
            e.body,
            Body::Creature(Creature::Goat) | Body::Young(Creature::Goat)
        ) && e.health > 0
            && let Some(brain) = self.brains.get(&e.id)
        {
            e.set_goat_pose(brain.goat_pose());
        }
        if matches!(e.body, Body::Creature(Creature::PolarBear))
            && e.health > 0
            && let Some(brain) = self.brains.get(&e.id)
        {
            let (height, warning) = brain.bear_pose(self.time);
            e.set_bear_pose(height, warning);
        }
        if matches!(e.body, Body::Creature(Creature::IronGolem)) {
            e.set_offering_flower(e.health > 0 && self.offering_flower(e.id));
        }
        if matches!(e.body, Body::Creature(Creature::Allay)) && e.health > 0 {
            e.set_allay(self.allay_pose(e.id));
        }
        if matches!(
            e.body,
            Body::Creature(Creature::Squid) | Body::Young(Creature::Squid)
        ) {
            e.set_ink_age(
                self.brains
                    .get(&e.id)
                    .and_then(|brain| brain.squid_ink(self.time)),
            );
        }
        if matches!(
            e.body,
            Body::Creature(Creature::Sheep) | Body::Young(Creature::Sheep)
        ) {
            let age = if self.flowers.locked(e.id) {
                self.time as u32
            } else {
                age
            };
            e.set_rainbow_wool((self.name_for(e.id) == Some("jeb_")).then_some(age));
        }
        if matches!(
            e.body,
            Body::Creature(Creature::Rabbit) | Body::Young(Creature::Rabbit)
        ) && self.name_for(e.id) == Some("Toast")
        {
            // Only the visible copy wears Toast. Breeding and AI use the underlying coat.
            e.paint(6);
        }
        if e.zombie_villager().is_some() {
            e.kit = self.recovery.patient_kit(e.id, e.kit);
        }
        let burning = e.health > 0 && self.burning.get(&e.id).is_some_and(|&end| end > self.time);
        if matches!(e.body, Body::Creature(k) if k.is_display()) && e.health > 0 {
            let mut yaw = match e.form {
                Form::Display { yaw, .. } => f32::from(yaw) * std::f32::consts::TAU / 256.,
                _ => 0.,
            };
            if matches!(e.body, Body::Creature(Creature::ArmorStand))
                && let Some(age) = self.tap_age(e.id)
            {
                yaw += [0.14, -0.12, 0.10, -0.08, 0.04, 0.][age];
            }
            e.set_pose(MobSignal::Rest, Some((yaw, 0.)), burning);
            if let Some(state) = self.displays.get(&e.id)
                && state.stacks().next().is_some()
            {
                e.pose.detail = Detail::Display(state.appearance());
            }
            return;
        }
        let brain = self.brains.get(&e.id);
        if e.health > 0
            && e.villager().is_some()
            && brain.is_some_and(|b| b.sleeping_at_pillow(e.at))
        {
            e.set_pose(MobSignal::Rest, None, burning);
            e.pose.posture = Posture::Asleep;
            return;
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
        let charge = if matches!(
            e.body,
            Body::Creature(Creature::Creeper) | Body::Young(Creature::Creeper)
        ) {
            self.charge(e.id)
        } else {
            Default::default()
        };
        e.set_powered(charge.powered);
        if matches!(e.body, Body::Creature(Creature::Pig)) {
            e.set_saddled(self.saddles.contains_key(&e.id));
        }
        let gaze = brain.and_then(|b| b.gaze(self.time));
        let seated = if let Some(kind) = e.bond_kind() {
            let bonded = if matches!(kind, Creature::Fox | Creature::Ocelot) {
                self.families.trust.contains_key(&e.id)
            } else if kind.horse_mount() {
                self.horses.get(&e.id).is_some_and(horses::Horse::tame)
            } else {
                self.environment.owner.contains_key(&e.id)
            };
            e.pose.bonded = bonded;
            if kind == Creature::Wolf {
                let (wet, shake, angry, begging) =
                    brain.map(|b| b.wolf_pose(self.time)).unwrap_or_default();
                e.project_wolf(wet, shake, angry, begging);
            } else if kind == Creature::Fox {
                e.project_fox_find(self.carried(e));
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
                    e.project_request(begging, courting);
                    e.project_meal(age);
                } else if e.health == 0 {
                    let poison = self
                        .parrot_losses
                        .get(&e.id)
                        .map(|(t, _)| self.time.wrapping_sub(*t));
                    e.project_meal(poison);
                } else {
                    e.project_meal(age);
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
        let chewing = matches!(e.body, Body::Creature(Creature::Panda))
            && self
                .families
                .panda_meals
                .get(&e.id)
                .and_then(|m| m.food())
                .is_some();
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
        } else if charge.fuse_ticks > 0 {
            (MobSignal::Fuse(charge.fuse_ticks), e.at)
        } else if brain.is_some_and(|b| b.priming(self.time)) {
            (MobSignal::Fuse(0), e.at)
        } else if self.affection.contains_key(&e.id) {
            (MobSignal::Affection, e.at)
        } else if seated || chewing || brain.and_then(wildlife::Brain::panda_pose).is_some() {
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
            e.set_spell(brain.and_then(|b| b.spell(self.time, signal)));
        }
        if matches!(e.body, Body::Creature(Creature::WanderingTrader)) {
            e.set_milk(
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
        let aim = (target != e.at).then(|| {
            let dx = target[0] - e.at[0];
            let dz = target[2] - e.at[2];
            let dy = (target[1] - e.at[1]) + 1.62 - e.gaze_height();
            if casting {
                e.set_beam_length(dx.hypot(dz).hypot(dy));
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
        if signal == MobSignal::Rest && chewing {
            e.pose.posture = Posture::Sitting;
        } else if signal == MobSignal::Rest
            && let Some(pose) = brain.and_then(wildlife::Brain::panda_pose)
        {
            e.pose.posture = Posture::Panda(pose);
        } else if signal == MobSignal::Rest
            && let Some(asleep) = brain.and_then(wildlife::Brain::fox_rest)
        {
            e.pose.posture = if asleep {
                Posture::Asleep
            } else {
                Posture::Sitting
            };
        } else if seated && matches!(signal, MobSignal::Rest | MobSignal::Affection) {
            e.pose.posture = Posture::Seated;
        }
    }
}

impl Stack {
    /// The seven natural finds with a dedicated muzzle attachment.
    pub const FOX_FINDS: [u16; 7] = [388, 344, 586, 415, 296, 334, 288];

    pub(in crate::life) fn fox_treasure(self) -> bool {
        Self::FOX_FINDS.contains(&self.id) && Stack::one(self.id) == self
    }
}

impl ActorView {
    /// Only an adult's natural find has a built-in muzzle attachment.
    /// Picked-up food and weapons are ordinary held items in the loadout.
    pub fn project_fox_find(&mut self, item: Option<Stack>) {
        if matches!(self.body, Body::Creature(Creature::Fox)) {
            self.pose.detail = item
                .filter(|s| s.fox_treasure())
                .map_or(Detail::None, |s| Detail::Find(s.id));
        }
    }

    pub fn fox_find(&self) -> Option<u16> {
        match (self.body, self.pose.detail) {
            (Body::Creature(Creature::Fox), Detail::Find(item)) => Some(item),
            _ => None,
        }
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
            // These old ages used to collide with a sleeping, burning view.
            for timer in [0xc700_001a, 0xc700_801a, u32::MAX] {
                life.entities[0].age = timer;
                let mut e = life.entities[0].as_view();
                assert!(!e.villager_sleeping() && !e.on_fire());
                e.pose.posture = Posture::Asleep;
                assert!(e.villager_sleeping());
                assert!(!e.on_fire());
                assert_eq!(e.mob_signal(), MobSignal::Rest);
                assert_eq!(e.aim_yaw(), None);
                assert_eq!(e.aim_pitch(), None);
                assert!(!e.seated() && !e.fox_sleeping());
                let mut awake = e.clone();
                life.signal_view(&mut awake, timer, None);
                assert!(!awake.villager_sleeping());
                assert_eq!(life.entities[0].age, timer);
                e.body = Body::Creature(Creature::Fox);
                assert!(!e.villager_sleeping() && e.fox_sleeping());
                e.body = body;
                e.health = 0;
                assert!(!e.villager_sleeping());
                life.signal_view(&mut e, timer, Some(DEATH_TICKS.into()));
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
            let mut pet = life.entities.last().unwrap().as_view();
            if kind.coats().len() > 1 {
                pet.paint(1);
            }
            for signal in [
                MobSignal::Rest,
                MobSignal::Affection,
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
                assert_eq!(seated.form, pet.form);
                assert_eq!(seated.kit, pet.kit);
                assert_eq!(seated.bonded(), kind != Pig);
                let can_sit = matches!(kind, Wolf | Cat | Parrot)
                    && matches!(signal, MobSignal::Rest | MobSignal::Affection);
                assert_eq!(seated.seated(), can_sit);
                assert_eq!(seated.with_companion_pose(false, false).pose, view.pose);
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
    fn spectators_only_receive_fuses_and_drinks_from_bodies_that_perform_them() {
        use Creature::*;
        for kind in Creature::ALL.iter().copied() {
            for (body, adult) in [(Body::Creature(kind), true), (Body::Young(kind), false)] {
                let mut e = ActorView::staged(7, [0.; 3], body, Form::Natural);
                for (signal, permitted) in [
                    (
                        MobSignal::Fuse(30),
                        kind == Creeper || (adult && kind == SulfurCube),
                    ),
                    (MobSignal::Fuse(31), false),
                    (
                        MobSignal::Drink(31),
                        adult && matches!(kind, Witch | WanderingTrader),
                    ),
                    (MobSignal::Drink(32), false),
                ] {
                    e.set_pose(signal, None, true);
                    assert_eq!(
                        e.mob_signal(),
                        if permitted { signal } else { MobSignal::Rest }
                    );
                    assert!(e.valid_pose());
                    e.pose.signal = signal;
                    assert_eq!(e.valid_pose(), permitted, "{body:?} {signal:?}");
                }
            }
        }
        let mut drop = ActorView::staged(7, [0.; 3], Body::Drop(Stack::one(264)), Form::Natural);
        assert!(drop.valid_pose());
        drop.pose.burning = true;
        assert!(!drop.valid_pose());
        drop.pose.burning = false;
        drop.pose.heading = Some(Heading::sample((1., 0.)));
        assert!(!drop.valid_pose());
    }

    #[test]
    fn a_missing_heading_does_not_steal_a_valid_angle_or_a_fuse_tick() {
        let mut l = Life::default();
        l.entity([0.; 3], Body::Creature(Creature::Creeper), 20);
        let mut e = l.entities[0].as_view();
        for (body, signal) in (0..32)
            .map(|age| (Body::Creature(Creature::Witch), MobSignal::Drink(age)))
            .chain([
                (Body::Creature(Creature::Creeper), MobSignal::Fuse(0)),
                (Body::Creature(Creature::Creeper), MobSignal::Fuse(29)),
                (Body::Creature(Creature::Pig), MobSignal::Follow),
                (Body::Creature(Creature::Pig), MobSignal::Flee),
            ])
        {
            e.body = body;
            e.pose = Pose::default();
            e.set_saddled(true);
            e.set_powered(signal == MobSignal::Fuse(29));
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
        e.body = Body::Creature(Creature::Creeper);
        e.set_powered(true);
        for t in 0..=30 {
            e.set_pose(MobSignal::Fuse(t), None, true);
            assert!(e.powered());
            assert_eq!(e.mob_signal(), MobSignal::Fuse(t));
            assert_eq!(e.aim_yaw(), None);
            e.set_pose(MobSignal::Fuse(t), Some((0., 0.)), true);
            assert_eq!(e.mob_signal(), MobSignal::Fuse(t));
            assert_eq!(e.aim_yaw(), Some(0.));
            assert_eq!(e.aim_pitch(), Some(0.));
            assert!(e.on_fire());
        }
        e.pose = Pose::default();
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
                if kind == Creature::IronGolem {
                    e.form = Form::Constructed;
                }
                let flight = e.as_view().with_mob_pose(MobSignal::Flee, 0.4, -0.8, false);
                assert_eq!(
                    flight.aim_yaw().is_some(),
                    matches!(e.body, Body::Creature(Creature::Phantom))
                );
                for age in 0..32 {
                    let view = e
                        .as_view()
                        .with_mob_pose(MobSignal::Strike(age), 0.4, -0.8, true);
                    assert!(view.on_fire());
                    assert_eq!(view.form, Form::Natural);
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
                    MobSignal::Defeat(19),
                ]) {
                    let e = original.as_view().with_mob_pose(signal, -0.7, p, burning);
                    assert_eq!(e.on_fire(), burning);
                    assert_eq!(e.mob_signal(), signal);
                    if matches!(signal, MobSignal::Defeat(_)) {
                        assert_eq!(e.aim_pitch(), None);
                    } else {
                        assert!((e.aim_yaw().unwrap() - (TAU - 0.7)).abs() <= TAU / 512.);
                        assert!((e.aim_pitch().unwrap() - p).abs() < 0.0001);
                    }
                }
            }
        }
        assert_eq!(original.age, 0);
        let mut legacy = original
            .as_view()
            .with_mob_pose(MobSignal::Draw(4), 0., 0., true);
        assert_eq!(legacy.aim_pitch(), Some(0.));
        assert_eq!(legacy.mob_signal(), MobSignal::Draw(4));
        legacy.set_pose(MobSignal::Rest, None, true);
        assert!(legacy.on_fire());
        assert_eq!(legacy.aim_yaw(), None);
        legacy.body = Body::Thrown {
            item: 262,
            velocity: [1., 0., 0.],
        };
        legacy.flight = 8;
        assert_eq!(
            legacy
                .with_mob_pose(MobSignal::Draw(20), 0., 0., false)
                .arrow_sample(),
            Some(([1., 0., 0.], 8))
        );
    }
}
