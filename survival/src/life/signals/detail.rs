//! A spectator can see one species-specific performance at a time.
//! These cues have no place in equipment, coat genes or saved AI.
use super::*;
use rustcraft_voxel::vehicles::RideState;

#[derive(Debug, Clone, Copy, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct AllayPose {
    pub holding: bool,
    pub delivering: bool,
    pub dancing: bool,
    pub ready: bool,
}

#[derive(Debug, Clone, Copy, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum GoatPose {
    #[default]
    Standing,
    Crouching,
    Airborne,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Detail {
    #[default]
    None,
    Feline(Feline),
    Bird(Bird),
    Wolf(Wolf),
    Rainbow(u16),
    Pulse(CubePulse),
    Feint,
    Find(u16),
    Saddle,
    Powered,
    Goat(GoatPose),
    Bear {
        height: u8,
        warning: bool,
    },
    Offering,
    Allay(AllayPose),
    Ink(u8),
    Casting(Spell),
    Milk,
    Beam {
        eighths: u8,
    },
    Lodged {
        ticks: u8,
    },
    Falling {
        variant: u8,
    },
    Vehicle(RideState),
    StagedVehicle(RideState),
    Display(DisplayGear),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Feline {
    gait: FelinePose,
    begging: bool,
    courting: bool,
    meal: Option<u8>,
    collar: Option<u8>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Wolf {
    wet: bool,
    shake: Option<u8>,
    angry: bool,
    begging: bool,
    collar: Option<u8>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Bird {
    position: Position,
    dancing: bool,
    call: Option<ParrotCall>,
    meal: Option<u8>,
    poison: Option<u8>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
enum Position {
    #[default]
    Standing,
    Flying,
    LeftShoulder,
    RightShoulder,
}

impl ActorView {
    pub fn display_gear(&self) -> Option<DisplayGear> {
        match self.pose.detail {
            Detail::Display(gear) => Some(gear),
            _ => None,
        }
    }

    pub(super) fn valid_detail(&self) -> bool {
        let meal = |age: Option<u8>| age.is_none_or(|t| t < 7);
        let dye = |color: Option<u8>| color.is_none_or(|n| n < 16 && self.bonded());
        match self.pose.detail {
            Detail::None => true,
            Detail::Display(gear) => {
                self.health > 0
                    && matches!(self.body, Body::Creature(k) if k.is_display())
                    && gear.valid()
            }
            Detail::Feline(cat) => {
                matches!(self.bond_kind(), Some(Creature::Cat | Creature::Ocelot))
                    && meal(cat.meal)
                    && dye(cat.collar)
            }
            Detail::Wolf(wolf) => {
                self.bond_kind() == Some(Creature::Wolf)
                    && dye(wolf.collar)
                    && wolf.shake.is_none_or(|age| wolf.wet && age <= 40)
            }
            Detail::Bird(bird) => {
                self.bond_kind() == Some(Creature::Parrot)
                    && (!bird.dancing
                        || matches!(bird.position, Position::Standing | Position::Flying))
                    && bird.call.is_none_or(|call| call.index().is_some())
                    && meal(bird.meal)
                    && meal(bird.poison)
                    && if self.health > 0 {
                        bird.poison.is_none()
                    } else {
                        bird.meal.is_none()
                    }
            }
            Detail::Pulse(pulse) => {
                pulse.age() < 3
                    && (self.hopping_cube()
                        || (self.rigid_cube() && matches!(pulse, CubePulse::Land(_))))
            }
            Detail::Rainbow(t) => {
                t < 400
                    && matches!(
                        self.body,
                        Body::Creature(Creature::Sheep) | Body::Young(Creature::Sheep)
                    )
            }
            Detail::Feint => self.playing_dead(),
            Detail::Find(id) => self.fox_find().is_some() && Stack::FOX_FINDS.contains(&id),
            Detail::Saddle => self.saddled(),
            Detail::Powered => self.powered(),
            Detail::Goat(_) => matches!(
                self.body,
                Body::Creature(Creature::Goat) | Body::Young(Creature::Goat)
            ),
            Detail::Bear { height, .. } => {
                height <= 6 && matches!(self.body, Body::Creature(Creature::PolarBear))
            }
            Detail::Offering => {
                matches!(self.body, Body::Creature(Creature::IronGolem)) && self.health > 0
            }
            Detail::Allay(p) => {
                matches!(self.body, Body::Creature(Creature::Allay)) && (!p.delivering || p.holding)
            }
            Detail::Ink(age) => {
                age < 20
                    && matches!(
                        self.body,
                        Body::Creature(Creature::Squid) | Body::Young(Creature::Squid)
                    )
            }
            Detail::Casting(_) => self.spell().is_some(),
            Detail::Milk => self.trader_milk(),
            Detail::Beam { eighths } => {
                eighths > 0
                    && matches!(
                        self.body,
                        Body::Creature(
                            Creature::Guardian | Creature::ElderGuardian | Creature::Warden
                        )
                    )
            }
            Detail::Lodged { ticks } => ticks < 255 && self.arrow_impact_age().is_some(),
            Detail::Falling { .. } => matches!(self.body, Body::FallingBlock { .. }),
            Detail::StagedVehicle(_) => false,
            Detail::Vehicle(state) => {
                matches!(self.body,Body::Vehicle(kind,_) if state.valid(kind))
            }
        }
    }

    fn bird(&self) -> Bird {
        if let Detail::Bird(bird) = self.pose.detail {
            bird
        } else {
            Bird::default()
        }
    }

    fn bird_position(&self) -> Position {
        if self.health == 0 {
            Position::Standing
        } else {
            self.bird().position
        }
    }

    pub fn parrot_dancing(&self) -> bool {
        self.health > 0 && self.bird().dancing
    }

    pub fn parrot_flying(&self) -> bool {
        self.bird_position() == Position::Flying
    }

    #[must_use]
    pub fn with_parrot_flight(mut self) -> Self {
        self.project_flight();
        self
    }

    pub(super) fn project_flight(&mut self) {
        if self.bond_kind() == Some(Creature::Parrot) && self.parrot_shoulder().is_none() {
            self.pose.detail = Detail::Bird(Bird {
                position: Position::Flying,
                ..self.bird()
            });
        }
    }

    /// True for the wearer's left shoulder, false for the right.
    pub fn parrot_shoulder(&self) -> Option<bool> {
        match self.bird_position() {
            Position::LeftShoulder => Some(true),
            Position::RightShoulder => Some(false),
            _ => None,
        }
    }

    pub fn parrot_imitation(&self) -> Option<ParrotCall> {
        (self.health > 0).then(|| self.bird().call).flatten()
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

    pub(super) fn project_parrot(
        &mut self,
        dancing: bool,
        left: Option<bool>,
        mimic: Option<ParrotCall>,
    ) {
        if self.bond_kind() != Some(Creature::Parrot) {
            return;
        }
        let position = match left {
            Some(true) => Position::LeftShoulder,
            Some(false) => Position::RightShoulder,
            None => Position::Standing,
        };
        self.pose.detail = Detail::Bird(Bird {
            position,
            dancing: dancing && left.is_none(),
            call: mimic.filter(|call| call.index().is_some()),
            ..self.bird()
        });
    }

    fn feline(&self) -> Feline {
        if let Detail::Feline(feline) = self.pose.detail {
            feline
        } else {
            Feline::default()
        }
    }

    pub fn cat_begging(&self) -> bool {
        self.health > 0 && self.feline().begging
    }

    pub fn cat_courting(&self) -> bool {
        self.health > 0 && self.feline().courting
    }

    pub fn pet_meal_age(&self) -> Option<u8> {
        if self.health == 0 {
            return None;
        }
        match self.pose.detail {
            Detail::Feline(cat) => cat.meal,
            Detail::Bird(bird) => bird.meal,
            _ => None,
        }
    }

    pub fn parrot_poison_age(&self) -> Option<u8> {
        (self.health == 0).then(|| self.bird().poison).flatten()
    }

    /// Stage an observed meal at the same age as a live cat or parrot.
    #[must_use]
    pub fn with_pet_meal(mut self, age: Option<u8>) -> Self {
        match self.bond_kind() {
            Some(Creature::Cat) => self.pose.detail = Detail::Feline(self.feline()),
            Some(Creature::Parrot) => self.pose.detail = Detail::Bird(self.bird()),
            _ => return self,
        }
        self.project_meal(age.map(u64::from));
        self
    }

    pub(super) fn project_meal(&mut self, age: Option<u64>) {
        let meal = age.filter(|&t| t < 7).map(|t| t as u8);
        match &mut self.pose.detail {
            Detail::Feline(cat) => cat.meal = meal,
            Detail::Bird(bird) if self.actor.health == 0 => bird.poison = meal,
            Detail::Bird(bird) => bird.meal = meal,
            _ => {}
        }
    }

    pub(super) fn project_request(&mut self, begging: bool, courting: bool) {
        if let Detail::Feline(cat) = &mut self.pose.detail {
            cat.begging = begging;
            cat.courting = courting;
        }
    }

    pub fn feline_pose(&self) -> FelinePose {
        if self.health == 0 {
            FelinePose::Idle
        } else {
            self.feline().gait
        }
    }

    pub fn with_feline_pose(mut self, pose: FelinePose) -> Self {
        self.project_feline(pose);
        self
    }

    pub(super) fn project_feline(&mut self, gait: FelinePose) {
        if matches!(self.bond_kind(), Some(Creature::Cat | Creature::Ocelot)) {
            self.pose.detail = Detail::Feline(Feline {
                gait,
                ..self.feline()
            });
        }
    }

    fn wolf(&self) -> Wolf {
        if let Detail::Wolf(wolf) = self.pose.detail {
            wolf
        } else {
            Wolf::default()
        }
    }

    pub fn wolf_wet(&self) -> bool {
        self.health > 0 && self.wolf().wet
    }

    pub fn wolf_shake(&self) -> Option<u8> {
        (self.health > 0).then(|| self.wolf().shake).flatten()
    }

    pub fn wolf_angry(&self) -> bool {
        self.health > 0 && self.wolf().angry
    }

    pub fn wolf_begging(&self) -> bool {
        self.health > 0 && self.wolf().begging
    }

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

    pub(super) fn project_wolf(
        &mut self,
        wet: bool,
        shake: Option<u8>,
        angry: bool,
        begging: bool,
    ) {
        if self.bond_kind() == Some(Creature::Wolf) {
            self.pose.detail = Detail::Wolf(Wolf {
                wet: wet || shake.is_some(),
                shake: shake.map(|age| age.min(40)),
                angry,
                begging,
                ..self.wolf()
            });
        }
    }

    /// Red is the default collar on a newly bonded pet.
    pub fn collar_dye(&self) -> Option<u8> {
        if !self.bonded() {
            return None;
        }
        match self.bond_kind()? {
            Creature::Cat => Some(self.feline().collar.unwrap_or(1)),
            Creature::Wolf => Some(self.wolf().collar.unwrap_or(1)),
            _ => None,
        }
    }

    #[must_use]
    pub fn with_collar_dye(mut self, dye: u8) -> Self {
        if dye < 16 && self.collar_dye().is_some() {
            self.project_collar(dye);
        }
        self
    }

    pub(super) fn clear_collar(&mut self) {
        match &mut self.pose.detail {
            Detail::Feline(cat) => cat.collar = None,
            Detail::Wolf(wolf) => wolf.collar = None,
            _ => {}
        }
    }

    pub(super) fn project_collar(&mut self, dye: u8) {
        let collar = Some(dye);
        match self.bond_kind() {
            Some(Creature::Cat) => {
                self.pose.detail = Detail::Feline(Feline {
                    collar,
                    ..self.feline()
                })
            }
            Some(Creature::Wolf) => {
                self.pose.detail = Detail::Wolf(Wolf {
                    collar,
                    ..self.wolf()
                })
            }
            _ => {}
        }
    }
}

impl ActorView {
    pub fn set_goat_pose(&mut self, pose: GoatPose) {
        self.pose.detail = if pose == GoatPose::Standing {
            Detail::None
        } else {
            Detail::Goat(pose)
        };
    }

    pub fn goat_pose(&self) -> GoatPose {
        if let Detail::Goat(pose) = self.pose.detail {
            pose
        } else {
            GoatPose::Standing
        }
    }

    pub fn goat_crouching(&self) -> bool {
        self.goat_pose() == GoatPose::Crouching
    }
    pub fn goat_airborne(&self) -> bool {
        self.goat_pose() == GoatPose::Airborne
    }

    pub fn set_bear_pose(&mut self, height: u8, warning: bool) {
        self.pose.detail = Detail::Bear { height, warning };
    }

    pub fn iron_cracks(&self) -> u8 {
        match self.health {
            75.. => 0,
            50.. => 1,
            25.. => 2,
            _ => 3,
        }
    }
    pub fn offering_flower(&self) -> bool {
        self.pose.detail == Detail::Offering
    }
    pub fn set_offering_flower(&mut self, offering: bool) {
        self.pose.detail = if offering {
            Detail::Offering
        } else {
            Detail::None
        };
    }

    pub fn allay(&self) -> AllayPose {
        if let Detail::Allay(p) = self.pose.detail {
            p
        } else {
            AllayPose::default()
        }
    }
    pub fn set_allay(&mut self, p: AllayPose) {
        self.pose.detail = Detail::Allay(p);
    }

    pub fn ink_age(&self) -> Option<u8> {
        if let Detail::Ink(age) = self.pose.detail {
            Some(age)
        } else {
            self.actor.ink_age()
        }
    }
    pub fn set_ink_age(&mut self, age: Option<u8>) {
        self.pose.detail = age.map_or(Detail::None, Detail::Ink);
    }

    pub fn set_spell(&mut self, spell: Option<Spell>) {
        self.pose.detail = spell.map_or(Detail::None, Detail::Casting);
    }
    pub fn set_milk(&mut self, holding: bool) {
        self.pose.detail = if holding { Detail::Milk } else { Detail::None };
    }

    pub fn set_beam_length(&mut self, blocks: f32) {
        self.pose.detail = if blocks > 0. {
            Detail::Beam {
                eighths: (blocks * 8.).round().clamp(1., 255.) as u8,
            }
        } else {
            Detail::None
        };
    }

    pub fn set_arrow_impact(&mut self, ticks: Option<u8>) {
        self.pose.detail = ticks.map_or(Detail::None, |ticks| Detail::Lodged { ticks });
    }
    pub(in crate::life) fn lodged_ticks(&self) -> Option<u8> {
        if let Detail::Lodged { ticks } = self.pose.detail {
            Some(ticks)
        } else {
            None
        }
    }

    pub fn set_falling_variant(&mut self, variant: u8) {
        self.pose.detail = Detail::Falling { variant };
    }
    pub fn falling_variant(&self) -> u8 {
        if let Detail::Falling { variant } = self.pose.detail {
            variant
        } else {
            0
        }
    }

    pub fn set_ride(&mut self, state: RideState) {
        self.pose.detail = Detail::Vehicle(state);
    }
    pub fn stage_ride(&mut self, state: RideState) {
        self.pose.detail = Detail::StagedVehicle(state);
    }
    pub fn scripted_ride(&self) -> bool {
        matches!(self.pose.detail, Detail::StagedVehicle(_))
    }
    pub fn ride(&self) -> RideState {
        if let Detail::Vehicle(state) | Detail::StagedVehicle(state) = self.pose.detail {
            state
        } else {
            RideState::default()
        }
    }
}
