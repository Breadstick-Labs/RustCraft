//! Interpolate consecutive creature and item snapshots. Creatures share
//! geometry across instances. Loose items only need the previous position.
mod feline;
mod flight;
mod inversion;
pub(super) use inversion::Inversion;
mod panda;
mod plumage;
mod shell;
mod wolf;
use glam::{Vec2, Vec3};
use rustcraft_survival::life::{ActorView, Body, Creature};
use std::collections::HashMap;

/// Keep arrows separate from the short-distance walk and pickup filters.
/// A full draw travels three blocks per tick. The final step can stop
/// anywhere along that segment when the point strikes a face.
struct Arrow {
    at: Vec3,
    velocity: Vec3,
    tick: u64,
    age: u32,
    skeleton: bool,
    snowball: bool,
    shot: Option<rustcraft_survival::life::ShotKind>,
    launch: Vec3,
}

#[derive(Default)]
pub(super) struct Arrows {
    current: HashMap<u64, Arrow>,
    previous: HashMap<u64, Arrow>,
}

impl Arrows {
    pub fn advance(&mut self) {
        std::mem::swap(&mut self.previous, &mut self.current);
        self.current.clear();
    }

    pub fn offset(
        &mut self,
        e: &ActorView,
        velocity: Vec3,
        age: u32,
        tick: u64,
        listener: [f32; 3],
    ) -> Option<[f32; 4]> {
        let at = Vec3::from(e.at);
        let skeleton = matches!(e.body, Body::Missile { arrow: true, .. });
        let snowball = matches!(e.body, Body::Missile { arrow: false, .. });
        let shot = if let Body::Shot { kind, .. } = e.body {
            Some(kind)
        } else {
            None
        };
        self.current.insert(
            e.id,
            Arrow {
                at,
                velocity,
                tick,
                age,
                skeleton,
                snowball,
                shot,
                launch: Vec3::ZERO,
            },
        );
        let prior = self.previous.get(&e.id)?;
        if prior.shot != shot
            || prior.skeleton != skeleton
            || prior.snowball != snowball
            || prior.tick.checked_add(1) != Some(tick)
            || prior.age.checked_add(1) != Some(age)
        {
            return None;
        }
        let step = at - prior.at;
        // Never sweep the shaft through the camera at release. Reject
        // stale IDs and impulses inconsistent with the previous vector.
        let eye = Vec3::from(listener) + Vec3::Y * 1.62;
        if prior.at.distance_squared(eye) < 1.
            || step.length_squared() < prior.launch.length_squared()
            || step.dot(velocity) <= 0.
            || step.dot(prior.velocity) <= 0.
        {
            return None;
        }
        // Thrown charges accelerate before movement, shafts afterwards.
        use rustcraft_survival::life::ShotKind::{Spit, Trident};
        let axis = if snowball || shot.is_some_and(|k| !matches!(k, Trident | Spit)) {
            velocity
        } else {
            prior.velocity
        };
        let fraction = (step.dot(axis) / axis.length_squared()).min(1.);
        step.abs_diff_eq(axis * fraction, 0.01)
            .then(|| (prior.launch - step).extend(0.).to_array())
    }

    /// Simulation tracks the point of contact at the shooter's eye on
    /// tick zero. Start the visible *tail* on the string. The next
    /// interpolation ends exactly at the first swept contact or sample.
    pub fn launch(&mut self, id: u64, listener: [f32; 3], world: &rustcraft_voxel::World) -> Vec3 {
        let Some(shot) = self.current.get_mut(&id) else {
            return Vec3::ZERO;
        };
        if shot.age != 0 || !shot.skeleton || shot.velocity.length_squared() < 1.2 * 1.2 {
            return Vec3::ZERO;
        }
        let offset = shot.velocity.normalize_or_zero() * 1.18;
        let eye = Vec3::from(listener) + Vec3::Y * 1.62;
        let nearest = ((eye - shot.at).dot(offset) / offset.length_squared()).clamp(0., 1.);
        if eye.distance_squared(shot.at + nearest * offset) < 0.36 {
            return Vec3::ZERO;
        }
        // A short diagonal can clip a corner between any two samples.
        // Conservatively require a clear box (at most twelve cells).
        let end = shot.at + offset;
        let lo = shot.at.min(end).floor().as_ivec3();
        let hi = shot.at.max(end).floor().as_ivec3();
        for x in lo.x..=hi.x {
            for y in lo.y..=hi.y {
                for z in lo.z..=hi.z {
                    if world.loaded_block([x, y, z]).is_none_or(|b| b.is_solid()) {
                        return Vec3::ZERO;
                    }
                }
            }
        }
        shot.launch = offset;
        offset
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Instance {
    at: [f32; 3],
    pub lighting: u32,
    pub previous: [f32; 3],
    stride: f32,
    facing: [f32; 2],
    // Previous relative yaw, previous/current pitch and previous pull.
    look: [f32; 4],
    // Low 16 bits hold the one-based hull index. Bits 16..=21 and
    // 28..=29 animate enchanted layers. Bit 22 flips a named body.
    // Bit 30 pins a sleeper and bit 31 selects the shorter riding rig.
    // Combat and attention already use every high bit of lighting.
    ride: u32,
    // Packed skin tint, independent of pose, attachment and lighting.
    pub tint: u32,
}

// RGB fits exactly in the 24 significant bits of one instance channel.
// The GPU interpolates between neighboring ticks for smoother motion.
fn wool_color(tick: u32) -> f32 {
    let dyes = &crate::item_art::DYES;
    let i = (tick / 25) as usize;
    let t = tick % 25;
    let mut bytes = [0; 4];
    for (channel, result) in bytes[..3].iter_mut().enumerate() {
        let from = u32::from(dyes[i][channel]);
        let to = u32::from(dyes[(i + 1) % dyes.len()][channel]);
        *result = ((from * (25 - t) + to * t) / 25) as u8;
    }
    u32::from_le_bytes(bytes) as f32
}

impl Instance {
    const CAGE: u32 = 1 << 11;

    pub(super) fn position(self) -> [f32; 3] {
        self.at
    }

    /// Match the center used by voxel.wgsl for this frame. Cages store a
    /// local pivot in the previous-position field and have no motion history.
    pub(super) fn interpolated_position(&self, blend: f32) -> Vec3 {
        let at = Vec3::from(self.at);
        if self.lighting & Self::CAGE != 0 {
            at
        } else {
            Vec3::from(self.previous).lerp(at, blend)
        }
    }

    /// Four rendered copies of one caster. Each offset occupies a different
    /// quadrant of the half-block grid. Briefly regroup on damage, then
    /// scatter again. Use the same seed for every client and equipment layer.
    pub fn mirrors(self, id: u64, tick: u64, motion: &Motion) -> [Self; 4] {
        let sample = |t: u64, slot: usize| {
            let mut seed = id.wrapping_mul(0x9e3779b97f4a7c15)
                ^ (t / 1200).wrapping_mul(0xd1b54a32d192ed03)
                ^ (u64::from(motion.health) << 32)
                ^ (slot as u64 + 1).wrapping_mul(0x94d049bb133111eb);
            seed = (seed ^ (seed >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
            let x = 0.5 * (1 + seed % 6) as f32;
            let z = 0.5 * (1 + (seed >> 12) % 6) as f32;
            let y = f32::from((seed >> 24).is_multiple_of(6));
            Vec3::new(
                if slot & 1 == 0 { x } else { -x },
                y,
                if slot & 2 == 0 { z } else { -z },
            )
        };
        let offset = |t: u64, slot| {
            let age = t % 1200;
            let scattered = if t >= 1200 && age < 3 {
                sample(t - age - 1, slot).lerp(sample(t, slot), (age + 1) as f32 / 3.)
            } else {
                sample(t, slot)
            };
            let elapsed = t.saturating_add(3).saturating_sub(motion.flash_until);
            let mix = if motion.flash_until == 0 {
                1.
            } else {
                elapsed.min(3) as f32 / 3.
            };
            scattered * mix
        };
        std::array::from_fn(|i| Self {
            at: (Vec3::from(self.at) + offset(tick, i)).into(),
            previous: (Vec3::from(self.previous) + offset(tick.saturating_sub(1), i)).into(),
            ..self
        })
    }

    #[cfg(all(test, feature = "item-studio"))]
    pub fn crawl_step(&self) -> (f32, f32) {
        (self.look[3], self.stride)
    }

    // Bits 14..=23 are free outside horse motion. Keep bit 13 intact
    // for glow squid. The pose is per instance, never a mesh cache key.
    pub fn react(&mut self, e: &ActorView) {
        use rustcraft_survival::life::{Creature, MobSignal::*};
        if let Some(tick) = e.rainbow_wool_tick() {
            self.look[1] = wool_color((tick + 399) % 400);
            self.look[2] = wool_color(tick);
        }
        if let Some(yaw) = e.aim_yaw() {
            self.facing = [yaw.sin(), yaw.cos()];
        }
        let (mode, n): (u32, u8) = match e.mob_signal() {
            Fuse(n) => (1, n),
            Strike(n)
                if matches!(
                    e.body,
                    Body::Creature(k) | Body::Young(k) if crate::avatars::CreatureModel::archer(k)
                ) && e.weapon() == rustcraft_survival::life::Weapon::Bow =>
            {
                (5, n)
            }
            Strike(n) => (2, n),
            Draw(n) => (3, n),
            Drink(n) => (7, n),
            Defeat(n) => {
                self.stride = 0.;
                match e.body {
                    Body::Creature(k) | Body::Young(k) => match k {
                        Creature::Squid | Creature::GlowSquid => return,
                        Creature::Spider | Creature::CaveSpider | Creature::Silverfish => (6, n),
                        _ => (4, n),
                    },
                    _ => (4, n),
                }
            }
            Flee => {
                self.stride *= 1.45;
                return;
            }
            _ => return,
        };
        self.lighting |= mode << 14 | u32::from(n) << 17;
    }

    // Match the sleeping player's rotation. Lighting and glint remain
    // independent. The host chose the bed, the client only needs its turn.
    pub fn rest_on_bed(&mut self, e: &ActorView, world: &rustcraft_voxel::World) -> bool {
        if !e.villager_sleeping() {
            return false;
        }
        let head = e.at.map(|v| v.floor() as i32);
        let Some(bed) = world.loaded_block(head) else {
            return false;
        };
        self.facing = if bed == rustcraft_voxel::Block::Bed {
            [0., -1.]
        } else if bed.is_bed_head()
            && !bed.is_straw_bed()
            && let Some(turn) = bed.bed_turn()
        {
            // Local +Z now points from the feet to the head.
            [[0., -1.], [-1., 0.], [0., 1.], [1., 0.]][turn]
        } else {
            return false;
        };
        self.previous = self.at;
        self.stride = 0.;
        self.ride |= 1 << 30;
        true
    }

    /// Mark an armor mesh or the weapon joints on a shared body. The low
    /// bits still address the hull, and bit 31 still selects the small rig.
    pub fn enchanted(mut self, hand: bool, tick: u64) -> Self {
        self.ride |= (if hand { 1 } else { 2 }) << 28 | (tick as u32 & 63) << 16;
        self
    }

    /// Patient gear predates the typed kit and has its own bounded slot.
    /// A previously unknown item may still be carried as a parcel.
    pub fn patient_tool(&mut self) {
        self.lighting = (self.lighting & !(7 << 24)) | (1 << 24);
    }

    /// A condition changes the displayed pose, never the movement heading
    /// saved for the following tick.
    pub fn turn(&mut self, radians: f32) {
        self.facing = Vec2::from_angle(radians)
            .rotate(Vec2::from(self.facing))
            .to_array();
    }

    // A zero hull index selects the creature seat. Keep the rider's own
    // scale and follow the mount's interpolation, including after recoil.
    pub fn sit_on_mob(
        &mut self,
        rider: &Body,
        mount: &ActorView,
        previous: Option<Motion>,
        tick: u64,
    ) {
        use Creature::{Hoglin, Piglin, Pigman, Zoglin};
        let (_, sample) = Motion::sample(previous, mount.at, mount.health, tick, 0);
        self.previous = sample.previous;
        for i in 0..3 {
            self.previous[i] += self.at[i] - mount.at[i];
        }
        if matches!(rider, Body::Young(Pigman))
            && matches!(mount.body, Body::Young(Hoglin | Zoglin | Piglin | Pigman))
        {
            // Nursery seats support the feet. Folding the converted soldier's
            // legs around the hip would lift both soles off the rider below.
            self.look[3] = 0.;
            self.stride = 0.;
        } else {
            self.ride = 1 << 31;
        }
    }

    // The hull supplies motion. The passenger retains its own pose.
    pub fn sit(
        &mut self,
        slot: usize,
        translation: Vec3,
        rail: crate::machine_art::TrackPose,
        (view, index): (rustcraft_voxel::vehicles::VehicleView, usize),
        entity: &ActorView,
    ) {
        use rustcraft_survival::life::Creature::*;
        let kind = match entity.body {
            Body::Creature(k) | Body::Young(k) => k,
            _ => return,
        };
        let hip = view.kind.seat_hip(index);
        let mut yaw = view.yaw;
        let y = match kind {
            Villager | Zombie | Skeleton => {
                let village = kind == Villager || entity.zombie_villager().is_some();
                let scale = if !matches!(entity.body, Body::Young(_)) {
                    1.
                } else if village {
                    self.ride |= 1 << 31;
                    0.5
                } else {
                    0.5
                };
                let pivot = if village {
                    0.625
                } else if kind == Skeleton
                    && entity.weapon() == rustcraft_survival::life::Weapon::Bow
                {
                    0.75
                } else {
                    0.74
                };
                hip - scale * pivot
            }
            Chicken | Pig | Wolf | Cow | Sheep | Mooshroom => {
                // Face long bodies across the stern so the muzzle clears
                // the pilot. The legs rest on the bench or exposed deck.
                if index == 1 {
                    yaw += if entity.id.is_multiple_of(2) { 1. } else { -1. }
                        * std::f32::consts::FRAC_PI_2;
                }
                match view.kind {
                    rustcraft_voxel::vehicles::VehicleKind::Cart => 0.20,
                    rustcraft_voxel::vehicles::VehicleKind::WoodBoat(641)
                    | rustcraft_voxel::vehicles::VehicleKind::ChestBoat(631) => 0.16,
                    _ => hip - 0.115,
                }
            }
            _ => return,
        };
        self.ride |= slot as u32 + 1;
        self.stride = 0.;
        self.look[0] = 0.;
        self.at[1] = view.at[1];
        self.at = (Vec3::from(self.at) + rail.seat(view.yaw, y)).to_array();
        self.previous = (Vec3::from(self.at) + translation).to_array();
        // On a seated model heading gives yaw and length gives grade.
        // The positive length keeps treatment and dizzy turns independent.
        self.facing = [yaw.sin(), -yaw.cos()].map(|v| v * (1. + rail.pitch));
    }

    /// Offset phase by resident to avoid synchronized strokes in a school.
    pub fn swim(&mut self, tick: u64, id: u64) {
        let sequence = (tick % 20 + id.wrapping_mul(7) % 20) % 20;
        self.stride = sequence as f32 * std::f32::consts::TAU / 20.;
    }

    /// Glow squid share their mesh through the dark interval. Bit 13
    /// carries light only for joints 44..47, separately from horse pace.
    pub fn pulse(&mut self, tick: u64, id: u64, bright: bool) {
        let sequence = (tick % 40 + id.wrapping_mul(11) % 40) % 40;
        self.stride = sequence as f32 * std::f32::consts::TAU / 40.;
        if bright {
            self.lighting |= 1 << 13;
        }
    }

    /// A cage has no motion history or gait. Its instance uses those
    /// attributes for the local pivot and scale in voxel.wgsl::creature.
    pub fn preview(at: Vec3, pivot: Vec3, scale: f32, yaw: f32, light: u8) -> Self {
        let (s, c) = yaw.sin_cos();
        Self {
            at: at.into(),
            lighting: u32::from(light) | Self::CAGE,
            previous: pivot.into(),
            stride: scale,
            facing: [-s, c],
            look: [0.; 4],
            ride: 0,
            tint: 0,
        }
    }

    #[cfg(test)]
    pub fn preview_point(self, point: [f32; 3]) -> Vec3 {
        let [s, c] = self.facing;
        let v = (Vec3::from(point) - Vec3::from(self.previous)) * self.stride;
        Vec3::from(self.at) + Vec3::new(v.x * c - v.z * s, v.y, v.x * s + v.z * c)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Motion {
    /// Attachment anchor for this draw. On an early reply it is moved
    /// to the displayed point before any creature or layer samples it.
    pub(super) at: [f32; 3],
    from: [f32; 3],
    target: [f32; 3],
    health: u16,
    flash_until: u64,
    heading: Vec2,
    phase: f32,
    lid: Option<u8>,
    horse: HorseGait,
    aim: Option<Aim>,
    gaze: Option<Gaze>,
    spring: Spring,
    reach: f32,
    throwing: bool,
}

#[derive(Clone, Copy)]
struct Aim {
    yaw: f32,
    pitch: f32,
    pull: f32,
    casting: bool,
    tick: u64,
}

// Entirely local interpolation. Only the simulation can issue a launch
// or a landing. Vertical movement, knockback and teleporting cannot.
#[derive(Clone, Copy, Default)]
struct Spring {
    target: f32,
    amount: f32,
}

impl Spring {
    fn advance(&mut self, e: &ActorView, dt: u64, magma: bool) {
        use rustcraft_survival::life::CubePulse::{Jump, Land};
        let pulse = e.cube_pulse();
        for age in (0..dt).rev() {
            self.amount += 0.5 * (self.target - self.amount);
            if let Some(edge) = pulse.filter(|p| u64::from(p.age()) == age) {
                self.target = match edge {
                    Jump(_) => 1.,
                    Land(_) => -0.5,
                };
            }
            self.target *= if magma { 0.9 } else { 0.6 };
        }
    }
}

#[derive(Clone, Copy)]
struct Gaze {
    yaw: f32,
    pitch: f32,
    pace: f32,
    fuse: u8,
    sleeping_fox: bool,
    beat: u8,
    tick: u64,
}

impl Gaze {
    // Previous and current neck angles and leg strength, each fitting
    // exactly in one float. See voxel.wgsl::unpack_gaze.
    fn pack(self) -> f32 {
        let angle = |n: f32| (127. + 127. * n).round() as u32;
        (angle(self.yaw) | angle(self.pitch) << 8 | ((self.pace * 255.).round() as u32) << 16)
            as f32
    }
}

#[derive(Clone, Copy, Default)]
struct HorseGait {
    kind: Option<Creature>,
    start: Option<Vec3>,
    graze: f32,
    lift: f32,
    pace: f32,
}

impl Motion {
    /// Rotate a body-local emission point with the same shoulders as
    /// creature_surface, without applying any of the head's extra turn.
    pub(super) fn body_offset(&self, local: Vec3) -> Vec3 {
        let Vec2 { x: s, y: c } = self.heading;
        Vec3::new(
            local.x * c - local.z * s,
            local.y,
            local.x * s + local.z * c,
        )
    }

    pub fn rebase(&mut self, blend: f32) {
        // Mount and shell controllers already have their own pose rules.
        if self.horse.start.is_none() && self.lid.is_none() && (0. ..1.).contains(&blend) {
            self.at = Vec3::from(self.from)
                .lerp(self.target.into(), blend)
                .to_array();
        }
    }

    fn new(at: [f32; 3], health: u16) -> Self {
        Self {
            at,
            from: at,
            target: at,
            health,
            flash_until: 0,
            heading: Vec2::Y,
            phase: 0.,
            lid: None,
            horse: HorseGait::default(),
            aim: None,
            gaze: None,
            spring: Spring::default(),
            reach: 0.,
            throwing: false,
        }
    }

    /// Keep the feet moving along their actual path while the archer
    /// trains the bow on another bearing. Wrap through the nearest angle.
    pub fn archer(
        &mut self,
        instance: &mut Instance,
        previous: Option<&Self>,
        e: &ActorView,
        tick: u64,
    ) {
        use rustcraft_survival::life::{BOW_DRAW_TICKS, MobSignal::*};
        let prior = previous
            .filter(|p| p.at == instance.previous)
            .and_then(|p| p.aim)
            .filter(|p| tick.checked_sub(p.tick).is_some_and(|dt| dt <= 8));
        let mut yaw = e
            .aim_yaw()
            .unwrap_or_else(|| self.heading.x.atan2(self.heading.y));
        let mut pitch = e.aim_pitch().unwrap_or(0.);
        let mut delta = 0.;
        if let Some(last) = prior {
            let dt = (tick - last.tick) as f32;
            let angle = yaw - last.yaw;
            let cap = dt * if e.aim_yaw().is_some() { 0.78 } else { 0.26 };
            delta = angle.sin().atan2(angle.cos()).clamp(-cap, cap);
            yaw = last.yaw + delta;
            pitch = last.pitch + (pitch - last.pitch).clamp(-cap, cap);
        }
        let casting = e.spell().is_some()
            || (!matches!(e.mob_signal(), Draw(_) | Strike(_))
                && prior.is_some_and(|p| p.casting && p.pull > 0.));
        let pull = match e.mob_signal() {
            // Draw(0) is the first of twenty visible frames.
            Draw(n) => (f32::from(n + 1) / f32::from(BOW_DRAW_TICKS)).min(1.),
            // A subsequent spell can start after just two recovery ticks.
            Strike(n) if casting => (0.75 - 0.375 * f32::from(n)).max(0.),
            Strike(n) => 1. - f32::from(n) / 7.,
            _ => prior.map_or(0., |p| (p.pull - 0.20 * (tick - p.tick) as f32).max(0.)),
        };
        let aim = Aim {
            yaw,
            pitch,
            pull,
            casting,
            tick,
        };
        let last = prior.unwrap_or(aim);
        let (s, c) = yaw.sin_cos();
        instance.facing = [s, c];
        instance.look = [
            -delta,
            last.pitch,
            pitch,
            if last.casting { -last.pull } else { last.pull },
        ];
        instance.lighting |= u32::from(casting) << 23;
        if matches!(
            e.body,
            Body::Creature(
                rustcraft_survival::life::Creature::Illusioner
                    | rustcraft_survival::life::Creature::Evoker
            )
        ) {
            // The two robed casters share a folded resting pose.
            instance.lighting |= 1 << 13;
        }
        instance.lighting |=
            ((pull * 255.).round() as u32) << 24 | u32::from(e.kit.left_handed()) << 22;
        self.aim = Some(aim);
    }

    /// Follow raises the hands over five ticks. A strike is a snapshot,
    /// never a locally predicted contact. Only the frost throw needs
    /// memory to distinguish it from a close-range swipe.
    pub fn soldier(
        &mut self,
        instance: &mut Instance,
        previous: Option<&Self>,
        e: &ActorView,
        tick: u64,
    ) {
        use rustcraft_survival::life::{Creature, MobSignal::*, Weapon};
        self.watch(instance, previous, e, tick);
        let prior = previous
            .filter(|p| p.at == instance.previous)
            .and_then(|p| Some((p, tick.checked_sub(p.gaze?.tick)?)))
            .filter(|(_, dt)| *dt <= 8);
        let active = matches!(e.mob_signal(), Follow | Draw(_) | Strike(_));
        let (last, dt) = prior.map_or((0., 1.), |(p, n)| (p.reach, n as f32));
        self.reach = if matches!(e.mob_signal(), Strike(_)) {
            1.
        } else if active {
            (last + dt * 0.20).min(1.)
        } else {
            (last - dt * 0.15).max(0.)
        };
        let weapon = e.weapon();
        self.throwing = matches!(e.mob_signal(), Draw(_))
            || matches!(e.mob_signal(), Strike(_)) && prior.is_some_and(|(p, _)| p.throwing);
        let style = match weapon {
            Weapon::Bare => 0u32,
            // During inspection the weapon rides on the primary wrist,
            // leaving the off hand free instead of driving both arms.
            Weapon::Crossbow if !e.kit.inspecting_gold() => 5,
            w if w.spear() => 2,
            Weapon::Trident => 3,
            Weapon::IceBall if self.throwing || !matches!(e.mob_signal(), Strike(_)) => 4,
            Weapon::IceBall => 0,
            _ => 1,
        };
        let tall = matches!(
            e.body,
            Body::Creature(Creature::WitherSkeleton) | Body::Young(Creature::WitherSkeleton)
        );
        // The undead stalk with outstretched hands, even before noticing
        // the player. Keep the action clock independent of the resting
        // pose so a change of weapon does not restart a lunge.
        let reaching = matches!(
            e.body,
            Body::Creature(k) | Body::Young(k)
                if matches!(k, Creature::Zombie | Creature::Drowned | Creature::Husk | Creature::Frostbite)
        );
        let rest = if reaching { 0.91 } else { 0. };
        let lift = rest + (1. - rest) * self.reach;
        // Repurpose the watch clock and fuse channels on this rig.
        instance.lighting &= (1 << 22) - 1;
        instance.lighting |= u32::from(e.kit.left_handed()) << 22
            | u32::from(tall) << 23
            | style << 24
            | ((lift * 31.).round() as u32) << 27;
    }

    /// Pig and seedpod heads may lead the shoulders. A walking animal
    /// keeps its feet aligned to its path, including when it looks aside.
    pub fn watch(
        &mut self,
        instance: &mut Instance,
        previous: Option<&Self>,
        e: &ActorView,
        tick: u64,
    ) {
        use rustcraft_survival::life::MobSignal;
        let prior = previous
            .filter(|p| p.at == instance.previous)
            .and_then(|p| Some((p, p.gaze?)))
            .filter(|(_, g)| tick.checked_sub(g.tick).is_some_and(|dt| dt <= 8));
        let elapsed = prior.map_or(1., |(_, g)| (tick - g.tick) as f32);
        let travel = Vec3::from(self.at) - Vec3::from(instance.previous);
        let horizontal = travel.x.hypot(travel.z);
        let distance = if matches!(e.body, Body::Creature(Dolphin) | Body::Young(Dolphin)) {
            travel.length()
        } else {
            horizontal
        };
        let mut body = self.heading.x.atan2(self.heading.y);
        let mut yaw = e.aim_yaw().map_or(0., |aim| {
            let d = aim - body;
            d.sin().atan2(d.cos())
        });
        // Turn the shoulders under the hands before loading, including
        // when strafing. A projectile must not leave the actor's back.
        use rustcraft_survival::life::Creature::{
            Blaze, Breeze, Cat, Dolphin, ElderGuardian, Fox, Ghast, Goat, Guardian, Llama, Ocelot,
            Piglin, Pillager, SnowGolem, SulfurCube, TraderLlama, Warden, Witch, Wither, Wolf,
        };
        let sulfur = matches!(e.body, Body::Creature(SulfurCube) | Body::Young(SulfurCube));
        let armed = matches!(e.body, Body::Creature(Pillager | Piglin | Witch));
        let caster = matches!(
            e.body,
            Body::Creature(
                Blaze
                    | Breeze
                    | Ghast
                    | Wither
                    | Guardian
                    | ElderGuardian
                    | Warden
                    | SnowGolem
                    | Llama
                    | TraderLlama
            ) | Body::Young(Llama | TraderLlama)
        );
        if armed && e.kit.left_handed() {
            instance.lighting |= 1 << 13;
        }
        // A perch follows its carrier's gaze through strafing and reversals.
        let sighted = (armed
            || caster
            || (matches!(e.body, Body::Creature(Goat | Fox) | Body::Young(Goat | Fox))
                && matches!(e.mob_signal(), MobSignal::Draw(_))))
            && e.aim_yaw().is_some()
            && matches!(
                e.mob_signal(),
                MobSignal::Draw(_) | MobSignal::Strike(_) | MobSignal::Follow
            );
        if sighted || e.parrot_shoulder().is_some() {
            body += yaw;
            yaw = 0.;
            self.heading = Vec2::new(body.sin(), body.cos());
        } else if distance < 0.001 && !e.creaking_frozen() {
            // Let the neck cover small turns on its own. Once the head
            // reaches the shoulder, bring the body around gradually.
            let turn = (yaw - yaw.clamp(-0.58, 0.58)).clamp(-0.16 * elapsed, 0.16 * elapsed);
            body += turn;
            yaw -= turn;
            self.heading = Vec2::new(body.sin(), body.cos());
        }
        let mut gaze = Gaze {
            yaw: yaw.clamp(-0.95, 0.95),
            // Natural looks can reach 40 degrees. A ridden pig follows
            // half the rider's elevation up to a vertical view.
            pitch: e
                .aim_pitch()
                .unwrap_or(0.)
                .clamp(-std::f32::consts::FRAC_PI_4, std::f32::consts::FRAC_PI_4),
            pace: if e.health == 0 {
                0.
            } else {
                (distance * 18.).min(1.)
            },
            beat: 0,
            sleeping_fox: e.fox_sleeping(),
            fuse: match e.mob_signal() {
                MobSignal::Fuse(n) => n,
                _ => 0,
            },
            tick,
        };
        let mut delta = 0.;
        if let Some((motion, last)) = prior {
            delta = motion.heading.angle_to(self.heading);
            // Compensate for body rotation during acquisition so the
            // animal doesn't sweep past a stationary point of interest.
            // An undirected cube turns with its path. Compensating for
            // that turn would make the shell lag behind each new hop.
            let from = if sulfur && e.aim_yaw().is_none() {
                last.yaw
            } else {
                last.yaw + delta
            };
            // A reversing lure can turn the shoulders faster than the
            // normal gaze rate. Let the head lead the moving body,
            // without pulling the eyes away from a fixed world target.
            let speed = if e.aim_yaw().is_none() {
                0.10
            } else if distance >= 0.001 {
                (delta.abs() + 0.10).max(0.23)
            } else {
                0.23
            };
            gaze.yaw = (from + (gaze.yaw - from).clamp(-speed * elapsed, speed * elapsed))
                .clamp(-0.95, 0.95);
            gaze.pitch =
                last.pitch + (gaze.pitch - last.pitch).clamp(-0.13 * elapsed, 0.13 * elapsed);
            gaze.pace = last.pace + (gaze.pace - last.pace).clamp(-0.32 * elapsed, 0.60 * elapsed);
        }
        if e.creaking_frozen() {
            gaze.pace = 0.;
        }
        let last = prior.map_or(gaze, |(_, g)| g);
        let phase = prior.map_or(0., |(p, _)| p.phase);
        let scale = match e.body {
            Body::Young(
                rustcraft_survival::life::Creature::Pig
                | Cat
                | Ocelot
                | Goat
                | rustcraft_survival::life::Creature::PolarBear,
            ) => 0.5,
            Body::Young(k) if crate::avatars::CreatureModel::soldier(k) => 0.5,
            Body::Young(_) => 0.58,
            _ => 1.,
        };
        // One cycle spans 0.64 blocks. Send unwrapped endpoints across
        // the seam so linear frame interpolation never runs backwards.
        let cycle = match e.body {
            Body::Creature(k) | Body::Young(k) if crate::avatars::CreatureModel::soldier(k) => 1.75,
            Body::Creature(Piglin) => 1.75,
            Body::Creature(Goat) | Body::Young(Goat) => 1.48,
            Body::Creature(rustcraft_survival::life::Creature::IronGolem) => 3.25,
            Body::Creature(rustcraft_survival::life::Creature::PolarBear)
            | Body::Young(rustcraft_survival::life::Creature::PolarBear) => 2.1,
            _ => 0.64,
        };
        instance.stride = phase + distance / (cycle * scale);
        self.phase = instance.stride.fract();
        self.gaze = Some(gaze);
        instance.look = [delta, last.pack(), gaze.pack(), phase];
        // Apply exposure tremor to the visible pose only. Using it as a
        // heading sample would turn the animal or steer the next attack.
        use rustcraft_survival::life::Creature::{Hoglin, PiglinBrute, Skeleton};
        let changing = match e.body {
            Body::Creature(Hoglin | Piglin | PiglinBrute | Skeleton)
            | Body::Young(Hoglin | Piglin | PiglinBrute) => {
                e.form == rustcraft_survival::life::Form::Transforming
            }
            _ => e.undead_shaking(),
        };
        let exposed = e.health > 0 && changing;
        instance.facing = if exposed {
            let phase = (tick as f64 + (e.id % 4096) as f64) * 3.25;
            let tremor = (0.4 * std::f32::consts::PI).to_radians() * phase.cos() as f32;
            let yaw = body + tremor;
            [yaw.sin(), yaw.cos()]
        } else {
            self.heading.to_array()
        };
        use rustcraft_survival::life::Creature::{MagmaCube, Slime};
        if let Body::Creature(k) | Body::Young(k) = e.body
            && matches!(k, Slime | MagmaCube | SulfurCube)
        {
            // A sulfur cube has no neck. Turn the shell, face and load
            // together at both ends of the tick, leaving the hop alone.
            if sulfur && (gaze.yaw != 0. || last.yaw != 0.) {
                let (s, c) = (body + gaze.yaw).sin_cos();
                instance.facing = [s, c];
                instance.look[0] += last.yaw - gaze.yaw;
            }
            let active = e.health != 0 && e.form.swallowed().is_none();
            let old = prior
                .filter(|_| active)
                .map_or_else(Spring::default, |(m, _)| m.spring);
            self.spring = old;
            if active {
                // An edge can still be visible in a newly received snapshot.
                let dt = prior.map_or_else(
                    || e.cube_pulse().map_or(0, |p| u64::from(p.age()) + 1),
                    |(_, g)| tick - g.tick,
                );
                self.spring.advance(e, dt, k == MagmaCube);
            }
            let units = e
                .cube_size()
                .unwrap_or(if matches!(e.body, Body::Young(_)) {
                    1
                } else {
                    2
                });
            let side = f32::from(units) * 0.5;
            instance.look[1] = side;
            instance.look[3] = old.amount / (1. + side);
            instance.stride = self.spring.amount / (1. + side);
            instance.lighting |= 14 << 22 | u32::from(last.fuse) << 27;
            return;
        }
        if matches!(e.body, Body::Creature(Goat) | Body::Young(Goat)) {
            // One five-bit sample per endpoint. Decode the three mutually
            // exclusive postures before mixing, including a cancelled run.
            let goal = match e.mob_signal() {
                _ if e.health == 0 => 0,
                _ if e.goat_airborne() => 31,
                _ if e.goat_crouching() => 23,
                MobSignal::Draw(n) => n.min(14) + 1,
                MobSignal::Strike(n) => 15u8.saturating_sub(n.saturating_mul(2)),
                _ => 0,
            };
            let start = prior.map_or(goal, |(_, g)| g.beat);
            let step = elapsed as u8;
            let end = match (start, goal) {
                (0..=15, 0) => start.saturating_sub(3 * step),
                (0..=23, 23) => start.max(16).saturating_add(step).min(23),
                _ => goal,
            };
            self.gaze = Some(Gaze { beat: end, ..gaze });
            instance.lighting |= u32::from(start) << 22 | u32::from(end) << 27;
            return;
        }
        if matches!(
            e.body,
            Body::Creature(rustcraft_survival::life::Creature::PolarBear)
                | Body::Young(rustcraft_survival::life::Creature::PolarBear)
        ) {
            let end = e.bear_stance() | (u8::from(e.bear_warning()) << 3);
            let start = prior.map_or(end, |(_, g)| g.beat);
            self.gaze = Some(Gaze { beat: end, ..gaze });
            instance.lighting |= u32::from(start) << 22 | u32::from(end) << 27;
            return;
        }
        if matches!(
            e.body,
            Body::Creature(rustcraft_survival::life::Creature::IronGolem)
        ) {
            // Offer the poppy with the right hand. Give a newly observed
            // gift its current pose and let established arms lift over five
            // ticks. A strike immediately claims both shoulders.
            let offer = if e.health > 0
                && e.offering_flower()
                && !matches!(e.mob_signal(), MobSignal::Strike(_))
            {
                let t = (tick % 70) as f32 / 70.;
                31 - (4. * (t - 0.5).abs()).round() as u8
            } else {
                0
            };
            let start = prior.map_or(offer, |(_, g)| g.beat.min(31));
            let step = 7 * elapsed as u8;
            let end = offer.clamp(start.saturating_sub(step), start.saturating_add(step));
            self.gaze = Some(Gaze { beat: end, ..gaze });
            instance.lighting |= u32::from(start) << 22 | u32::from(end) << 27;
            return;
        }
        if matches!(
            e.body,
            Body::Creature(rustcraft_survival::life::Creature::Parrot)
        ) {
            self.parrot(instance, e, prior.map(|(_, g)| g), elapsed as u8, tick);
            return;
        }
        let clock = (tick.wrapping_add(e.id.wrapping_mul(7)) % 20) as u32;
        if matches!(
            e.body,
            Body::Creature(Cat | Ocelot) | Body::Young(Cat | Ocelot)
        ) {
            self.feline(instance, e, prior.map(|(_, g)| g), elapsed as u8, tick);
            return;
        }
        if matches!(e.body, Body::Creature(Wolf) | Body::Young(Wolf)) {
            self.wolf(instance, e, prior, elapsed as u8, clock);
            return;
        }
        // A fuse only exists on creepers. Other hinged models use the
        // same five bits for their gait and the length of a juvenile step.
        let gesture = match e.body {
            Body::Creature(k) | Body::Young(k) if crate::avatars::CreatureModel::hinged(k) => {
                use rustcraft_survival::life::{Creature, species::Movement};
                let gait = match k {
                    Creature::Wither if e.health > 0 && e.form.spawn_ticks() != 0 => 8,
                    Creature::Wither if e.health > 0 && e.health <= 150 => 9,
                    Creature::Creaking if !e.creaking_awake() => 10,
                    Creature::Creaking if e.creaking_frozen() => 11,
                    Creature::Creaking => 12,
                    // Rest carries no clock on boars. Distinguish two folded
                    // stances without allocating a new rig or a mesh cache key.
                    Creature::Fox if e.fox_sleeping() || e.fox_sitting() => {
                        let pose = if e.fox_sleeping() { 27 } else { 29 };
                        instance.lighting |= pose << 17;
                        13
                    }
                    // Gait 13 has no draw phase on boars. Foxes use that
                    // combination only during the crouch, arc and landing.
                    Creature::Fox if matches!(e.mob_signal(), MobSignal::Draw(_)) => 13,
                    Creature::Hoglin | Creature::Zoglin => 13,
                    Creature::Panda => {
                        self.panda(instance, e, prior.map(|(_, g)| g), elapsed as u8)
                    }
                    Creature::Armadillo => self.shell(instance, e, prior, elapsed as u8),
                    Creature::Dolphin => {
                        // The spine follows the observed slope, not the
                        // direction of the player's face or the next waypoint.
                        // Return to level gradually at the waterline.
                        let from = prior.map_or(0., |(m, _)| m.phase);
                        let limit = if e.form.dolphin().breaching {
                            1.12
                        } else {
                            0.57
                        };
                        let target = if distance > 0.001 && e.health != 0 {
                            travel.y.atan2(horizontal.max(0.011)).clamp(-limit, limit)
                        } else {
                            0.
                        };
                        let step = elapsed
                            * if e.form.dolphin().breaching {
                                0.43
                            } else {
                                0.19
                            };
                        self.phase = from + (target - from).clamp(-step, step);
                        instance.look[3] = from;
                        instance.stride = self.phase;
                        2
                    }
                    Creature::Llama | Creature::TraderLlama => 7,
                    // Two adult-only poses. Reserve the high bit to keep
                    // these distinct from cube compression and the Wither.
                    Creature::Giant => 30,
                    Creature::Vindicator => 24,
                    Creature::Vex => 4,
                    // Share the bat wing clock with both wrists unfolded.
                    // A moth has no roost, carried object or dance state.
                    Creature::LanternMoth => {
                        self.phase = 0.;
                        instance.look[3] = 0.;
                        instance.stride = 0.;
                        21
                    }
                    Creature::Allay | Creature::Bat => self.flight(instance, e, prior, elapsed, k),
                    Creature::Phantom => 5,
                    Creature::Axolotl => {
                        // Swimming uses a clock, so its stride channel can
                        // carry a reversible ten-tick defensive roll. A new
                        // view has no prior transition to replay.
                        let target = if e.playing_dead() { 1_f32 } else { 0. };
                        let from = prior.map_or(target, |(m, _)| m.phase);
                        self.phase = from + (target - from).clamp(-0.1 * elapsed, 0.1 * elapsed);
                        instance.look[3] = from;
                        instance.stride = self.phase;
                        15
                    }
                    _ => match k.species().movement {
                        Movement::Swim => 1,
                        Movement::Fly => 3,
                        Movement::Hop => 6,
                        _ => 0,
                    },
                };
                gait | (u32::from(matches!(e.body, Body::Young(_))) << 4)
            }
            _ => u32::from(last.fuse),
        };
        instance.lighting |= gesture << 22 | clock << 27;
    }

    fn displayed_horse(&self, blend: f32) -> Option<Vec3> {
        Some(self.horse.start?.lerp(self.at.into(), blend))
    }

    pub fn mount_kind(&self) -> Option<Creature> {
        self.horse.kind
    }

    /// Riders, including the first-person eye, follow exactly the displayed
    /// animal. A replacement peer or teleport cannot carry a stale offset.
    pub fn seat_offset(&self, feet: [f32; 3], blend: f32) -> Option<Vec3> {
        let kind = self.horse.kind?;
        if kind.camel() || kind == Creature::HappyGhast {
            // The host has already offset each seat along the body. Apply
            // just the body interpolation or the two players collapse together.
            let offset = self.displayed_horse(blend)? - Vec3::from(self.at);
            return (offset.length_squared() <= 4.).then_some(offset);
        }
        let offset = self.displayed_horse(blend)?
            + Vec3::Y * rustcraft_survival::life::horses::seat(kind)
            - Vec3::from(feet);
        (offset.length_squared() <= 4.).then_some(offset)
    }

    const HORSE_PHASE: f32 = 4.8;

    #[cfg(feature = "item-studio")]
    pub fn horse_walk_step() -> f32 {
        let phase = std::f32::consts::TAU / 20.;
        phase / (Self::HORSE_PHASE * (1. - phase))
    }

    /// A full gallop can advance nearly three quarters of a block per
    /// tick. Bound the phase step below a radian to keep the legs moving
    /// forward at the fastest pace, even in a sparse snapshot.
    pub fn horse(
        &mut self,
        instance: &mut Instance,
        previous: Option<&Self>,
        appearance: Option<&rustcraft_survival::life::horses::Appearance>,
        rider_yaw: Option<f32>,
        blend: f32,
    ) {
        let prior = previous.filter(|p| p.at == instance.previous && p.horse.start.is_some());
        let d = Vec3::from(self.at) - Vec3::from(instance.previous);
        let distance = d.x.hypot(d.z);
        let phase = distance * Self::HORSE_PHASE;
        self.phase = (prior.map_or(0., |p| p.phase) + phase / (1. + phase)) % std::f32::consts::TAU;
        let grazing = appearance.is_some_and(|h| h.grazing && h.rider.is_none());
        let airborne = appearance.is_some_and(|h| h.airborne);
        let mut pose = prior.map_or_else(HorseGait::default, |p| p.horse);
        pose.graze = (pose.graze + if grazing { 0.10 } else { -0.16 }).clamp(0., 1.);
        pose.lift = (pose.lift + if airborne { 0.35 } else { -0.45 }).clamp(0., 1.);
        let pace = (distance * 3.).min(1.);
        pose.pace += (pace - pose.pace).clamp(-0.35, 0.5);
        self.horse = pose;
        self.mount_anchor(Creature::Horse, instance, previous, rider_yaw, blend);
        // Light, hurt, age and preview occupy bits 0..11. Horse layers
        // share one snapshot of the gait and a single facing direction.
        let encode = |v: f32| (v * 63.).round() as u32;
        instance.lighting |=
            1 << 12 | encode(pose.pace) << 13 | encode(pose.graze) << 19 | encode(pose.lift) << 25;
        instance.stride = self.phase;
    }

    /// A mounted archer aims with its upper body only. Sample the mount
    /// from the same tick pair even if the rider arrived first in the view.
    /// Archer foot swing stays within ±0.45 radians, so an integer at
    /// least one can carry both leg bearings without growing Instance.
    pub fn seat_archer(
        rider: &mut Instance,
        mount: &ActorView,
        previous: Option<&Self>,
        tick: u64,
        blend: f32,
    ) {
        let (mut movement, mut horse) =
            Self::sample(previous.copied(), mount.at, mount.health, tick, 0);
        movement.watch(&mut horse, previous, mount, tick);
        movement.mount_anchor(Creature::SkeletonHorse, &mut horse, previous, None, blend);
        rider.previous = horse.previous;
        rider.previous[1] += rustcraft_survival::life::horses::JOCKEY_SEAT;
        let yaw = horse.facing[0].atan2(horse.facing[1]);
        let angle = |a: f32| (a * (2047. / std::f32::consts::PI)).round() as i32 + 2047;
        rider.stride = (1 + angle(yaw) + (angle(horse.look[0]) << 12)) as f32;
    }

    // The other ridable species have mesh-local leg and head pivots.
    // Share the saddle anchor without overwriting their joint signals.
    pub fn mount_anchor(
        &mut self,
        kind: Creature,
        instance: &mut Instance,
        previous: Option<&Self>,
        rider_yaw: Option<f32>,
        blend: f32,
    ) {
        let prior = previous.filter(|p| p.at == instance.previous && p.horse.start.is_some());
        if let Some(yaw) = rider_yaw {
            let (s, c) = yaw.sin_cos();
            self.heading = Vec2::new(s, c);
            instance.facing = self.heading.to_array();
        }
        let start = prior
            .and_then(|m| m.displayed_horse(blend))
            .filter(|&p| p.distance_squared(self.at.into()) <= 4.)
            .unwrap_or_else(|| self.at.into());
        instance.previous = start.to_array();
        self.horse.start = Some(start);
        self.horse.kind = Some(kind);
    }

    pub fn pickup(previous: Option<Self>, at: [f32; 3]) -> (Self, [f32; 3]) {
        let last = previous
            .filter(|p| Vec3::from(at).distance_squared(Vec3::from(p.target)) <= 4.)
            .map_or(at, |p| p.at);
        (
            Self {
                from: last,
                ..Self::new(at, 1)
            },
            last,
        )
    }

    // A sentry can teleport even one cell. Never blend its position or
    // turn it toward that displacement. Only the lid and head move.
    pub fn shulker(&mut self, instance: &mut Instance, previous: Option<&Self>, state: u8) {
        const STEPS: u8 = 5;
        let shell = rustcraft_survival::life::ShulkerShell::decode(state);
        let target = if shell.open { STEPS } else { 0 };
        let last = previous
            .filter(|p| p.at == self.at)
            .and_then(|p| p.lid)
            .unwrap_or(target);
        let next = if last < target {
            last + 1
        } else {
            last.saturating_sub(1).max(target)
        };
        self.lid = Some(next);
        instance.previous = self.at;
        instance.facing =
            [last, next].map(|n| (f32::from(n) - f32::from(target)) / f32::from(STEPS));
        // Signed cardinal index in voxel.wgsl::shell_axis.
        instance.stride = [2., 3., 4., 5., 0., 1.][usize::from(shell.face)];
    }

    /// Keep contact and lift a quarter-cycle apart. Recover the distance
    /// from the sampled feet so stops and teleports plant all the feet.
    pub fn crawl(&self, instance: &mut Instance) {
        let delta = Vec3::from(instance.at) - Vec3::from(instance.previous);
        let travel = Vec2::new(delta.x, delta.z).length();
        instance.look[3] = self.phase - travel * 6.;
        instance.stride = travel * 6.;
    }

    pub fn sample(
        previous: Option<Self>,
        at: [f32; 3],
        health: u16,
        time: u64,
        light: u32,
    ) -> (Self, Instance) {
        let last = previous.unwrap_or_else(|| Self::new(at, health));
        // Walk phase, heading and teleport guards use the actual distance
        // traveled even when a previous draw was still in flight.
        let delta = Vec3::from(at) - Vec3::from(last.target);
        // Enchanted attacks can displace a resident by 2.4 blocks.
        // Keep the narrower teleport guard for ordinary movement.
        let hit = health < last.health;
        let warp = delta.length_squared() > if hit { 9. } else { 4. };
        let travel = Vec2::new(delta.x, -delta.z);
        let distance = travel.length();
        let mut heading = last.heading;
        let mut phase = last.phase;
        if !warp && distance > 0.0001 {
            let goal = travel / distance;
            // Recoil carries the body backwards while the legs keep moving.
            if !(hit && distance > 0.18 || time < last.flash_until && delta.y.abs() > 0.001) {
                let angle = heading.angle_to(goal).clamp(-0.45, 0.45);
                heading = Vec2::from_angle(angle).rotate(heading).normalize_or_zero();
            }
            phase = (phase + distance * 6.) % std::f32::consts::TAU;
        }
        // Match the combat recovery interval. Stronger follow-up hits
        // within the same interval can reduce HP without restarting it.
        use rustcraft_survival::life::combat::HURT_TICKS;
        let flash_until = if warp || last.flash_until > time.saturating_add(HURT_TICKS) {
            0
        } else if hit && time >= last.flash_until {
            time.saturating_add(HURT_TICKS)
        } else {
            last.flash_until
        };
        let hurt = health == 0 || time < flash_until;
        let motion = Self {
            at,
            target: at,
            from: if warp { at } else { last.at },
            health,
            flash_until,
            heading,
            phase,
            lid: None,
            horse: HorseGait::default(),
            aim: None,
            gaze: None,
            spring: Spring::default(),
            reach: 0.,
            throwing: false,
        };
        let instance = Instance {
            at,
            lighting: light | ((hurt as u32) << 9),
            previous: motion.from,
            stride: if warp {
                0.
            } else {
                phase.sin() * (distance * 20.).min(1.) * 0.45
            },
            facing: heading.to_array(),
            look: [0.; 4],
            ride: 0,
            tint: 0,
        };
        (motion, instance)
    }
}

#[test]
fn rainbow_wool_packs_adjacent_ticks_through_the_wrap() {
    use rustcraft_survival::life::Creature;
    let mut life = crate::avatars::Cast::default();
    life.entity([0.; 3], Body::Creature(Creature::Sheep), 8);
    let e = &mut life.entities[0];
    let mut previous = None;
    for t in 0..=400 {
        e.set_rainbow_wool(Some(t));
        let (_, mut instance) = Motion::sample(None, [0.; 3], 8, t.into(), 511);
        instance.react(e);
        if let Some(before) = previous {
            assert_eq!(instance.look[1], before);
        }
        previous = Some(instance.look[2]);
        let color = (instance.look[2] as u32).to_le_bytes();
        let from = crate::item_art::DYES[(t as usize / 25) % 16];
        let to = crate::item_art::DYES[(t as usize / 25 + 1) % 16];
        for c in 0..3 {
            let expected = f32::from(from[c])
                + (f32::from(to[c]) - f32::from(from[c])) * (t % 25) as f32 / 25.;
            assert!((expected - f32::from(color[c])).abs() < 1.);
        }
        assert_eq!(instance.lighting, 511);
    }
}

#[test]
fn glow_squid_stroke_is_periodic_and_does_not_change_ambient_light_flash_or_horse_flag() {
    let p = [0.; 3];
    let (motion, _) = Motion::sample(None, p, 10, 0, 141);
    let (_, base) = Motion::sample(Some(motion), p, 9, 1, 141);
    let mut samples = [base; 4];
    for (i, (tick, id)) in [(1, 5), (1, 6), (41, 5), (1, 5)].into_iter().enumerate() {
        samples[i].pulse(tick, id, i != 3);
        assert_eq!(samples[i].lighting & 8191, 141 | 512);
        assert_eq!(samples[i].lighting >> 13, u32::from(i != 3));
    }
    assert_ne!(samples[0].stride, samples[1].stride);
    assert_eq!(samples[0].stride, samples[2].stride);
    assert_eq!(samples[0].stride, samples[3].stride);
    assert_eq!(base.lighting, 141 | 512);
}

#[test]
fn early_samples_begin_at_displayed_anchors_without_replaying_a_stride() {
    let a = [0., 1., 0.];
    let b = [1., 1., 0.];
    let c = [2., 1., 0.];
    let (first, _) = Motion::sample(None, a, 8, 1, 0);
    let (second, _) = Motion::sample(Some(first), b, 8, 2, 0);
    let (full, _) = Motion::sample(Some(second), c, 8, 3, 0);
    for blend in [0., 0.25, 0.5, 1.] {
        let mut current = second;
        current.rebase(blend);
        let (early, pose) = Motion::sample(Some(current), c, 8, 3, 0);
        assert_eq!(pose.previous, [blend, 1., 0.]);
        assert_eq!(early.phase, full.phase);
        assert_eq!(early.heading, full.heading);
        let (_, prior) = Motion::pickup(Some(current), c);
        assert_eq!(prior, pose.previous);
        let (_, warp) = Motion::pickup(Some(current), [4., 1., 0.]);
        assert_eq!(warp, [4., 1., 0.]);
    }
}

#[test]
fn pickups_interpolate_tosses_without_flying_in_from_stale_positions() {
    let hand = [0.5, 70.25, 0.5];
    let toss = [0.5, 70.31, 0.25];
    let (item, prior) = Motion::pickup(None, hand);
    assert_eq!(prior, hand);
    let (item, prior) = Motion::pickup(Some(item), toss);
    assert_eq!(prior, hand);
    let elsewhere = [0.5, 63., 1.5];
    assert_eq!(Motion::pickup(Some(item), elsewhere).1, elsewhere);
}

#[test]
fn motion_interpolates_walks_but_snaps_teleports_and_expires_damage() {
    let (a, _) = Motion::sample(None, [0.; 3], 8, 1, 0);
    let (b, walk) = Motion::sample(Some(a), [0.1, 0., 0.], 6, 2, 42);
    assert_eq!(walk.previous, a.at);
    assert!(walk.facing[0] > 0. && walk.stride > 0.);
    assert_eq!(walk.lighting, 512 | 42);
    let (_, warp) = Motion::sample(Some(b), [80., 0., 80.], 6, 6, 42);
    assert_eq!(warp.previous, warp.at);
    assert_eq!(warp.lighting, 42);
    assert_eq!(warp.stride, 0.);
}

#[test]
fn hurt_window_survives_skipped_frames_but_does_not_restart_on_extra_damage() {
    let at = [2.4, 0., 0.];
    let (before, first) = Motion::sample(None, [0.; 3], 20, 10, 42);
    assert_eq!(first.lighting, 42);
    let (mut last, hit) = Motion::sample(Some(before), at, 17, 11, 42);
    assert_eq!(hit.previous, before.at);
    assert_eq!(hit.facing, first.facing);
    assert_eq!(hit.lighting, 42 | 512);
    for (tick, hp, hurt) in [
        (11, 17, true),
        (16, 15, true),
        (20, 15, true),
        (21, 15, false),
        (23, 12, true),
        (1, 12, false),
    ] {
        let (motion, frame) = Motion::sample(Some(last), at, hp, tick, 42);
        assert_eq!(frame.lighting & 512 != 0, hurt, "tick {tick}");
        last = motion;
    }
}

#[test]
fn arrow_interpolation_only_follows_a_continuous_visible_flight() {
    let mut shots = Arrows::default();
    let mut life = crate::avatars::Cast::default();
    life.entity(
        [0., 1.62, 0.],
        Body::Thrown {
            velocity: [3., 0., 0.],
            item: 262,
        },
        1,
    );
    let mut e = life.entities.pop().unwrap();
    let mut age = 0;
    let forward = Vec3::X * 3.;
    let camera = [4., 0., 8.];
    assert_eq!(shots.offset(&e, forward, age, 1, camera), None);
    shots.advance();
    age = 1;
    e.at[0] = 3.;
    assert_eq!(shots.offset(&e, forward, age, 2, [0.; 3]), None);
    assert_eq!(
        shots.offset(&e, forward, age, 2, camera),
        Some([-3., 0., 0., 0.])
    );
    shots.advance();
    age = 2;
    e.at[0] = 3.25;
    assert_eq!(
        shots.offset(&e, forward, age, 3, camera),
        Some([-0.25, 0., 0., 0.])
    );
    assert_eq!(shots.offset(&e, forward, age, 4, camera), None);
    assert_eq!(shots.offset(&e, forward, age, 2, camera), None);
    assert_eq!(shots.offset(&e, -forward, age, 3, camera), None);
    e.at[2] = 1.;
    assert_eq!(shots.offset(&e, forward, age, 3, camera), None);
    e.at[2] = 0.;
    age = 0;
    assert_eq!(shots.offset(&e, forward, age, 3, camera), None);
    age = 2;
    e.body = Body::Missile {
        arrow: true,
        velocity: forward.to_array(),
    };
    assert_eq!(shots.offset(&e, forward, age, 3, camera), None);
    shots.advance();
    assert_eq!(shots.offset(&e, forward, age, 4, camera), None);
    age = 3;
    assert_eq!(shots.offset(&e, forward, age, 4, camera), None);
    age = 4;
    e.at[0] = 4.;
    shots.advance();
    assert_eq!(
        shots.offset(&e, forward, age, 5, camera),
        Some([-0.75, 0., 0., 0.])
    );
    shots.advance();
    shots.advance(); // absent from a snapshot
    age = 5;
    e.at[0] = 5.;
    assert_eq!(shots.offset(&e, forward, age, 6, camera), None);
    shots = Arrows::default(); // reconnect
    shots.advance();
    age = 6;
    e.at[0] = 6.;
    assert_eq!(shots.offset(&e, forward, age, 7, camera), None);
}

#[test]
fn gallop_shares_the_seat_at_late_and_early_replies_without_stealing_light_bits() {
    use rustcraft_survival::life::horses::{Appearance, SEAT};
    let mut look = Appearance {
        id: 8,
        tame: true,
        tack: Default::default(),
        cargo_slots: 0,
        max_health: 27,
        charge: 0,
        grazing: true,
        airborne: false,
        jockey: None,
        rider: None,
    };
    let mut prior = None;
    for i in 0..28 {
        let rise = if (15..20).contains(&i) {
            [0.72, 1.1, 1.24, 1.1, 0.72][i as usize - 15]
        } else {
            0.
        };
        let at = [i as f32 * 0.72, 68. + rise, 0.];
        let feet = [at[0], at[1] + SEAT, 0.];
        let (mut m, mut inst) = Motion::sample(prior, at, if i == 15 { 25 } else { 26 }, i, 0x1bd);
        let light = inst.lighting;
        assert!(light == 0x1bd || light == 0x3bd);
        let blend = if i % 2 == 0 { 0.63 } else { 1. };
        let painted = prior.and_then(|p| p.seat_offset(feet, blend));
        if i == 10 {
            look.grazing = false;
            look.rider = Some(0);
        }
        look.airborne = (15..20).contains(&i);
        m.horse(
            &mut inst,
            prior.as_ref(),
            Some(&look),
            Some(std::f32::consts::FRAC_PI_2),
            blend,
        );
        assert_eq!(inst.lighting & 0xfff, light);
        assert_eq!(inst.lighting & (1 << 12), 1 << 12);
        assert!(Vec2::from(inst.facing).abs_diff_eq(Vec2::X, 1e-6));
        assert!(
            m.seat_offset(feet, 0.)
                .unwrap()
                .abs_diff_eq(painted.unwrap_or_default(), 1e-5)
        );
        for j in 0..=10 {
            let alpha = j as f32 / 10.;
            let rider = Vec3::from(feet) + m.seat_offset(feet, alpha).unwrap();
            let body = Vec3::from(inst.previous).lerp(inst.at.into(), alpha);
            assert!(rider.abs_diff_eq(body + Vec3::Y * SEAT, 1e-5));
        }
        if i == 9 {
            assert_eq!((inst.lighting >> 19) & 63, 63);
        }
        if i == 19 {
            assert_eq!(inst.lighting >> 25, 63);
        }
        if i == 27 {
            assert_eq!(inst.lighting >> 19, 0);
        }
        prior = Some(m);
    }
    let at = [0., 5., 40.];
    let (mut warp, mut inst) = Motion::sample(prior, at, 24, 29, 7);
    warp.horse(&mut inst, prior.as_ref(), None, None, 0.5);
    assert_eq!(inst.previous, at);
    assert_eq!(inst.stride, 0.);
    assert!(warp.seat_offset([0.; 3], 0.).is_none());
    assert_eq!(
        Instance::preview(Vec3::ZERO, Vec3::X, 0.2, 1., 188).lighting,
        2048 | 188
    );
}

#[cfg(all(test, feature = "item-studio", not(target_arch = "wasm32")))]
#[test]
fn horse_walk_loops_on_a_twenty_frame_turn_without_a_stop() {
    let step = Motion::horse_walk_step();
    let mut prior = None;
    for i in 0..41 {
        let (mut m, mut instance) =
            Motion::sample(prior, [0., 12., -(i as f32) * step], 20, i, 511);
        m.horse(&mut instance, prior.as_ref(), None, None, 1.);
        if i >= 20 {
            let phase = std::f32::consts::TAU * ((i % 20) as f32) / 20.;
            assert!((instance.stride.sin() - phase.sin()).abs() < 1e-5);
            assert!((instance.stride.cos() - phase.cos()).abs() < 1e-5);
            assert_eq!((instance.lighting >> 13) & 63, 18);
        }
        prior = Some(m);
    }
}

#[test]
fn shulker_lid_reverses_in_place_and_snaps_to_a_new_attachment() {
    let at = [12.5, 15., -5.5];
    for (face, axis) in [2., 3., 4., 5., 0., 1.].into_iter().enumerate() {
        let mut previous = None;
        for (tick, open, expected) in [
            (0, false, [0., 0.]),
            (1, true, [-1., -0.8]),
            (2, true, [-0.8, -0.6]),
            (3, false, [0.4, 0.2]),
            (4, false, [0.2, 0.]),
        ] {
            let (mut motion, mut instance) = Motion::sample(previous, at, 30, tick, 98);
            motion.shulker(
                &mut instance,
                previous.as_ref(),
                face as u8 | if open { 8 } else { 0 },
            );
            assert_eq!(instance.stride, axis);
            assert_eq!(instance.facing, expected);
            assert_eq!(instance.previous, at);
            assert_eq!(instance.lighting, 98);
            previous = Some(motion);
        }
        let moved = [13.5, 15., -5.5];
        let (mut motion, mut instance) = Motion::sample(previous, moved, 24, 5, 98);
        motion.shulker(&mut instance, previous.as_ref(), 8);
        assert_eq!(instance.previous, moved);
        assert_eq!(instance.facing, [0., 0.]);
        assert_eq!(instance.lighting, 98 | 512);
    }
}

#[test]
fn storm_archer_legs_share_the_saddle_but_not_the_bow_heading() {
    use rustcraft_survival::life::{Creature::*, MobSignal::Draw, horses::JOCKEY_SEAT};
    let mut life = crate::avatars::Cast::default();
    life.entity([0., 74., 0.], Body::Creature(SkeletonHorse), 15);
    life.entity([0., 74. + JOCKEY_SEAT, 0.], Body::Creature(Skeleton), 20);
    let mut rider = life
        .entities
        .pop()
        .unwrap()
        .with_mob_pose(Draw(14), 1.1, -0.32, false);
    let mut mount = life.entities.pop().unwrap();
    let (mut animal, mut bow) = (None, None);
    for tick in [0, 1, 2, 3, 7, 8, 9, 10, 11, 12, 13, 14, 15, 45, 46, 47, 48] {
        mount.at = [
            tick as f32 * 0.13,
            74. + 0.09 * (tick % 4) as f32,
            tick as f32 * 0.19,
        ];
        if tick == 12 {
            mount.health -= 3;
        }
        rider.at = mount.at;
        rider.at[1] += JOCKEY_SEAT;
        let (mut h, mut horse) = Motion::sample(animal, mount.at, mount.health, tick, 80);
        h.watch(&mut horse, animal.as_ref(), &mount, tick);
        h.mount_anchor(
            Creature::SkeletonHorse,
            &mut horse,
            animal.as_ref(),
            None,
            0.37,
        );
        let (mut m, mut i) = Motion::sample(bow, rider.at, rider.health, tick, 61);
        m.archer(&mut i, bow.as_ref(), &rider, tick);
        assert!(i.stride.abs() <= 0.45);
        let hands = (i.facing, i.look, i.lighting);
        Motion::seat_archer(&mut i, &mount, animal.as_ref(), tick, 0.37);
        assert_eq!(hands, (i.facing, i.look, i.lighting));
        assert!((1.0..=16_777_216.).contains(&i.stride));
        let bearings = i.stride as u32 - 1;
        let decode = |n: u32| (n as f32 - 2047.) * std::f32::consts::PI / 2047.;
        for blend in [0., 0.17, 0.63, 1.] {
            let seat =
                Vec3::from(horse.previous).lerp(horse.at.into(), blend) + Vec3::Y * JOCKEY_SEAT;
            assert!(
                Vec3::from(i.previous)
                    .lerp(i.at.into(), blend)
                    .distance(seat)
                    < 0.00002
            );
            let legs = decode(bearings & 4095) + decode(bearings >> 12) * (1. - blend);
            let bearing = horse.facing[0].atan2(horse.facing[1]) + horse.look[0] * (1. - blend);
            assert!((legs - bearing).abs() < 0.0016);
        }
        animal = Some(h);
        bow = Some(m);
    }
}

#[test]
fn archer_wraps_yaw_tracks_pitch_and_preserves_strafe_while_drawing() {
    use rustcraft_survival::life::{Creature::*, MobSignal::*};
    for kind in [Skeleton, Stray, Bogged] {
        let mut life = crate::avatars::Cast::default();
        life.entity([0.; 3], Body::Creature(kind), 20);
        let actor = life.entities.pop().unwrap();
        let mut prev = None;
        let mut last_pull = 0.;
        for tick in 0..=29 {
            let (pose, pull) = match tick as u8 {
                n @ 0..=19 => (Draw(n), f32::from(n + 1) / 20.),
                n @ 20..=27 => (Strike(n - 20), 1. - f32::from(n - 20) / 7.),
                _ => (Rest, 0.),
            };
            let yaw = if tick == 0 { 3.1 } else { -3.1 };
            let pitch = if tick < 7 { -0.32 } else { 0.44 };
            let e = actor.clone().with_mob_pose(pose, yaw, pitch, false);
            let at = [tick as f32 * 0.1, 0., 0.];
            let (mut m, mut i) = Motion::sample(prev, at, 20, tick, 131);
            let heading = m.heading;
            i.react(&e);
            m.archer(&mut i, prev.as_ref(), &e, tick);
            assert_eq!(heading, m.heading);
            assert!(i.look[0].abs() < 0.1);
            assert!((i.look[2] - pitch).abs() < 0.025);
            assert!((i.look[3] - last_pull).abs() < 0.001 || tick == 0);
            assert!(((i.lighting >> 24) as f32 / 255. - pull).abs() < 0.003);
            assert_eq!(i.lighting & 511, 131);
            assert!(i.facing[1] < -0.99);
            if tick == 7 {
                assert!(i.look[1] < 0. && i.look[2] > 0.);
            }
            if tick == 9 {
                assert!(i.stride.abs() > 0.15);
            }
            prev = Some(m);
            last_pull = pull;
        }
        let e = actor.clone().with_mob_pose(Draw(20), 1., 0., false);
        let (mut m, mut i) = Motion::sample(prev, [5., 0., 0.], 20, 31, 0);
        i.react(&e);
        m.archer(&mut i, prev.as_ref(), &e, 31);
        assert_eq!(i.look[0], 0.); // warp
        assert_eq!(i.look[3], 1.);
        let (mut n, mut j) = Motion::sample(Some(m), i.at, 20, 33, 0);
        n.archer(&mut j, Some(&m), &actor, 33);
        assert_eq!(j.lighting >> 24, 153); // interrupted, two ticks
        let (mut k, mut l) = Motion::sample(Some(n), i.at, 20, 42, 0);
        k.archer(&mut l, Some(&n), &actor, 42);
        assert_eq!(l.look, [0.; 4]); // stale
    }
}

#[test]
fn arrow_tail_starts_at_the_bow_and_never_interpolates_backwards() {
    use rustcraft_voxel::{Block, World};
    let mut w = World::new(64);
    let mut life = crate::avatars::Cast::default();
    let velocity = Vec3::X * 1.6;
    let start = [4., 92.64, 4.];
    life.entity(
        start,
        Body::Missile {
            arrow: true,
            velocity: velocity.into(),
        },
        1,
    );
    let mut e = life.entities.pop().unwrap();
    let mut shots = Arrows::default();
    let observer = [8., 91., 4.];
    shots.offset(&e, velocity, 0, 1, observer);
    assert_eq!(shots.launch(e.id, observer, &w), Vec3::ZERO);
    w.set(4, 92, 4, Block::Air);
    w.set(5, 92, 4, Block::Stone);
    assert_eq!(shots.launch(e.id, observer, &w), Vec3::ZERO);
    w.set(5, 92, 4, Block::Air);
    assert_eq!(shots.launch(e.id, [5., 91., 4.], &w), Vec3::ZERO);
    let offset = shots.launch(e.id, observer, &w);
    assert!((offset.x - 1.18).abs() < 0.001);
    shots.advance();
    e.at[0] += 0.78;
    assert!(shots.offset(&e, velocity, 1, 2, observer).is_none());
    e.at[0] = start[0] + velocity.x;
    let blend = shots.offset(&e, velocity, 1, 2, observer).unwrap();
    assert!((blend[0] + 0.42).abs() < 0.001);
}

#[test]
fn launch_leaves_a_grazing_arrow_at_the_authoritative_point() {
    use rustcraft_voxel::{Block, World};
    let mut world = World::new(64);
    let start = [4.55, 92.64, 4.53];
    let observer = [9., 91., 4.];
    let v = Vec3::new(1., 0., 1.).normalize() * 1.6;
    let mut life = crate::avatars::Cast::default();
    life.entity(
        start,
        Body::Missile {
            arrow: true,
            velocity: v.into(),
        },
        1,
    );
    let arrow = life.entities.pop().unwrap();
    for x in 4..=5 {
        for z in 4..=5 {
            world.set(x, 92, z, Block::Air);
        }
    }
    let mut shots = Arrows::default();
    shots.offset(&arrow, v, 0, 21, observer);
    // Only 0.028 blocks of this segment lie inside the wall.
    world.set(5, 92, 4, Block::Stone);
    assert_eq!(shots.launch(arrow.id, observer, &world), Vec3::ZERO);
    world.set(5, 92, 4, Block::Air);
    assert!((shots.launch(arrow.id, observer, &world).length() - 1.18).abs() < 1e-5);
}

#[test]
fn observation_stops_the_stride_but_leaves_the_crown_free_to_turn() {
    use rustcraft_survival::life::{Creature::Creaking, MobSignal};
    let mut life = crate::avatars::Cast::default();
    life.entity([0.; 3], Body::Creature(Creaking), 10);
    let actor = life.entities.pop().unwrap();
    let mut prior = None;
    for (n, (state, appearance, z)) in [
        (0, 10, 0.),
        (4, 12, -0.2),
        (6, 11, -0.2),
        (6, 11, -0.2),
        (1, 10, -0.2),
    ]
    .into_iter()
    .enumerate()
    {
        let tick = n as u64;
        let mut e = actor.clone().with_mob_pose(
            MobSignal::Rest,
            if state == 6 { 1.2 } else { 0. },
            0.2,
            false,
        );
        e.at[2] = z;
        e.form = rustcraft_survival::life::Form::Creaking {
            rooted: state == 1,
            still: state == 6,
            awake: state == 4 || state == 6,
        };
        let (mut m, mut i) = Motion::sample(prior, e.at, 10, tick, 142);
        i.react(&e);
        m.watch(&mut i, prior.as_ref(), &e, tick);
        assert_eq!(i.lighting >> 22 & 31, appearance);
        assert_eq!(i.lighting & 511, 142);
        if state == 6 {
            assert_eq!(m.heading, Vec2::Y);
            assert_eq!(m.gaze.unwrap().pace, 0.);
            assert!(m.gaze.unwrap().yaw > 0.);
        }
        prior = Some(m);
    }
}

#[test]
fn sleepers_face_up_with_their_heads_on_the_pillow_in_both_sizes() {
    use rustcraft_survival::life::{Creature::Villager, Life};
    use rustcraft_voxel::{Block, World};
    for body in [Body::Creature(Villager), Body::Young(Villager)] {
        for bed in [
            Block::BedHeadNorth,
            Block::BedHeadWest,
            Block::WhiteBedHeadSouth,
            Block::BedHeadEast,
            Block::Bed,
        ] {
            let mut world = World::new(7);
            let mut life = Life::default();
            life.rules.spawn_animals = false;
            life.rules.spawn_monsters = false;
            life.rules.advance_time = false;
            life.time = 99;
            life.set_world_time(15000);
            let head = [8, 116, 6];
            let (foot, block) = bed.bed_partner(head).unwrap_or((head, bed));
            for [x, y, z] in [head, foot, [7, 116, 5]] {
                world.set(x, y - 1, z, Block::Stone);
            }
            world.set(8, 116, 6, bed);
            world.set(foot[0], foot[1], foot[2], block);
            let at = [7.5, 116., 5.5];
            life.entity(at, body, 20);
            let listener = [8.5, 116., 11.5];
            life.tick(&mut world, &[listener]);
            let sleeper = life.visible(listener).pop().unwrap();
            assert!(sleeper.villager_sleeping(), "{body:?}, {bed:?}");
            let (_, initial) = Motion::sample(None, sleeper.at, 20, 100, 511);
            let mut i = initial;
            i.previous = at;
            assert!(i.rest_on_bed(&sleeper, &world));
            assert!(i.orient_name(&sleeper, Some("Grumm")).is_none());
            assert_eq!(i.previous, sleeper.at);
            assert_eq!(i.ride, 1 << 30);
            assert_eq!(i.lighting, 511);
            let heading = if foot == head {
                [0., -1.]
            } else {
                [(foot[0] - head[0]) as f32, (head[2] - foot[2]) as f32]
            };
            assert_eq!(i.facing, heading);
            let mut fresh = initial;
            assert!(!fresh.rest_on_bed(&sleeper, &World::new(7)));
            life.set_world_time(5000);
            life.tick(&mut world, &[listener]);
            let awake = life.visible(listener).pop().unwrap();
            assert!(!fresh.rest_on_bed(&awake, &world));
            assert_eq!(fresh.ride, 0);
        }
    }
}

#[test]
fn fox_den_poses_reuse_the_rest_clock_and_clear_on_waking() {
    use rustcraft_survival::life::{Creature::Fox, Life, MobSignal::Rest};
    fn den_pose(body: Body, roof: bool) -> ActorView {
        use rustcraft_voxel::{Block, World};

        // The shaded fox falls asleep on tick one. The exposed fox sits
        // on that same tick. Sample both through the normal visible frame.
        let mut w = World::new(if roof { 15 } else { 85 });
        let mut life = Life::default();
        life.rules.spawn_animals = false;
        life.rules.spawn_monsters = false;
        life.set_world_time(6000);
        let at = [8.5, 116., 6.5];
        w.set(8, 115, 6, Block::Stone);
        if roof {
            w.set(8, 118, 6, Block::Stone);
        }
        life.entity(at, body, 10);
        life.tick(&mut w, &[[26.5, 116., 6.5]]);
        let fox = life.visible(at).pop().unwrap();
        assert_eq!((fox.fox_sleeping(), fox.fox_sitting()), (roof, !roof));
        fox
    }

    for body in [Body::Creature(Fox), Body::Young(Fox)] {
        let sleeping = den_pose(body, true);
        let sitting = den_pose(body, false);
        let awake = sitting.clone().with_mob_pose(Rest, 0., 0., false);
        let mut prior = None;
        for (t, e, phase) in [(1, sleeping, 27), (2, sitting, 29), (3, awake, 0)] {
            let (mut m, mut i) = Motion::sample(prior, e.at, 10, t, 141);
            i.react(&e);
            m.watch(&mut i, prior.as_ref(), &e, t);
            assert_eq!(
                i.lighting >> 26 & 1,
                u32::from(matches!(body, Body::Young(_)))
            );
            assert_eq!(i.lighting >> 22 & 15, if phase == 0 { 0 } else { 13 });
            assert_eq!(i.lighting >> 14 & 7, 0);
            assert_eq!(i.lighting >> 17 & 31, phase);
            assert_eq!(m.gaze.unwrap().sleeping_fox, phase == 27);
            prior = Some(m);
        }
    }
}

#[test]
fn fox_pounce_and_faceplant_leave_the_walking_rig_free() {
    use rustcraft_survival::life::{Creature::Fox, MobSignal::*};
    for body in [Body::Creature(Fox), Body::Young(Fox)] {
        let mut life = crate::avatars::Cast::default();
        life.entity([0.; 3], body, 10);
        let actor = life.entities.pop().unwrap();
        let mut prior = None;
        for t in 0..=21 {
            let signal = if t == 21 { Follow } else { Draw(t as u8) };
            let e = actor.clone().with_mob_pose(signal, 1.1, 0., false);
            let (mut m, mut i) = Motion::sample(prior, e.at, 10, t, 141);
            i.react(&e);
            m.watch(&mut i, prior.as_ref(), &e, t);
            assert_eq!(
                i.lighting >> 26 & 1,
                u32::from(matches!(body, Body::Young(_)))
            );
            if t < 21 {
                assert_eq!(i.lighting >> 22 & 15, 13);
                assert_eq!(i.lighting >> 14 & 7, 3);
                assert_eq!(i.lighting >> 17 & 31, t as u32);
                assert!((m.heading.x - 1.1_f32.sin()).abs() < 0.03);
            } else {
                assert_eq!(i.lighting >> 22 & 15, 0);
            }
            prior = Some(m);
        }
    }
}

#[test]
fn boar_strike_and_conversion_tremor_leave_navigation_unaffected() {
    use rustcraft_survival::life::{Creature::*, MobSignal::*};
    for kind in [Hoglin, Zoglin, Piglin, PiglinBrute, Pigman, Pig] {
        for body in [Body::Creature(kind), Body::Young(kind)] {
            let mut life = crate::avatars::Cast::default();
            life.entity([0.; 3], body, 10);
            let actor = life.entities.pop().unwrap();
            let mut prior = None;
            let mut extent = 0_f32;
            for t in 0..=10 {
                let mut e = actor.clone();
                if t < 10 {
                    e.form = rustcraft_survival::life::Form::Transforming;
                    if matches!(kind, Hoglin | Zoglin) {
                        e = e.with_mob_pose(Strike(t as u8), 0., 0., false);
                    }
                }
                let (mut m, mut i) = Motion::sample(prior, e.at, 10, t, 141);
                i.react(&e);
                m.watch(&mut i, prior.as_ref(), &e, t);
                if t < 10 && matches!(kind, Hoglin | Zoglin) {
                    assert_eq!(i.lighting >> 22 & 15, 13);
                    assert_eq!(i.lighting >> 14 & 7, 2);
                    assert_eq!(i.lighting >> 17 & 31, t as u32);
                }
                assert_eq!(m.heading, Vec2::Y);
                if t == 10 {
                    assert_eq!(i.facing, Vec2::Y.to_array());
                }
                extent = extent.max(i.facing[0].abs());
                prior = Some(m);
            }
            if matches!(kind, Hoglin | Piglin | PiglinBrute) {
                assert!((0.009..=0.022).contains(&extent), "{kind:?}: {extent}");
            } else {
                assert_eq!(extent, 0.);
            }
        }
    }
}

#[test]
fn undead_tremor_respects_villager_outfits_and_stops_after_conversion() {
    use rustcraft_survival::life::Creature::*;
    for (kind, code, shaking) in [
        (Zombie, 1, false),
        (Zombie, 105, false),
        (Zombie, 128, true),
        (Husk, 128, true),
        (Drowned, 128, true),
        (Frostbite, 128, true),
        (Skeleton, 1, true),
        (Stray, 1, false),
        (Pigman, 128, false),
    ] {
        let mut life = crate::avatars::Cast::default();
        life.entity([0.; 3], Body::Creature(kind), 10);
        let mut actor = life.entities.pop().unwrap();
        let mut prior = None;
        let mut extent = 0_f32;
        for t in 0..=10 {
            actor.form = if t >= 10 {
                rustcraft_survival::life::Form::Natural
            } else if kind == Zombie && code < 128 {
                rustcraft_survival::life::Form::Infected(
                    rustcraft_survival::life::villagers::Outfit::from_code(code, false),
                )
            } else {
                rustcraft_survival::life::Form::Transforming
            };
            let (mut m, mut i) = Motion::sample(prior, actor.at, 10, t, 141);
            i.react(&actor);
            m.watch(&mut i, prior.as_ref(), &actor, t);
            assert_eq!(m.heading, Vec2::Y);
            if t == 10 {
                assert_eq!(i.facing, Vec2::Y.to_array());
            }
            extent = extent.max(i.facing[0].abs());
            prior = Some(m);
        }
        assert_eq!(extent > 0., shaking, "{kind:?} {code}");
    }
}

#[test]
fn gaze_leads_the_torso_and_returns_after_losing_interest() {
    use rustcraft_survival::life::{Creature::*, MobSignal::*};
    for body in [
        Body::Creature(Pig),
        Body::Young(Pig),
        Body::Creature(Creeper),
    ]
    .into_iter()
    .map(|b| (b, false))
    .chain([(Body::Creature(Pig), true), (Body::Creature(Creeper), true)])
    {
        let (body, special) = body;
        let mut life = crate::avatars::Cast::default();
        life.entity([0.; 3], body, 10);
        let mut actor = life.entities.pop().unwrap();
        actor.set_saddled(special);
        actor.set_powered(special);
        let mut previous = None;
        for tick in 0..=48 {
            let mut e = actor.clone();
            if (1..=24).contains(&tick) {
                e = e.with_mob_pose(
                    if tick < 8 { Rest } else { Follow },
                    1.6,
                    40_f32.to_radians(),
                    false,
                );
            }
            let (mut m, mut i) = Motion::sample(previous, e.at, 10, tick, 144);
            i.react(&e);
            m.watch(&mut i, previous.as_ref(), &e, tick);
            let g = m.gaze.unwrap();
            let body_angle = m.heading.x.atan2(m.heading.y);
            assert!(g.yaw.abs() <= 0.95 && g.pitch.abs() <= 0.71 && g.pace == 0.);
            assert_eq!(i.lighting & 511, 144);
            if let Some(p) = previous {
                let before = p.heading.x.atan2(p.heading.y);
                assert!((before - body_angle - i.look[0]).abs() < 1e-5);
                assert!((before + p.gaze.unwrap().yaw - body_angle - g.yaw).abs() < 0.24);
            }
            if tick == 1 {
                assert!(body_angle > 0. && g.yaw > 0. && g.pitch > 0.);
            }
            if tick == 24 {
                assert!((body_angle + g.yaw - 1.6).abs() < 0.02);
                assert!((g.pitch - 40_f32.to_radians()).abs() < 0.02);
            }
            if tick == 48 {
                assert!(body_angle > 0.9 && g.yaw == 0. && g.pitch == 0.);
            }
            previous = Some(m);
        }
    }
}

#[test]
fn diagonal_stance_cancels_ground_travel_and_fuse_runs_both_ways() {
    use rustcraft_survival::life::MobSignal::*;
    let mut life = crate::avatars::Cast::default();
    life.entity(
        [0.; 3],
        Body::Creature(rustcraft_survival::life::Creature::Creeper),
        20,
    );
    let mut actor = life.entities.pop().unwrap();
    actor.set_powered(true);
    let mut previous = None;
    let mut last = 0;
    for tick in 0..=80 {
        let n = match tick {
            11..=39 => tick - 10,
            40..=67 => 68 - tick,
            _ => 0,
        } as u8;
        let e = actor
            .clone()
            .with_mob_pose(if n == 0 { Rest } else { Fuse(n) }, 0., 0., false);
        let at = [0., 0., -0.04 * tick.min(9) as f32];
        let (mut m, mut i) = Motion::sample(previous, at, 20, tick, 100);
        i.react(&e);
        m.watch(&mut i, previous.as_ref(), &e, tick);
        assert_eq!((i.lighting >> 22) & 31, last);
        assert_eq!((i.lighting >> 17) & 31, u32::from(n));
        if (2..=9).contains(&tick) {
            assert!((i.stride - i.look[3] - 0.04 / 0.64).abs() < 1e-5);
            assert!(((at[2] - i.previous[2]) + (i.stride - i.look[3]) * 0.64).abs() < 1e-5);
        }
        previous = Some(m);
        last = u32::from(n);
    }
}

#[test]
fn piglets_follow_a_reversing_lure_at_half_scale() {
    use rustcraft_survival::life::{Creature::Pig, MobSignal::Follow};
    for (body, scale) in [(Body::Young(Pig), 0.5), (Body::Creature(Pig), 1.)] {
        let mut life = crate::avatars::Cast::default();
        life.entity([0.; 3], body, 10);
        let actor = life.entities.pop().unwrap();
        let mut previous = None;
        for tick in 0u64..=18 {
            let yaw = if tick < 8 { 0. } else { std::f32::consts::PI };
            let at = [0., 0., (tick.abs_diff(7u64) as f32) * 0.064];
            let e = actor.clone().with_mob_pose(Follow, yaw, 0.22, false);
            let (mut m, mut i) = Motion::sample(previous, at, 10, tick, 100);
            i.react(&e);
            m.watch(&mut i, previous.as_ref(), &e, tick);
            if tick > 0 {
                assert!((i.stride - i.look[3] - 0.1 / scale).abs() < 1e-5);
            }
            if tick >= 15 {
                assert!(m.heading.y < -0.99);
                let look = m.heading.x.atan2(m.heading.y) + m.gaze.unwrap().yaw;
                assert!(look.cos() < -0.96);
            }
            previous = Some(m);
        }
    }
}

#[test]
fn the_undead_reach_at_rest_without_priming_the_attack_clock() {
    use rustcraft_survival::life::Creature::*;
    for kind in [Zombie, Drowned, Frostbite, Husk, Pigman, WitherSkeleton] {
        for body in [Body::Creature(kind), Body::Young(kind)] {
            let mut cast = crate::avatars::Cast::default();
            cast.entity([0.; 3], body, 20);
            let actor = &cast.entities[0];
            let (mut motion, mut instance) = Motion::sample(None, actor.at, actor.health, 1, 193);
            motion.soldier(&mut instance, None, actor, 1);
            let rest = if matches!(kind, Pigman | WitherSkeleton) {
                0
            } else {
                28
            };
            assert_eq!(instance.lighting >> 27, rest, "{body:?}");
            assert_eq!(motion.reach, 0.);
        }
    }
}

#[test]
fn attack_pose_distinguishes_hands_charge_contact_and_recovery() {
    use rustcraft_survival::life::{Creature::*, MobSignal::*, Weapon::*};
    for (kind, weapon, style) in [
        (Zombie, Bare, 0),
        (WitherSkeleton, StoneSword, 1),
        (Pigman, GoldenSpear, 2),
        (Drowned, Trident, 3),
        (Frostbite, IceBall, 4),
    ] {
        let mut life = crate::avatars::Cast::default();
        life.entity([0.; 3], Body::Creature(kind), 20);
        let mut actor = life.entities.pop().unwrap();
        for left in [false, true] {
            actor.kit = actor.kit.with_weapon(weapon).with_left_handed(left);
            let mut prior = None;
            for tick in 0..=40 {
                let signal = match tick {
                    1..=5 | 25..=26 => Follow,
                    6..=7 => Draw((tick + 12) as u8),
                    8..=15 => Strike((tick - 8) as u8),
                    27..=34 => Strike((tick - 27) as u8),
                    40 => Defeat(2),
                    _ => Rest,
                };
                let e = actor.clone().with_mob_pose(signal, 0.4, 0.3, false);
                let (mut m, mut i) = Motion::sample(prior, e.at, e.health, tick, 193);
                i.react(&e);
                m.soldier(&mut i, prior.as_ref(), &e, tick);
                assert_eq!(i.lighting & 511, 193);
                assert_eq!(i.lighting >> 22 & 1, u32::from(left));
                assert_eq!(i.lighting >> 23 & 1, u32::from(kind == WitherSkeleton));
                let swipe = weapon == IceBall && (27..=34).contains(&tick);
                assert_eq!(i.lighting >> 24 & 7, if swipe { 0 } else { style });
                if tick <= 5 {
                    assert!((m.reach - 0.2 * tick as f32).abs() < 0.01);
                } else if tick == 24 {
                    assert_eq!(m.reach, 0.);
                }
                if let Strike(age) = signal {
                    assert_eq!(i.lighting >> 14 & 7, 2);
                    assert_eq!(i.lighting >> 17 & 31, u32::from(age));
                    assert_eq!(i.lighting >> 27, 31);
                }
                if tick == 40 {
                    assert_eq!(i.lighting >> 14 & 7, 4);
                }
                prior = Some(m);
            }
            let (mut m, mut i) = Motion::sample(prior, actor.at, actor.health, 2, 193);
            m.soldier(&mut i, prior.as_ref(), &actor, 2);
            assert_eq!(m.reach, 0.);
            assert!(!m.throwing);
        }
    }
}

#[test]
fn ice_snow_spit_and_three_pronged_shots_follow_their_own_integration_order() {
    use rustcraft_survival::life::ShotKind::*;
    for kind in [Some(IceBall), Some(Trident), Some(Spit), None] {
        let mut life = crate::avatars::Cast::default();
        let velocity = [1.2, 0.2, -1.];
        let body = match kind {
            None => Body::Missile {
                arrow: false,
                velocity,
            },
            Some(kind) => Body::Shot { kind, velocity },
        };
        life.entity([3., 5., 6.], body, 1);
        let e = &mut life.entities[0];
        let mut tracks = Arrows::default();
        let mut position = Vec3::from(e.at);
        for tick in 0..4 {
            let (v, age) = e.projectile_sample().unwrap();
            let shift = tracks.offset(e, v.into(), age, tick, [0.; 3]);
            if tick == 0 {
                assert!(shift.is_none());
            } else {
                assert!(
                    Vec3::from_slice(&shift.unwrap())
                        .abs_diff_eq(position - Vec3::from(e.at), 0.001)
                );
            }
            position = Vec3::from(e.at);
            tracks.advance();
            e.stage_bow_step();
        }
        let (velocity, age) = e.projectile_sample().unwrap();
        e.body = Body::Shot {
            kind: if kind == Some(Trident) {
                IceBall
            } else {
                Trident
            },
            velocity,
        };
        assert!(tracks.offset(e, velocity.into(), age, 4, [0.; 3]).is_none());
    }
}

#[test]
fn piglin_barter_frees_the_offhand_then_restores_the_crossbow_pose() {
    use rustcraft_survival::life::MobKit;
    let mut life = crate::avatars::Cast::default();
    life.entity([0.; 3], Body::Creature(Creature::Piglin), 16);
    let mut e = life.entities.pop().unwrap();
    let mut previous = None;
    for (tick, pose) in [0u32, 1, 0].into_iter().enumerate() {
        e.kit = MobKit::try_from(pose << 19).unwrap().with_left_handed(true);
        let tick = tick as u64;
        let (mut motion, mut i) = Motion::sample(previous, e.at, 12, tick, 0x188);
        motion.soldier(&mut i, previous.as_ref(), &e, tick);
        assert_eq!(i.lighting & 511, 0x188);
        assert_eq!((i.lighting >> 22) & 1, 1);
        assert_eq!((i.lighting >> 24) & 7, if pose == 1 { 1 } else { 5 });
        previous = Some(motion);
    }
}

#[test]
fn loaded_raiders_turn_over_strafing_feet_without_losing_pose_or_lighting() {
    use rustcraft_survival::life::{Creature::*, MobSignal::*, Weapon};
    for kind in [Pillager, Piglin, Witch, Ghast, Blaze, Breeze] {
        let mut life = crate::avatars::Cast::default();
        life.entity([0.; 3], Body::Creature(kind), 12);
        let actor = life.entities.pop().unwrap();
        let mut previous = None;
        for tick in 0..=34 {
            let (pose, code, age) = match tick {
                0..=19 => (Draw(tick as u8), 3, tick),
                20..=24 => (Draw(20), 3, 20),
                25..=32 => (Strike((tick - 25) as u8), 2, tick - 25),
                _ if kind == Witch => (Drink(12), 7, 12),
                _ => (Follow, 0, 0),
            };
            let mut e = actor.clone().with_mob_pose(pose, 2.34, 0.42, false);
            e.at[0] += 0.12 * tick as f32;
            e.kit = e.kit.with_left_handed(true);
            let (mut motion, mut i) = Motion::sample(previous, e.at, 12, tick, 0x188);
            i.react(&e);
            if kind == Piglin {
                assert_eq!(e.weapon(), Weapon::Crossbow);
                motion.soldier(&mut i, previous.as_ref(), &e, tick);
                assert_eq!((i.lighting >> 24) & 7, 5);
            } else {
                motion.watch(&mut i, previous.as_ref(), &e, tick);
            }
            assert_eq!(i.lighting & 511, 0x188);
            assert_eq!(
                (i.lighting >> 13) & 1,
                u32::from(matches!(kind, Piglin | Pillager | Witch))
            );
            assert_eq!((i.lighting >> 14) & 7, code);
            assert_eq!((i.lighting >> 17) & 31, age as u32);
            if tick <= 32 {
                let heading = i.facing[0].atan2(i.facing[1]);
                assert!((heading - 2.34).abs() < 0.02);
                if tick >= 2 {
                    assert!(motion.gaze.unwrap().pace > 0.8);
                }
            }
            previous = Some(motion);
        }
    }
}

#[test]
fn mirrors_move_in_step_and_do_not_leak_a_stationary_weapon() {
    let (sample, _) = Motion::sample(None, [2., 4., -3.], 32, 4, 255);
    let (next, instance) = Motion::sample(Some(sample), [2.2, 4., -3.], 32, 5, 255);
    let copies = instance.mirrors(71, 5, &next);
    for (i, copy) in copies.iter().enumerate() {
        assert_eq!(copy.facing, instance.facing);
        assert_eq!(copy.stride, instance.stride);
        assert!(copies[..i].iter().all(|c| c.at != copy.at));
        let shift = Vec3::from(copy.at) - Vec3::from(instance.at);
        assert!((0.5..=3.0001).contains(&shift.z.abs()));
        assert!((0.49..=3.0001).contains(&shift.x.abs()));
        assert!(shift.abs_diff_eq(
            Vec3::from(copy.previous) - Vec3::from(instance.previous),
            1e-5
        ));
        assert_eq!(copy.at, instance.mirrors(71, 1199, &next)[i].at);
    }
    let changed = instance.mirrors(71, 1203, &next);
    assert!(copies.iter().zip(changed).any(|(a, b)| a.at != b.at));
    let (hurt, body) = Motion::sample(Some(next), instance.at, 22, 6, 255);
    assert!(body.mirrors(71, 6, &hurt).iter().all(|v| v.at == body.at));
    assert!(
        body.mirrors(71, hurt.flash_until, &hurt)
            .iter()
            .all(|v| v.at != body.at)
    );
}

#[test]
fn sulfur_cubes_turn_the_shell_to_watch_without_steering_the_next_hop() {
    use rustcraft_survival::life::{Creature::SulfurCube, Form, MobSignal::Rest, Swallowed};
    for (body, form, side) in [
        (Body::Young(SulfurCube), Form::Natural, 0.5),
        (Body::Creature(SulfurCube), Form::Natural, 1.),
        (Body::Creature(SulfurCube), Form::Sulfur(Swallowed::Tnt), 1.),
    ] {
        let cube = ActorView::staged(1, [0.; 3], body, form);
        let mut previous = None;
        let mut last = 0.;
        for tick in 0..=16 {
            let mut e = cube.clone();
            if (1..=6).contains(&tick) {
                e = e.with_mob_pose(Rest, 0.5, -0.3, false);
            } else if tick > 12 {
                e.at[0] += 0.08 * (tick - 12) as f32;
            }
            let (mut m, mut i) = Motion::sample(previous, e.at, e.health, tick, 137);
            i.react(&e);
            m.watch(&mut i, previous.as_ref(), &e, tick);
            let yaw = i.facing[0].atan2(i.facing[1]);
            // At zero blend the shader must reconstruct the last visible angle.
            assert!((yaw + i.look[0] - last).abs() < 1e-5);
            assert_eq!((i.look[1], i.look[3], i.stride), (side, 0., 0.));
            if tick <= 12 {
                assert_eq!(m.heading, Vec2::Y);
                assert!((yaw - last).abs() <= 0.231);
            }
            if (3..=6).contains(&tick) {
                assert!((yaw - e.aim_yaw().unwrap()).abs() < 1e-5);
            } else if tick >= 12 {
                assert_eq!(i.facing, m.heading.to_array());
            }
            previous = Some(m);
            last = yaw;
        }
    }
}

#[test]
fn only_cube_contacts_drive_the_spring_across_repeats_gaps_and_warps() {
    use rustcraft_survival::life::{Creature::*, CubePulse::*, MobSignal};
    for kind in [Slime, MagmaCube, SulfurCube] {
        let mut life = crate::avatars::Cast::default();
        life.entity([0.; 3], Body::Creature(kind), 10);
        let actor = life.entities.pop().unwrap();
        let sample = |e: &ActorView, tick, previous: Option<Motion>| {
            let (mut m, mut i) = Motion::sample(previous, e.at, e.health, tick, 137);
            i.react(e);
            m.watch(&mut i, previous.as_ref(), e, tick);
            assert_eq!(i.lighting & 511, 137);
            assert_eq!(i.lighting >> 22 & 15, 14);
            (m, i)
        };
        let (rest, _) = sample(&actor, 0, None);
        let edge = |n| actor.clone().with_cube_pulse(Jump(n));
        let (jump, i) = sample(&edge(0), 1, Some(rest));
        assert_eq!(i.stride, 0.);
        let (rise, i) = sample(&edge(1), 2, Some(jump));
        let target = if kind == MagmaCube { 0.225 } else { 0.15 };
        assert!((i.stride - target).abs() < 0.0001);
        let (apex, i) = sample(&edge(2), 3, Some(rise));
        let (replay, skipped) = sample(&edge(2), 3, Some(rest));
        assert_eq!(i.stride, skipped.stride);
        assert_eq!(apex.spring.target, replay.spring.target);
        let (same, repeat) = sample(&edge(2), 3, Some(replay));
        assert_eq!(i.stride, repeat.stride);
        let mut warp = actor.clone();
        warp.at[1] = 8.;
        assert_eq!(sample(&warp, 4, Some(same)).1.stride, 0.);
        assert_eq!(sample(&actor, 0, Some(same)).1.stride, 0.);
        assert_eq!(sample(&actor, 13, Some(same)).1.stride, 0.);
        let land = actor.clone().with_cube_pulse(Land(1));
        assert!(sample(&land, 12, Some(rest)).1.stride < 0.);
        if kind == SulfurCube {
            let mut full = actor.clone();
            full.form =
                rustcraft_survival::life::Form::Sulfur(rustcraft_survival::life::Swallowed::Tnt);
            full = full
                .with_mob_pose(MobSignal::Fuse(27), 0., 0., false)
                .with_cube_pulse(Jump(0));
            assert!(full.cube_pulse().is_none());
            let (b, i) = sample(&full, 4, Some(same));
            assert_eq!((i.look[3], i.stride), (0., 0.));
            let (_, i) = sample(&full, 5, Some(b));
            assert_eq!(i.lighting >> 27, 27);
        }
    }
}

#[test]
fn axolotl_roll_reverses_from_the_current_sample_and_rejoins_at_rest() {
    use rustcraft_survival::life::Creature::Axolotl;
    for body in [Body::Creature(Axolotl), Body::Young(Axolotl)] {
        let mut life = crate::avatars::Cast::default();
        life.entity([0.; 3], body, 10);
        let mut e = life.entities.pop().unwrap();
        let mut prior = None;
        for (tick, resting, start, end) in [
            (0, false, 0., 0.),
            (1, true, 0., 0.1),
            (5, true, 0.1, 0.5),
            (5, true, 0.5, 0.5),
            (7, false, 0.5, 0.3),
            (14, true, 0.3, 1.),
            (22, true, 1., 1.),
            (28, false, 1., 0.4),
            (32, false, 0.4, 0.),
            (60, true, 1., 1.),
        ] {
            e.set_playing_dead(resting);
            let (mut m, mut i) = Motion::sample(prior, e.at, 10, tick, 142);
            i.react(&e);
            m.watch(&mut i, prior.as_ref(), &e, tick);
            assert_eq!(
                i.lighting >> 22 & 31,
                if matches!(body, Body::Young(_)) {
                    31
                } else {
                    15
                }
            );
            assert!((i.look[3] - start).abs() < 1e-5, "start {tick}");
            assert!((i.stride - end).abs() < 1e-5, "end {tick}");
            prior = Some(m);
        }
    }
}

#[test]
fn ravager_rider_keeps_the_rear_offset_while_the_mount_steps() {
    use rustcraft_survival::life::Creature::Ravager;
    let mut life = crate::avatars::Cast::default();
    let prior = [4., 65., 4.];
    let at = [5., 66., 4.5];
    life.entity(at, Body::Creature(Ravager), 100);
    let (previous, _) = Motion::sample(None, prior, 100, 1, 0);
    let end = [at[0], at[1] + 1.6625, at[2] - 0.0625];
    let (_, mut rider) = Motion::sample(None, end, 24, 2, 0);
    rider.sit_on_mob(
        &Body::Creature(Creature::Pillager),
        &life.entities[0],
        Some(previous),
        2,
    );
    assert_eq!(
        rider.previous,
        [prior[0], prior[1] + 1.6625, prior[2] - 0.0625]
    );
    assert_eq!(rider.ride, 1 << 31);
    assert_eq!(rider.at, end);
}

#[test]
fn nursery_seats_follow_the_lowest_survivor_through_conversion() {
    use super::actors::jockey_mount;
    use crate::avatars::CreatureModel;
    use rustcraft_survival::life::{Creature::*, Jockey, horses::HorseView};

    let prior = [4., 65., 4.];
    let (previous, _) = Motion::sample(None, prior, 40, 1, 0);
    for host in [Hoglin, Zoglin, Piglin, Pigman] {
        let heights = if matches!(host, Piglin | Pigman) {
            &[0.7925, 1.585][..]
        } else {
            &[0.6875, 1.48, 2.2725][..]
        };
        for (at, hp) in [([5., 65., 4.5], 40), ([6.4, 65., 4.], 38)] {
            let mut life = crate::avatars::Cast::default();
            life.entity(
                at,
                Body::Young(host),
                if matches!(host, Piglin | Pigman) {
                    16
                } else {
                    hp
                },
            );
            let mut view = HorseView::default();
            for (i, &height) in heights.iter().enumerate() {
                let end = [at[0], at[1] + height, at[2]];
                life.entity(end, Body::Young(Piglin), 16);
                view.jockeys.push(Jockey {
                    mount: life.entities[0].id,
                    rider: life.entities[i + 1].id,
                });
            }
            for i in 1..=heights.len() {
                for kind in [Piglin, Pigman] {
                    life.entities[i].body = Body::Young(kind);
                    let rider = &life.entities[i];
                    let mount = jockey_mount(rider, Some(&view), &life.entities).unwrap();
                    assert_eq!(mount.id, life.entities[0].id);
                    for history in [Some(previous), None] {
                        let (_, mut instance) = Motion::sample(None, rider.at, rider.health, 2, 0);
                        instance.sit_on_mob(&rider.body, mount, history, 2);
                        let start = if history.is_some() { prior } else { at };
                        assert_eq!(instance.previous, [start[0], rider.at[1], start[2]]);
                        assert_eq!(instance.ride, if kind == Pigman { 0 } else { 1 << 31 });
                        assert_eq!(instance.at, rider.at);
                    }
                    // Conversion switches from hinged to soldier joints.
                    let legs = if kind == Pigman { [123, 124] } else { [98, 99] };
                    {
                        let mut mesh = Vec::new();
                        CreatureModel::of(rider)
                            .unwrap()
                            .append(&mut mesh, rider.at);
                        for leg in legs {
                            assert!(mesh.iter().any(|v| v.tile & 255 == leg));
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn nursery_conversion_keeps_feet_and_boots_planted() {
    use crate::avatars::CreatureModel;
    use rustcraft_survival::life::{ArmorMaterial, Creature::*, Weapon};

    let mut life = crate::avatars::Cast::default();
    life.entity([4., 65., 4.], Body::Young(Zoglin), 40);
    life.entity([4., 65.6875, 4.], Body::Young(Pigman), 20);
    let mut rider = life.entities.pop().unwrap();
    rider.kit = rider
        .kit
        .with_weapon(Weapon::GoldenSword)
        .with_armor(3, ArmorMaterial::Gold);
    let (mut prior, mut first) = Motion::sample(None, rider.at, rider.health, 1, 0);
    prior.soldier(&mut first, None, &rider, 1);
    prior.phase = 0.25;
    rider.at[0] += 0.2;
    let (mut motion, mut instance) =
        Motion::sample(Some(prior), rider.at, rider.health, 2, 1 << 10);
    motion.soldier(&mut instance, Some(&prior), &rider, 2);
    assert!(instance.stride > instance.look[3] && instance.look[3] > 0.);
    let before = instance;
    let mount = &mut life.entities[0];
    mount.at[0] = rider.at[0];
    instance.sit_on_mob(&rider.body, mount, None, 2);
    // In the soldier rig the two phase endpoints drive leg swing, and
    // the seated bit folds legs 123/124 up around the hip.
    assert_eq!((instance.look[3], instance.stride), (0., 0.));
    assert_eq!(&instance.look[..3], &before.look[..3]);
    assert_eq!(instance.lighting, before.lighting);
    for hand in [false, true] {
        let layer = instance.enchanted(hand, 2);
        assert_eq!(layer.ride & 0x8000_ffff, 0);
        assert_eq!(layer.position(), rider.at);
    }
    let layers = CreatureModel::loadout(&rider, [0; 5]);
    {
        let mut held = Vec::new();
        layers[0].unwrap().append(&mut held, rider.at);
        assert!(held.iter().any(|v| v.tile & 255 == 127));
        for model in [CreatureModel::of(&rider), layers[4]] {
            let mut mesh = Vec::new();
            model.unwrap().append(&mut mesh, rider.at);
            for leg in [123, 124] {
                let foot = mesh
                    .iter()
                    .filter(|v| v.tile & 255 == leg)
                    .map(|v| v.pos[1])
                    .fold(f32::INFINITY, f32::min);
                assert!((foot - rider.at[1]).abs() < 1e-4);
            }
        }
    }
    for host in [
        Body::Young(Chicken),
        Body::Creature(Chicken),
        Body::Creature(Strider),
    ] {
        mount.body = host;
        let mut other = before;
        other.sit_on_mob(&rider.body, mount, None, 2);
        assert_eq!(other.ride, 1 << 31);
    }
}

#[test]
fn nursery_seats_require_a_live_linked_rider_and_visible_juvenile_host() {
    use super::actors::jockey_mount;
    use rustcraft_survival::life::{Creature::*, Jockey, horses::HorseView};

    let mut life = crate::avatars::Cast::default();
    life.entity([4., 65., 4.], Body::Young(Zoglin), 40);
    life.entity([4., 65.6875, 4.], Body::Young(Pigman), 20);
    let mut rider = life.entities.pop().unwrap();
    let mut view = HorseView::default();
    assert!(jockey_mount(&rider, Some(&view), &life.entities).is_none());
    view.jockeys.push(Jockey {
        mount: life.entities[0].id,
        rider: rider.id,
    });
    assert!(jockey_mount(&rider, None, &life.entities).is_none());
    assert!(jockey_mount(&rider, Some(&view), &[]).is_none());
    assert!(jockey_mount(&rider, Some(&view), &life.entities).is_some());
    rider.health = 0;
    assert!(jockey_mount(&rider, Some(&view), &life.entities).is_none());
    rider.health = 20;
    view.jockeys[0].rider += 1;
    assert!(jockey_mount(&rider, Some(&view), &life.entities).is_none());
    view.jockeys[0].rider = rider.id;
    view.jockeys[0].mount += 1;
    assert!(jockey_mount(&rider, Some(&view), &life.entities).is_none());
    view.jockeys[0].mount = life.entities[0].id;
    for body in [
        Body::Creature(Hoglin),
        Body::Creature(Zoglin),
        Body::Creature(Piglin),
        Body::Creature(Pigman),
        Body::Young(Pig),
    ] {
        life.entities[0].body = body;
        assert!(jockey_mount(&rider, Some(&view), &life.entities).is_none());
    }
}

#[test]
fn chicken_passenger_shares_the_mounts_recoil_without_a_vehicle_index() {
    use rustcraft_survival::life::Creature::Chicken;
    let mut life = crate::avatars::Cast::default();
    let prior = [4., 65., 4.];
    let at = [6.4, 65., 4.];
    life.entity(at, Body::Creature(Chicken), 2);
    let (previous, _) = Motion::sample(None, prior, 4, 1, 0);
    for offset in [0.1875, 0.5125, 0.575] {
        let end = [at[0], at[1] + offset, at[2]];
        let (_, mut rider) = Motion::sample(None, end, 20, 2, 0);
        rider.sit_on_mob(
            &Body::Young(Creature::Zombie),
            &life.entities[0],
            Some(previous),
            2,
        );
        assert_eq!(rider.previous, [prior[0], end[1], prior[2]]);
        assert_eq!(rider.ride, 1 << 31);
        assert_eq!(rider.at, end);
    }
}

#[test]
fn seated_creatures_face_out_at_the_stern_and_leave_the_walk_cycle_on_land() {
    use rustcraft_survival::life::Creature::*;
    use rustcraft_voxel::vehicles::{VehicleKind, VehicleView};
    let mut life = crate::avatars::Cast::default();
    let view = VehicleView {
        kind: VehicleKind::Boat,
        id: 1,
        at: [0., 65., 0.],
        yaw: 0.,
    };
    let translation = Vec3::new(-0.3, 0., 0.1);
    for kind in [
        Chicken, Pig, Wolf, Cow, Sheep, Mooshroom, Zombie, Skeleton, Villager,
    ] {
        for pose in [0, 0xff00_0000] {
            for body in [Body::Creature(kind), Body::Young(kind)] {
                let at = view.seat(1).unwrap();
                life.entity(at, body, 1);
                let e = life.entities.pop().unwrap();
                let (motion, mut sample) = Motion::sample(None, at, 1, 0, 77);
                if matches!(body, Body::Young(_)) {
                    sample.lighting |= 1 << 10;
                }
                // A full draw or a completed attention cycle uses the
                // high byte even when there is no vehicle in the world.
                sample.lighting |= pose;
                let light = sample.lighting;
                assert_eq!(sample.ride, 0);
                sample.sit(17, translation, Default::default(), (view, 1), &e);
                assert_eq!(sample.lighting, light);
                assert_eq!(sample.ride & 0x7fff_ffff, 18);
                assert_eq!(sample.stride, 0.);
                assert_eq!(
                    Vec3::from(sample.previous),
                    Vec3::from(sample.at) + translation
                );
                if matches!(kind, Zombie | Skeleton | Villager) {
                    assert_eq!(sample.facing, [0., -1.]);
                    let half = kind == Villager && matches!(body, Body::Young(_));
                    assert_eq!(sample.ride & (1 << 31) != 0, half);
                } else {
                    assert!((sample.facing[0].abs() - 1.).abs() < 1e-5);
                    assert!((sample.at[1] - 65.275).abs() < 1e-5);
                }
                let (_, on_land) = Motion::sample(Some(motion), at, 1, 1, 77);
                assert_eq!(on_land.ride, 0);
                assert_eq!(on_land.lighting, 77);
                assert_eq!(on_land.stride, 0.);
            }
        }
    }
}

#[test]
fn harness_preserves_four_seats_and_the_drivers_turn_during_interpolation() {
    let mut previous = None;
    for t in 0..4 {
        let at = [0., 60. + t as f32 * 0.2, -(t as f32)];
        let yaw = t as f32 * 0.3;
        let (mut motion, mut draw) = Motion::sample(previous, at, 15, t, 0);
        motion.mount_anchor(
            Creature::HappyGhast,
            &mut draw,
            previous.as_ref(),
            Some(yaw),
            1.,
        );
        assert_eq!(draw.facing, [yaw.sin(), yaw.cos()]);
        for blend in [0., 0.4, 1.] {
            let body = Vec3::from(draw.previous).lerp(at.into(), blend);
            for i in 0..4 {
                let (s, c) = (yaw + i as f32 * std::f32::consts::FRAC_PI_2).sin_cos();
                let offset = Vec3::new(s * 1.7, 4., -c * 1.7);
                let feet = Vec3::from(at) + offset;
                let actual = feet + motion.seat_offset(feet.into(), blend).unwrap();
                assert!(actual.abs_diff_eq(body + offset, 1e-5));
            }
        }
        previous = Some(motion);
    }
}

#[test]
fn camel_eyes_stay_in_different_seats_during_interpolation() {
    for kind in [Creature::Camel, Creature::CamelHusk] {
        let mut previous = None;
        for t in 0..4 {
            let at = [0., 60. + t as f32 * 0.2, -(t as f32)];
            let (mut motion, mut draw) = Motion::sample(previous, at, 15, t, 0);
            motion.mount_anchor(kind, &mut draw, previous.as_ref(), Some(0.), 1.);
            for blend in [0., 0.4, 1.] {
                for dz in [-0.5, 0.7] {
                    let feet = [at[0], at[1] + 1.4, at[2] + dz];
                    let actual = Vec3::from(feet) + motion.seat_offset(feet, blend).unwrap();
                    let body = Vec3::from(draw.previous).lerp(at.into(), blend);
                    assert!(actual.abs_diff_eq(body + Vec3::new(0., 1.4, dz), 1e-5));
                }
            }
            previous = Some(motion);
        }
    }
}

#[test]
fn nautilus_eye_follows_the_shell_at_its_own_seat_height() {
    for kind in [Creature::Nautilus, Creature::ZombieNautilus] {
        let mut previous = None;
        for i in 0..4 {
            let at = [0., 60. + i as f32 * 0.3, -(i as f32)];
            let (mut motion, mut draw) = Motion::sample(previous, at, 15, i, 0);
            motion.mount_anchor(kind, &mut draw, previous.as_ref(), Some(0.), 1.);
            let feet = [at[0], at[1] + 1.1375, at[2]];
            for blend in [0., 0.4, 1.] {
                let actual = Vec3::from(feet) + motion.seat_offset(feet, blend).unwrap();
                let shell = Vec3::from(draw.previous).lerp(at.into(), blend);
                assert!(actual.abs_diff_eq(shell + Vec3::Y * 1.1375, 1e-5));
            }
            previous = Some(motion);
        }
    }
}

#[test]
fn enchanted_instances_preserve_the_seat_and_do_not_change_the_body() {
    let mut body = Instance::preview(Vec3::ZERO, Vec3::ZERO, 1., 0., 15);
    for ride in [0, 1, 512, 1 << 31, (1 << 31) | 511] {
        body.ride = ride;
        for hand in [false, true] {
            let layer = body.enchanted(hand, 127);
            assert_eq!(layer.ride & 0x8000_ffff, ride);
            assert_eq!(layer.ride >> 28 & 3, if hand { 1 } else { 2 });
            assert_eq!(layer.ride >> 16 & 63, 63);
            assert_eq!(layer.lighting, body.lighting);
            assert_eq!(body.ride, ride);
        }
    }
}

#[test]
fn giant_and_vindicator_gaits_do_not_trigger_cube_or_hop_motion() {
    use rustcraft_survival::life::Creature::*;
    for (kind, expected) in [(Giant, 30), (Vindicator, 24), (Rabbit, 6), (SulfurCube, 14)] {
        let mut cast = crate::avatars::Cast::default();
        cast.entity([0.; 3], Body::Creature(kind), 20);
        let actor = &cast.entities[0];
        let (mut motion, mut instance) = Motion::sample(None, actor.at, actor.health, 1, 193);
        motion.watch(&mut instance, None, actor, 1);
        assert_eq!(instance.lighting >> 22 & 31, expected, "{kind:?}");
    }
}
