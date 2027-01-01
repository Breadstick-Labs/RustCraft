//! Ordinary rockets rise, while dispensers and crossbows aim in a straight
//! line. An Elytra launch follows its owner. The last ticks of an explosive
//! rocket are a visual effect, with damage resolved once at ignition.
use super::*;
use crate::fireworks::{ROCKET, Rocket};
use form::RocketPath;
use splash::flight::{Bounds, contact};

impl Life {
    pub(in crate::life) fn use_rocket(
        &mut self,
        w: &mut World,
        actor: &mut Explorer,
        aim: Aim,
        rocket: Stack,
        gliding: bool,
    ) {
        if self.entities.len() >= 256 {
            return;
        }
        let (start, velocity, path) = if gliding {
            let [x, y, z] = aim.feet;
            ([x, y + 0.5, z], aim.direction, RocketPath::Attached)
        } else {
            let Some((hit, adjacent)) = aim.hit else {
                return;
            };
            let offset: Cell = std::array::from_fn(|i| adjacent[i].saturating_sub(hit[i]));
            if offset
                .into_iter()
                .map(|n| u64::from(n.unsigned_abs()))
                .sum::<u64>()
                != 1
                || !w.contains_y(adjacent[1])
                || !w.contains_y(hit[1])
                || !(0.0..=36.).contains(&dist(aim.feet, center(hit)))
                || at(w, hit) == Block::Air
                || at(w, adjacent).is_solid()
            {
                return;
            }
            // Start just outside the clicked face. The ordinary pickup point
            // is lower than the middle of the block and embeds a rising
            // rocket in the floor before its first collision sweep.
            let pos = std::array::from_fn(|i| hit[i] as f32 + 0.5 + 0.68 * offset[i] as f32);
            let v = self.projectile_velocity([0., 1., 0.], 0.05, 2., [0.; 3]);
            (pos, v, RocketPath::Rising)
        };
        let ticks = self.launch_rocket(rocket, start, velocity, Some(actor.owner), path);
        if gliding {
            // Three player movement steps per world tick.
            actor.rocket_boost = ticks * 3;
        }
        consume(actor.held_mut(aim.slot));
        self.machines
            .vibrate_from(w, cell(start), self.time, 2, Some(actor.owner));
        actor.journal.use_item(ROCKET);
    }

    pub(in crate::life) fn fire_rocket(
        &mut self,
        stack: Stack,
        start: Point,
        velocity: Point,
        owner: Option<u64>,
    ) {
        self.launch_rocket(stack, start, velocity, owner, RocketPath::Straight);
    }

    fn launch_rocket(
        &mut self,
        stack: Stack,
        start: Point,
        velocity: Point,
        owner: Option<u64>,
        path: RocketPath,
    ) -> u8 {
        let rocket = Rocket::read(stack.meta).expect("checked rocket");
        let id = self.launch_projectile(start, velocity, ROCKET, owner);
        let fuse = rocket.lifetime(crate::environment::mix(self.time ^ id.rotate_left(29)));
        self.entities.last_mut().unwrap().form = Form::Rocket {
            meta: stack.meta,
            path,
            fuse,
            sparks: 0,
        };
        fuse
    }

    pub(super) fn step_rockets(
        &mut self,
        w: &mut World,
        players: &[Point],
        observers: &[wildlife::Observer],
        targets: &[Bounds],
    ) {
        let mut bursts = Vec::new();
        for e in &mut self.entities {
            let Body::Thrown {
                item: ROCKET,
                mut velocity,
            } = e.body
            else {
                continue;
            };
            let Form::Rocket {
                meta,
                path,
                fuse,
                sparks,
            } = e.form
            else {
                e.health = 0;
                continue;
            };
            if e.health == 0 || e.age >= 120 {
                e.health = 0;
                self.throwers.remove(&e.id);
                continue;
            }
            if sparks != 0 {
                if sparks == 1 {
                    e.health = 0;
                } else {
                    e.form = Form::Rocket {
                        meta,
                        path,
                        fuse: 0,
                        sparks: sparks - 1,
                    };
                }
                continue;
            }
            let owner = self.throwers.get(&e.id).copied();
            let mut hit = false;
            if path == RocketPath::Attached {
                let Some(p) = observers
                    .iter()
                    .find(|o| Some(o.owner) == owner && o.active)
                else {
                    // A disconnected rider leaves no projectile behind to
                    // attach to a different player after a realm transfer.
                    e.health = 0;
                    self.throwers.remove(&e.id);
                    continue;
                };
                let [x, y, z] = p.feet;
                e.at = [x, y + 0.5, z];
                velocity = p.gaze;
            } else {
                if !players.iter().any(|&p| dist(p, e.at) < 128. * 128.) {
                    continue;
                }
                if path == RocketPath::Rising {
                    velocity[0] *= 1.15;
                    velocity[1] += 0.04;
                    velocity[2] *= 1.15;
                }
                let people = players.iter().copied().enumerate().filter_map(|(i, feet)| {
                    let observer = observers.get(i);
                    if let Some(p) = observer
                        && (!p.active || (owner == Some(p.owner) && e.age < 3))
                    {
                        return None;
                    }
                    if owner.is_some()
                        && e.age < 3
                        && observer.is_none_or(|p| p.position_only)
                        && dist(feet, e.at) < 4.
                    {
                        return None;
                    }
                    Some(Bounds::player(feet, observer, None))
                });
                if let Some(c) = contact(
                    w,
                    e.at,
                    velocity,
                    targets.iter().copied(),
                    people,
                    owner,
                    false,
                ) {
                    if let Some((block, at)) = c.support
                        && w.loaded_block(block).is_some_and(|b| b.launch_id() == 4287)
                    {
                        TargetHit {
                            block,
                            at,
                            arrow: false,
                            owner,
                            origin: self.arrow_starts.get(&e.id).copied(),
                        }
                        .apply(
                            w,
                            self.time,
                            &mut self.machines,
                            observers,
                            &mut self.achievements,
                        );
                    }
                    e.at = c.at;
                    hit = true;
                } else {
                    let start = e.at;
                    e.at = std::array::from_fn(|i| start[i] + velocity[i]);
                }
            }
            e.body = Body::Thrown {
                item: ROCKET,
                velocity,
            };
            if !hit && fuse > 1 {
                e.form = Form::Rocket {
                    meta,
                    path,
                    fuse: fuse - 1,
                    sparks: 0,
                };
                continue;
            }
            self.throwers.remove(&e.id);
            self.arrow_starts.remove(&e.id);
            let Some(rocket) = Rocket::read(meta).filter(|r| r.stars > 0) else {
                e.health = 0;
                continue;
            };
            e.form = Form::Rocket {
                meta,
                path,
                fuse: 0,
                sparks: 20,
            };
            bursts.push((
                Impact {
                    projectile: e.id,
                    item: ROCKET,
                    at: e.at,
                    owner,
                },
                rocket.stars,
            ));
        }
        let mut killed = Vec::new();
        for (blast, stars) in bursts {
            self.machines
                .vibrate_from(w, cell(blast.at), self.time, 15, blast.owner);
            self.impacts.push(blast);
            for e in &mut self.entities {
                if e.health == 0
                    || !matches!(e.body, Body::Creature(_) | Body::Young(_))
                    || combat::storm_protected(&self.creature_recovery, e, self.time)
                {
                    continue;
                }
                let damage = rocket_damage(w, blast.at, e.at, stars);
                if damage == 0 {
                    continue;
                }
                if matches!(e.body, Body::Creature(Creature::ArmorStand)) {
                    e.health = 0;
                    continue;
                }
                let damage = self
                    .horses
                    .get_mut(&e.id)
                    .map_or(damage, |h| h.physical_damage(damage));
                let (damage, landed) = self.alchemy.physical_hit(e, damage, &mut self.recovery);
                rescue::hands!(self).injure(e, damage, &mut self.alchemy);
                if landed && let Some(owner) = self.combat_roster.resolve(blast.owner) {
                    self.recent_hits
                        .credit(e.id, self.time, owner, true, e.health == 0);
                    self.flowers.rose_mobs.remove(&e.id);
                    if e.health == 0 {
                        killed.push((e.clone(), owner));
                    }
                }
            }
        }
        for (victim, owner) in killed {
            self.ranged_loss(w, &victim, owner, observers, true);
        }
    }

    pub(in crate::life) fn rocket_hit(&self, w: &mut World, a: &mut Explorer, feet: Point) -> bool {
        let hit = self
            .impacts
            .iter()
            .filter_map(|hit| {
                if hit.item != ROCKET
                    || !self.rules.pvp && hit.owner.is_some_and(|id| id != a.owner)
                {
                    return None;
                }
                let shot = self.entities.iter().find(|e| e.id == hit.projectile)?;
                let Form::Rocket {
                    meta,
                    path,
                    sparks: 20,
                    ..
                } = shot.form
                else {
                    return None;
                };
                let stars = Rocket::read(meta)?.stars;
                if path == RocketPath::Attached && hit.owner == Some(a.owner) {
                    return Some((5 + 2 * stars, hit.owner));
                }
                Some((rocket_damage(w, hit.at, feet, stars), hit.owner))
            })
            .max_by_key(|&(damage, _)| damage);
        if let Some((damage, owner)) = hit
            && damage > 0
            && a.apply_hit(damage, 3, true)
        {
            if let Some(owner) = self.combat_roster.resolve(owner) {
                a.attacked_by(Combatant::Player(owner));
            }
            true
        } else {
            false
        }
    }
}

// The five-block radius has a square-root falloff. Sample the feet and
// torso separately so a low parapet is only partial cover.
fn rocket_damage(w: &mut World, at: Point, [x, y, z]: Point, stars: u8) -> u8 {
    let distance = dist(at, [x, y, z]).sqrt();
    if distance >= 5.
        || ![0.05, 0.9]
            .into_iter()
            .any(|height| Life::dragon_sight(w, at, [x, y + height, z]))
    {
        return 0;
    }
    (f32::from(5 + 2 * stars) * (1. - distance / 5.).sqrt()).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::progress::Mode;
    use rustcraft_voxel::Generator;

    const FEET: Point = [5.5, 116., 3.5];
    const AIM: Aim = Aim {
        feet: FEET,
        direction: [0., -0.5, 0.8],
        slot: 0,
        hit: Some(([5, 115, 6], [5, 116, 6])),
        can_place: false,
    };
    const STARRED: u64 = (1 << 37) | (2 << 5) | 4;

    fn stage() -> (World, Life) {
        let mut w = World::with_generator(75, Generator::Void);
        w.set(5, 115, 6, Block::Stone);
        (w, Life::default())
    }

    #[test]
    fn a_hand_launch_starts_clear_of_each_of_the_six_support_faces() {
        let (support, _) = AIM.hit.unwrap();
        for axis in 0..3 {
            for step in [-1, 1] {
                let mut outward = support;
                outward[axis] += step;
                let (mut w, mut life) = stage();
                let mut a = Explorer::default();
                let rocket = Stack::checked(ROCKET, STARRED, 1).unwrap();
                a.pack.items.belt[0] = Some(rocket);
                let aim = Aim {
                    hit: Some((support, outward)),
                    ..AIM
                };
                life.use_rocket(&mut w, &mut a, aim, rocket, false);
                assert_eq!(a.pack.items.belt[0], None);
                let start = life.entities[0].at;
                assert_eq!(cell(start), outward);
                for i in 0..3 {
                    let middle = support[i] as f32 + 0.5;
                    let distance = if i == axis { 0.68 * step as f32 } else { 0. };
                    assert!((start[i] - middle - distance).abs() < 0.001);
                }
                life.step_machines(&mut w, &[FEET]);
                assert!(life.entities[0].at[1] > start[1]);
                assert!(
                    matches!(life.entities[0].form, Form::Rocket { sparks: 0, fuse, .. } if fuse > 0)
                );
            }
        }
    }

    #[test]
    fn hand_launch_needs_a_face_and_the_charge_counts_down_across_a_save() {
        for mode in [Mode::Survival, Mode::Creative] {
            let (mut w, mut l) = stage();
            let mut a = Explorer {
                mode,
                ..Default::default()
            };
            a.pack.items.belt[0] = Stack::checked(ROCKET, 1, 2);
            l.act(
                &mut w,
                &mut a,
                Aim { hit: None, ..AIM },
                false,
                Some(Command::Use),
            );
            assert!(l.entities.is_empty());
            l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
            assert_eq!(
                a.pack.items.belt[0].unwrap().count,
                if mode == Mode::Creative { 2 } else { 1 }
            );
            let Form::Rocket {
                fuse,
                path: RocketPath::Rising,
                ..
            } = l.entities[0].form
            else {
                panic!()
            };
            assert!((30..=41).contains(&fuse));
            let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            let mut h = l.entities[0].at[1];
            for _ in 1..fuse {
                l.step_machines(&mut w, &[FEET]);
                assert!(l.entities[0].at[1] > h && l.entities[0].health > 0);
                h = l.entities[0].at[1];
                assert!(l.impacts.is_empty());
            }
            l.step_machines(&mut w, &[FEET]);
            assert!(l.impacts.is_empty() && l.throwers.is_empty());
            assert_eq!(l.entities[0].health, 0);
        }
    }

    #[test]
    fn glide_burn_follows_the_rider_and_a_star_can_hurt_the_wearer() {
        let (mut w, mut l) = stage();
        let mut a = Explorer {
            owner: 8,
            ..Default::default()
        };
        a.gear.armor[1] = Some(Stack::one(842));
        a.pack.items.belt[0] = Stack::checked(ROCKET, STARRED, 1);
        a.interaction.gliding = true;
        l.act(
            &mut w,
            &mut a,
            Aim { hit: None, ..AIM },
            false,
            Some(Command::Use),
        );
        assert!(a.pack.items.belt[0].is_none());
        let Form::Rocket {
            fuse,
            path: RocketPath::Attached,
            ..
        } = l.entities[0].form
        else {
            panic!()
        };
        assert_eq!(a.rocket_boost, fuse * 3);
        let mut rider = wildlife::Observer::at(FEET);
        rider.owner = 8;
        for _ in 0..fuse {
            rider.feet[0] += 0.4;
            l.dispenser_flight(&mut w, &[rider.feet], &[rider]);
            assert_eq!(l.entities[0].at[0], rider.feet[0]);
        }
        assert!(l.rocket_hit(&mut w, &mut a, rider.feet));
        assert_eq!(a.vitals.health, 13);
    }

    #[test]
    fn ranged_kills_from_overlapping_rockets_credit_each_target_once() {
        for owner in [None, Some(733)] {
            let (mut w, mut life) = stage();
            let rocket = Stack::checked(ROCKET, STARRED, 1).unwrap();
            for z in [6.5, 8.5] {
                life.entity([6.25, 116., z], Body::Creature(Creature::ElderGuardian), 1);
            }
            for _ in 0..2 {
                life.fire_rocket(rocket, [3.5, 116.8, 6.5], [6., 0., 0.], owner);
            }
            life.tick(&mut w, &[FEET]);
            assert!(
                !life
                    .entities
                    .iter()
                    .any(|e| matches!(e.body, Body::Creature(Creature::ElderGuardian)))
            );
            for _ in 0..2 {
                let sponges = life
                    .entities
                    .iter()
                    .filter_map(|e| match e.body {
                        Body::Drop(s) if s.id == 4232 => Some(u32::from(s.count)),
                        _ => None,
                    })
                    .sum::<u32>();
                assert_eq!(sponges, if owner.is_some() { 2 } else { 0 });
                assert_eq!(life.ranged_kills.get(&733).map(|r| r.0), owner.map(|_| 2));
                assert!(life.recent_hits.is_empty());
                life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
                life.tick(&mut w, &[FEET]);
            }
        }
    }

    #[test]
    fn one_swept_impact_damages_visible_bodies_without_damaging_cover_or_replaying() {
        let (mut w, mut l) = stage();
        for y in 115..=118 {
            w.set(7, y, 6, Block::Stone);
        }
        l.entity([6.25, 116., 6.5], Body::Creature(Creature::Villager), 20);
        l.entity([8.25, 116., 6.5], Body::Creature(Creature::Villager), 20);
        let rocket = Stack::checked(ROCKET, STARRED, 1).unwrap();
        l.fire_rocket(rocket, [3.5, 116.8, 6.5], [6., 0., 0.], Some(733));
        l.step_machines(&mut w, &[FEET]);
        assert_eq!(l.impacts.len(), 1);
        assert!(l.impacts[0].at[0] < 6.25);
        assert!(l.throwers.is_empty());
        let hp = l.entities[0].health;
        assert!(hp < 20);
        assert_eq!(l.entities[1].health, 20);
        assert_eq!(w.get(7, 116, 6), Block::Stone);
        let mut a = Explorer {
            owner: 12,
            ..Default::default()
        };
        l.rules.pvp = false;
        assert!(!l.rocket_hit(&mut w, &mut a, FEET));
        l.rules.pvp = true;
        assert!(!l.rocket_hit(&mut w, &mut a, [8.5, 116., 6.5]));
        assert!(l.rocket_hit(&mut w, &mut a, FEET));
        let visible = l.entities[2].as_view();
        assert!(visible.valid_for_play());
        let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        for _ in 0..20 {
            l.step_machines(&mut w, &[FEET]);
            assert!(l.impacts.is_empty());
            assert_eq!(l.entities[0].health, hp);
        }
        assert_eq!(l.entities[2].health, 0);
    }

    #[test]
    fn powered_dispenser_fires_a_single_straight_charge() {
        let (mut w, mut l) = stage();
        let p = [5, 116, 6];
        let lever = [5, 117, 6];
        for (pos, b) in [(p, Block::Dispenser), (lever, Block::Lever)] {
            w.set(pos[0], pos[1], pos[2], b);
            l.machines.edit(&mut w, pos, [1., 0., 0.], [1, 0, 0]);
        }
        assert!(l.machines.load_dispenser(&mut w, p, ROCKET, STARRED, 64));
        assert!(l.machines.interact(&mut w, lever, 0));
        for _ in 0..7 {
            l.time += 1;
            l.step_machines(&mut w, &[FEET]);
        }
        assert!(l.machines.dispenser_stacks(p).next().is_none());
        let shots: Vec<_> = l
            .entities
            .iter()
            .filter(|e| {
                matches!(
                    e.form,
                    Form::Rocket {
                        path: RocketPath::Straight,
                        meta: STARRED,
                        ..
                    }
                )
            })
            .collect();
        assert_eq!(shots.len(), 1);
        assert!(shots[0].at[0] > 6.);
    }
}
