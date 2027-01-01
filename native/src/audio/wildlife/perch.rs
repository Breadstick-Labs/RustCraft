//! Transient companion voices only use public signals. Pausing, joining
//! mid-call, or looking away cannot queue a second copy of a heard event.
use super::{
    ActorView,
    Creature::{self, *},
    Sound, Voice,
    calls::Action,
    draw, sample_clip,
};
use rustcraft_survival::life::{FelinePose, ParrotCall};
mod echo;
type Clip = (&'static [u8], f32, f32);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phrase {
    Quiet,
    Beg,
    Purr,
    Hiss,
    Imitate(ParrotCall),
}

pub(super) struct Presence {
    phrase: Phrase,
    repeat: u64,
    flying: bool,
    carried: bool,
}

impl Phrase {
    fn current(kind: Creature, e: &ActorView) -> Self {
        match kind {
            Parrot => e.parrot_imitation().map_or(Self::Quiet, Self::Imitate),
            Cat | Ocelot => match e.feline_pose() {
                FelinePose::Hiss => Self::Hiss,
                FelinePose::Lying | FelinePose::Relax => Self::Purr,
                _ if e.cat_begging() => Self::Beg,
                _ => Self::Quiet,
            },
            _ => Self::Quiet,
        }
    }

    fn interval(self) -> u64 {
        match self {
            // Use a whole purr at a time, instead of piling several copies
            // of the same tail on top of one another.
            Self::Purr => 34,
            Self::Beg => 100,
            _ => u64::MAX,
        }
    }

    fn action(self) -> Option<Action> {
        Some(match self {
            Self::Quiet => return None,
            Self::Hiss => Action::Spit,
            Self::Beg => Action::Beg,
            Self::Purr => Action::Purr,
            Self::Imitate(call) => {
                let index = ParrotCall::ALL.iter().position(|&name| name == call)?;
                Action::Imitate(index as u8)
            }
        })
    }
}

impl Presence {
    pub(super) fn new(kind: Creature, e: &ActorView, now: u64) -> Self {
        let phrase = Phrase::current(kind, e);
        Self {
            phrase,
            repeat: now.saturating_add(phrase.interval()),
            flying: kind == Parrot && e.parrot_flying(),
            carried: kind == Parrot && e.parrot_shoulder().is_some(),
        }
    }

    pub(super) fn hear(
        &mut self,
        kind: Creature,
        e: &ActorView,
        now: u64,
        elapsed: u64,
        stride: &mut f32,
    ) -> Option<Sound> {
        let phrase = Phrase::current(kind, e);
        let mut action = None;
        if self.phrase != phrase || now >= self.repeat {
            self.phrase = phrase;
            self.repeat = now.saturating_add(phrase.interval());
            action = phrase.action();
        }
        if kind == Parrot {
            if self.flying != e.parrot_flying() || self.carried != e.parrot_shoulder().is_some() {
                *stride = 0.;
            }
            self.flying = e.parrot_flying();
            self.carried = e.parrot_shoulder().is_some();
        }
        if e.pet_meal_age().is_some_and(|n| u64::from(n) < elapsed) {
            return Some(Sound::Action(Action::Feed));
        }
        action.map(Sound::Action)
    }

    pub(super) fn busy(&self) -> bool {
        self.phrase != Phrase::Quiet
    }

    pub(super) fn movement(&self, stride: &mut f32, distance: f32, elapsed: f32) -> Option<Sound> {
        if self.carried || distance > 0.4 * elapsed {
            *stride = 0.;
            return None;
        }
        if self.flying {
            *stride += elapsed;
            if *stride >= 11. {
                *stride %= 11.;
                return Some(Sound::Motion);
            }
        } else {
            *stride += distance;
            if *stride >= 0.68 {
                *stride %= 0.68;
                return Some(Sound::Motion);
            }
        }
        None
    }
}

// The interval is a refractory period. After it the chance of speaking
// rises by one in a thousand each tick. Compute once when scheduling a
// voice so a skipped client frame does not change the result.
pub(super) fn pause(kind: Creature, id: u64, tick: u64, ridden: bool) -> u64 {
    use rustcraft_survival::life::species::Population;
    let rest = match kind {
        Ocelot => 900,
        HappyGhast if ridden => 720,
        Horse | Donkey | Mule | ZombieHorse | SkeletonHorse | Llama | TraderLlama | Camel
        | CamelHusk => 400,
        Turtle => 200,
        Guardian | ElderGuardian => 160,
        // Keep the native moth's cadence independent of the animal groups.
        LanternMoth => return 130 + u64::from(draw(id, tick) % 128),
        Allay | WanderingTrader => 80,
        Giant | Hoglin | Shulker | ZombieNautilus | IronGolem | SnowGolem | CopperGolem => 120,
        _ if matches!(
            kind.species().population,
            Population::Animal
                | Population::Water
                | Population::CaveWater
                | Population::Fish
                | Population::Axolotl
        ) =>
        {
            120
        }
        _ => 80,
    };
    let chance = (1..=1000)
        .find(|&n| draw(id, tick.wrapping_add(n)) % 1000 < n as u32)
        .unwrap_or(1000);
    rest + chance + 1
}

pub(super) fn inflection(kind: Creature, e: &ActorView, young: bool, seed: u32) -> u32 {
    match kind {
        Cat => {
            (seed & 0x1fff_ffff)
                | (u32::from(!young && e.form.voice() == 1) << 31)
                | (u32::from(e.bonded()) << 30)
                | (u32::from(e.cat_courting()) << 29)
        }
        Parrot => (seed & 0x7fff_ffff) | (u32::from(e.parrot_flying()) << 31),
        _ => seed,
    }
}

fn feline(v: Voice) -> Option<Clip> {
    use Sound::*;
    let royal = v.kind == Cat && !v.young && v.seed >> 31 != 0;
    let tame = v.kind == Cat && v.seed & (1 << 30) != 0;
    let register = if royal { 1.16 } else { 1. };
    let (clip, speed, level): Clip = match v.sound {
        Motion => return Some((include_bytes!("den/paws.ulaw"), 1.21, 0.17)),
        Action(self::Action::Feed) => (include_bytes!("den/munch.ulaw"), 1.25, 0.48),
        Action(self::Action::Spit) => (include_bytes!("perch/spit.ulaw"), 0.86, 0.57),
        Action(self::Action::Beg) if v.young => (include_bytes!("perch/mew.ulaw"), 0.89, 0.36),
        Action(self::Action::Beg) => (include_bytes!("perch/chirrup.ulaw"), 0.93, 0.50),
        Action(self::Action::Purr) => (include_bytes!("perch/purr.ulaw"), 1., 0.23),
        Hurt => (include_bytes!("perch/yelp.ulaw"), 1., 0.30),
        Lost => (include_bytes!("perch/moan.ulaw"), 0.93, 0.32),
        Idle if v.kind == Ocelot => (include_bytes!("perch/feral.ulaw"), 1.08, 0.37),
        Idle if tame && v.seed & (1 << 29) != 0 => (include_bytes!("perch/purr.ulaw"), 0.98, 0.27),
        Idle if v.young => (include_bytes!("perch/mew.ulaw"), 0.85, 0.38),
        Idle if !tame && v.seed & 0x300 == 0 => (include_bytes!("perch/snarl.ulaw"), 1.19, 0.36),
        Idle if !tame => (include_bytes!("perch/feral.ulaw"), 0.93, 0.31),
        Idle if (v.seed & 0x300 == 0) != royal => {
            (include_bytes!("perch/chirrup.ulaw"), 1.04, 0.53)
        }
        Idle => (include_bytes!("perch/greet.ulaw"), 1., 0.33),
        _ => return None,
    };
    Some((clip, speed * register, level))
}

fn bird(v: Voice) -> Option<Clip> {
    use Sound::*;
    Some(match v.sound {
        Action(self::Action::Imitate(index)) => {
            return echo::call(*ParrotCall::ALL.get(usize::from(index))?);
        }
        Action(self::Action::Feed) => (include_bytes!("perch/nibble.ulaw"), 1.25, 0.63),
        Motion if v.seed >> 31 != 0 => (include_bytes!("calls/flutter.ulaw"), 1.18, 0.46),
        Motion => (include_bytes!("perch/skip.ulaw"), 1.28, 0.48),
        Hurt => (include_bytes!("perch/squeal.ulaw"), 0.97, 0.36),
        Lost => (include_bytes!("perch/keel.ulaw"), 0.94, 0.44),
        Idle => match v.seed >> 8 & 3 {
            0 => (include_bytes!("perch/peep.ulaw"), 1., 0.43),
            1 => (include_bytes!("perch/pip.ulaw"), 1., 0.43),
            2 => (include_bytes!("perch/rasp.ulaw"), 1., 0.36),
            _ => (include_bytes!("perch/chatter.ulaw"), 1., 0.63),
        },
        _ => return None,
    })
}

pub(super) fn samples(v: Voice, gain: f32) -> Option<Vec<f32>> {
    let (clip, rate, level) = if v.kind == Parrot {
        bird(v)?
    } else {
        feline(v)?
    };
    let pitch = 0.953 + 0.094 * ((v.seed & 255) as f32 / 255.);
    let young = if v.young { 1.26 } else { 1. };
    Some(sample_clip(clip, rate * pitch * young, gain * level))
}

/// Note blocks reuse the game's own imitations at normal pitch. Decode
/// once per head on demand, even for a bank triggered on the same tick.
pub(crate) fn head_call(head: rustcraft_voxel::machines::HeadSound) -> &'static [f32] {
    use rustcraft_voxel::machines::HeadSound as Head;
    use std::sync::OnceLock;

    static VOICES: [OnceLock<Vec<f32>>; 7] = [const { OnceLock::new() }; 7];
    let call = match head {
        Head::Creeper => ParrotCall::Mob(Creeper),
        Head::Dragon => ParrotCall::EnderDragon,
        Head::Piglin => ParrotCall::Mob(Piglin),
        Head::Player => return &[],
        Head::Skeleton => ParrotCall::Mob(Skeleton),
        Head::WitherSkeleton => ParrotCall::Mob(WitherSkeleton),
        Head::Zombie => ParrotCall::Mob(Zombie),
    };
    VOICES[head as usize].get_or_init(|| {
        let (frames, _, _) = echo::call(call).expect("all six mob heads have calls");
        sample_clip(frames, 1., 1.)
    })
}
