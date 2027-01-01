use super::*;
use crate::alchemy::{BREATH, Delivery, Formula, Grade, Kind, LINGERING};

// A detonation transfers its current effects into a shorter, smaller
// cloud. The inherited effects share a single contraction and cooldown.
const FUSE_WAIT: u16 = 10;
const FUSE_ACTIVE: u16 = 300;
const FUSE_RADIUS: u16 = 2500;
const WAIT: u16 = 20;
const ACTIVE: u16 = 600;
const PERIOD: u16 = 5;
const RETRY: u16 = 20;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Target {
    Avatar(u64),
    Creature(u64),
}

impl Target {
    pub(super) fn resident(self) -> Option<u64> {
        match self {
            Self::Avatar(_) => None,
            Self::Creature(id) => Some(id),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Cloud {
    pub(super) at: Point,
    pub(super) source: Stack,
    owner: Option<u64>,
    age: u16,
    // A thousandth of a block represents both the five-blocks-per-thousand
    // decay rate and the half-block contraction on each hit exactly.
    radius: u16,
    next: Vec<(Target, u16)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    inherited: Vec<Dose>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    perched: bool,
}

// Derive an existing display swatch without inventing a potion item
// for an arbitrary mixture. Spectral marks have their own swatch.
fn swatch(d: Dose) -> Option<Stack> {
    if d.ticks == 0 || d.splash {
        return None;
    }
    if d.effect == Effect::Glowing {
        return (d.amplifier == 0 && d.ticks <= 200).then_some(Stack::one(SPECTRAL));
    }
    if matches!(d.effect, Effect::Healing | Effect::Harming) {
        return None;
    }
    Formula::all()
        .find(|f| {
            f.doses(Delivery::Drink)
                .any(|v| v.effect == d.effect && v.amplifier == d.amplifier && d.ticks <= 9600)
        })
        .map(|f| f.stack(Delivery::Lingering))
}

impl Alchemy {
    pub(in crate::life) fn assign_solo_owner(&mut self, owner: u64) {
        for cloud in &mut self.clouds {
            for (target, _) in &mut cloud.next {
                if *target == Target::Avatar(0) {
                    *target = Target::Avatar(owner);
                }
            }
        }
        for id in self
            .clouds
            .iter_mut()
            .map(|cloud| &mut cloud.owner)
            .chain(self.sprays.iter_mut().map(|spray| &mut spray.owner))
            .chain(self.burst.iter_mut().map(|burst| &mut burst.2))
        {
            if *id == Some(0) {
                *id = Some(owner);
            }
        }
    }

    pub(in crate::life) fn detonation(&mut self, e: &Entity) {
        let Some(doses) = self.affected.get(&e.id) else {
            return;
        };
        let inherited: Vec<_> = active_effects(doses)
            .map(|d| Dose {
                splash: false,
                ..*d
            })
            .filter(|&d| swatch(d).is_some())
            .collect();
        let Some(source) = inherited.first().copied().and_then(swatch) else {
            return;
        };
        self.clouds.push(Cloud {
            radius: FUSE_RADIUS,
            inherited,
            ..Cloud::new(e.at, source, None)
        });
    }
}

impl Life {
    pub(crate) fn exhale(&mut self, at: Option<Point>) {
        // A landed dragon maintains a single fixed plume. It ends on
        // takeoff, unlike the expanding pools left by flying projectiles.
        self.alchemy.clouds.retain(|c| !c.perched);
        if let Some(origin) = at {
            self.alchemy.clouds.push(Cloud {
                radius: 5000,
                perched: true,
                ..Cloud::new(origin, Stack::one(BREATH), None)
            });
        }
    }
}

impl Cloud {
    pub(super) fn residents(&self) -> impl Iterator<Item = u64> + '_ {
        self.next.iter().filter_map(|(target, _)| target.resident())
    }

    pub(super) fn new(at: Point, source: Stack, owner: Option<u64>) -> Self {
        Self {
            at,
            source,
            owner,
            age: 0,
            radius: 3000,
            next: Vec::new(),
            inherited: Vec::new(),
            perched: false,
        }
    }

    pub(super) fn valid(&self) -> bool {
        self.at.iter().all(|x| x.is_finite())
            && self.source.valid()
            && self.source.count == 1
            && self.valid_contents()
            && self.age < self.wait() + self.lifetime()
            && self.next.windows(2).all(|pair| pair[0].0 < pair[1].0)
            && self
                .next
                .iter()
                .all(|(_, t)| self.age < *t && *t <= self.age + RETRY)
    }

    fn valid_contents(&self) -> bool {
        if self.perched {
            return self.inherited.is_empty()
                && self.source == Stack::one(BREATH)
                && self.radius <= 5000
                && self.owner.is_none();
        }
        if self.inherited.is_empty() {
            return match self.source.id {
                BREATH => self.radius <= 7000 && self.owner.is_none(),
                LINGERING => self.radius <= 3000,
                _ => false,
            };
        }
        self.inherited.len() <= 24
            && self.owner.is_none()
            && self.radius <= FUSE_RADIUS
            && swatch(self.inherited[0]) == Some(self.source)
            && self.inherited.iter().enumerate().all(|(i, &dose)| {
                swatch(dose).is_some()
                    && !self.inherited[..i]
                        .iter()
                        .any(|old| old.effect == dose.effect)
            })
    }

    fn wait(&self) -> u16 {
        if self.inherited.is_empty() {
            WAIT
        } else {
            FUSE_WAIT
        }
    }
    fn lifetime(&self) -> u16 {
        if self.perched {
            200
        } else if self.inherited.is_empty() {
            ACTIVE
        } else {
            FUSE_ACTIVE
        }
    }

    pub(super) fn radius(&self) -> f32 {
        f32::from(self.radius) / 1000.
    }

    pub(super) fn advance(&mut self) -> bool {
        self.age += 1;
        if !self.perched && self.age > self.wait() {
            self.radius = if self.source.id == BREATH {
                self.radius.saturating_add(6).min(7000)
            } else if !self.inherited.is_empty() {
                // The difference of cumulative losses avoids rounding
                // the full cloud lifetime to whole milliblocks per tick.
                let t = u32::from(self.age - FUSE_WAIT);
                let lost = |n: u32| n * u32::from(FUSE_RADIUS) / u32::from(FUSE_ACTIVE);
                self.radius.saturating_sub((lost(t) - lost(t - 1)) as u16)
            } else {
                self.radius.saturating_sub(5)
            };
        }
        self.next.retain(|(_, t)| *t > self.age);
        self.live()
    }

    pub(super) fn visible(&self) -> bool {
        self.live() && self.age >= self.wait()
    }

    fn live(&self) -> bool {
        self.age < self.wait() + self.lifetime() && self.radius >= 500
    }

    pub(super) fn harvest(&mut self, feet: Point) -> bool {
        if self.source.id != BREATH
            || !self.visible()
            || self.at[1] < feet[1] - 2.
            || self.at[1] > feet[1] + 3.8
            || (self.at[0] - feet[0]).hypot(self.at[2] - feet[2]) > self.radius() + 2.
        {
            return false;
        }
        self.radius = self.radius.saturating_sub(500);
        true
    }

    fn effects(&self) -> impl Iterator<Item = Dose> + '_ {
        let formula = if !self.inherited.is_empty() {
            None
        } else if self.source.id == BREATH {
            Formula::find(Kind::Harming, Grade::Strong)
        } else {
            Formula::read(self.source).map(|(f, _)| f)
        };
        formula
            .into_iter()
            .flat_map(|f| f.doses(Delivery::Lingering))
            .chain(self.inherited.iter().copied())
    }

    pub(super) fn expose(
        &mut self,
        who: Target,
        at: Point,
        height: f32,
        pvp: bool,
    ) -> Option<impl Iterator<Item = Dose> + '_> {
        if !self.visible()
            || !self.age.is_multiple_of(PERIOD)
            || self.at[1] > at[1] + height
            || self.at[1] + 0.5 < at[1]
            || (at[0] - self.at[0]).hypot(at[2] - self.at[2]) > self.radius()
        {
            return None;
        }
        // Breath can reach an entire pen. Track cooldowns by target, independently
        // of how many bodies any one client's scene can display.
        let index = self
            .next
            .binary_search_by_key(&who, |&(target, _)| target)
            .err()?;
        let dragon = self.source.id == BREATH;
        if !self
            .effects()
            .any(|d| allowed(d.effect, self.owner, who, pvp))
        {
            return None;
        }
        self.next.insert(index, (who, self.age + RETRY));
        if !dragon {
            self.radius = self.radius.saturating_sub(500);
        }
        Some(self.effects())
    }

    pub(super) fn owner(&self) -> Option<u64> {
        self.owner
    }
}

pub(super) fn allowed(effect: Effect, owner: Option<u64>, target: Target, pvp: bool) -> bool {
    if !pvp
        && let Target::Avatar(id) = target
        && owner.is_some_and(|o| o != id)
    {
        return !matches!(
            effect,
            Effect::Harming
                | Effect::Weakness
                | Effect::Slowness
                | Effect::Poison
                | Effect::Freezing
                | Effect::Infested
                | Effect::Glowing
                | Effect::Oozing
                | Effect::Weaving
                | Effect::WindCharged
        );
    }
    true
}
