//! The hand may already be empty, holding the next serving or a returned bowl.
//! Only a confirmed Finish can start a burst, even when the stack didn't change.
use super::{Quat, Stack, Vec3, Vertex, avatars, meal_ticks, sample, solid};
use rustcraft_net::Peer;
use rustcraft_survival::life::{ActionSound, Feedback, Interaction, MEAL_TICKS};
use rustcraft_voxel::SOUND_WINDOW;

#[derive(Clone, Copy)]
pub(crate) struct Serving {
    item: u16,
    at: u64,
}

fn finish(sound: Option<(u64, ActionSound)>, now: u64) -> Option<u64> {
    let (at, ActionSound::Finish) = sound? else {
        return None;
    };
    (now.checked_sub(at)? < SOUND_WINDOW).then_some(at)
}

impl Serving {
    pub(crate) fn owner(action: Interaction, now: u64) -> Option<Self> {
        let (Feedback::Ate(item, _), at) = action.notice? else {
            return None;
        };
        (finish(action.last_sound, now)? == at && solid(Stack::one(item)))
            .then_some(Self { item, at })
    }

    fn pending(peer: &Peer, now: u64) -> Option<Self> {
        // The public pose is normalized to 32 ticks, even for short servings.
        let tick = u64::from(peer.gesture.meal_tick?);
        let stack = match peer.offhand {
            Some(left) if left.active => Some(left.stack),
            _ => peer.held,
        }
        .filter(|s| solid(*s))?;
        let duration = meal_ticks(stack.id);
        if tick >= MEAL_TICKS || !(tick * duration).is_multiple_of(MEAL_TICKS) {
            return None;
        }
        let at = now.checked_add(duration - tick * duration / MEAL_TICKS)?;
        Some(Self { item: stack.id, at })
    }

    pub(crate) fn burst(self, elapsed: impl FnOnce(u64, u64) -> f32) -> Burst {
        Burst {
            item: self.item,
            age: elapsed(self.at, SOUND_WINDOW),
        }
    }
}

#[derive(Default)]
pub(crate) struct Observed {
    pending: Option<Serving>,
    pub(crate) finished: Option<Serving>,
}

impl Observed {
    pub(crate) fn update(&mut self, peer: &Peer, now: u64) {
        // An observer knows only the last pose and a timestamped sound. Match
        // before replacing the pose so a held repeat can finish and start at
        // once. Repeated frames must keep the same burst and original clock.
        self.finished = finish(peer.gesture.sound, now).and_then(|at| {
            self.pending
                .filter(|s| s.at == at)
                .or_else(|| self.finished.filter(|s| s.at == at))
        });
        self.pending = Serving::pending(peer, now);
    }

    pub(crate) fn append(&self, out: &mut Vec<Vertex>, peer: &Peer, now: u64, seated: bool) {
        let Some(s) = self.finished else { return };
        let burst = s.burst(|at, ticks| now.wrapping_sub(at) as f32 / ticks as f32);
        let scale = 1.8 / 32.;
        let facing = Quat::from_rotation_y(-peer.yaw) * Quat::from_rotation_x(peer.pitch);
        let neck = if seated {
            rustcraft_voxel::vehicles::SEATED_EYE - 4. * scale
        } else {
            (if peer.sneak { 22. } else { 24. }) * scale
        };
        let mouth =
            Vec3::from(peer.feet) + Vec3::Y * neck + facing * Vec3::new(0., 1., -8.) * scale;
        burst.append(out, mouth, facing, 0.72 * scale);
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Burst {
    item: u16,
    age: f32,
}

impl Burst {
    pub(crate) fn camera(self, out: &mut Vec<Vertex>, aspect: f32) {
        let size = (aspect.max(0.1) / (16. / 9.)).min(1.);
        self.append(out, Vec3::new(0., -4.8, -16.), Quat::IDENTITY, size);
    }

    fn append(self, out: &mut Vec<Vertex>, mouth: Vec3, facing: Quat, size: f32) {
        let Self { item, age } = self;
        if !(0.0..1.).contains(&age) {
            return;
        }
        // Keep the same sixteen fragments for the life of the cue. Both
        // views use the base sprite, never private effect metadata.
        for i in 0..16 {
            let seed = u32::from(item) + 53 * i;
            let Some(color) = sample(Stack::one(item), seed) else {
                continue;
            };
            let lane = (i as f32 - 7.5) / 7.5;
            let speed = (seed * 13 % 37) as f32 / 36.;
            let depth = (seed * 7 % 31) as f32 / 15. - 1.;
            let offset = Vec3::new(
                lane * (2. + 3.8 * age),
                (speed - 0.5) * 2. + (4. + 3.5 * speed) * age - 6.5 * age * age,
                depth * (0.8 + age),
            );
            let center = mouth + facing * offset * size;
            let half = size * (0.14 + 0.08 * speed) * (1. - age * age);
            avatars::cuboid(
                out,
                center.to_array(),
                4. * (speed + age),
                [0.; 3],
                [half, 0.8 * half, half],
                color,
            );
        }
    }
}

#[cfg(test)]
mod tests;
