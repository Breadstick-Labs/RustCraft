//! Listen to the same visible residents as the renderer. Observations are
//! transient, keyed by resident ID, never by the order in a snapshot.
use super::{Audio, Cue};
use glam::Vec3;
use rustcraft_survival::life::{Body, Creature, Creature::*, Entity, recovery::VillageView};
use std::collections::HashMap;

mod bee;
mod voice;
pub(super) use voice::render;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Sound {
    Motion,
    Alarm,
    Pollinate,
    Idle,
    Inflate,
    Deflate,
    Hurt,
    Squirt,
    Sting,
    Lost,
    Treatment,
    Recovered,
    Release,
    Hiss,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Voice {
    kind: Creature,
    young: bool,
    sound: Sound,
    seed: u32,
}

struct Track {
    signal: rustcraft_survival::life::MobSignal,
    kind: Creature,
    at: Vec3,
    health: u8,
    tick: u64,
    stride: f32,
    idle: u64,
    treating: Option<bool>,
    inflation: u8,
}

#[derive(Default)]
pub(super) struct Nearby {
    last: Option<(u64, Vec3)>,
    residents: HashMap<u64, Track>,
    seats: std::collections::HashSet<[u32; 3]>,
    rolling: super::freight::Rolling,
    riding: super::freight::Riding,
    next_motion: u64,
    yaw: f32,
    pan: f32,
    next_voice: u64,
    next_idle: u64,
}

fn draw(id: u64, tick: u64) -> u32 {
    let x = id.wrapping_mul(0x9e3779b97f4a7c15) ^ tick;
    let x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    (x ^ (x >> 31)) as u32
}

impl Track {
    fn listen(&mut self, now: u64, at: Vec3, health: u8, id: u64) -> Option<Sound> {
        let ticks = now - self.tick;
        if ticks == 0 {
            return None;
        }
        self.tick = now;
        let delta = at - std::mem::replace(&mut self.at, at);
        let before = std::mem::replace(&mut self.health, health);
        // The simulation shows a defeated body briefly. A missing ID can
        // just as easily mean a crowded snapshot or a change of distance.
        if health == 0 {
            return (before > 0).then_some(Sound::Lost);
        }
        if health < before {
            self.idle = now.saturating_add(130 + u64::from(draw(id, now) % 128));
            return Some(Sound::Hurt);
        }
        if self.kind == Bee {
            self.stride = delta.x.hypot(delta.z) / ticks as f32;
            if self.inflation & 8 != 0 {
                if now >= self.idle {
                    self.idle = now.saturating_add(40);
                    return Some(Sound::Pollinate);
                }
                return None;
            }
            if self.stride > 0. && self.stride <= 0.5 {
                return Some(if self.inflation & 2 != 0 {
                    Sound::Alarm
                } else {
                    Sound::Motion
                });
            }
            return None;
        }
        // No chatter or footsteps while schooling. Only a land flop
        // has the distinct upward impulse of 0.36 blocks in one tick.
        if self.kind.fish() {
            return (ticks == 1
                && (delta.y - 0.36).abs() < 0.001
                && (delta.x.hypot(delta.z) - 0.24).abs() < 0.001)
                .then_some(Sound::Motion);
        }
        if now >= self.idle && !matches!(self.kind, Creeper | SnowGolem | Slime | MagmaCube) {
            self.idle = self
                .idle
                .saturating_add(130 + u64::from(draw(id, self.idle) % 128));
            return Some(Sound::Idle);
        }

        // No support bit travels on the wire. Count short level strides,
        // swimming strokes and the start of an upward hop, never a warp.
        let distance = delta.x.hypot(delta.z);
        let limit = if self.kind == Horse { 0.8 } else { 0.27 };
        if distance > limit * ticks as f32 {
            self.stride = 0.;
            return None;
        }
        let spacing = match self.kind {
            Blaze | Breeze | Ghast | HappyGhast | Enderman | GlowSquid | Shulker => return None,
            Slime | MagmaCube => {
                let lift = if self.kind == Slime { 0.24 } else { 0.32 };
                return ((delta.y - lift).abs() < 0.001).then_some(Sound::Motion);
            }
            Squid => 1.7,
            Chicken | Silverfish | CaveSpider => 0.78,
            Horse => 1.81,
            Cow | Mooshroom => 1.42,
            _ => 1.16,
        };
        if self.kind == Squid && delta.length() <= 0.3 * ticks as f32 {
            self.stride += delta.length();
        } else if delta.y.abs() < 0.055 {
            self.stride += distance;
        }
        if self.stride >= spacing {
            self.stride %= spacing;
            return Some(Sound::Motion);
        }
        None
    }
}

impl Audio {
    pub fn reset_wildlife(&mut self) {
        self.wildlife = Nearby::default();
    }

    pub fn listener_yaw(&mut self, yaw: f32) {
        self.wildlife.yaw = yaw;
    }

    /// Call after wildlife so the interior layer shares wheel speeds.
    pub fn ride_sounds(
        &mut self,
        entities: &[Entity],
        now: u64,
        feet: [f32; 3],
        eye: Option<Vec3>,
        volume: f32,
        world: &rustcraft_voxel::World,
    ) {
        let nearby = &mut self.wildlife;
        if !volume.is_finite() || volume <= 0. {
            nearby.riding = Default::default();
            return;
        }
        let water = |point: Vec3| {
            world
                .loaded_block(point.floor().as_ivec3().to_array())
                .is_some_and(|b| b.is_water())
        };
        if let Some((at, level)) = nearby.riding.stroke(entities, now, feet.into()) {
            let wet = water(at - Vec3::Y * 0.05) || water(at);
            self.play(
                Cue::Paddle(wet),
                volume.min(1.) * level * if wet { 0.8 } else { 1. },
            );
        }
        if let Some(eye) = eye
            && let Some(level) = self.wildlife.rolling.inside(now, feet.into())
        {
            self.play(Cue::InsideCart(water(eye)), volume.min(1.) * level);
        }
    }

    pub fn wildlife(
        &mut self,
        entities: &[Entity],
        now: u64,
        feet: [f32; 3],
        volume: f32,
        village: &VillageView,
    ) {
        let fresh = self.wildlife.last.is_none_or(|(tick, _)| now > tick);
        if let Some((voice, level)) = self.wildlife.sample(entities, now, feet, volume, village) {
            let cue = match voice.sound {
                Sound::Treatment => Cue::Ignite,
                Sound::Recovered => Cue::Grow,
                _ if self.wildlife.pan.abs() > 0.01 => Cue::Positioned(voice, self.wildlife.pan),
                _ => Cue::Wildlife(voice),
            };
            self.play(cue, level);
        }
        if fresh && let Some((pitch, level)) = self.wildlife.rolling.mix(now) {
            self.play(Cue::Freight(pitch), level * volume.min(1.));
        }
    }
}

impl Nearby {
    fn sample(
        &mut self,
        entities: &[Entity],
        now: u64,
        feet: [f32; 3],
        volume: f32,
        village: &VillageView,
    ) -> Option<(Voice, f32)> {
        let listener = Vec3::from(feet);
        if let Some((tick, previous)) = self.last {
            if now <= tick {
                return None;
            }
            // A gap of N ticks can contain events at most N - 1 ticks old.
            if now - tick > rustcraft_voxel::SOUND_WINDOW
                || previous.distance_squared(listener) > 64.
            {
                self.residents.clear();
                self.rolling = Default::default();
                self.riding = Default::default();
            }
        }
        self.last = Some((now, listener));
        if !volume.is_finite() || volume <= 0. || !listener.is_finite() {
            self.residents.clear();
            self.rolling = Default::default();
            return None;
        }

        // A passenger can appear before the hull in a snapshot. Only
        // ground travel should accumulate toward the next footstep.
        self.seats.clear();
        for e in entities.iter().take(512) {
            if let Body::Vehicle(kind, yaw) = e.body {
                let view = rustcraft_voxel::vehicles::VehicleView {
                    id: e.id,
                    kind,
                    yaw,
                    at: e.at,
                };
                for (_, feet) in crate::machine_art::occupied_seats(view, e.fleece) {
                    self.seats.insert(feet.map(f32::to_bits));
                }
            }
        }
        let mut chosen: Option<(Voice, f32)> = None;
        // Match the Life::visible limit even for a larger incoming list.
        for e in entities.iter().take(512) {
            let (kind, young) = match e.body {
                Body::Vehicle(kind, _) if !kind.boat() => {
                    self.rolling.hear(e.id, now, listener, e.at.into());
                    continue;
                }
                Body::Creature(k) => (k, false),
                Body::Young(k) => (k, true),
                Body::SaddledPig => (Pig, false),
                Body::ChargedCreeper => (Creeper, false),
                _ => continue,
            };
            if kind == Bee && e.fleece & !15 != 0 {
                continue;
            }
            let at = Vec3::from(e.at);
            let d2 = listener.distance_squared(at);
            if !d2.is_finite() || d2 >= 16. * 16. {
                continue;
            }
            let treating = if kind == Zombie && e.zombie_villager().is_some() {
                village.patient(e.id).map(|p| p.remaining > 0)
            } else {
                None
            };
            let first = || Track {
                treating,
                signal: Default::default(),
                inflation: e.fleece,
                kind,
                at,
                tick: now,
                health: e.health,
                stride: 0.,
                // Anchor to the simulation second. Adjacent join frames
                // get the same first call, still at least 45 ticks away.
                idle: (now - now % 20).saturating_add(64 + u64::from(draw(e.id, now / 20) % 100)),
            };
            let track = self.residents.entry(e.id).or_insert_with(first);
            // Observe only transitions for the same live resident. A patient
            // first seen during treatment or after a rejoin is silent.
            let change = match (track.treating, treating) {
                _ if track.health == 0 || e.health == 0 => None,
                _ if track.kind == Bee && kind == Bee && track.tick != now => {
                    // A first frame with the stinger missing is silent.
                    if track.inflation & 4 == 0 && e.fleece & 4 != 0 {
                        Some(Sound::Sting)
                    } else {
                        if track.inflation & 8 == 0 && e.fleece & 8 != 0 {
                            track.idle = now;
                        }
                        None
                    }
                }
                // A recent squirt combines the hurt tone with a jet of
                // bubbles. A dark appearance alone must never replay it.
                _ if track.kind == GlowSquid
                    && kind == GlowSquid
                    && e.health < track.health
                    && e.ink_age()
                        .is_some_and(|age| u64::from(age) < now - track.tick) =>
                {
                    Some(Sound::Squirt)
                }
                _ if track.kind == Pufferfish
                    && kind == Pufferfish
                    && track.inflation != e.fleece =>
                {
                    Some(if track.inflation < e.fleece {
                        Sound::Inflate
                    } else {
                        Sound::Deflate
                    })
                }
                (Some(false), Some(true)) => Some(Sound::Treatment),
                (Some(true), None) if kind == Villager && village.dizzy.contains(&e.id) => {
                    Some(Sound::Recovered)
                }
                _ => None,
            };
            track.treating = treating;
            track.inflation = e.fleece;
            if track.kind != kind {
                *track = first();
            }
            // A sparse frame can cross a due time. Retain the intended
            // inflection and next due time instead of drifting each call.
            if !self.seats.is_empty() && self.seats.contains(&e.at.map(f32::to_bits)) {
                track.at = at;
                track.stride = 0.;
            }
            let due = track.idle;
            let heard = track.listen(now, at, e.health, e.id).filter(|sound| {
                // Tadpoles have neither a croak nor footsteps.
                !(young && kind == Frog && matches!(sound, Sound::Idle | Sound::Motion))
            });
            use rustcraft_survival::life::MobSignal::{Fuse, Strike};
            let old = std::mem::replace(&mut track.signal, e.mob_signal());
            let warning = match (kind, old, track.signal) {
                (Creeper, Fuse(_), Fuse(_)) | (Skeleton | Stray | Bogged, Strike(_), Strike(_)) => {
                    None
                }
                (Creeper, _, Fuse(_)) => Some(Sound::Hiss),
                (Skeleton | Stray | Bogged, _, Strike(_)) => Some(Sound::Release),
                _ => None,
            };
            let Some(sound) = warning.or(change).or(heard) else {
                continue;
            };
            // Consume every transition, even when another resident gets
            // the slot. A crowded pasture never builds a backlog of calls.
            let (range, level) = match sound {
                Sound::Hiss => (16., 1.),
                Sound::Release => (16., 0.8),
                Sound::Inflate | Sound::Deflate if now >= self.next_motion => (10., 0.60),
                Sound::Motion | Sound::Alarm if kind == Bee && now >= self.next_motion => {
                    let motion = 1.2 * track.stride.min(0.5);
                    if sound == Sound::Alarm {
                        (10., 0.8 * motion)
                    } else {
                        let level =
                            [0.60, 0.60, 0.65, 0.65, 0.70, 0.75][(draw(e.id, now) % 6) as usize];
                        (6., level * motion)
                    }
                }
                Sound::Pollinate if now >= self.next_idle => (12., 0.8),
                Sound::Sting if now >= self.next_voice => (16., 1.),
                Sound::Hurt | Sound::Lost if kind == Bee && now >= self.next_voice => (16., 0.4),
                Sound::Motion if now >= self.next_motion => match kind {
                    Zombie | Husk | Spider | Skeleton | Stray | Bogged | CaveSpider | Creeper
                    | Pigman | Silverfish => (13., 0.48),
                    _ => (9., 0.27),
                },
                Sound::Idle if now >= self.next_idle => {
                    (16., if kind == GlowSquid { 1. } else { 0.62 })
                }
                Sound::Hurt | Sound::Squirt | Sound::Lost if now >= self.next_voice => {
                    (16., if kind == GlowSquid { 1. } else { 0.9 })
                }
                Sound::Treatment | Sound::Recovered => (16., 0.65),
                _ => continue,
            };
            let mut seed = draw(e.id, if sound == Sound::Idle { due } else { now });
            if kind == Bee && matches!(sound, Sound::Motion | Sound::Alarm) {
                let speed = (track.stride * 510.).round() as u32;
                seed = (seed & 0x00ff_ffff) | (speed.min(255) << 24);
            }
            let gain = level * (1. - d2.sqrt() / range);
            if gain > 0. && chosen.is_none_or(|(v, g)| (sound, gain, seed) > (v.sound, g, v.seed)) {
                let delta = at - listener;
                let (s, c) = self.yaw.sin_cos();
                self.pan = 0.84 * (delta.x * c + delta.z * s) / delta.x.hypot(delta.z).max(0.5);
                chosen = Some((
                    Voice {
                        kind,
                        young,
                        sound,
                        seed,
                    },
                    gain,
                ));
            }
        }
        self.residents.retain(|_, t| t.tick == now);
        let (voice, gain) = chosen?;
        match voice.sound {
            Sound::Hiss | Sound::Release => {}
            Sound::Motion | Sound::Alarm | Sound::Inflate | Sound::Deflate => {
                self.next_motion = now.saturating_add(5)
            }
            Sound::Idle | Sound::Pollinate => self.next_idle = now.saturating_add(42),
            Sound::Hurt
            | Sound::Sting
            | Sound::Squirt
            | Sound::Lost
            | Sound::Treatment
            | Sound::Recovered => {
                self.next_voice = now.saturating_add(5);
                self.next_idle = now.saturating_add(42);
            }
        }
        Some((voice, gain * volume.min(1.)))
    }
}

#[test]
fn seated_passengers_keep_their_voices_without_walking() {
    use rustcraft_survival::life::Life;
    use rustcraft_voxel::vehicles::{VehicleKind, VehicleView};
    let mut life = Life::default();
    life.entity([0.; 3], Body::Creature(Chicken), 4);
    life.entity([0.; 3], Body::Vehicle(VehicleKind::Boat, 1.35), 1);
    let mut scene = Nearby::default();
    let mut walked = false;
    for tick in 0..30 {
        let at = [0.15 * tick as f32, 0., 0.];
        let view = VehicleView {
            id: 2,
            kind: VehicleKind::Boat,
            yaw: 1.35,
            at,
        };
        life.entities[0].at = view.seat(1).unwrap();
        life.entities[1].at = at;
        life.entities[1].fleece = if tick < 18 { 0x72 } else { 0x71 };
        if tick == 12 {
            life.entities[0].health -= 1;
        }
        let sound = scene
            .sample(&life.entities, tick, at, 1., &VillageView::default())
            .map(|v| v.0.sound);
        if tick < 18 {
            assert_eq!(sound, (tick == 12).then_some(Sound::Hurt));
        } else {
            walked |= sound == Some(Sound::Motion);
        }
    }
    assert!(walked);
}
