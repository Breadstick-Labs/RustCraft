use super::*;
use crate::alchemy::BREATH;
use rustcraft_voxel::machines::PressureBody;

#[derive(Clone, Copy, Debug)]
pub(super) enum Target {
    Creature(u64),
    Player(Option<u64>),
}

#[derive(Clone, Copy)]
pub(in crate::life) struct Bounds {
    pub(super) feet: Point,
    pub(super) target: Target,
    radius: f32,
    height: f32,
    riders: [Option<u64>; 4],
    pub(in crate::life) reflector: Option<u64>,
}

impl Bounds {
    pub(in crate::life) fn player(
        feet: Point,
        observer: Option<&wildlife::Observer>,
        owner: Option<u64>,
    ) -> Self {
        Self {
            feet,
            radius: 0.3,
            height: observer.map_or(rustcraft_voxel::player::HEIGHT, |o| o.height),
            riders: [None; 4],
            reflector: None,
            target: Target::Player(owner),
        }
    }

    // First intersection of the current segment with the box. A thin
    // creature must not be skipped by a fast dispenser shot.
    pub(in crate::life) fn contact(self, start: Point, velocity: Point) -> Option<f32> {
        let mut enter = 0.0_f32;
        let mut leave = 1.0_f32;
        for i in 0..3 {
            let lower = self.feet[i] - if i == 1 { 0. } else { self.radius } - 0.3;
            let upper = self.feet[i] + if i == 1 { self.height } else { self.radius } + 0.3;
            if velocity[i].abs() < 1e-6 {
                if !(lower..=upper).contains(&start[i]) {
                    return None;
                }
            } else {
                let a = (lower - start[i]) / velocity[i];
                let b = (upper - start[i]) / velocity[i];
                enter = enter.max(a.min(b));
                leave = leave.min(a.max(b));
            }
        }
        (enter <= leave).then_some(enter)
    }

    // Collision uses the expanded box, but a direct hit still receives
    // the full dose. Put the spray on the nearest point of the body.
    fn surface(self, p: Point) -> Point {
        let [x, y, z] = self.feet;
        [
            p[0].clamp(x - self.radius, x + self.radius),
            p[1].clamp(y, y + self.height),
            p[2].clamp(z - self.radius, z + self.radius),
        ]
    }
}

impl Life {
    pub(in crate::life) fn projectile_targets(&self) -> Vec<Bounds> {
        let typed = self.alchemy.payloads.values().any(|s| {
            crate::alchemy::throwable(*s) || matches!(s.id, BREATH | crate::alchemy::ICE_BALL)
        });
        if !typed
            && !self.entities.iter().any(|e| {
                matches!(
                    e.body,
                    Body::Thrown {
                        item: 332 | 344 | 368 | 841 | crate::fireworks::ROCKET,
                        ..
                    }
                )
            })
        {
            return Vec::new();
        }
        self.entities
            .iter()
            .filter(|e| e.health > 0)
            .filter_map(|e| {
                let PressureBody::Creature { radius, height } = e.pressure_body() else {
                    return None;
                };
                Some(Bounds {
                    feet: e.at,
                    target: Target::Creature(e.id),
                    reflector: matches!(e.body, Body::Creature(Creature::Breeze)).then_some(e.id),
                    radius,
                    height,
                    riders: self
                        .horses
                        .get(&e.id)
                        .map(horses::Horse::riders)
                        .unwrap_or_default(),
                })
            })
            .collect()
    }

    pub(in crate::life) fn cast_bottle(
        &mut self,
        at: Point,
        mut direction: Point,
        source: Stack,
        owner: Option<u64>,
        motion: Point,
    ) {
        // The upward pitch offset applies only to the player's vertical aim.
        // Normalize first, then add uncertainty, power and inherited motion.
        let (power, spread) = if owner.is_some() {
            let (sin, cos) = 20.0_f32.to_radians().sin_cos();
            direction[1] = direction[1] * cos + direction[0].hypot(direction[2]) * sin;
            (if source.id == 841 { 0.7 } else { 0.5 }, 1.)
        } else {
            (1.375, 3.)
        };
        let length = direction
            .iter()
            .map(|x| x * x)
            .sum::<f32>()
            .sqrt()
            .max(0.001);
        let velocity =
            self.projectile_velocity(direction.map(|x| x / length), power, spread, motion);
        if source.id == 841 {
            self.launch_projectile(at, velocity, source.id, owner);
        } else {
            self.launch_bottle(at, velocity, source, owner);
        }
    }

    pub(super) fn launch_bottle(
        &mut self,
        at: Point,
        velocity: Point,
        source: Stack,
        owner: Option<u64>,
    ) {
        let id = self.launch_projectile(at, velocity, 373, owner);
        self.alchemy.payloads.insert(id, source);
    }

    pub(in crate::life) fn bottle_dragon_breath(&mut self, a: &mut Explorer, aim: Aim) -> bool {
        if !a.held(aim.slot).is_some_and(|s| s.id == 374 && s.valid()) {
            return false;
        }
        if !self.alchemy.clouds.iter_mut().any(|c| c.harvest(aim.feet)) {
            return false;
        }
        let flask = Stack::one(BREATH);
        if a.mode != crate::progress::Mode::Creative {
            a.journal.use_item(374);
            crate::inventory::take_one(a.held_mut(aim.slot));
        } else if a
            .pack
            .items
            .belt
            .iter()
            .chain(&a.pack.items.bag)
            .flatten()
            .any(|s| s.id == BREATH)
        {
            return true;
        }
        if a.held(aim.slot).is_none() {
            *a.held_mut(aim.slot) = Some(flask);
        } else if let Some(extra) = a.pack.items.insert(flask) {
            self.drop_stack(aim.feet, extra);
        }
        true
    }

    pub(crate) fn cast_dragon_fireball(&mut self, at: Point, target: Point) {
        let length = dist(at, target).sqrt().max(0.001);
        let velocity = std::array::from_fn(|i| (target[i] - at[i]) * 0.1 / length);
        self.entity(
            at,
            Body::Shot {
                kind: ShotKind::DragonFireball,
                velocity,
            },
            1,
        );
        self.alchemy
            .payloads
            .insert(self.next_id, Stack::one(BREATH));
    }
}

/// Keep the face contact for target scoring. The visible impact is
/// offset slightly into the adjacent cell to keep the burst unobstructed.
pub(super) enum Strike {
    Block(Cell, Point),
    Body(Bounds),
}

#[derive(Clone, Copy)]
pub(in crate::life) struct Contact {
    pub at: Point,
    pub support: Option<(Cell, Point)>,
    pub reflector: Option<u64>,
    pub creature: Option<u64>,
}

pub(in crate::life) fn contact(
    world: &mut World,
    start: Point,
    velocity: Point,
    targets: impl Iterator<Item = Bounds>,
    people: impl Iterator<Item = Bounds>,
    shooter: Option<u64>,
    lingering: bool,
) -> Option<Contact> {
    let (at, direct) = sweep(world, start, velocity, targets, people, shooter)?;
    // An intact projectile reverses at the contact point. A cloud
    // starts at the target's feet even for a head shot.
    let creature = match direct {
        Strike::Body(Bounds {
            target: Target::Creature(id),
            ..
        }) => Some(id),
        _ => None,
    };
    let (at, support, reflector) = match direct {
        Strike::Block(p, face) => (at, Some((p, face)), None),
        Strike::Body(b) if b.reflector.is_some() => (at, None, b.reflector),
        Strike::Body(b) => (if lingering { b.feet } else { b.surface(at) }, None, None),
    };
    Some(Contact {
        at,
        support,
        reflector,
        creature,
    })
}

pub(super) fn sweep(
    world: &mut World,
    start: Point,
    velocity: Point,
    targets: impl Iterator<Item = Bounds>,
    players: impl Iterator<Item = Bounds>,
    shooter: Option<u64>,
) -> Option<(Point, Strike)> {
    let mut nearest = arrows::contact(world, start, velocity).map(|hit| {
        (
            (hit.fraction - 0.0001).max(0.),
            Strike::Block(hit.support, hit.at),
        )
    });
    for body in targets.chain(players) {
        if shooter.is_some() && body.riders.contains(&shooter) {
            continue;
        }
        if let Some(t) = body.contact(start, velocity)
            && nearest.as_ref().is_none_or(|(best, _)| t < *best)
        {
            nearest = Some((t, Strike::Body(body)));
        }
    }
    nearest.map(|(t, direct)| {
        let at = std::array::from_fn(|i| start[i] + t * velocity[i]);
        (at, direct)
    })
}
