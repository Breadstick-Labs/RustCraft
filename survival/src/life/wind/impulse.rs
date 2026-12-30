use super::*;
use rustcraft_voxel::{
    Generator,
    machines::{Blast, PressureBody},
};

/// Queued between the world step and each avatar's turn only. The launch
/// itself belongs to Player, which already saves and reconciles momentum.
#[derive(Clone, Debug)]
pub(in crate::life) struct Gust {
    seed: u64,
    world: Generator,
    owner: u64,
    feet: Point,
    origin: Point,
    strength: f32,
    portable: bool,
}

impl Burst {
    fn strength(self, w: &World, at: Point, body: PressureBody) -> f32 {
        let distance = dist(self.at, at).sqrt();
        let radius = self.radius();
        if !distance.is_finite() || distance >= radius {
            return 0.;
        }
        let exposed = Blast::wind_exposure(w, self.at, at, body);
        let force = if self.portable { 1.22 } else { 1. };
        (1. - distance / radius) * exposed * force
    }
}

impl Life {
    pub(super) fn gust(&mut self, w: &mut World, burst: Burst, players: &[wildlife::Observer]) {
        for observer in players.iter().filter(|o| o.active && !o.position_only) {
            let feet = w.after_push(observer.feet);
            let strength = burst.strength(w, feet, PressureBody::Player);
            if strength > 0. {
                self.gusts.push(Gust {
                    seed: w.seed(),
                    world: w.generator(),
                    owner: observer.owner,
                    feet,
                    origin: burst.at,
                    strength,
                    portable: burst.portable,
                });
            }
        }
        for e in &mut self.entities {
            if e.health == 0 || dist(burst.at, e.at) >= burst.radius().powi(2) {
                continue;
            }
            let body = e.pressure_body();
            if !matches!(body, PressureBody::Creature { .. }) {
                continue;
            }
            let strength = burst.strength(w, e.at, body);
            if strength <= 0. {
                continue;
            }
            let mut eye = e.at;
            eye[1] += e.gaze_height();
            let distance = dist(eye, burst.at).sqrt();
            if distance > 0. {
                let scale = strength / distance;
                e.wind_slide(
                    w,
                    [
                        (eye[0] - burst.at[0]) * scale,
                        (eye[2] - burst.at[2]) * scale,
                    ],
                );
            }
        }
        self.sync_jockeys();
    }

    pub(in crate::life) fn take_wind(
        &mut self,
        w: &World,
        actor: &mut Explorer,
        player: &mut Player,
    ) {
        if self.gusts.is_empty() {
            return;
        }
        self.gusts.retain(|g| {
            if g.owner != actor.owner {
                return true;
            }
            if g.seed != w.seed()
                || g.world != w.generator()
                || g.feet != player.feet
                || w.loaded_block(cell(g.feet)).is_none()
                || w.loaded_block(cell(g.origin)).is_none()
                || actor.vitals.health == 0
                || actor.mount.is_some()
                || actor.flying
            {
                return false;
            }
            let levels = actor.gear.armor_enchantment(3);
            let remaining = 100u16.saturating_sub(15 * u16::from(levels));
            if remaining > 0 && player.eye().to_array() != g.origin {
                player.blast_impulse(g.origin, g.strength * (f32::from(remaining) / 100.));
                // Only the latest blast can account for the next descent.
                actor.marks.wind_spent = !g.portable && actor.wind_height.is_some();
                if g.portable {
                    actor.wind_height = Some(player.feet[1]);
                }
            }
            false
        });
    }
}
