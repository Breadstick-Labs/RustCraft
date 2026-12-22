//! Resolve a piston stroke containing slime as one small rigid assembly.
//! A side neighbor can decline to stick. An obstruction in front of an
//! attached block stalls the assembly. Never shift a partial result.
use super::*;

const LIMIT: usize = 12;
struct Assembly {
    moving: Vec<Cell>,
    broken: Vec<(Cell, Block)>,
}

impl Machines {
    fn assembly(&self, w: &mut World, base: Cell, start: Cell, delta: Cell) -> Option<Assembly> {
        let mut moving = vec![start];
        let mut broken = Vec::new();
        let mut i = 0;
        while i < moving.len() {
            let from = moving[i];
            i += 1;
            let front = offset(from, delta, 1);
            if front == base || !(0..HEIGHT as i32).contains(&front[1]) {
                return None;
            }
            let b = read(w, front);
            if b != Block::Air && !moving.contains(&front) {
                if Self::displaced(b) {
                    broken.push((front, b));
                } else if self.movable(front, b) {
                    moving.push(front);
                } else {
                    return None;
                }
            }
            if read(w, from) == Block::SlimeBlock {
                for direction in NEIGHBORS {
                    let q = offset(from, direction, 1);
                    if q == front
                        || q == base
                        || moving.contains(&q)
                        || !(0..HEIGHT as i32).contains(&q[1])
                    {
                        continue;
                    }
                    let neighbor = read(w, q);
                    // Glazed terracotta can be pushed, but never adhered.
                    // Keep dissimilar adhesive materials separate here.
                    if neighbor != Block::Air
                        && neighbor.launch_id() != 235
                        && self.movable(q, neighbor)
                    {
                        moving.push(q);
                    }
                }
            }
            if moving.len() > LIMIT {
                return None;
            }
        }
        // Farthest destinations first. Every source still exists at shift.
        let axis = delta.iter().position(|c| *c != 0)?;
        moving.sort_by_key(|q| -i64::from(q[axis]) * i64::from(delta[axis]));
        Some(Assembly { moving, broken })
    }
}

impl Machines {
    pub(super) fn move_slime(
        &mut self,
        w: &mut World,
        base: Cell,
        extend: bool,
        time: u64,
        push: &mut push::Contact<'_>,
    ) -> bool {
        let direction = self.nodes[&base].facing;
        let head = offset(base, direction, 1);
        let delta = if extend {
            direction
        } else {
            direction.map(|n| -n)
        };
        let start = if extend {
            head
        } else {
            offset(head, direction, 1)
        };
        let Some(plan) = self.assembly(w, base, start, delta) else {
            // A distant branch may be unblocked without notifying the base.
            if extend {
                self.due
                    .entry(time.saturating_add(20))
                    .or_default()
                    .insert(base);
            }
            return false;
        };
        let stroke = Stroke::assembly(extend.then_some(head), delta, &plan.moving);
        if plan.broken.iter().any(|&(p, b)| {
            !b.is_fluid()
                && b.coral().is_none()
                && !matches!(b, Block::Fire | Block::Vines)
                && !stroke.has_outlet(w, p)
        }) || !push(w, stroke)
        {
            if extend {
                self.due
                    .entry(time.saturating_add(1))
                    .or_default()
                    .insert(base);
            }
            return false;
        }
        for (at, block) in plan.broken {
            self.remove_node(at);
            self.write(w, at, Block::Air);
            self.effects.push(Effect::PistonDisplaced {
                at,
                block,
                direction: delta,
            });
        }
        for from in plan.moving {
            self.shift(w, from, offset(from, delta, 1));
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const BASE: Cell = [14, 112, 0];
    fn setup() -> (World, Machines) {
        let mut world = World::new(4567);
        for x in 12..=30 {
            for y in 110..=115 {
                for z in -3..=3 {
                    world.set(x, y, z, Block::Air);
                }
            }
        }
        world.set(14, 112, 0, Block::StickyPistonEast);
        world.set(15, 112, 0, Block::SlimeBlock);
        let mut m = Machines::default();
        m.nodes.insert(BASE, Node::new(Block::StickyPistonEast));
        assert_eq!(m.nodes[&BASE].facing, [1, 0, 0]);
        (world, m)
    }
    #[test]
    fn reef_growth_moves_only_when_dead_and_direct_and_slime_strokes_agree() {
        let (mut w, _) = setup();
        for b in Block::ALL.iter().copied().filter(|b| b.coral().is_some()) {
            let breaks = b.launch_id() != 216 && b.variant() < 5;
            assert_eq!(Machines::displaced(b), breaks);
            for adhesive in [false, true] {
                let mut machines = Machines::default();
                machines
                    .nodes
                    .insert(BASE, Node::new(Block::StickyPistonEast));
                for x in 14..=19 {
                    w.set(x, 112, 0, Block::Air);
                }
                w.set(14, 112, 0, Block::StickyPistonEast);
                if adhesive {
                    w.set(15, 112, 0, Block::SlimeBlock);
                }
                let x = if adhesive { 16 } else { 15 };
                w.set(x, 112, 0, b);
                assert!(
                    machines.piston(&mut w, BASE, true, 1, &mut |_, _| true),
                    "{b:?}"
                );
                assert_eq!(
                    w.get(x + 1, 112, 0),
                    if breaks {
                        Block::Air
                    } else {
                        b.with_waterlogged(false)
                    }
                );
                let displaced = machines
                    .take_effects()
                    .into_iter()
                    .filter(|e| matches!(e,Effect::PistonDisplaced{block,..} if *block==b))
                    .count();
                assert_eq!(displaced, usize::from(breaks));
            }
        }
    }

    #[test]
    fn every_brewing_stand_blocks_direct_and_adhesive_strokes_but_detaches_on_the_side() {
        for mask in 0..8 {
            let stand = Block::brewing_stand(mask).unwrap();
            for x in [15, 16] {
                let (mut w, mut m) = setup();
                w.set(x, 112, 0, stand);
                assert!(!m.piston(&mut w, BASE, true, 1, &mut |_, _| true));
                assert_eq!(w.get(x, 112, 0), stand);
                assert_eq!(w.get(14, 112, 0), Block::StickyPistonEast);
            }
            let (mut w, mut m) = setup();
            w.set(15, 112, 1, stand);
            assert!(m.piston(&mut w, BASE, true, 1, &mut |_, _| true));
            assert_eq!(w.get(15, 112, 1), stand);
            assert_eq!(w.get(16, 112, 0), Block::SlimeBlock);
        }
    }
    #[test]
    fn adjacent_obstructions_are_ignored_until_a_move_is_blocked() {
        let (mut w, mut m) = setup();
        w.set(15, 112, -1, Block::Obsidian);
        w.set(15, 112, 1, Block::DiamondBlock);
        w.set(16, 112, 1, Block::Obsidian);
        w.set(15, 113, 0, Block::WhiteGlazedTerracotta);
        w.set(15, 111, 0, Block::Chest);
        assert!(!m.piston(&mut w, BASE, true, 1, &mut |_, _| true));
        assert_eq!(w.get(15, 112, 0), Block::SlimeBlock);
        assert_eq!(w.get(15, 112, 1), Block::DiamondBlock);
        w.set(16, 112, 1, Block::Air);
        assert!(m.piston(&mut w, BASE, true, 2, &mut |_, _| true));
        assert_eq!(w.get(16, 112, 0), Block::SlimeBlock);
        assert_eq!(w.get(16, 112, 1), Block::DiamondBlock);
        assert_eq!(w.get(15, 112, -1), Block::Obsidian);
        assert_eq!(w.get(15, 113, 0), Block::WhiteGlazedTerracotta);
        assert_eq!(w.get(15, 111, 0), Block::Chest);
        assert!(m.piston(&mut w, BASE, false, 3, &mut |_, _| true));
        assert_eq!(w.get(15, 112, 0), Block::SlimeBlock);
        assert_eq!(w.get(15, 112, 1), Block::DiamondBlock);
    }
    #[test]
    fn exactly_twelve_can_move_across_a_seam_but_a_thirteenth_stalls_all() {
        let (mut w, mut m) = setup();
        for x in 15..18 {
            for y in 112..114 {
                for z in 0..2 {
                    w.set(x, y, z, Block::SlimeBlock);
                }
            }
        }
        w.set(18, 113, 1, Block::Stone);
        assert!(!m.piston(&mut w, BASE, true, 1, &mut |_, _| true));
        w.set(18, 113, 1, Block::Air);
        assert!(m.piston(&mut w, BASE, true, 2, &mut |_, _| true));
        for x in 16..19 {
            for y in 112..114 {
                for z in 0..2 {
                    assert_eq!(w.get(x, y, z), Block::SlimeBlock);
                }
            }
        }
        w.set(15, 113, 1, Block::Obsidian);
        assert!(m.piston(&mut w, BASE, false, 3, &mut |_, _| true));
        assert_eq!(w.get(15, 112, 0), Block::Air);
        assert_eq!(w.get(18, 113, 1), Block::SlimeBlock);
    }
    #[test]
    fn sparse_projection_checks_every_body_without_treating_holes_as_solids() {
        let (mut w, mut m) = setup();
        w.set(15, 112, 1, Block::SlimeBlock);
        w.set(15, 113, 1, Block::Stone);
        let body = [16.5, 113., 1.5];
        let hole = [16.5, 113., 0.5];
        w.set(17, 113, 1, Block::Obsidian);
        let mut test = |w: &mut World, s: Stroke| s.try_push(w, &[hole, body], &mut |_, _| true);
        assert!(!m.piston(&mut w, BASE, true, 1, &mut test));
        assert_eq!(w.after_push(body), body);
        w.set(17, 113, 1, Block::Air);
        assert!(m.piston(&mut w, BASE, true, 2, &mut test));
        assert_eq!(w.after_push(body), [17.5, 113., 1.5]);
        assert_eq!(w.after_push(hole), hole);
    }
}

#[test]
fn a_moving_face_launches_one_avatar_without_throwing_the_rest_of_the_stroke() {
    let mut w = World::new(12);
    for x in 14..=23 {
        for y in 111..=115 {
            for z in 0..2 {
                w.set(x, y, z, Block::Air);
            }
        }
    }
    let mut m = Machines::default();
    w.set(14, 112, 0, Block::StickyPistonEast);
    w.set(15, 112, 0, Block::SlimeBlock);
    w.set(15, 112, 1, Block::Stone);
    m.nodes
        .insert([14, 112, 0], Node::new(Block::StickyPistonEast));
    let mut p = crate::player::Player::new(88);
    p.relocate([16.5, 112., 0.5]);
    let other = [16.5, 112., 1.5];
    let feet = p.feet;
    assert!(
        m.piston(&mut w, [14, 112, 0], true, 1, &mut |w, s| s.try_push(
            w,
            &[feet, other],
            &mut |_, _| true
        ))
    );
    p.apply_push(&w);
    assert_eq!(p.feet, [17.5, 112., 0.5]);
    assert_eq!(p.launch_velocity(), Some([20., 0., 0.]));
    assert_eq!(w.slime_launch(w.after_push(other)), None);
    p.step(&mut w, glam::Vec2::ZERO, false, 1. / 60.);
    assert!(p.feet[0] > 17.8);
    p.relocate(feet);
    assert_eq!(p.launch_velocity(), None);
}
