//! Listen to the same visible residents as the renderer. Observations are
//! transient, keyed by resident ID, never by the order in a snapshot.
use super::{Audio, Cue};
use glam::Vec3;
use rustcraft_survival::life::{
    ActorView, Body, Creature, Creature::*, Form, GoatPose, recovery::VillageView,
};
use std::collections::HashMap;

mod bank;
mod bee;
mod calls;
mod cast;
mod companions;
mod cube;
mod launch;
mod perch;
mod voice;
pub(super) use bank::sample_clip;
pub(crate) use perch::head_call;
pub(super) use voice::render;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Sound {
    Motion,
    Alarm,
    Pollinate,
    Idle,
    Contact(cube::Contact),
    Inflate,
    Deflate,
    Action(calls::Action),
    Eat,
    Saddle,
    Unsaddle,
    Hurt,
    Squirt,
    Sting,
    Lost,
    Treatment,
    Recovered,
    Cast(cast::Cast),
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
    health: u16,
    tick: u64,
    stride: f32,
    idle: u64,
    treating: Option<bool>,
    form: Form,
    goat: GoatPose,
    warning: bool,
    holding: bool,
    cracks: u8,
    saddled: bool,
    shake: Option<u8>,
    presence: perch::Presence,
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
    // Keep the three clearest simultaneous releases. Never queue a
    // missed transition for a later tick.
    volley: Vec<(Voice, f32, f32)>,
    // Separate from launches so a nearby wall hit cannot swallow a bowstring.
    impact: Option<(f32, u32, f32)>,
    // The chamber warning is independent of creature calls and attacks.
    warning: Option<(f32, bool, f32)>,
    next_idle: u64,
}

pub(super) fn balance(yaw: f32, delta: Vec3) -> f32 {
    let (s, c) = yaw.sin_cos();
    0.84 * (delta.x * c + delta.z * s) / delta.x.hypot(delta.z).max(0.5)
}

fn draw(id: u64, tick: u64) -> u32 {
    let x = id.wrapping_mul(0x9e3779b97f4a7c15) ^ tick;
    let x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    (x ^ (x >> 31)) as u32
}

impl Track {
    fn listen(&mut self, now: u64, at: Vec3, health: u16, id: u64, ridden: bool) -> Option<Sound> {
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
            self.idle = now.saturating_add(perch::pause(self.kind, id, now, ridden));
            return Some(Sound::Hurt);
        }
        if self.kind == Bee {
            self.stride = delta.x.hypot(delta.z) / ticks as f32;
            if self.form.bee().foraging {
                if now >= self.idle {
                    self.idle = now.saturating_add(40);
                    return Some(Sound::Pollinate);
                }
                return None;
            }
            if self.stride > 0. && self.stride <= 0.5 {
                return Some(if self.form.bee().angry {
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
        if now >= self.idle
            && !self.kind.is_display()
            && !matches!(
                self.kind,
                Creeper
                    | SnowGolem
                    | Slime
                    | MagmaCube
                    | IronGolem
                    | CopperGolem
                    | SulfurCube
                    | Giant
            )
        {
            let roll = draw(id, self.idle);
            self.idle = self
                .idle
                .saturating_add(perch::pause(self.kind, id, self.idle, ridden));
            if self.kind != Bat || self.form != Form::Hanging || roll.is_multiple_of(4) {
                return Some(Sound::Idle);
            }
        }
        if self.kind == Parrot {
            return self
                .presence
                .movement(&mut self.stride, delta.length(), ticks as f32);
        }
        if self.kind == Bat {
            if self.form == Form::Hanging || delta.length_squared() < 0.0001 {
                self.stride = 0.;
            } else {
                self.stride += ticks as f32;
                if self.stride >= 30. {
                    self.stride %= 30.;
                    return Some(Sound::Motion);
                }
            }
            return None;
        }

        // Measure a swimmer in three dimensions, including the ascent.
        // A dry slide, breach or large correction resets the stroke.
        if self.kind == Dolphin {
            if !self.form.dolphin().wet || delta.length() > 0.5 * ticks as f32 {
                self.stride = 0.;
            } else {
                self.stride += delta.length();
                if self.stride >= 1.7 {
                    self.stride %= 1.7;
                    return Some(Sound::Motion);
                }
            }
            return None;
        }

        // Count short level strides and swimming strokes. Cubes have
        // authoritative contact edges separate from these distances.
        let distance = delta.x.hypot(delta.z);
        let limit = if self.kind == Horse { 0.8 } else { 0.27 };
        if distance > limit * ticks as f32 {
            self.stride = 0.;
            return None;
        }
        let spacing = match self.kind {
            Blaze | Breeze | Ghast | HappyGhast | Enderman | GlowSquid | Shulker | Allay | Vex
            | Phantom | Bat | Wither | Giant => return None,
            Slime | MagmaCube | SulfurCube => return None,
            Squid | Guardian | ElderGuardian | Nautilus | ZombieNautilus => 1.7,
            Cat | Ocelot | Fox | Rabbit | Armadillo | Endermite => 0.72,
            Warden | IronGolem | Ravager | Camel | CamelHusk => 1.64,
            Chicken | Silverfish | CaveSpider => 0.78,
            Horse => 1.81,
            PolarBear => 1.05,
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

    pub fn needs_wildlife_origin(&self) -> bool {
        self.wildlife.last.is_none()
    }

    pub fn listener_yaw(&mut self, yaw: f32) {
        self.wildlife.yaw = yaw;
    }

    /// Call after wildlife so the interior layer shares wheel speeds.
    pub fn ride_sounds(
        &mut self,
        entities: &[ActorView],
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

    #[cfg(test)]
    pub fn wildlife(
        &mut self,
        entities: &[ActorView],
        now: u64,
        feet: [f32; 3],
        volume: f32,
        village: &VillageView,
    ) {
        self.wildlife_with_riders(entities, now, feet, volume, village, |_| false);
    }

    pub fn wildlife_with_riders(
        &mut self,
        entities: &[ActorView],
        now: u64,
        feet: [f32; 3],
        volume: f32,
        village: &VillageView,
        occupied: impl Fn(u64) -> bool,
    ) {
        let fresh = self.wildlife.last.is_none_or(|(tick, _)| now > tick);
        if let Some((voice, level)) = self
            .wildlife
            .sample_with_riders(entities, now, feet, volume, village, occupied)
        {
            let cue = match voice.sound {
                Sound::Treatment => Cue::Ignite,
                Sound::Recovered => Cue::Grow,
                _ if self.wildlife.pan.abs() > 0.01 => Cue::Positioned(voice, self.wildlife.pan),
                _ => Cue::Wildlife(voice),
            };
            self.play(cue, level);
            for i in 0..self.wildlife.volley.len() {
                let (shot, gain, pan) = self.wildlife.volley[i];
                self.play(Cue::Positioned(shot, pan), gain * volume.min(1.));
            }
        }
        if let Some((gain, armed, pan)) = self.wildlife.warning {
            use rustcraft_survival::life::ActionSound;
            let sound = if armed {
                ActionSound::FireCharge
            } else {
                ActionSound::Lunge
            };
            self.play(Cue::PositionedAction(sound, pan), gain * volume.min(1.));
        }
        if let Some((gain, seed, pan)) = self.wildlife.impact {
            self.play(Cue::Lodged(seed, pan), gain * volume.min(1.));
        }
        if fresh && let Some((pitch, level)) = self.wildlife.rolling.mix(now) {
            self.play(Cue::Freight(pitch), level * volume.min(1.));
        }
    }
}

impl Nearby {
    #[cfg(test)]
    fn sample(
        &mut self,
        entities: &[ActorView],
        now: u64,
        feet: [f32; 3],
        volume: f32,
        village: &VillageView,
    ) -> Option<(Voice, f32)> {
        self.sample_with_riders(entities, now, feet, volume, village, |_| false)
    }

    fn sample_with_riders(
        &mut self,
        entities: &[ActorView],
        now: u64,
        feet: [f32; 3],
        volume: f32,
        village: &VillageView,
        occupied: impl Fn(u64) -> bool,
    ) -> Option<(Voice, f32)> {
        self.volley.clear();
        self.impact = None;
        self.warning = None;
        let mut elapsed = 0;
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
            } else {
                elapsed = now - tick;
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
                for (_, feet) in crate::machine_art::occupied_seats(view, e.ride().seats) {
                    self.seats.insert(feet.map(f32::to_bits));
                }
            }
        }
        let mut chosen: Option<(Voice, f32)> = None;
        // Match the Life::visible limit even for a larger incoming list.
        for e in entities.iter().take(512) {
            if let Body::OminousItem { age, delay, .. } = e.body {
                // The preview has a frame-local ID. Derive onset and final
                // warning from its countdown instead of tracking that ID.
                let armed = age
                    .checked_sub(delay.saturating_sub(36))
                    .is_some_and(|since| u64::from(since) < elapsed);
                if armed || u64::from(age) < elapsed {
                    let delta = Vec3::from(e.at) - listener;
                    let gain = (1. - delta.length() / 16.) * if armed { 1. } else { 0.5 };
                    if gain > 0. && self.warning.is_none_or(|(g, _, _)| gain > g) {
                        self.warning = Some((gain, armed, balance(self.yaw, delta)));
                    }
                }
                continue;
            }
            if let Some(age) = e.arrow_impact_age() {
                // The impact belongs to the interval (previous, now]. The
                // same landed shaft may remain visible for a full minute.
                if u64::from(age) < elapsed {
                    let delta = Vec3::from(e.at) - listener;
                    let distance = delta.length();
                    let gain = 1. - distance / 16.;
                    let seed = draw(e.id, now.saturating_sub(u64::from(age)));
                    if gain > 0. && self.impact.is_none_or(|(g, s, _)| (gain, seed) > (g, s)) {
                        self.impact = Some((gain, seed, balance(self.yaw, delta)));
                    }
                }
                continue;
            }
            let (kind, young) = match e.body {
                Body::Vehicle(kind, _) if !kind.boat() => {
                    self.rolling.hear(e.id, now, listener, e.at.into());
                    continue;
                }
                Body::Creature(k) => (k, false),
                Body::Young(k) => (k, true),
                // A bite belongs to the trap's ID and world position, even
                // when its caster is out of earshot or already dead.
                Body::Shot {
                    kind: rustcraft_survival::life::ShotKind::Fangs,
                    ..
                } => (Evoker, false),
                _ => continue,
            };
            if kind == Bee && !e.valid_form() {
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
            let saddled = e.saddled();
            let first = || Track {
                saddled,
                shake: e.wolf_shake(),
                presence: perch::Presence::new(kind, e, now),
                treating,
                signal: Default::default(),
                form: e.form,
                goat: e.goat_pose(),
                warning: e.bear_warning(),
                holding: e.allay().holding,
                cracks: e.iron_cracks(),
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
            let phrase = if track.kind == kind
                && now > track.tick
                && matches!(kind, Cat | Ocelot | Parrot)
            {
                track
                    .presence
                    .hear(kind, e, now, now - track.tick, &mut track.stride)
            } else {
                None
            };
            let change = match (track.treating, treating) {
                _ if track.health == 0 || e.health == 0 => None,
                _ if kind == IronGolem
                    && track.kind == kind
                    && now > track.tick
                    && e.health > track.health =>
                {
                    Some(Sound::Action(calls::Action::Repair))
                }
                _ if kind == IronGolem
                    && track.kind == kind
                    && now > track.tick
                    && e.health < track.health
                    && e.iron_cracks() > track.cracks =>
                {
                    Some(Sound::Action(calls::Action::Crack))
                }
                _ if phrase.is_some() && e.health >= track.health => phrase,
                _ if kind == Wolf
                    && track.kind == kind
                    && e.health >= track.health
                    && track.shake.is_none()
                    && e.wolf_shake()
                        .is_some_and(|age| u64::from(age) < now - track.tick) =>
                {
                    Some(Sound::Action(calls::Action::Shake))
                }
                _ if matches!(kind, Allay | Armadillo | Bat | Dolphin | Goat | PolarBear)
                    && (kind != PolarBear || !young && e.bear_warning())
                    && track.kind == kind
                    && e.health >= track.health
                    && track.tick != now =>
                {
                    calls::change(track, e)
                        .filter(|sound| !young || *sound != Sound::Action(calls::Action::SnapHorn))
                }
                _ if kind == Pig
                    && track.kind == Pig
                    && track.tick != now
                    && e.health >= track.health =>
                {
                    use rustcraft_survival::life::MobSignal::Affection;
                    if track.saddled != saddled {
                        Some(if saddled {
                            Sound::Saddle
                        } else {
                            Sound::Unsaddle
                        })
                    } else if track.signal != Affection && e.mob_signal() == Affection {
                        Some(Sound::Eat)
                    } else {
                        None
                    }
                }
                _ if track.kind == Bee && kind == Bee && track.tick != now => {
                    // A first frame with the stinger missing is silent.
                    if !track.form.bee().spent && e.form.bee().spent {
                        Some(Sound::Sting)
                    } else {
                        if !track.form.bee().foraging && e.form.bee().foraging {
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
                    && track.form.puff() != e.form.puff() =>
                {
                    Some(if (track.form.puff() as u8) < e.form.puff() as u8 {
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
            let previous_form = std::mem::replace(&mut track.form, e.form);
            track.goat = e.goat_pose();
            track.warning = e.bear_warning();
            track.holding = e.allay().holding;
            track.cracks = e.iron_cracks();
            track.saddled = saddled;
            track.shake = e.wolf_shake();
            if track.kind != kind {
                *track = first();
            }
            // A sparse frame can cross a due time. Retain the intended
            // inflection and next due time instead of drifting each call.
            if !self.seats.is_empty() && self.seats.contains(&e.at.map(f32::to_bits)) {
                track.at = at;
                track.stride = 0.;
            }
            let elapsed = now - track.tick;
            let due = track.idle;
            let ridden = kind == HappyGhast && occupied(e.id);
            let heard = track
                .listen(now, at, e.health, e.id, ridden)
                .filter(|sound| {
                    // A feigning animal keeps its live track and hurt cues,
                    // but is as quiet as a tadpole between injuries.
                    if *sound == Sound::Idle && (track.presence.busy() || young && kind == Turtle) {
                        return false;
                    }
                    !((young && kind == Frog
                        || e.goat_airborne()
                        || e.goat_crouching()
                        || e.playing_dead()
                        || e.villager_sleeping()
                        || kind == Armadillo
                            && e.form.armor().roll != rustcraft_survival::life::form::Roll::Open)
                        && matches!(sound, Sound::Idle | Sound::Motion))
                });
            use rustcraft_survival::life::{
                MobSignal::{Draw, Drink, Fuse, Strike},
                Weapon,
            };
            let old = std::mem::replace(&mut track.signal, e.mob_signal());
            let cast = if let Some((_, age)) = e.projectile_sample() {
                // Store the previously seen age to suppress repeated views.
                // A whole ring receives at most one slot per observation.
                let age = age.min(22) as u8;
                track.signal = Draw(age);
                (e.health > 0
                    && age >= 8
                    && u64::from(age - 8) < elapsed
                    && matches!(old,Draw(n) if n<8))
                .then_some(cast::Cast::Snap)
            } else {
                cast::event(e, old, elapsed)
            };
            let warning = match (kind, old, track.signal) {
                (Goat, Draw(_), Draw(_)) => None,
                (Goat, _, Draw(age))
                    if e.health > 0
                        && u64::from(age) < elapsed
                        && age < 20
                        && heard != Some(Sound::Hurt) =>
                {
                    Some(Sound::Action(calls::Action::Prepare))
                }
                (Creeper, Fuse(_), Fuse(_)) => None,
                // A salvo crosses release every six ticks without a new draw.
                // Never infer a new shot from a stale repeated pose.
                (Blaze, Strike(prev), Strike(age))
                    if e.health > 0
                        && age < 6
                        && elapsed + u64::from(prev) == 6 + u64::from(age) =>
                {
                    Some(Sound::Release)
                }
                (_, Strike(_), Strike(_)) => None,
                (Witch | WanderingTrader, _, Drink(age))
                    if e.health > 0
                        && [7, 23].into_iter().any(|at| {
                            age >= at
                                && u64::from(age - at) < elapsed
                                && !matches!(old, Drink(prev) if prev >= at)
                        }) =>
                {
                    Some(Sound::Eat)
                }
                // Only sound a transition observed on a live track.
                // Loading beside an already primed pod must be silent.
                (Creeper, _, Fuse(_)) if elapsed > 0 && e.health > 0 => Some(Sound::Hiss),
                // A late snapshot may cross release, but an old follow-through
                // must be silent on join, unmute, teleport or reappearance.
                (_, _, Strike(age)) if e.health > 0 && u64::from(age) < elapsed => {
                    match (kind, e.weapon()) {
                        // A courier can collect and return in one tick, or
                        // send one from a larger stack. Neither changes
                        // the public "has cargo" bit.
                        (Allay, _) if e.allay().holding && heard != Some(Sound::Hurt) => {
                            Some(Sound::Action(calls::Action::Deliver))
                        }
                        (Dolphin | Wolf | IronGolem | Goat, _) if heard != Some(Sound::Hurt) => {
                            Some(Sound::Action(calls::Action::Attack))
                        }
                        (Illusioner, Weapon::Bow) if e.spell().is_none() => Some(Sound::Release),
                        (Skeleton | Stray | Bogged | Parched, Weapon::Bow)
                        | (Drowned, Weapon::Trident)
                        | (Pillager | Piglin, Weapon::Crossbow)
                        | (Witch | Ghast | Shulker | Breeze | SnowGolem | Llama | TraderLlama, _) => {
                            Some(Sound::Release)
                        }
                        // A close hit can interrupt ignition. Require the
                        // last observed charge to agree with a full windup.
                        (Blaze, _)
                            if matches!(old, Draw(n)
                            if u64::from(n)==(60+u64::from(age)).saturating_sub(elapsed)/3) =>
                        {
                            Some(Sound::Release)
                        }
                        // The same icy fighter can switch to a close swipe.
                        (Frostbite, Weapon::IceBall) if matches!(old, Draw(_)) => {
                            Some(Sound::Release)
                        }
                        _ => None,
                    }
                }
                _ => None,
            };
            let contact = if matches!(kind, Slime | MagmaCube | SulfurCube) {
                cube::event(e, kind, previous_form, old, elapsed)
            } else {
                None
            };
            let Some(sound) = warning
                .or_else(|| cast.map(Sound::Cast))
                .or(change)
                .or(heard)
                .or(contact)
            else {
                continue;
            };
            // Consume every transition, even when another resident gets
            // the slot. A crowded pasture never builds a backlog of calls.
            let (range, level) = match sound {
                Sound::Hiss | Sound::Eat | Sound::Unsaddle => (16., 1.),
                Sound::Saddle => (16., 0.5),
                Sound::Action(calls::Action::TakeOff) => (16., 0.45),
                Sound::Action(_) => (16., 1.),
                Sound::Motion if kind == Bat && now >= self.next_motion => (10., 0.16),
                Sound::Idle if kind == Bat && now >= self.next_idle => (16., 0.10),
                Sound::Hurt | Sound::Lost if kind == Bat && now >= self.next_voice => (16., 0.10),
                Sound::Motion if kind == Pig && now >= self.next_motion => {
                    (16., if young { 1. } else { 0.15 })
                }
                Sound::Motion if kind == Creeper && now >= self.next_motion => (16., 0.15),
                Sound::Contact(cube::Contact::Swallow | cube::Contact::Expel) => (16., 0.8),
                Sound::Contact(_) if now >= self.next_motion => (16., cube::level(e, young)),
                Sound::Hurt | Sound::Lost
                    if matches!(kind, Slime | MagmaCube | SulfurCube) && now >= self.next_voice =>
                {
                    (16., cube::level(e, young))
                }
                Sound::Cast(cast::Cast::Snap) => (16., 0.7),
                Sound::Cast(_) => (16., 1.),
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
                    Zombie | Husk | Spider | Skeleton | Stray | Bogged | Parched | CaveSpider
                    | Pigman | Silverfish => (13., 0.48),
                    _ => (9., 0.27),
                },
                Sound::Idle if now >= self.next_idle => (
                    16.,
                    if matches!(kind, GlowSquid | Pig) {
                        1.
                    } else {
                        0.62
                    },
                ),
                Sound::Hurt | Sound::Squirt | Sound::Lost if now >= self.next_voice => (
                    16.,
                    if matches!(kind, GlowSquid | Pig | Creeper) {
                        1.
                    } else {
                        0.9
                    },
                ),
                Sound::Treatment | Sound::Recovered => (16., 0.65),
                _ => continue,
            };
            let event = match (sound, track.signal) {
                (Sound::Idle, _) => due,
                (Sound::Action(calls::Action::Prepare), Draw(age)) => {
                    now.saturating_sub(u64::from(age))
                }
                (
                    Sound::Contact(
                        cube::Contact::Jump | cube::Contact::Land | cube::Contact::Bounce,
                    ),
                    _,
                ) => now.saturating_sub(e.cube_pulse().map_or(0, |p| u64::from(p.age()))),
                (Sound::Cast(cast::Cast::Snap), Draw(n)) => now.saturating_sub(u64::from(n - 8)),
                (
                    Sound::Cast(_)
                    | Sound::Release
                    | Sound::Action(calls::Action::Deliver | calls::Action::Attack),
                    Strike(age),
                ) => now.saturating_sub(u64::from(age)),
                _ => now,
            };
            let mut seed = perch::inflection(kind, e, young, draw(e.id, event));
            if kind == Goat {
                seed = (seed & !(1 << 30)) | (u32::from(e.form.voice()) << 30);
            }
            if kind == Wolf {
                seed = companions::wolf_voice(e, young, seed);
            }
            if matches!(kind, Allay | Dolphin) && sound == Sound::Idle {
                seed = (seed & 0x7fff_ffff)
                    | (u32::from(e.allay().holding || e.form.dolphin().wet) << 31);
            }
            if voice::pasture_call(kind, young, sound) {
                seed = (seed & 0x7fff_ffff) | (u32::from(e.form.voice()) << 31);
            }
            if kind == Pig {
                // The top two bits select a call bank, independently of
                // the coat. Steps, tack and piglet calls are shared.
                let bank = match (young, sound, e.form.voice()) {
                    (false, Sound::Idle | Sound::Eat | Sound::Lost | Sound::Hurt, code @ 1..=2) => {
                        code
                    }
                    _ => 0,
                };
                seed = (seed & 0x3fff_ffff) | (u32::from(bank) << 30);
            }
            if kind == Bee && matches!(sound, Sound::Motion | Sound::Alarm) {
                let speed = (track.stride * 510.).round() as u32;
                seed = (seed & 0x00ff_ffff) | (speed.min(255) << 24);
            }
            let gain = level * (1. - d2.sqrt() / range);
            if gain <= 0. {
                continue;
            }
            let pan = balance(self.yaw, at - listener);
            let voice = Voice {
                kind,
                young,
                sound,
                seed,
            };
            if sound == Sound::Release {
                // Rank all shots at the same precision as the principal slot.
                let slot = self
                    .volley
                    .partition_point(|(v, g, _)| (*g, v.seed) > (gain, seed));
                if slot < 3 {
                    self.volley.insert(slot, (voice, gain, pan));
                    self.volley.truncate(3);
                }
            }
            if chosen.is_none_or(|(v, g)| (sound, gain, seed) > (v.sound, g, v.seed)) {
                self.pan = pan;
                chosen = Some((voice, gain));
            }
        }
        self.residents.retain(|_, t| t.tick == now);
        let (voice, gain) = chosen?;
        if voice.sound == Sound::Release {
            // The strongest release already occupies the principal slot.
            self.volley.remove(0);
        }
        match voice.sound {
            Sound::Hiss | Sound::Release | Sound::Cast(_) | Sound::Action(_) => {}
            Sound::Contact(_) => self.next_motion = now.saturating_add(3),
            Sound::Motion | Sound::Alarm | Sound::Inflate | Sound::Deflate => {
                self.next_motion = now.saturating_add(5)
            }
            Sound::Idle | Sound::Pollinate => self.next_idle = now.saturating_add(42),
            Sound::Eat
            | Sound::Saddle
            | Sound::Unsaddle
            | Sound::Hurt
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
    use rustcraft_voxel::vehicles::{VehicleKind, VehicleView};
    let mut life = crate::avatars::Cast::default();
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
        use rustcraft_voxel::vehicles::{RideState, Seats, VehicleKind};
        let seats = if tick < 18 { Seats::BOTH } else { Seats::FRONT };
        life.entities[1].set_ride(RideState::staged(VehicleKind::Boat, seats, true));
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
