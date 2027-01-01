//! Each hop has a launch, an airborne arc, and a grounded delay.
//! Cubes advance in the air only. Never step over a wall or path around it.
use super::*;

fn impulse(magma: bool, size: f32) -> f32 {
    0.42 + if magma { size * 0.1 } else { 0. }
}

fn gravity(velocity: f32) -> f32 {
    (velocity - 0.08) * 0.98
}

#[cfg(feature = "studio")]
impl crate::life::ActorView {
    /// Replay a standing jump on a flat, dry studio floor from a fresh pose.
    /// The same three snapshots carry each edge as in a live encounter.
    pub fn stage_hop(&mut self, step: u32) -> f32 {
        use crate::life::CubePulse;
        let magma = matches!(
            self.body,
            Body::Creature(Creature::MagmaCube) | Body::Young(Creature::MagmaCube)
        );
        let mut dy = impulse(magma, f32::from(self.cube_size().unwrap_or(1)));
        let mut height = 0.;
        for n in 1..=step {
            height += dy;
            dy = gravity(dy);
            if height <= 0. {
                if step - n < 3 {
                    *self = self
                        .clone()
                        .with_cube_pulse(CubePulse::Land((step - n) as u8));
                }
                return 0.;
            }
        }
        if (1..=3).contains(&step) {
            *self = self
                .clone()
                .with_cube_pulse(CubePulse::Jump((step - 1) as u8));
        }
        height
    }
}

impl Navigation {
    pub(super) fn hop(
        &mut self,
        w: &mut World,
        e: &mut Entity,
        s: &Senses,
        plan: Plan,
        stride: f32,
        traction: f32,
    ) {
        let mut me = s.me;
        let magma = me.kind == Creature::MagmaCube;
        let size = f32::from(me.cube_size().unwrap_or(1));
        let floor = floor_here(w, me).is_some_and(|top| (me.at[1] - top).abs() <= 0.001);
        let fluid = at(w, cell(me.at));
        let swimming = water(fluid) || magma && matches!(fluid, Block::Lava | Block::FlowingLava);
        let mut launching = false;
        if swimming {
            self.vertical = self
                .vertical
                .max(if magma { 0.24 + 0.05 * size } else { 0.22 });
        } else if floor && self.vertical <= 0. {
            if s.now < self.jump_at {
                return;
            }
            launching = true;
            self.vertical = traction * impulse(magma, size);
        }

        let mut landed = false;
        let y = e.at[1];
        if self.vertical > 0. {
            // Substeps keep thin ceilings solid even on a tall launch.
            let steps = (self.vertical / 0.24).ceil().max(1.);
            for _ in 0..steps as usize {
                let next = above(e.at, self.vertical / steps);
                if !fits(w, me, next) {
                    landed = floor && e.at[1] == y;
                    self.vertical = 0.;
                    break;
                }
                e.at = next;
            }
        } else if let Some(top) =
            terrain::surface(w, e.at, me.radius(), y + self.vertical, y + 0.001)
        {
            e.at[1] = top;
            landed = true;
        } else {
            e.at[1] += self.vertical;
        }
        if e.at[1] < w.min_y() as f32 - 64. {
            e.health = 0;
            return;
        }
        if launching && e.at[1] > y {
            self.cube_edge = Some((s.now, true));
        } else if landed && !floor {
            self.cube_edge = Some((s.now, false));
        }
        if landed {
            self.vertical = 0.;
            let delay = (10 + s.draw(w) % 20) * if magma { 4 } else { 1 };
            self.jump_at = if me.kind == Creature::SulfurCube {
                // Its controller advances every tick. Food and edible drops
                // speed up the next jump without making the animal hostile.
                s.now
                    + 1
                    + if plan.goal == Goal::Follow {
                        delay / 3
                    } else {
                        delay
                    }
            } else {
                let attacking = plan.focus.is_some() && me.cube_damage() > 0;
                s.now + 2 * if attacking { delay / 3 } else { delay }
            };
        } else {
            self.vertical = gravity(self.vertical);
        }
        if stride > 0. && !plan.reached(e.at) && (!floor || !landed) {
            me.at = e.at;
            let next = towards(e.at, plan.destination, stride);
            if me.clear_slide(w, next, true) {
                e.at = next;
            }
        }
    }
}
