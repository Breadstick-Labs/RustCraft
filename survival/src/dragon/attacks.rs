//! Server-side attack decisions. Motion, crystals, and death still share
//! the same dragon as the public encounter view.
use super::*;
use crate::life::{Life, Point};

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Strafe {
    owner: Option<u64>,
    last: Point,
    started: u64,
    charge: u8,
    #[serde(default)]
    remaining: u8,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub(crate) struct Battle {
    strafe: Option<Strafe>,
    settled: u16,
    updated: u64,
}

#[derive(Debug, PartialEq)]
pub(crate) enum Attack {
    Wait,
    Fire(Point, Point),
    Breath(Option<Point>),
}

impl Dragon {
    fn mouth(&self) -> Point {
        let mut from = self.head();
        from[1] += 1.;
        from
    }

    fn unblocked(&self, w: &mut World, to: Point) -> bool {
        let [x, _, z] = self.position;
        let from = self.mouth();
        // A wall across the neck can otherwise put the launch point on
        // the far side of cover, especially against a pillar.
        Life::dragon_sight(w, [x, from[1], z], from) && Life::dragon_sight(w, from, to)
    }

    fn forward(&self) -> [f32; 2] {
        let (sin, cos) = self.heading().sin_cos();
        [-sin, cos]
    }

    fn face(&mut self, feet: Point) {
        let dx = feet[0] - self.position[0];
        let dz = feet[2] - self.position[2];
        let distance = dx.hypot(dz);
        if distance > 0.01 {
            self.target = [
                Self::PERCH[0] + dx / distance * 0.125,
                Self::PERCH[1],
                Self::PERCH[2] + dz / distance * 0.125,
            ];
        }
    }

    fn ground(&self, w: &mut World) -> Option<Point> {
        let [x, y, z] = self.head();
        let [dx, dz] = self.forward();
        let x = x + dx;
        let z = z + dz;
        let ground = (w.min_y()..=y.floor() as i32)
            .rev()
            .find(|&h| w.get(x.floor() as i32, h, z.floor() as i32).is_solid())?;
        let surface = [x, ground as f32 + 1., z];
        self.unblocked(w, surface).then_some(surface)
    }

    pub(crate) fn contact(&self, feet: Point) -> Option<(u8, Point)> {
        if self.phase != Phase::Flying || self.hurt > 0 {
            return None;
        }
        let [x, y, z] = self.position;
        let [dx, dz] = self.forward();
        let body = [feet[0], feet[1] + 0.9, feet[2]];
        let rx = feet[0] - x;
        let rz = feet[2] - z;
        let forward = rx * dx + rz * dz;
        let lateral = (rx * dz - rz * dx).abs();
        let height = (body[1] - y).abs();
        let damage = if dist(body, self.head()) < 2.25 * 2.25
            || (0.0..3.).contains(&forward) && lateral < 1.7 && height < 1.8
        {
            10
        } else if forward.abs() < 2.5 && lateral < 6.5 && height < 2. {
            5
        } else {
            return None;
        };
        let scale = 1.25 / rx.hypot(rz).max(0.25);
        Some((damage, [rx * scale, 0.55, rz * scale]))
    }
}

impl Battle {
    pub(crate) fn step(
        &mut self,
        dragon: &mut Dragon,
        w: &mut World,
        now: u64,
        targets: &[Point],
        owners: &[u64],
        shattered: u8,
    ) -> Attack {
        if self.updated.checked_add(1) != Some(now) {
            *self = Self::default();
        }
        self.updated = now;
        let nearest = |from| {
            targets
                .iter()
                .copied()
                .enumerate()
                .min_by(|(i, a), (j, b)| {
                    dist(*a, from)
                        .total_cmp(&dist(*b, from))
                        .then_with(|| owners.get(*i).cmp(&owners.get(*j)))
                })
        };
        if dragon.perched() {
            self.strafe = None;
            if self.settled < 25 {
                let Some((_, feet)) =
                    nearest(dragon.position).filter(|(_, p)| dist(*p, dragon.position) < 400.)
                else {
                    self.settled = 0;
                    return Attack::Wait;
                };
                dragon.face(feet);
            }
            self.settled = self.settled.saturating_add(1);
            return if self.settled == 34 {
                Attack::Breath(dragon.ground(w))
            } else {
                Attack::Wait
            };
        }
        if self.settled > 0 {
            self.settled = 0;
            return Attack::Breath(None);
        }
        if dragon.landing() {
            self.strafe = None;
            return Attack::Wait;
        }
        // Each crystal can provoke one pass. Keep a single target and
        // require a fresh windup between shots, even for simultaneous hits.
        if let Some(lock) = &mut self.strafe {
            lock.remaining = lock.remaining.saturating_add(shattered).min(10);
        } else if (shattered != 0 || now.is_multiple_of(160))
            && let Some((i, feet)) = nearest(dragon.position)
        {
            self.strafe = Some(Strafe {
                owner: owners.get(i).copied(),
                last: feet,
                started: now,
                charge: 0,
                remaining: shattered.max(1),
            });
        }
        let Some(lock) = self.strafe.as_mut() else {
            return Attack::Wait;
        };
        let target = if let Some(owner) = lock.owner {
            owners
                .iter()
                .position(|&id| id == owner)
                .and_then(|i| targets.get(i).copied())
        } else {
            nearest(lock.last)
                .filter(|(_, p)| owners.is_empty() && dist(*p, lock.last) <= 16.)
                .map(|(_, p)| p)
        };
        let Some(feet) = target.filter(|_| now.saturating_sub(lock.started) < 120) else {
            self.strafe = None;
            return Attack::Wait;
        };
        lock.last = feet;
        let to = [feet[0], feet[1] + 0.9, feet[2]];
        let distance = dist(dragon.position, feet);
        if distance >= 64. * 64. || !dragon.unblocked(w, to) {
            lock.charge = lock.charge.saturating_sub(1);
            return Attack::Wait;
        }
        lock.charge = lock.charge.saturating_add(1);
        let [dx, dz] = dragon.forward();
        let x = to[0] - dragon.position[0];
        let z = to[2] - dragon.position[2];
        if lock.charge >= 5 && dx * x + dz * z > 10_f32.to_radians().cos() * x.hypot(z) {
            if lock.remaining > 1 {
                lock.remaining -= 1;
                lock.charge = 0;
                lock.started = now;
            } else {
                self.strafe = None;
            }
            Attack::Fire(dragon.mouth(), to)
        } else {
            dragon.target = [
                to[0],
                (to[1] + 5.).clamp(50., (w.max_y() - 13) as f32),
                to[2],
            ];
            Attack::Wait
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dragon() -> Dragon {
        let mut d = Dragon::new(64);
        d.position = [0.5, 111., 0.5];
        d.velocity = [0., 0., 0.8];
        d
    }

    fn reload(b: &mut Battle) {
        *b = serde_json::from_slice(&serde_json::to_vec(b).unwrap()).unwrap();
    }

    #[test]
    fn five_sighted_ticks_and_a_close_forward_target_are_required() {
        for (range, angle, expected) in [
            (12., 0_f32, true),
            (12., 9., true),
            (12., 10., false),
            (12., 15., false),
            (63.999, 0., true),
            (64., 0., false),
            (64.001, 0., false),
        ] {
            let mut w = World::new(64);
            let mut d = dragon();
            let (x, z) = angle.to_radians().sin_cos();
            d.velocity = [x, 0., z];
            let mut b = Battle::default();
            let feet = [0.5, 111., 0.5 + range];
            for t in 1..=10 {
                if t == 5 {
                    reload(&mut b);
                }
                let shot = b.step(&mut d, &mut w, t, &[feet], &[1], u8::from(t == 1));
                assert_eq!(
                    matches!(shot, Attack::Fire(..)),
                    expected && t == 5,
                    "{t} {angle} {range}"
                );
                if let Attack::Fire(from, to) = shot {
                    assert_eq!(from[1], d.head()[1] + 1.);
                    assert_eq!(to, [feet[0], 111.9, feet[2]]);
                }
            }
        }
    }

    #[test]
    fn cover_costs_one_tick_per_tick_and_another_player_cannot_inherit_a_strafe() {
        let a = [0.5, 111., 12.5];
        let other = [0.5, 111., 11.5];
        for (wall, restored, fire) in [(5, 7, 9), (4, 11, 15), (1, 20, 0), (5, 6, 7)] {
            let mut w = World::new(64);
            let mut d = dragon();
            let mut b = Battle::default();
            for t in 1..=18 {
                if t == wall || t == restored {
                    w.set(0, 112, 8, if t == wall { Block::Stone } else { Block::Air });
                }
                let shot = if t == 1 {
                    b.step(&mut d, &mut w, t, &[a], &[1], 1)
                } else {
                    b.step(&mut d, &mut w, t, &[other, a], &[2, 1], 0)
                };
                assert_eq!(
                    matches!(shot,Attack::Fire(_,p) if p[2]==a[2]),
                    t == fire,
                    "{wall} {restored} {t}"
                );
            }
        }
        for skip in [false, true] {
            let mut w = World::new(64);
            let mut d = dragon();
            let mut b = Battle::default();
            for t in 1..=8 {
                if skip && t == 5 {
                    continue;
                }
                let owner = if skip || t < 5 { 1 } else { 2 };
                assert_eq!(
                    b.step(&mut d, &mut w, t, &[a], &[owner], u8::from(t == 1)),
                    Attack::Wait
                );
            }
        }
    }

    #[test]
    fn two_shattered_crystals_and_one_mid_cast_survive_reload_without_stacking_impacts() {
        let mut w = World::new(64);
        let mut d = dragon();
        let mut b = Battle::default();
        for t in 1..=29 {
            let broken = match t {
                1 => 2,
                4 => 1,
                _ => 0,
            };
            if t == 7 {
                reload(&mut b);
            }
            let shot = b.step(&mut d, &mut w, t, &[[0.5, 111., 12.5]], &[1], broken);
            assert_eq!(matches!(shot, Attack::Fire(..)), matches!(t, 5 | 10 | 15));
        }
    }

    #[test]
    fn a_pillar_between_the_neck_and_mouth_also_breaks_sight() {
        let mut w = World::new(64);
        let mut d = dragon();
        let mut b = Battle::default();
        w.set(0, 112, 2, Block::Obsidian);
        for t in 1..=12 {
            assert_eq!(
                b.step(
                    &mut d,
                    &mut w,
                    t,
                    &[[0.5, 111., 12.5]],
                    &[1],
                    u8::from(t == 1)
                ),
                Attack::Wait
            );
        }
    }

    #[test]
    fn a_perch_tracks_the_approach_then_exhales_once_and_clears_on_takeoff() {
        let mut w = World::new(64);
        let mut d = dragon();
        d.position = Dragon::PERCH;
        d.target = Dragon::PERCH;
        d.velocity = [0.; 3];
        let mut p = d.position;
        p[0] += 20.;
        let mut b = Battle::default();
        assert_eq!(b.step(&mut d, &mut w, 1, &[p], &[], 1), Attack::Wait);
        p[0] -= 1.;
        let h = d.position[1] as i32;
        w.set(5, h - 1, 0, Block::EndStone);
        for y in h..=h + 1 {
            for x in 0..=5 {
                w.set(x, y, 0, Block::Air);
            }
        }
        for t in 2..=73 {
            if t == 35 {
                reload(&mut b);
                d = serde_json::from_slice(&serde_json::to_vec(&d).unwrap()).unwrap();
            }
            let attack = b.step(&mut d, &mut w, t, &[p], &[], 0);
            if t == 35 {
                let Attack::Breath(Some(spot)) = attack else {
                    panic!("{attack:?}")
                };
                assert!(dist(spot, [5.5, h as f32, 0.5]) < 0.0001);
            } else {
                assert_eq!(attack, Attack::Wait);
            }
            assert!(d.perched());
            assert_eq!(d.velocity, [0.; 3]);
            assert!((d.head()[0] - 4.5).abs() < 0.001);
        }
        d.target = [15., 95., 15.];
        assert_eq!(
            b.step(&mut d, &mut w, 74, &[p], &[], 0),
            Attack::Breath(None)
        );
    }

    #[test]
    fn head_and_wings_have_distinct_reach_and_recent_hits_interrupt_contact() {
        let mut d = dragon();
        assert_eq!(d.contact([0.5, 110., 5.]).unwrap().0, 10);
        assert_eq!(d.contact([6., 110., 0.5]).unwrap().0, 5);
        assert!(d.contact([7., 110., 0.5]).is_none());
        assert!(d.contact([6., 113., 0.5]).is_none());
        assert!(d.hit(1, true));
        assert!(d.contact([0.5, 110., 5.]).is_none());
        assert!(d.contact([6., 110., 0.5]).is_none());
        d.hurt = 0;
        d.phase = Phase::Dying(1);
        assert!(d.contact([6., 110., 0.5]).is_none());
    }
}
