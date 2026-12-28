//! Crossings belong to the confirmed body. Immersion follows the rendered
//! eye, including in third person. All sampling is resident-only.
use super::{Audio, Block, Cue, Impact, wildlife::balance};
use crate::renderer::weather::Surroundings;
use glam::Vec3;
use rustcraft_voxel::{World, player};

mod voice;
pub(super) use voice::render;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sound {
    Enter,
    Leave,
    Immersion,
    Stream,
    Pop,
}

#[derive(Clone, Copy)]
pub(crate) struct LiquidView {
    pub eye: Vec3,
    pub look: Vec3,
    pub medium: Block,
    pub feet: Option<Vec3>,
    pub swimming: bool,
}

#[derive(Clone, Copy)]
struct Sample {
    tick: u64,
    feet: Option<Vec3>,
    surface: Option<Vec3>,
    submerged: bool,
}

#[derive(Default)]
pub(super) struct Listener {
    last: Option<Sample>,
    crossing: u64,
    ambient: u64,
    pop: u64,
}

// A toe can enter a shallow sheet before the center of the player reaches
// the cell. Project the point of contact onto the same triangles as the eye.
fn surface(world: &World, feet: Vec3, swimming: bool) -> Option<Vec3> {
    let mut highest: Option<Vec3> = None;
    for cell in player::occupied_cells_in_pose(feet.into(), swimming) {
        let Some(block) = world
            .loaded_block(cell)
            .filter(|b| b.water_level().is_some())
        else {
            continue;
        };
        let origin = Vec3::from(cell.map(|x| x as f32));
        // Keep the far face inside this cell even at large signed coordinates.
        let end = Vec3::from(cell.map(|n| (n as f32 + 1.).next_down()));
        let mut at = feet.clamp(origin, end.max(origin));
        if block.is_waterlogged() && !world.loaded_medium(at.into()).is_water() {
            continue;
        }
        if let Some(y) = world.loaded_water_surface(at.into())
            && y > at.y
        {
            at.y = y;
            // On a level pool the first cell in scan order may only
            // overlap one toe. Prefer the point directly under the body.
            if highest.is_none_or(|old| {
                y > old.y || y == old.y && at.distance_squared(feet) < old.distance_squared(feet)
            }) {
                highest = Some(at);
            }
        }
    }
    highest
}

fn positioned(view: LiquidView, at: Vec3, radius: f32, sound: Sound, gain: f32) -> (Cue, f32) {
    let delta = at - view.eye;
    let yaw = view.look.x.atan2(-view.look.z);
    let pan = balance(yaw, delta);
    (
        Cue::Liquid(sound, pan),
        gain * (1. - delta.length() / radius).max(0.),
    )
}

impl Listener {
    fn crossing(&mut self, world: &World, view: LiquidView, tick: u64) -> Option<(Cue, f32)> {
        let now = Sample {
            tick,
            feet: view.feet,
            surface: view
                .feet
                .and_then(|feet| surface(world, feet, view.swimming)),
            submerged: view.medium.is_water(),
        };
        let Some(last) = self.last.replace(now) else {
            self.pop = tick.saturating_add(18);
            self.ambient = tick.saturating_add(1);
            return None;
        };
        if now.submerged != last.submerged {
            self.ambient = tick;
        }
        let delta = now.feet? - last.feet?;
        // Drainage, paused input, teleports and long gaps never replay a splash.
        let gap = tick - last.tick;
        if tick < self.crossing
            || gap > rustcraft_voxel::SOUND_WINDOW
            || delta == Vec3::ZERO
            || delta.length_squared() >= 64.
        {
            return None;
        }
        let (point, sound) = match (last.surface, now.surface) {
            (None, Some(at)) => (at, Sound::Enter),
            (Some(at), None) => (at, Sound::Leave),
            _ => return None,
        };
        self.crossing = tick.saturating_add(4);
        let speed = (delta.length() / gap as f32).min(1.);
        Some(positioned(view, point, 12., sound, 0.48 + 0.52 * speed))
    }

    fn ambience(&mut self, medium: Block, nearby: Surroundings, tick: u64) -> Option<(Cue, f32)> {
        if tick < self.ambient {
            return None;
        }
        // Eight-tick grains overlap for two ticks, bounding the tail after
        // leaving the water. No background loop or backlog of missed sounds.
        if medium.is_water() {
            self.ambient = tick.saturating_add(6);
            Some((Cue::Liquid(Sound::Immersion, 0.), 0.65))
        } else if !medium.is_fluid() && nearby.stream * 0.33 > nearby.rain * 0.18 {
            self.ambient = tick.saturating_add(6);
            Some((Cue::Liquid(Sound::Stream, 0.), 0.62 * nearby.stream))
        } else if !medium.is_fluid() && nearby.rain > 0. {
            self.ambient = tick.saturating_add(7 + (tick.wrapping_mul(71) >> 5) % 8);
            Some((Cue::Contact(Impact::Step, Block::Water), 0.18 * nearby.rain))
        } else {
            None
        }
    }

    fn pop(
        &mut self,
        world: &World,
        view: LiquidView,
        nearby: Surroundings,
        tick: u64,
    ) -> Option<(Cue, f32)> {
        if tick < self.pop || view.medium.is_fluid() {
            return None;
        }
        let [x, y, z] = nearby.lava?;
        // Weather can cache a site for four ticks. Suppress a stale pop
        // immediately if the pool was covered, collected or hardened.
        let mut point = Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5);
        point.y = world.loaded_lava_surface(point.into())?;
        if world.loaded_block([x, y + 1, z]) != Some(Block::Air) {
            return None;
        }
        let seed =
            (tick ^ (x as u64).rotate_left(17) ^ z as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        self.pop = tick.saturating_add(27 + (seed >> 32) % 51);
        Some(positioned(view, point, 6., Sound::Pop, 0.78))
    }
}

impl Audio {
    pub fn reset_water(&mut self) {
        self.listener = Listener::default();
    }

    pub fn water(
        &mut self,
        world: &World,
        view: LiquidView,
        nearby: Surroundings,
        tick: u64,
        gain: f32,
    ) {
        let listener = &mut self.listener;
        if listener.last.as_ref().is_some_and(|last| tick <= last.tick) {
            return;
        }
        let cues = [
            listener.crossing(world, view, tick),
            listener.ambience(view.medium, nearby, tick),
            listener.pop(world, view, nearby, tick),
        ];
        if gain.is_finite() && gain > 0. {
            for (cue, level) in cues.into_iter().flatten() {
                self.play(cue, gain * level);
            }
        }
    }
}
