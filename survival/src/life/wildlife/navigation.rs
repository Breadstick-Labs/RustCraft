//! Continuous movement, with a bounded local path search only on obstruction.
use super::*;
use terrain::{fits, floor_here, landing, water};
#[cfg(test)]
mod breeze;
mod frog;
mod hopping;
#[cfg(test)]
mod tests;
mod vex;

fn walks_underwater(kind: Creature) -> bool {
    use Creature::*;
    matches!(kind, Zombie | Husk | Pigman | Skeleton | Stray | Bogged)
}

/// Land movement in free water, after swimming and flying controllers.
/// Settle without overshooting the waterline, even if the goal is idle.
fn immersed_step(w: &World, me: Mob, floor: Option<f32>) -> f32 {
    let [x, y, z] = me.at;
    let target = if walks_underwater(me.kind) {
        y - 0.10
    } else {
        let p = cell(me.at);
        if w.loaded_block([p[0], p[1] + 1, p[2]])
            .is_some_and(Block::is_water)
        {
            y + 0.12
        } else {
            let h = rustcraft_voxel::water::corners(p, |q| w.loaded_block(q).unwrap_or(Block::Air));
            let surface =
                y.floor() + rustcraft_voxel::water::height(h, x - x.floor(), z - z.floor());
            let draft = (me.height() * 0.50).min(0.65);
            (surface - draft).clamp(y - 0.1, y + 0.12)
        }
    };
    target.max(floor.unwrap_or(f32::NEG_INFINITY))
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Navigation {
    route: Vec<Point>,
    retry_at: u64,
    jump_at: u64,
    #[serde(skip)]
    pub(super) cube_edge: Option<(u64, bool)>,
    #[serde(skip)]
    pub(super) ravager_collision: bool,
    vertical: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    peak: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) impulse: Option<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) recoil: Option<Point>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    leap: Option<Leap>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    vex: Option<Box<vex::Flight>>,
}

impl Life {
    /// Count one uninterrupted fall on a living pig. Navigation clears the
    /// descent on a landing, swim or jump, even on a long downhill route.
    pub(in crate::life) fn record_pig_ride(&self, a: &mut Explorer) {
        let previous = a.pig_peak.take();
        let Some(Ride::Pig(id)) = a.mount else { return };
        let Some(pig) = self.pig_mount(id, a.owner) else {
            return;
        };
        if a.vitals.health == 0 || !matches!(pig.body, Body::Creature(Creature::Pig)) {
            return;
        }
        let seat = pig.at[1] + 1.;
        let start = previous.unwrap_or(seat);
        if start - seat > 5. {
            a.achieve(crate::progress::Goal::Pig);
        }
        a.pig_peak = Some(match self.brains.get(&id).and_then(|b| b.navigation.peak) {
            Some(peak) => start.min(peak + 1.).max(seat),
            None => seat,
        });
    }
}

// A Breeze or frog commits to a landing before takeoff. Recheck each half-step
// against world edits, including a newly placed ceiling or fence.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Leap {
    start: Point,
    end: Point,
    step: u8,
}

impl Leap {
    const STEPS: u8 = 34;

    fn point(self, step: u8) -> Point {
        let t = f32::from(step) / f32::from(Self::STEPS);
        let position = std::array::from_fn(|i| self.start[i] + (self.end[i] - self.start[i]) * t);
        above(position, 10.4 * t * (1. - t))
    }

    fn clear(self, w: &mut World, me: Mob, step: u8) -> bool {
        let next = self.point(step);
        if me.kind == Creature::Frog {
            if !route_loaded(w, me, next) {
                return false;
            }
            let b = at(w, cell(next));
            return !water(b) && !b.is_fluid() && !b.is_fire() && fits(w, me, next);
        }
        // Revalidate the exact spot beneath the Breeze at touchdown. A
        // newly dangerous or missing support invalidates the saved landing.
        use terrain::TerrainRead::Loaded;
        w.loaded_block(cell(next))
            .is_some_and(|b| !b.is_fluid() && !b.is_fire())
            && terrain::fits_read(w, me, next, Loaded)
            && (step != Self::STEPS
                || breeze_support(w, next, 0.001).is_some_and(|b| {
                    !b.campfire_lit() && !matches!(b, Block::MagmaBlock | Block::Cactus)
                }))
    }
}

impl Brain {
    /// The initial horizontal sweep is immediate. Continue the impulse
    /// on the simulation clock so a hitbox, shadow and mesh travel together.
    pub(in crate::life) fn hit_motion(
        brains: &mut std::collections::BTreeMap<u64, Self>,
        w: &mut World,
        entity: &mut Entity,
        now: u64,
        push: [f32; 2],
        terminal: bool,
    ) {
        let Some(mut me) = entity.collision_body() else {
            return;
        };
        if me.kind.is_display()
            || matches!(me.kind, Creature::Shulker | Creature::IronGolem)
            || entity.creaking_frozen()
        {
            return;
        }
        me.id = entity.id;
        if me.kind == Creature::Bat {
            entity.form = Form::Natural;
        }
        let [x, y, z] = me.at;
        entity.knockback(w, [x + push[0], y, z + push[1]], terminal);
        // Bees and fish have separate flight and swimming controllers.
        if me.kind.fish()
            || me.kind == Creature::HappyGhast
            || me.kind == Creature::Parrot
            || me.kind.ambient_flyer()
            || me.kind == Creature::Frog && me.young
            || me.kind == Creature::Bee
            || me.terrain_read().get(w, cell(me.at)).is_some_and(water)
            || floor_here(w, me) != Some(y)
        {
            return;
        }
        let brain = brains
            .entry(entity.id)
            .or_insert_with(|| Self::new(me, now));
        let nav = &mut brain.navigation;
        nav.clear_route();
        nav.impulse = None;
        nav.leap = None;
        nav.vertical = 0.;
        let dx = entity.at[0] - x;
        let dz = entity.at[2] - z;
        let scale = 0.16 / dx.hypot(dz).max(0.4);
        nav.recoil = Some([dx * scale, 0.4, dz * scale]);
    }
}

pub(super) fn advance_recoil(
    recoil: &mut Option<Point>,
    w: &mut World,
    e: &mut Entity,
    me: Mob,
    read: terrain::TerrainRead,
) -> bool {
    let Some([mut vx, vy, mut vz]) = recoil.take() else {
        return false;
    };
    // Golems launch vertically, charging goats horizontally. The entire
    // horizontal segment goes through the swept body check after vertical movement.
    if ![vx, vz].into_iter().all(|v| v.abs() <= 1.5)
        || !(-0.5..=0.8).contains(&vy)
        || read.get(w, cell(e.at)).is_some_and(water)
    {
        return false;
    }
    let next = above(e.at, vy);
    if vy <= 0.
        && let Some((ground, _)) =
            terrain::surface_contact_read(w, e.at, me.radius(), next[1], e.at[1], read)
    {
        e.at[1] = ground;
        return true;
    }
    let mut speed = vy;
    if terrain::fits_read(w, me, next, read) {
        e.at = next;
    } else if vy <= 0. {
        return false;
    } else {
        speed = 0.;
    }
    let start = e.at;
    let target = [start[0] + vx, start[1], start[2] + vz];
    if let Some(body) = e.collision_body()
        && body.slide_with(w, target, false, read)
    {
        e.at = target;
    }
    if e.at == start {
        vx = 0.;
        vz = 0.;
    }
    // Release long falls back to normal navigation after the impulse.
    if speed > -0.4 {
        *recoil = Some([vx * 0.86, (speed - 0.08) * 0.98, vz * 0.86]);
    }
    true
}

fn breeze_support(w: &mut World, feet: Point, radius: f32) -> Option<Block> {
    let (height, block) = terrain::surface_contact_read(
        w,
        feet,
        radius,
        feet[1] - 0.001,
        feet[1] + 0.001,
        terrain::TerrainRead::Loaded,
    )?;
    (height == feet[1]).then_some(block)
}

impl Navigation {
    pub(super) fn panda_hop(&mut self, w: &mut World, me: Mob) {
        if self.vertical <= 0.
            && floor_here(w, me) == Some(me.at[1])
            && w.loaded_block(cell(me.at)).is_some_and(|b| !water(b))
        {
            self.vertical = 0.27;
        }
    }

    pub(super) fn leap_toward(&mut self, w: &mut World, me: Mob, target: Point, sign: f32) {
        let range = dist(me.at, target);
        let [x, y, z] = cell(me.at);
        if self.recoil.is_some()
            || self.leap.is_some()
            || range <= 4. * 4.
            || range >= f32::from(me.kind.species().follow_range).powi(2)
            || w.loaded_block([x, y, z])
                .is_none_or(|b| b == Block::HoneyBlock || b.is_lava())
            || !(1..=4).all(|h| {
                w.loaded_block([x, y + h, z])
                    .is_some_and(|b| b == Block::Air || water(b))
            })
            || breeze_support(w, me.at, me.radius()).is_none()
        {
            return;
        }
        let dx = target[0] - me.at[0];
        let dz = target[2] - me.at[2];
        let distance = dx.hypot(dz);
        if distance <= f32::EPSILON {
            return;
        }
        for side in [sign, -sign] {
            // Curve the approach around the player, crossing the line of
            // engagement rather than landing on the player's feet.
            let length = (distance + 5.).min(12.);
            let end = [
                me.at[0] + (dx * length + dz * 4. * side) / distance,
                me.at[1],
                me.at[2] + (dz * length - dx * 4. * side) / distance,
            ];
            let leap = Leap {
                start: me.at,
                end,
                step: 0,
            };
            if (1..=Leap::STEPS).all(|i| leap.clear(w, me, i)) {
                self.clear_route();
                self.leap = Some(leap);
                return;
            }
        }
    }

    /// Follow continuous descents, resetting the peak on a jump, swim or
    /// ordinary landing. Walking onto the edge of a spike is harmless.
    pub(super) fn impalement(&mut self, w: &mut World, me: Mob, feet: Point) -> Option<u8> {
        let peak = self.peak.take().unwrap_or(me.at[1]);
        if feet[1] >= me.at[1]
            || matches!(
                me.kind,
                Creature::Chicken
                    | Creature::Parrot
                    | Creature::Slime
                    | Creature::MagmaCube
                    | Creature::SulfurCube
                    | Creature::Blaze
                    | Creature::Breeze
                    | Creature::Ghast
                    | Creature::Wither
                    | Creature::HappyGhast
                    | Creature::Phantom
                    | Creature::SnowGolem
                    | Creature::IronGolem
                    | Creature::CopperGolem
            )
            || water(at(w, cell(feet)))
        {
            return None;
        }
        let Some((_, floor)) =
            terrain::surface_contact(w, feet, me.radius(), feet[1] - 0.001, feet[1] + 0.001)
        else {
            self.peak = Some(peak);
            return None;
        };
        let fall = peak - feet[1];
        let damage = if floor.icicle() == Some((false, 0)) {
            (fall * 2. - 2.).ceil()
        } else if floor == Block::PointedDripstone {
            (fall * 2. - 1.).floor()
        } else if me.kind == Creature::Goat {
            (fall - 3.).ceil()
        } else {
            return None;
        };
        if me.kind == Creature::Goat {
            return (damage > 10.).then_some((damage - 10.) as u8);
        }
        Some(damage.max(0.) as u8)
    }

    // Only a straight walk across clear level ground is reversible.
    // Check the whole swept body and that the next step isn't blocked.
    // Sampling a saved site must not activate an unloaded column.
    pub(super) fn direct_step_origin(&self, w: &World, me: Mob, plan: Plan) -> Option<Point> {
        if !self.route.is_empty()
            || self.retry_at != 0
            || self.vertical != 0.
            || self.peak.is_some()
            || self.impulse.is_some()
            || self.recoil.is_some()
            || self.leap.is_some()
            || self.vex.is_some()
            || plan.reached(me.at)
            || !(0. < plan.speed && plan.speed <= 0.3)
            || !me.at.iter().all(|v| v.abs() < 16_000_000.)
            || me.at[1].fract() != 0.
            || me.at[1] != plan.destination[1]
        {
            return None;
        }
        let before = towards(me.at, plan.destination, -plan.speed);
        let after = towards(me.at, plan.destination, plan.speed);
        let span = |i: usize| {
            let from = (before[i].min(after[i]) - me.radius()).floor() as i32;
            let to = (before[i].max(after[i]) + me.radius()).floor() as i32;
            from..=to
        };
        let y = me.at[1] as i32;
        for x in span(0) {
            for z in span(2) {
                let floor = w.site_cell([x, y - 1, z]);
                if !rustcraft_voxel::shape::full_face(floor, [0, -1, 0])
                    || !(0..me.height().ceil() as i32).all(|i| w.site_cell([x, y + i, z]).is_air())
                {
                    return None;
                }
            }
        }
        Some(before)
    }

    pub(super) fn waiting_for_route(&self, now: u64) -> bool {
        self.route.is_empty() && self.retry_at > now
    }

    pub(super) fn clear_route(&mut self) {
        self.route.clear();
        self.retry_at = 0;
    }

    pub(super) fn advance(
        &mut self,
        w: &mut World,
        e: &mut Entity,
        s: &Senses,
        plan: Plan,
        speed: f32,
        searches: &mut u8,
    ) {
        let me = s.me;
        self.ravager_collision = false;
        if let Some(top) = w.geyser_top(e.at, me.radius(), me.height()) {
            let next = above(e.at, (top as f32 - e.at[1]).min(0.7));
            if fits(w, me, next) {
                self.vertical = 0.;
                e.at = next;
                return;
            }
        }
        if let Some([x, y, z]) = w.slime_launch_for(e.at, e.pressure_body()) {
            // The accepted stroke already supplied the first one-block
            // sweep at twenty ticks per second.
            self.recoil = None;
            self.vertical = y.max(0.) / 20.;
            self.impulse = Some([x / 20., z / 20.]);
            return;
        }
        if advance_recoil(&mut self.recoil, w, e, me, me.terrain_read()) {
            return;
        }
        if me.kind == Creature::Frog && !me.young {
            self.frog_jump(w, s, plan);
        }
        if let Some(mut leap) = self.leap.take()
            && (me.kind == Creature::Breeze || me.kind == Creature::Frog && !me.young)
            && leap.step <= Leap::STEPS - 2
            && dist(e.at, leap.point(leap.step)) < 0.001
            && leap.clear(w, me, leap.step + 1)
            && leap.clear(w, me, leap.step + 2)
        {
            leap.step += 2;
            e.at = leap.point(leap.step);
            self.leap = (leap.step < Leap::STEPS).then_some(leap);
            return;
        }
        if let Some([x, z]) = self.impulse.take()
            && x.abs().max(z.abs()) > 0.05
        {
            let p = e.at;
            e.displace(w, [p[0] + x, p[1], p[2] + z], false);
            if e.at != p {
                self.impulse = Some([x * 0.75, z * 0.75]);
                return;
            }
        }
        // A steering boost peaks just above a quarter block per tick.
        // Keep the full curve with ordinary speed effects on a ridden pig.
        let cap = if s.ridden && me.kind == Creature::Pig {
            0.37
        } else if me.kind == Creature::Enderman {
            0.46
        } else if me.kind == Creature::Creaking {
            0.34
        } else if (me.kind == Creature::CamelHusk
            || me.kind == Creature::Piglin && e.weapon().spear())
            && matches!(plan.goal, Goal::Pursue | Goal::Skirmish)
        {
            0.286
        } else if me.hunter() && me.young {
            0.3
        } else {
            0.25
        };
        let stride = (plan.speed * speed).min(cap);
        let current = at(w, cell(e.at));
        if me.kind == Creature::Allay {
            e.at = allay::fly(w, me, plan, stride);
            return;
        }
        if me.kind == Creature::Parrot {
            e.at = fly_parrot(w, me, plan, stride);
            return;
        }
        if me.kind == Creature::Vex {
            self.fly_vex(s, e, plan, current);
            return;
        }
        if me.kind.fish()
            || me.kind == Creature::Drowned
                && water(current)
                // Keep swimming locally when a random destination falls
                // outside the streamed area. Drift checks each actual step.
                && w.loaded_block(cell(plan.destination)).map_or(plan.goal == Goal::Roam, water)
            || me.kind == Creature::HappyGhast
            || me.amphibian() && water(current)
            || me.kind.nautilus()
            || me.kind == Creature::Turtle && plan.goal == Goal::Swim
            || matches!(
                me.kind,
                Creature::Guardian
                    | Creature::ElderGuardian
                    | Creature::Blaze
                    | Creature::Ghast
                    | Creature::Wither
                    | Creature::Squid
                    | Creature::GlowSquid
            )
        {
            e.at = drift(w, me, plan, stride);
            if current.is_bubble_column() {
                let next = above(
                    e.at,
                    if current == Block::BubbleColumn {
                        0.32
                    } else {
                        -0.22
                    },
                );
                if fits(w, me, next) {
                    e.at = next;
                }
            }
            return;
        }
        let traction = rustcraft_voxel::player::honey_factor(w, e.at);
        let stride = stride * traction;
        // A loaded sulfur cube has already been handled by its
        // material's flight model. Empty adults and young still hop.
        if (me.cube_size().is_some() || me.kind == Creature::SulfurCube)
            && !current.is_bubble_column()
            && plan.goal != Goal::Tether
        {
            self.hop(w, e, s, plan, stride, traction);
            return;
        }
        let mut ground = floor_here(w, me);
        let sinking = matches!(
            me.kind,
            Creature::IronGolem | Creature::CopperGolem | Creature::SnowGolem
        ) && water(current);
        // A taut vertical rope suspends a mob. Clamp both the upward
        // motion and the downward step so it cannot clip into a ceiling.
        if plan.goal == Goal::Tether {
            let floor = plan.destination[1] - 7.;
            let step = (floor - e.at[1]).clamp(0., 0.24);
            if step > 0. && fits(w, me, above(e.at, step)) {
                e.at[1] += step;
            }
            if e.at[1] - floor < 0.24 {
                ground = Some(ground.unwrap_or(f32::NEG_INFINITY).max(floor.min(e.at[1])));
            }
        }
        // The hostile coat springs at a visible target inside four blocks.
        // Use the low leap arc and the same clearance checks as other hunters.
        if me.killer_rabbit()
            && plan.goal == Goal::Pursue
            && ground == Some(me.at[1])
            && self.vertical <= 0.
            && s.now >= self.jump_at
            && stride > 0.
            && dist(me.at, plan.destination) < 16.
        {
            self.vertical = traction * 0.216;
            self.jump_at = s.now + 20;
        } else if matches!(
            me.kind,
            Creature::Spider
                | Creature::CaveSpider
                | Creature::Wolf
                | Creature::Cat
                | Creature::Ocelot
        ) && plan.goal == Goal::Pursue
            && ground.is_some()
            && self.vertical <= 0.
            && s.now >= self.jump_at
            && stride > 0.
            && (4.0..=16.0).contains(&dist(me.at, plan.destination))
            && s.draw(w).is_multiple_of(3)
        {
            self.vertical = traction
                * if matches!(me.kind, Creature::Cat | Creature::Ocelot) {
                    0.216
                } else {
                    0.283
                };
            self.jump_at = s.now + 20;
        }
        if current.is_bubble_column() {
            let step = if current == Block::BubbleColumn {
                0.32
            } else {
                -0.22
            };
            let next = above(e.at, step);
            if fits(w, me, next) {
                e.at = next;
            } else if step < 0.
                && let Some(floor) = ground
            {
                e.at[1] = floor;
            }
            self.vertical = 0.;
        } else if water(current) && !sinking && self.vertical <= 0. {
            let mut next = e.at;
            next[1] = immersed_step(w, Mob { at: e.at, ..me }, ground);
            if next[1] <= e.at[1] || fits(w, me, next) {
                e.at = next;
            }
        } else if self.vertical > 0. {
            let up = above(e.at, self.vertical);
            if fits(w, me, up) {
                e.at = up;
                self.vertical -= 0.04;
            } else {
                self.vertical = 0.;
            }
        } else {
            let fall = if sinking {
                0.025
            } else if at(w, cell(e.at)) == Block::PowderSnow {
                0.075
            } else if matches!(me.kind, Creature::Spider | Creature::CaveSpider)
                && e.at[1] > plan.destination[1] + 1.3
            {
                // Clingers ease down a tall drop. Ordinary leaps retain their arc.
                0.15
            } else if me.kind == Creature::Chicken {
                0.09
            } else {
                0.24
            };
            let before = e.at[1];
            e.at[1] = ground.unwrap_or(e.at[1] - fall).max(e.at[1] - fall);
            self.vertical = 0.;
            if before > e.at[1] && ground == Some(e.at[1]) && me.kind != Creature::Chicken {
                let floor = if me.kind == Creature::CopperGolem {
                    terrain::floor_contact(w, Mob { at: e.at, ..me }).map(|(_, block)| block)
                } else {
                    rustcraft_voxel::player::support(w, e.at)
                };
                if rustcraft_voxel::player::slime_surface(w, e.at, floor) {
                    self.vertical = fall * 0.8;
                }
            }
        }
        if e.at[1] < w.min_y() as f32 - 64. {
            e.health = 0;
            return;
        }
        if plan.goal == Goal::Follow
            && stride > 0.
            && ground == Some(me.at[1])
            && !s.ridden
            && !me.young
            && matches!(
                me.kind,
                Creature::Horse
                    | Creature::Cow
                    | Creature::Sheep
                    | Creature::Mooshroom
                    | Creature::Pig
                    | Creature::Chicken
            )
            && let Some(place) = follow_spacing(w, s, plan, stride)
        {
            e.at = place;
            return;
        }
        if stride == 0. || plan.reached(e.at) {
            if matches!(
                me.kind,
                Creature::Wolf | Creature::Cat | Creature::Ocelot | Creature::PolarBear
            ) && !current.is_bubble_column()
                && water(at(w, cell(e.at)))
            {
                let up = above(e.at, 0.32);
                if fits(w, me, up) {
                    e.at = up;
                }
            }
            return;
        }
        // A broad follower must finish the turn before heading across the
        // opening. Dropping a waypoint early can clip the inside corner.
        while self
            .route
            .last()
            .is_some_and(|p| horizontal(*p, e.at) <= waypoint_tolerance(me))
        {
            self.route.pop();
        }
        let destination = self.route.last().copied().unwrap_or(plan.destination);
        // Both partners advance from the same snapshot. Split the remaining
        // distance after speed effects, with a little slack for rounding.
        let stride = if plan.goal == Goal::Court && e.at[1] == plan.destination[1] {
            let remaining = horizontal(e.at, plan.destination) - plan.stop;
            stride.min((remaining + 0.01) * 0.5)
        } else if me.kind == Creature::PolarBear
            && plan.goal == Goal::Pursue
            && self.route.is_empty()
        {
            // Bound the last direct step after all speed multipliers.
            stride.min(horizontal(e.at, destination) - plan.stop + 0.01)
        } else {
            stride
        };
        let next = towards(e.at, destination, stride);
        // Both circling an opponent and walking to a random destination
        // can take a full body past the streamed area. Keep the plan until
        // the step becomes available or a new destination is chosen.
        let strafe = plan.goal == Goal::Skirmish && me.archer();
        // A zombie closing the last gap can overlap a fence or bars whose
        // shape depends on a neighbor beyond the player's loaded footprint.
        let closing = me.kind == Creature::Zombie
            && plan.goal == Goal::Pursue
            && plan.stop == 0.
            && matches!(plan.focus, Some(brain::Focus::Player(_)));
        let streamed = strafe || closing || matches!(plan.goal, Goal::Roam | Goal::Forage);
        if streamed && !me.loaded_strafe(w, next) {
            return;
        }
        let quench = matches!(me.kind, Creature::Wolf | Creature::PolarBear)
            && plan.goal == Goal::Flee
            && w.loaded_block(cell(plan.destination)).is_some_and(water);
        let fishing =
            me.kind == Creature::PolarBear && matches!(plan.goal, Goal::Pursue | Goal::Follow);
        if (me.amphibian() && plan.goal == Goal::Shelter || quench || fishing)
            && me.loaded_footprint(w, next)
        {
            // Generic ground routes avoid stepping into a pool. Bridge
            // the last fraction of a body width before the center crosses.
            let front = towards(e.at, destination, stride + me.radius());
            if [next, front].into_iter().any(|p| {
                [p, above(p, -0.5)]
                    .into_iter()
                    .any(|q| w.loaded_block(cell(q)).is_some_and(water))
            }) && fits(w, me, next)
            {
                e.at = next;
                return;
            }
        }
        if let Some(place) = walk_step(w, me, e.at, next, streamed) {
            e.at = place;
            return;
        }
        // A missing floor or route can also stop movement. Only an actual
        // side collision permits a Ravager to break nearby leaves.
        if me.kind == Creature::Ravager
            && e.at != next
            && route_loaded(w, me, e.at)
            && route_loaded(w, me, next)
        {
            let here = Mob { at: e.at, ..me };
            self.ravager_collision = !here.clear_slide(w, next, false);
        }
        // Permit a stride into a flooded drop, but never step off a dry
        // cliff. Continue moving horizontally as gravity takes over. A
        // swimmer may still leave via a normal, supported step above.
        if (walks_underwater(me.kind)
            || matches!(plan.goal, Goal::Follow | Goal::Tether)
            || fishing)
            && [next, above(next, -1.)]
                .into_iter()
                .any(|p| me.terrain_read().get(w, cell(p)).is_some_and(water))
            && fits(w, me, next)
        {
            e.at = next;
            return;
        }
        if matches!(me.kind, Creature::Spider | Creature::CaveSpider) && climb(w, me, next) {
            // When unsupported, overcome this tick's normal settling as well.
            e.at = above(me.at, 0.14);
            return;
        }
        if s.now >= self.retry_at && *searches > 0 {
            *searches -= 1;
            self.route = detour(w, me, plan.destination, strafe || closing);
            let cooldown = if self.route.is_empty() { 24 } else { 12 };
            self.retry_at = s.now + cooldown + s.draw(w) % 10;
        }
    }
}

/// At the food stop, leave enough room for separate crosshair targets.
/// Use the shared start-of-tick positions. Never push another body or
/// spend a detour search on a neighbor. Queue if neither side is safe.
fn follow_spacing(w: &mut World, s: &Senses, plan: Plan, stride: f32) -> Option<Point> {
    let me = s.me;
    let p = me.at;
    if horizontal(p, plan.destination) > 3.5 {
        return None;
    }
    let gap = match me.kind {
        Creature::Chicken => 0.75,
        Creature::Horse => 2.,
        // Two adult radii and the piglet's full width, with a little
        // slack for placing the child in a one-block-wide lane.
        Creature::Pig => 1.38,
        _ => 1.15,
    };
    let nearby = |m: &Mob| !m.young && m.kind == me.kind && m.at[1] == p[1];
    let other = s.closest(gap + stride, nearby)?;
    let d = horizontal(p, other.at);
    let next = towards(p, plan.destination, stride);
    if plan.reached(p) {
        if d >= gap {
            return None;
        }
    } else if horizontal(next, other.at) >= d.min(gap) {
        return None;
    }

    let dx = next[0] - p[0];
    let dz = next[2] - p[2];
    let side = (p[0] - other.at[0]) * dz - (p[2] - other.at[2]) * dx;
    let sign = if side < 0. || (side == 0. && me.id < other.id) {
        -1.
    } else {
        1.
    };
    let sides = [(dz * sign, -dx * sign), (-dz * sign, dx * sign)];
    // Back up only to untangle an existing overlap. A follower with
    // enough room in a narrow gate should simply wait for the leader.
    let back = if dx.abs() > dz.abs() {
        (-dx, 0.)
    } else {
        (0., -dz)
    };
    let behind = horizontal(p, plan.destination)
        .total_cmp(&horizontal(other.at, plan.destination))
        .then(me.id.cmp(&other.id))
        .is_gt();
    for (x, z) in sides.into_iter().chain((d < gap && behind).then_some(back)) {
        let q = [p[0] + x, p[1], p[2] + z];
        if horizontal(q, other.at) > d
            && !s.neighbors().any(|m| {
                m.id != me.id && nearby(&m) && dist(q, m.at) < dist(p, m.at).min(gap * gap)
            })
            && landing(w, me, q, 0., 0.).is_some()
        {
            return Some(q);
        }
    }
    Some(p)
}

fn horizontal(a: Point, b: Point) -> f32 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}

fn towards(start: Point, to: Point, stride: f32) -> Point {
    let scale = (stride / horizontal(start, to).max(0.001)).min(1.);
    [
        start[0] + (to[0] - start[0]) * scale,
        start[1],
        start[2] + (to[2] - start[2]) * scale,
    ]
}

fn walk_step(w: &mut World, me: Mob, start: Point, next: Point, strafe: bool) -> Option<Point> {
    // Climbers can carry their center across the lip once their front feet
    // reach the top.
    let down = match me.kind {
        Creature::Spider | Creature::CaveSpider => 4.25,
        _ => 1.25,
    };
    let mut step = terrain::walking_landing(w, me, next, down, 1.001, walks_underwater(me.kind))?;
    if step[1] > start[1] {
        let raised = above(start, step[1] - start[1]);
        // On a rise the head must clear blocks above the old footprint too.
        if (strafe && !me.loaded_rise(w, raised)) || !fits(w, me, raised) {
            return None;
        }
    } else if step[1] < start[1] {
        // Gravity takes over on the next tick. Don't snap down off steps or in mid-hop.
        step[1] = start[1];
        if !fits(w, me, step) {
            return None;
        }
    }
    Some(step)
}

fn climb(w: &mut World, me: Mob, mut next: Point) -> bool {
    next[1] = me.at[1];
    !fits(w, me, next) && fits(w, me, above(me.at, 0.14))
}

fn waypoint_tolerance(me: Mob) -> f32 {
    (0.5 - me.radius()).clamp(0.005, 0.13)
}

// Resolving a connected block against an adjacent stair can read two
// blocks past the body. A speculative route must not generate that terrain.
fn route_loaded(w: &World, me: Mob, [x, _, z]: Point) -> bool {
    let r = me.radius() + 2.;
    [x - r, x + r].into_iter().all(|x| {
        [z - r, z + r]
            .into_iter()
            .all(|z| w.loaded_block(cell([x, w.min_y() as f32, z])).is_some())
    })
}

/// Prefer reachable cells near the goal so open ground behind the mob does
/// not consume the search budget before it finds the end of a wall.
/// Keep cardinal steps and break ties by discovery order for stable replay.
/// Return waypoints in reverse order so stepping through the route needs no shifts.
fn detour(w: &mut World, me: Mob, target: Point, strafe: bool) -> Vec<Point> {
    use std::{cmp::Reverse, collections::BinaryHeap};

    const LIMIT: usize = 48;
    let [x, _, z] = cell(me.at);
    let center = [x as f32 + 0.5, me.at[1], z as f32 + 0.5];
    // A wide body can stop short of a wall while its cell center is
    // already too close. In that case keep cardinal turns on a grid
    // anchored at the actual feet instead of steering into the wall.
    let start = if center == me.at
        || route_loaded(w, me, me.at)
            && route_loaded(w, me, center)
            && me.clear_slide(w, center, true)
            && terrain::walking_landing(w, me, center, 0., 0., walks_underwater(me.kind)).is_some()
    {
        center
    } else {
        me.at
    };
    let mut queue = Vec::with_capacity(LIMIT);
    queue.push((start, 0));
    let mut visited = BTreeSet::from([[x, z]]);
    let mut frontier = BinaryHeap::with_capacity(LIMIT);
    frontier.push(Reverse((0, 0)));
    let mut best = 0;
    let mut distance = horizontal(start, target);
    while queue.len() < LIMIT
        && let Some(Reverse((_, head))) = frontier.pop()
    {
        let (here, _) = queue[head];
        for [dx, dz] in [[1., 0.], [-1., 0.], [0., 1.], [0., -1.]] {
            let next = [here[0] + dx, here[1], here[2] + dz];
            let [x, _, z] = cell(next);
            if !visited.insert([x, z]) {
                continue;
            }
            // Archers can resolve the exact shapes along a loaded edge.
            // Requiring the generic two-block margin as well can prevent
            // them from taking the first step back towards the interior.
            let loaded = if strafe {
                me.loaded_strafe(w, next)
            } else {
                route_loaded(w, me, next)
            };
            if !loaded {
                continue;
            }
            let Some(place) =
                terrain::walking_landing(w, me, next, 1.25, 1.001, walks_underwater(me.kind))
            else {
                continue;
            };
            let d = horizontal(place, target);
            if d < distance {
                distance = d;
                best = queue.len();
            }
            // Distance is nonnegative, so the bits preserve its sort order.
            frontier.push(Reverse((d.to_bits(), queue.len())));
            queue.push((place, head));
            if queue.len() == LIMIT {
                break;
            }
        }
        if distance < 0.75 {
            break;
        }
    }
    let mut route = Vec::new();
    while best != 0 {
        let (point, parent) = queue[best];
        route.push(point);
        best = parent;
    }
    if !route.is_empty() && horizontal(me.at, start) > waypoint_tolerance(me) {
        route.push(start);
    }
    route
}

/// An owner must be able to call the bird down for a grounded order.
/// Cross low obstacles in flight, then settle without snapping through
/// a landing surface. No speculative movement into an unloaded column.
fn fly_parrot(w: &mut World, me: Mob, mut plan: Plan, stride: f32) -> Point {
    let descending = me.at[1] > plan.destination[1] + 0.5;
    let ascending = me.at[1] < plan.destination[1] - 0.5;
    let vertical =
        plan.goal == Goal::Swim || plan.goal == Goal::Follow && (descending || ascending);
    let settling = plan.reached(me.at) && !vertical || matches!(plan.goal, Goal::Rest | Goal::Sit);
    let speed = if settling {
        if !me.loaded_footprint(w, me.at) {
            return me.at;
        }
        // A high flight above a ravine still descends a stride at a time.
        plan.destination = landing(w, me, me.at, 0.1, 0.001).unwrap_or_else(|| above(me.at, -0.10));
        if w.loaded_block(cell(plan.destination)).is_some_and(water) {
            return me.at;
        }
        0.10
    } else {
        if plan.goal == Goal::Roam {
            plan.destination[1] += 0.75;
        }
        stride
    };
    let r = me.radius() + speed;
    let [x, y, z] = me.at;
    for dx in [-r, r] {
        for dz in [-r, r] {
            if w.loaded_block(cell([x + dx, y, z + dz])).is_none() {
                return me.at;
            }
        }
    }
    let next = drift(w, me, plan, speed);
    if next[0] == x
        && next[2] == z
        && !settling
        && plan.destination[1] >= y - 0.1
        && !plan.reached(me.at)
    {
        let up = above(me.at, speed);
        if fits(w, me, up) {
            return up;
        }
        // A ceiling prevents climbing. Descend to the nearest foothold
        // rather than hovering indefinitely in the last crack.
        if let Some(p) = landing(w, me, me.at, speed, 0.001) {
            return p;
        }
    }
    next
}

fn drift(w: &mut World, me: Mob, plan: Plan, stride: f32) -> Point {
    let limit_step = me.amphibian() || me.kind.nautilus();
    let swimming = matches!(
        me.kind,
        Creature::Guardian | Creature::ElderGuardian | Creature::Squid | Creature::GlowSquid
    ) || me.kind.fish()
        || limit_step
        || me.kind == Creature::Turtle && plan.goal == Goal::Swim;
    if swimming && !water(at(w, cell(me.at))) {
        if me.kind == Creature::GlowSquid {
            // Its dry-step handler owns the fall and air timer.
            return me.at;
        }
        let mut p = me.at;
        p[1] = floor_here(w, me).unwrap_or(p[1] - 0.24);
        return p;
    }
    let mut p = me.at;
    let len = dist(p, plan.destination).sqrt().max(0.01);
    let stride = if limit_step {
        stride.min((len - plan.stop).max(0.))
    } else {
        stride
    };
    let scale = (stride / len).min(1.);
    let mut step: Point = std::array::from_fn(|i| (plan.destination[i] - me.at[i]) * scale);
    if me.kind == Creature::Nautilus && plan.goal == Goal::Court {
        // Both swimmers advance from the same snapshot. Split the free
        // space along their most separated axis and keep the other two
        // free to align, including when one shell is above the other.
        let width = 2. * me.radius();
        let gap = [width, me.height(), width];
        let free = |i: usize| (plan.destination[i] - me.at[i]).abs() - gap[i];
        let axis = (0..3).max_by(|&a, &b| free(a).total_cmp(&free(b))).unwrap();
        let limit = (free(axis) * 0.5 - 0.001).max(0.);
        step[axis] = step[axis].clamp(-limit, limit);
    }
    for axis in [1, 0, 2] {
        let mut next = p;
        next[axis] += step[axis];
        if limit_step && !me.loaded_footprint(w, next) {
            continue;
        }
        let clear = if me.kind == Creature::Drowned && plan.goal == Goal::Roam {
            terrain::fits_read(w, me, next, terrain::TerrainRead::Loaded)
        } else {
            fits(w, me, next)
        };
        if clear && (!swimming || water(at(w, cell(next)))) {
            p = next;
        }
    }
    p
}
