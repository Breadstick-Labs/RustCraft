use super::*;

const BREAK_TIME: u16 = 240;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(in crate::life::wildlife) struct Breach {
    foot: Cell,
    state: u16,
    elapsed: u16,
    last: u64,
}

impl Breach {
    fn pair(self, w: &World) -> Option<(Block, Cell, Block)> {
        let b = w.loaded_block(self.foot)?;
        if !matches!(b.launch_id(), 64 | 228)
            || b.is_upper_door()
            || b.is_open_door()
            || b.state_id() != self.state
        {
            return None;
        }
        let (upper, expected) = b.door_partner(self.foot)?;
        (w.loaded_block(upper)? == expected).then_some((b, upper, expected))
    }

    fn close(self, at: Point) -> bool {
        let [x, y, z] = self.foot.map(|q| q as f32 + 0.5);
        dist([x, y + 1., z], at) < 4.
    }
}

// Only an attempted forward stride that actually met the closed shape
// may start a breach. A door beside a wall or a resting mob is safe.
fn blocked(w: &World, me: Mob, plan: Plan, speed: f32, now: u64) -> Option<Breach> {
    if !matches!(plan.goal, Goal::Pursue | Goal::Investigate) || plan.reached(me.at) {
        return None;
    }
    let stride = (speed * plan.speed).min(if me.young { 0.3 } else { 0.25 });
    let [x, y, z] = me.at;
    let dx = plan.destination[0] - x;
    let dz = plan.destination[2] - z;
    let d = dx.hypot(dz);
    if d <= 0.001 || stride <= 0. {
        return None;
    }
    let k = (stride / d).min(1.);
    let next = [x + dx * k, y, z + dz * k];
    let r = me.radius();
    let body = me.pressure_body();
    for x in (next[0] - r).floor() as i32..=(next[0] + r).floor() as i32 {
        for z in (next[2] - r).floor() as i32..=(next[2] + r).floor() as i32 {
            let foot = [x, y.floor() as i32, z];
            let b = w.loaded_block(foot)?;
            if !matches!(b.launch_id(), 64 | 228) {
                continue;
            }
            let hit = Breach {
                foot,
                state: b.state_id(),
                elapsed: 1,
                last: now,
            };
            if hit.close(me.at) && hit.pair(w).is_some() {
                let shape = rustcraft_voxel::shape::resolve(b, foot, true, |p| {
                    w.loaded_block(p).unwrap_or(Block::Stone)
                });
                if body.intersects_shape(next, foot, &shape)
                    && !body.intersects_shape(me.at, foot, &shape)
                {
                    return Some(hit);
                }
            }
        }
    }
    None
}

impl Horde {
    pub(in crate::life::wildlife) fn blocked_at_door(
        &mut self,
        w: &World,
        s: &Senses,
        plan: Plan,
        speed: f32,
    ) {
        let me = s.me;
        if let Some(m) = self.members.get_mut(&me.id)
            && m.doors
            && m.kind == me.kind
            && me.kind != Creature::Drowned
        {
            m.breach = blocked(w, me, plan, speed, s.now);
        }
    }

    pub(in crate::life::wildlife) fn breaking(
        &mut self,
        w: &World,
        s: &Senses,
        difficulty: Difficulty,
        done: &mut Vec<Breach>,
    ) -> bool {
        let Some(m) = self.members.get_mut(&s.me.id) else {
            return false;
        };
        let Some(mut hit) = m.breach.take() else {
            return false;
        };
        // Losing the quarry does not cancel an already committed break.
        if difficulty != Difficulty::Hard
            || !m.doors
            || m.kind != s.me.kind
            || m.kind == Creature::Drowned
            || hit.last.checked_add(1) != Some(s.now)
            || !hit.close(s.me.at)
            || hit.pair(w).is_none()
        {
            return false;
        }
        hit.last = s.now;
        hit.elapsed = hit.elapsed.saturating_add(1);
        if hit.elapsed >= BREAK_TIME {
            done.push(hit);
        } else {
            m.breach = Some(hit);
        }
        true
    }

    pub(in crate::life) fn door_changed(&mut self, p: Cell) {
        for m in self.members.values_mut() {
            if m.breach.is_some_and(|hit| {
                let [x, y, z] = hit.foot;
                p == hit.foot || p == [x, y.saturating_add(1), z]
            }) {
                m.breach = None;
            }
        }
    }
}

impl Life {
    pub(in crate::life::wildlife) fn finish_breaches(&mut self, w: &mut World, done: Vec<Breach>) {
        for hit in done {
            let Some((b, upper, expected)) = hit.pair(w) else {
                continue;
            };
            let Some(item) = crate::placement::pick(b) else {
                continue;
            };
            let p = hit.foot;
            if self.change(w, p, Block::Air) {
                self.machines.edit(w, p, [0., 0., 1.], [0, -1, 0]);
                if w.loaded_block(upper) == Some(expected) {
                    self.environment.set(w, self.time, upper, Block::Air);
                }
                self.machines.vibrate(w, p, self.time, 12, true);
                self.drop_stack(center(p), item);
            }
        }
    }
}

#[cfg(test)]
mod cases {
    use super::{super::tests::*, *};
    const AT: Cell = [0, 116, 0];
    fn corridor(b: Block) -> (Life, World, Observer) {
        let mut w = arena();
        let mut l = start(&w, 19);
        let (a, mut p) = player();
        p.feet[2] = 4.5;
        let o = Observer::new(&a, &p);
        let e = &mut l.entities[0];
        e.body = Body::Creature(Creature::Zombie);
        e.at[2] = -3.5;
        e.kit = Default::default();
        let m = Mob::snapshot(e, &l.environment, true, l.time).unwrap();
        let mut brain = Brain::new(m, l.time);
        brain.answer_call(Focus::Player(a.owner), p.feet, l.time, Weapon::Bare);
        l.brains.insert(m.id, brain);
        l.horde.members.get_mut(&m.id).unwrap().doors = true;
        for z in -8..=8 {
            for y in 116..119 {
                for x in [-1, 1] {
                    w.set(x, y, z, Block::Stone);
                }
            }
            w.set(0, 119, z, Block::Stone);
        }
        w.set(0, 116, 0, b);
        w.set(0, 117, 0, b.door_partner(AT).unwrap().1);
        w.set(0, 118, 0, Block::Stone);
        (l, w, o)
    }

    fn step(l: &mut Life, w: &mut World, o: Observer) {
        l.time += 1;
        l.wildlife_step(w, &[o]);
    }

    #[test]
    fn the_full_240_ticks_require_a_closed_matched_pair_and_a_present_attacker() {
        for mode in [
            "keep",
            "depart",
            "open",
            "changed",
            "replaced",
            "broken",
            "retreat",
            "pushed",
            "duplicate",
            "skipped",
        ] {
            let (mut l, mut w, mut o) = corridor(Block::WoodDoor);
            let (top, upper) = Block::WoodDoor.door_partner(AT).unwrap();
            let columns = w.loaded_count();
            if mode == "duplicate" {
                l.machines.edit(&mut w, AT, [0., 0., 1.], [0, -1, 0]);
            }
            let mut first = 0;
            for t in 1..=80 {
                step(&mut l, &mut w, o);
                if l.horde.members[&1].breach.is_some() {
                    first = t;
                    break;
                }
            }
            assert_ne!(first, 0);
            for _ in 1..119 {
                step(&mut l, &mut w, o);
            }
            let hit = l.horde.members[&1].breach.unwrap();
            assert_eq!(hit.elapsed, 119);
            assert!(hit.close([0.5, 115.501, 0.5]));
            assert!(!hit.close([0.5, 115.5, 0.5]));
            match mode {
                "depart" => {
                    o.vulnerable = false;
                    o.feet[2] = 45.;
                }
                "open" => {
                    w.set(0, 116, 0, Block::OpenWoodDoor);
                    w.set(0, 117, 0, Block::UpperOpenWoodDoor);
                }
                "changed" => l.rules.difficulty = Difficulty::Normal,
                "replaced" => {
                    assert!(l.change(&mut w, top, Block::Air));
                    assert!(l.change(&mut w, top, upper));
                }
                "broken" => {
                    w.set(0, 117, 0, Block::UpperIronDoor);
                }
                "retreat" => l.entities[0].at[2] = -5.,
                "pushed" => l.entities[0].at[2] = -0.75,
                "skipped" => l.time += 1,
                "duplicate" => {
                    l.spawn_creature(l.entities[0].at, Creature::Zombie);
                    l.horde.members.insert(2, l.horde.members[&1].clone());
                }
                _ => {}
            }
            l = reload(&l);
            let completes = matches!(mode, "keep" | "depart" | "duplicate" | "pushed");
            for elapsed in 120..240 {
                step(&mut l, &mut w, o);
                let actual = l.horde.members[&1].breach.map(|h| h.elapsed);
                assert_eq!(actual == Some(elapsed), completes, "{mode} {elapsed}");
                assert_ne!(w.loaded_block(AT), Some(Block::Air));
            }
            let mut l = reload(&l);
            step(&mut l, &mut w, o);
            assert_eq!(w.loaded_block(AT) == Some(Block::Air), completes, "{mode}");
            assert_eq!(
                l.entities
                    .iter()
                    .filter(|e| matches!(e.body,Body::Drop(s) if s.id==324))
                    .count(),
                usize::from(completes)
            );
            if completes {
                let changes = l.take_changes();
                assert!(changes.contains(&AT) && changes.contains(&top));
                assert_eq!(w.loaded_block(top), Some(Block::Air));
            }
            if mode == "broken" {
                assert_eq!(w.loaded_block(top), Some(Block::UpperIronDoor));
            }
            assert_eq!(w.loaded_count(), columns);
            eprintln!("{mode} first={first} broken={completes} turns=240");
        }
    }

    #[test]
    fn only_a_blocked_forward_ground_pursuit_can_start_a_breach() {
        let (l, w, _) = corridor(Block::WoodDoor);
        let mut m = Mob::snapshot(&l.entities[0], &l.environment, true, l.time).unwrap();
        let ahead = [0.5, 116., 4.5];
        let back = [0.5, 116., -4.5];
        let go = Plan::go(Goal::Pursue, ahead, 0.115);
        assert!(blocked(&w, m, go, 1., 1).is_none());
        m.at[2] = -0.32;
        assert!(blocked(&w, m, go, 1., 1).is_some());
        assert!(blocked(&w, m, Plan::go(Goal::Pursue, back, 0.115), 1., 1).is_none());
        assert!(blocked(&w, m, Plan::wait(Goal::Rest, ahead), 1., 1).is_none());
        assert!(blocked(&w, m, go, 0., 1).is_none());
        for (kind, young, able) in [
            (Creature::Husk, false, true),
            (Creature::Zombie, true, true),
            (Creature::Drowned, false, false),
        ] {
            let (mut l, mut w, o) = corridor(Block::WoodDoor);
            l.entities[0].body = if young {
                Body::Young(kind)
            } else {
                Body::Creature(kind)
            };
            l.horde.members.get_mut(&1).unwrap().kind = kind;
            l.brains.get_mut(&1).unwrap().kind = kind;
            for _ in 1..=320 {
                step(&mut l, &mut w, o);
            }
            assert_eq!(w.loaded_block(AT) == Some(Block::Air), able, "{kind:?}");
        }
    }

    #[test]
    fn only_capable_attackers_on_hard_break_a_closed_door_across_reload() {
        for (mode, b) in [
            ("iron", Block::IronDoor),
            ("open", Block::OpenWoodDoor),
            ("no", Block::WoodDoor),
            ("normal", Block::WoodDoor),
            ("wood", Block::WoodDoor),
            ("copper", Block::CopperDoor),
        ] {
            let (mut l, mut w, o) = corridor(b);
            match mode {
                "normal" => l.rules.difficulty = Difficulty::Normal,
                "no" => l.horde.members.get_mut(&1).unwrap().doors = false,
                _ => {}
            }
            let expects = matches!(mode, "wood" | "copper");
            let mut broke = 0;
            for t in 1..=320 {
                if t == 120 {
                    l = reload(&l);
                }
                step(&mut l, &mut w, o);
                if w.loaded_block(AT) == Some(Block::Air) {
                    broke = t;
                    break;
                }
            }
            let z = l.entities[0].at[2];
            eprintln!("{mode} break={broke} z={z}");
            assert_eq!(broke != 0, expects, "{mode}");
            let (top, upper) = b.door_partner(AT).unwrap();
            assert_eq!(
                w.loaded_block(top),
                Some(if expects { Block::Air } else { upper })
            );
            let item = crate::placement::pick(b).unwrap();
            assert_eq!(
                l.entities
                    .iter()
                    .filter(|e| matches!(e.body,Body::Drop(s) if s==item))
                    .count(),
                usize::from(expects)
            );
            if expects {
                assert!((240..300).contains(&broke));
            }
        }
    }
}
