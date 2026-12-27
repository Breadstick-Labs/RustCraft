//! Long leaps are independent of ordinary pathfinding. Sample a few
//! landing columns, test the entire flight and recheck each live step.
use super::*;

const CROUCH: u8 = 40;
const FLIGHT: u8 = 32;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub(in crate::life::wildlife) struct Arc {
    from: Point,
    pub(super) to: Point,
    step: u8,
    duration: u8,
}

impl Arc {
    fn point(self, frame: f32) -> Point {
        let t = f32::from(self.duration);
        let mut p = std::array::from_fn(|i| self.from[i] + (self.to[i] - self.from[i]) * frame / t);
        // Vertical velocity loses .08 per tick. Fix both endpoints instead
        // of accumulating floating-point error over a long jump.
        p[1] += 0.04 * frame * (t - frame);
        p
    }

    fn clear(self, w: &mut World, me: Mob, step: u8) -> bool {
        (1..=4).all(|sample| {
            let p = self.point(f32::from(step) - 1. + sample as f32 / 4.);
            terrain::loaded_space(w, p, me.radius(), me.height())
                && w.loaded_block(cell(p))
                    .is_some_and(|b| !b.is_fluid() && b != Block::PowderSnow)
                && terrain::fits(w, me, p)
        })
    }

    fn valid(self, at: Point) -> bool {
        (12..=FLIGHT).contains(&self.duration)
            && self.step < CROUCH + self.duration
            && (self.to[1] - self.from[1]).abs() <= 5.
            && [0, 2]
                .into_iter()
                .all(|i| (self.to[i] - self.from[i]).abs() <= 5.51)
            && dist(self.point(f32::from(self.step.saturating_sub(CROUCH))), at) < 0.001
    }
}

fn traversable(w: &World, at: Point, to: Point) -> bool {
    if (to[1] - at[1]).abs() > 1. {
        return false;
    }
    (1..=6).all(|i| {
        let p = std::array::from_fn(|axis| at[axis] + (to[axis] - at[axis]) * i as f32 / 7.);
        w.loaded_block(cell(above(p, -0.1)))
            .is_some_and(terrain::spawn_floor)
            && w.loaded_block(cell(p)) == Some(Block::Air)
    })
}

fn choose(w: &mut World, me: Mob, draw: u64) -> Option<Arc> {
    if !runway(w, me, me.at) || w.loaded_block(cell(me.at)) == Some(Block::PowderSnow) {
        return None;
    }
    let [x, y, z] = cell(me.at);
    // Probe a ring, rotating it to avoid a constant preferred direction.
    // Only genuinely uneven approaches merit a long jump.
    const OFFSETS: [(i32, i32); 16] = [
        (5, 0),
        (4, 2),
        (3, 4),
        (2, 5),
        (0, 4),
        (-2, 4),
        (-4, 4),
        (-3, 1),
        (-5, 0),
        (-5, -2),
        (-3, -4),
        (-2, -3),
        (0, -5),
        (2, -4),
        (4, -3),
        (5, -2),
    ];
    let mut budget = 6;
    for index in 0..OFFSETS.len() {
        let (dx, dz) = OFFSETS[(index + (draw as usize & 15)) % OFFSETS.len()];
        let x = x + dx;
        let z = z + dz;
        let Some(h) = (-5..=5).rev().find(|rise| {
            w.loaded_block([x, y + rise - 1, z])
                .is_some_and(terrain::spawn_floor)
                && w.loaded_block([x, y + rise, z]) == Some(Block::Air)
        }) else {
            continue;
        };
        let to = [x as f32 + 0.5, (y + h) as f32, z as f32 + 0.5];
        if traversable(w, me.at, to) || !runway(w, me, to) {
            continue;
        }
        let rise = to[1] - me.at[1];
        if rise.abs() > 5. {
            continue;
        }
        let d = (to[0] - me.at[0]).hypot(to[2] - me.at[2]);
        for j in 0..3 {
            let slope = [1.72, 2.24, 3.31, 4.8][(((draw >> 18) as usize & 3) + j) & 3];
            let duration =
                ((25. * (d * slope - rise)).max(0.).sqrt().round() as u8).clamp(14, FLIGHT);
            let arc = Arc {
                from: me.at,
                to,
                step: 0,
                duration,
            };
            let n = f32::from(duration);
            let apex = arc.point((n * 0.5 + rise / (0.08 * n)).clamp(0., n))[1];
            if apex - me.at[1] <= 10. && (1..=duration).all(|step| arc.clear(w, me, step)) {
                return Some(arc);
            }
            budget -= 1;
            if budget == 0 {
                return None;
            }
        }
    }
    None
}

impl Brain {
    pub(in crate::life) fn goat_pose(&self) -> u8 {
        match self.goat.as_deref() {
            Some(Run::Jump(arc)) if arc.step > CROUCH => 16,
            Some(Run::Jump(_)) => 8,
            _ => 0,
        }
    }

    pub(super) fn vault(&mut self, w: &mut World, e: &mut Entity, s: &Senses) -> bool {
        let pending = self.goat.take();
        let interrupted = self.navigation.recoil.is_some() || s.lead.is_some();
        let idle = self.alarm.is_none()
            && s.mate.is_none()
            && !interrupted
            && s.visible_player(w, 10., |p| p.held == 296).is_none();
        let draw = s.draw(w);
        self.next_thought = s.now;
        self.next_blink = s.now + 300 + draw % 301;
        let mut arc = if let Some(Run::Jump(current)) = pending.as_deref() {
            if interrupted
                || !current.valid(e.at)
                || current.step <= CROUCH && (!idle || !runway(w, s.me, e.at))
            {
                return false;
            }
            *current
        } else {
            if !idle {
                self.next_blink = s.now + 20;
                return false;
            }
            let Some(arc) = choose(w, s.me, draw) else {
                return false;
            };
            self.navigation.clear_route();
            arc
        };
        self.plan = Plan::wait(Goal::Rest, e.at).until(s.now + 1);
        arc.step += 1;
        if arc.step > CROUCH {
            let frame = arc.step - CROUCH;
            if frame == 1
                && (!runway(w, s.me, arc.to)
                    || !(1..=arc.duration).all(|step| arc.clear(w, s.me, step)))
            {
                return false;
            }
            if !arc.clear(w, s.me, frame) {
                return false;
            }
            e.at = arc.point(f32::from(frame));
            if frame == arc.duration {
                self.next_blink = s.now + 600 + draw % 601;
                return true;
            }
        }
        self.goat = Some(Box::new(Run::Jump(arc)));
        true
    }
}

impl crate::life::Actor {
    /// The 40-tick crouch that precedes a long jump, separate from a ram.
    pub fn goat_crouching(&self) -> bool {
        matches!(
            self.body,
            Body::Creature(Creature::Goat) | Body::Young(Creature::Goat)
        ) && self.fleece & 24 == 8
    }
    pub fn goat_airborne(&self) -> bool {
        matches!(
            self.body,
            Body::Creature(Creature::Goat) | Body::Young(Creature::Goat)
        ) && self.fleece & 24 == 16
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_unseen_landing_is_generated_on_demand() {
        let mut w = World::new(8);
        w.set(15, 115, 15, Block::Stone);
        let n = w.loaded_count();
        let goat = Mob::unowned(Creature::Goat, [15.5, 116., 15.5], false);
        for draw in 0..16 {
            assert!(choose(&mut w, goat, draw).is_none());
        }
        assert_eq!(w.loaded_count(), n);
    }

    #[test]
    fn no_low_arc_through_powder_or_to_a_powder_landing() {
        let mut w = World::new(8);
        for x in -6i32..=6 {
            for z in -6i32..=6 {
                w.set(x, 115, z, Block::Stone);
                for y in 116..=119 {
                    w.set(x, y, z, Block::Air);
                }
                if x != 0 || z != 0 {
                    w.set(x, 116, z, Block::PowderSnow);
                }
            }
        }
        let goat = Mob::unowned(Creature::Goat, [0.5, 116., 0.5], false);
        assert!(terrain::landing(&mut w, goat, [1.5, 116., 0.5], 1., 1.).is_none());
        assert!(choose(&mut w, goat, 0).is_none());
    }

    #[test]
    fn corrupted_jumps_cannot_teleport_an_animal() {
        let from = [0.5, 116., 0.5];
        let valid = Arc {
            from,
            to: [5.5, 116., 0.5],
            duration: 20,
            step: 36,
        };
        assert!(valid.valid(from));
        assert!(!valid.valid(above(from, 0.5)));
        assert!(
            !Arc {
                duration: 0,
                ..valid
            }
            .valid(from)
        );
        assert!(!Arc { step: 200, ..valid }.valid(from));
        assert!(
            !Arc {
                to: above(from, 7.),
                ..valid
            }
            .valid(from)
        );
        assert!(
            !Arc {
                to: [17.5, 116., 0.5],
                ..valid
            }
            .valid(from)
        );
    }
}
