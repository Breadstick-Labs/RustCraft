//! Select a call from the observed public pose. The observer never mutates
//! a resident or rolls gameplay randomness to choose audio.
use super::{
    ActorView,
    Creature::*,
    Sound, Voice,
    calls::Action::{self as Cue, Attack, Shake},
    sample_clip,
};

pub(super) fn wolf_voice(e: &ActorView, young: bool, seed: u32) -> u32 {
    let bank = if young { 0 } else { Wolf.voice(e.fleece) };
    let mood = if e.wolf_angry() {
        1
    } else if seed.is_multiple_of(3) {
        if e.bonded() && e.health < 20 { 3 } else { 2 }
    } else {
        0
    };
    u32::from(bank) << 29 | mood << 27 | (seed & 0x07ff_ffff)
}

fn wolf(v: Voice) -> Option<(&'static [u8], f32, f32)> {
    use Sound::*;
    let bank = if v.young {
        0
    } else {
        (v.seed >> 29).min(6) as usize
    };
    let register = [1., 0.93, 0.82, 1.19, 0.88, 1.08, 0.97][bank];
    // Steps and shaking are shared across packs and voices. Young wolves
    // have their own bark even when both parents have an adult variant.
    Some(match v.sound {
        Motion => (include_bytes!("den/paws.ulaw"), 1., 0.22),
        Action(Shake) => (include_bytes!("den/wring.ulaw"), 0.92, 0.82),
        Action(Attack) => (include_bytes!("den/snap.ulaw"), register, 0.42),
        Hurt => (include_bytes!("den/yelp.ulaw"), register, 0.41),
        Lost => (include_bytes!("den/whine.ulaw"), register * 0.78, 0.47),
        Idle => match (v.seed >> 27) & 3 {
            1 => (include_bytes!("den/snarl.ulaw"), register, 0.30),
            2 => (include_bytes!("den/pant.ulaw"), register, 0.28),
            3 => (include_bytes!("den/whine.ulaw"), register, 0.29),
            _ if v.young => (include_bytes!("den/yip.ulaw"), 0.84, 0.29),
            _ => match bank {
                1 => (include_bytes!("den/angry.ulaw"), 1., 0.37),
                2 => (include_bytes!("den/big.ulaw"), 1., 0.34),
                3 => (include_bytes!("den/cute.ulaw"), 1., 0.38),
                4 => (include_bytes!("den/grump.ulaw"), 1., 0.42),
                5 => (include_bytes!("den/puglin.ulaw"), 1., 0.57),
                6 => (include_bytes!("den/sad.ulaw"), 1., 0.32),
                _ => (include_bytes!("den/bark.ulaw"), 1., 0.39),
            },
        },
        _ => return None,
    })
}

fn armadillo(v: Voice) -> Option<(&'static [u8], f32, f32)> {
    use self::Cue::*;
    use Sound::*;
    Some(match v.sound {
        Motion => (include_bytes!("den/scuff.ulaw"), 1., 0.23),
        Idle if v.seed & 256 != 0 => (include_bytes!("den/tiny.ulaw"), 1., 0.34),
        Idle => (include_bytes!("den/snout.ulaw"), 1., 0.33),
        Action(Roll) => (include_bytes!("den/curl.ulaw"), 1.72, 0.44),
        Action(Close) => (include_bytes!("den/bristle.ulaw"), 1.15, 0.55),
        Action(Peek) => (include_bytes!("den/shelter.ulaw"), 1., 0.38),
        Action(Open) => (include_bytes!("den/unroll.ulaw"), 0.89, 0.39),
        Action(Brush) => (include_bytes!("den/rub.ulaw"), 1.16, 0.47),
        Action(Shed) => (include_bytes!("den/flake.ulaw"), 1., 0.47),
        Action(Feed) => (include_bytes!("den/munch.ulaw"), 1., 0.77),
        Action(Deflect) => (include_bytes!("den/crunch.ulaw"), 1., 0.59),
        Hurt => (include_bytes!("den/squeal.ulaw"), 1., 0.48),
        Lost => (include_bytes!("den/squeal.ulaw"), 0.61, 0.55),
        _ => return None,
    })
}

pub(super) fn samples(v: Voice, gain: f32) -> Option<Vec<f32>> {
    let (clip, rate, level) = match v.kind {
        Wolf => wolf(v)?,
        Armadillo => armadillo(v)?,
        _ => return None,
    };
    let pitch = 0.955 + 0.09 * ((v.seed & 255) as f32 / 255.);
    let child = if v.young { 1.34 } else { 1. };
    Some(sample_clip(clip, rate * pitch * child, gain * level))
}
