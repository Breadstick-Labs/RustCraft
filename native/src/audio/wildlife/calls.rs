//! One-shot events inferred only from adjacent public snapshots. The
//! inventory copy used to draw a courier never enters the mixer.
use super::{Creature::*, Sound, Voice, sample_clip};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Action {
    TakeOff,
    Prepare,
    SnapHorn,
    Jump,
    Breach,
    Splash,
    Play,
    Deliver,
    Receive,
    Return,
    Feed,
    Attack,
    Repair,
    Crack,
    Warn,
    Roll,
    Close,
    Peek,
    Open,
    Brush,
    Shed,
    Deflect,
    Shake,
    Spit,
    Purr,
    Beg,
    Imitate(u8),
}

pub(super) fn change(track: &super::Track, e: &super::ActorView) -> Option<Sound> {
    use Action::*;
    use rustcraft_survival::life::{
        Form, GoatPose,
        form::{Horns, Roll as Shell},
    };
    let before = track.form;
    let after = e.form;
    let armor = after.armor();
    let prior = before.armor();
    let swim = after.dolphin();
    let last = before.dolphin();
    Some(Sound::Action(match track.kind {
        Goat if matches!(
            (before.horns(), after.horns()),
            (Horns::Both, Horns::Left | Horns::Right) | (Horns::Left | Horns::Right, Horns::None)
        ) =>
        {
            SnapHorn
        }
        Goat if track.goat == GoatPose::Crouching && e.goat_airborne() => Jump,
        PolarBear if !track.warning && e.bear_warning() => Warn,
        Armadillo if armor.deflected && !prior.deflected => Deflect,
        Armadillo if armor.fed && !prior.fed => Feed,
        Armadillo if armor.brushed && !prior.brushed => Brush,
        Armadillo if armor.shed && !prior.shed => Shed,
        Armadillo if armor.peeking && !prior.peeking => Peek,
        Armadillo if armor.roll != prior.roll => match armor.roll {
            Shell::Closing => Roll,
            Shell::Closed => Close,
            Shell::Opening => Open,
            Shell::Open => return None,
        },
        Allay if !track.holding && e.allay().holding => Receive,
        Allay if track.holding && !e.allay().holding => Return,
        Bat if before == Form::Hanging && after != Form::Hanging => TakeOff,
        Dolphin if swim.fed && !last.fed => Feed,
        Dolphin if swim.playing && !last.playing => Play,
        Dolphin if swim.breaching && !last.breaching => Breach,
        Dolphin if swim.wet && !last.wet && last.breaching => Splash,
        _ => return None,
    }))
}

pub(super) fn samples(v: Voice, gain: f32) -> Option<Vec<f32>> {
    use self::Action::*;
    use Sound::*;
    if matches!(v.kind, Cat | Ocelot | Parrot) {
        return super::perch::samples(v, gain);
    }
    if matches!(v.kind, Wolf | Armadillo) {
        return super::companions::samples(v, gain);
    }
    // Keep pitch variation independent of the item / submerged flag.
    let alternative = v.seed & (1 << 31) != 0;
    let (clip, rate, level): (&[u8], f32, f32) = match (v.kind, v.sound) {
        // Bit 30 carries the voice, independent of coat and sound variation.
        (Goat, Idle | Lost) if v.seed & (1 << 30) != 0 && (alternative || v.sound == Lost) => {
            (include_bytes!("alpine/yell.ulaw"), 1., 0.48)
        }
        (Goat, Idle | Hurt) if v.seed & (1 << 30) != 0 => {
            (include_bytes!("alpine/alarm.ulaw"), 0.86, 0.51)
        }
        (Goat, Idle) if v.young => (include_bytes!("alpine/kid.ulaw"), 0.72, 0.28),
        (Goat, Idle) if alternative => (include_bytes!("alpine/chirp.ulaw"), 0.94, 0.27),
        (Goat, Idle) => (include_bytes!("alpine/call.ulaw"), 1., 0.32),
        (Goat, Motion) if alternative => (include_bytes!("alpine/step.ulaw"), 1., 0.36),
        (Goat, Motion) => (include_bytes!("alpine/hoof.ulaw"), 1., 0.39),
        (Goat, Hurt) => (include_bytes!("alpine/hurt.ulaw"), 1.12, 0.45),
        (Goat, Lost) => (include_bytes!("alpine/hurt.ulaw"), 0.73, 0.56),
        (Goat, Action(Jump)) => (include_bytes!("alpine/grit.ulaw"), 0.87, 0.48),
        (Goat, Action(Prepare)) if v.seed & (1 << 30) != 0 => {
            (include_bytes!("alpine/alarm.ulaw"), 0.77, 0.52)
        }
        (Goat, Action(Prepare)) => (include_bytes!("alpine/lower.ulaw"), 0.83, 0.57),
        (Goat, Action(SnapHorn)) => (include_bytes!("alpine/break.ulaw"), 1., 0.82),
        (Goat, Action(Attack)) if v.young => (include_bytes!("alpine/clop.ulaw"), 0.98, 0.53),
        (Goat, Action(Attack)) if alternative => (include_bytes!("alpine/knock.ulaw"), 1.1, 0.67),
        (Goat, Action(Attack)) => (include_bytes!("alpine/butt.ulaw"), 1.07, 0.71),
        (PolarBear, Idle) if v.young && alternative => {
            (include_bytes!("frost/call.ulaw"), 0.63, 0.24)
        }
        (PolarBear, Idle) if v.young => (include_bytes!("frost/cub.ulaw"), 0.62, 0.24),
        (PolarBear, Idle) if alternative => (include_bytes!("frost/sniff.ulaw"), 1., 0.40),
        (PolarBear, Idle) => (include_bytes!("frost/breath.ulaw"), 0.91, 0.40),
        (PolarBear, Motion) if alternative => (include_bytes!("frost/crunch.ulaw"), 0.94, 0.24),
        (PolarBear, Motion) => (include_bytes!("frost/plant.ulaw"), 1., 0.23),
        (PolarBear, Action(Warn)) if alternative => (include_bytes!("frost/warn.ulaw"), 1., 0.66),
        (PolarBear, Action(Warn)) => (include_bytes!("frost/roar.ulaw"), 0.95, 0.58),
        (PolarBear, Hurt) => (include_bytes!("frost/hurt.ulaw"), 1., 0.58),
        (PolarBear, Lost) => (include_bytes!("frost/lost.ulaw"), 1., 0.52),
        (IronGolem, Motion) if alternative => (include_bytes!("forge/tread.ulaw"), 1., 0.24),
        (IronGolem, Motion) => (include_bytes!("forge/plant.ulaw"), 1., 0.24),
        (IronGolem, Action(Attack)) if alternative => {
            (include_bytes!("forge/launch.ulaw"), 1., 0.54)
        }
        (IronGolem, Action(Attack)) => (include_bytes!("forge/heave.ulaw"), 1., 0.54),
        (IronGolem, Action(Crack)) => (include_bytes!("forge/crack.ulaw"), 1., 0.65),
        (IronGolem, Action(Repair)) => (include_bytes!("forge/hammer.ulaw"), 1., 0.50),
        (IronGolem, Hurt) => (include_bytes!("forge/dent.ulaw"), 0.71, 0.59),
        (IronGolem, Lost) => (include_bytes!("forge/break.ulaw"), 0.84, 0.69),
        (CopperGolem, Motion) if alternative => (include_bytes!("forge/tick.ulaw"), 1., 0.51),
        (CopperGolem, Motion) => (include_bytes!("forge/pot.ulaw"), 1., 0.51),
        (CopperGolem, Hurt) => (include_bytes!("forge/dent.ulaw"), 1.16, 0.56),
        (CopperGolem, Lost) => (include_bytes!("forge/clatter.ulaw"), 1., 0.73),
        (Allay, Idle) if alternative => (include_bytes!("calls/purr.ulaw"), 0.94, 0.38),
        (Allay, Idle) => (include_bytes!("calls/wonder.ulaw"), 0.86, 0.40),
        (Allay, Action(Receive)) => (include_bytes!("calls/receive.ulaw"), 1., 0.54),
        (Allay, Action(Return)) => (include_bytes!("calls/return.ulaw"), 1., 0.36),
        (Allay, Action(Deliver)) => (include_bytes!("calls/throw.ulaw"), 1., 0.29),
        (Allay, Hurt) => (include_bytes!("calls/startle.ulaw"), 1., 0.55),
        (Allay, Lost) => (include_bytes!("calls/fade.ulaw"), 0.92, 0.48),
        (Bat, Action(TakeOff)) => (include_bytes!("calls/flurry.ulaw"), 1., 0.57),
        (Bat, Motion) => (include_bytes!("calls/flutter.ulaw"), 1., 0.31),
        (Bat, Idle) if alternative => (include_bytes!("calls/peep.ulaw"), 0.95, 0.76),
        (Bat, Idle) => (include_bytes!("calls/tweet.ulaw"), 0.95, 0.76),
        (Bat, Hurt) => (include_bytes!("calls/tweet.ulaw"), 1.17, 0.84),
        (Bat, Lost) => (include_bytes!("calls/peep.ulaw"), 0.53, 0.89),
        (Dolphin, Action(Feed)) => (include_bytes!("calls/gulp.ulaw"), 1., 0.39),
        (Dolphin, Action(Attack)) => (include_bytes!("calls/chatter.ulaw"), 1., 0.46),
        (Dolphin, Motion) => (include_bytes!("calls/stroke.ulaw"), 1., 0.44),
        (Dolphin, Idle) if alternative => (include_bytes!("calls/echo.ulaw"), 1., 0.19),
        (Dolphin, Idle) => (include_bytes!("calls/whistle.ulaw"), 1.13, 0.34),
        (Dolphin, Action(Breach)) => (include_bytes!("calls/whistle.ulaw"), 0.85, 0.42),
        (Dolphin, Action(Splash)) => (include_bytes!("calls/plunge.ulaw"), 1., 0.50),
        (Dolphin, Action(Play)) => (include_bytes!("calls/play.ulaw"), 1.12, 0.42),
        (Dolphin, Hurt) => (include_bytes!("calls/rasp.ulaw"), 1.22, 0.48),
        (Dolphin, Lost) => (include_bytes!("calls/rasp.ulaw"), 0.78, 0.55),
        _ => return None,
    };
    let pitch = 0.955 + 0.09 * ((v.seed & 255) as f32 / 255.);
    Some(sample_clip(
        clip,
        rate * pitch * if v.young { 1.34 } else { 1. },
        gain * level,
    ))
}
