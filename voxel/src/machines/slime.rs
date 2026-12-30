//! Resolve a piston stroke containing slime or honey as one small rigid assembly.
//! A side neighbor can decline to stick. An obstruction in front of an
//! attached block stalls the assembly. Never shift a partial result.
use super::*;

const LIMIT: usize = 12;
struct Assembly {
    moving: Vec<Cell>,
    broken: Vec<(Cell, Block)>,
}

impl Assembly {
    // If two branches hit one pair, either impact can release its single
    // drop. Remove a sealed impact only while the matching one remains
    // in the plan. Two sealed impacts still stall the whole assembly.
    fn check_outlets(&mut self, w: &mut World, stroke: Stroke) -> bool {
        let mut i = 0;
        while let Some(&(p, block)) = self.broken.get(i) {
            if !Machines::needs_outlet(block) || stroke.has_outlet(w, p) {
                i += 1;
            } else if Machines::displaced_partner(p, block)
                .is_some_and(|pair| self.broken.contains(&pair))
            {
                self.broken.remove(i);
            } else {
                return false;
            }
        }
        true
    }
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
            if front == base || !w.contains_y(front[1]) {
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
            let adhesive = read(w, from);
            if matches!(adhesive, Block::SlimeBlock | Block::HoneyBlock) {
                for direction in NEIGHBORS {
                    let q = offset(from, direction, 1);
                    if q == front || q == base || moving.contains(&q) || !w.contains_y(q[1]) {
                        continue;
                    }
                    let neighbor = read(w, q);
                    // Glazed terracotta can be pushed, but never adhered.
                    // Keep dissimilar adhesive materials separate here.
                    if neighbor != Block::Air
                        && neighbor.launch_id() != 235
                        && (neighbor == adhesive
                            || !matches!(neighbor, Block::SlimeBlock | Block::HoneyBlock))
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
    pub(super) fn move_assembly(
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
        let Some(mut plan) = self.assembly(w, base, start, delta) else {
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
        if !plan.check_outlets(w, stroke) || !self.push_stroke(w, stroke, push) {
            if extend {
                self.due
                    .entry(time.saturating_add(1))
                    .or_default()
                    .insert(base);
            }
            return false;
        }
        for (at, block) in plan.broken {
            // An earlier branch can already have removed the other half
            // of this door, bed or plant. Only the first hit earns a drop.
            if read(w, at) != block {
                continue;
            }
            self.displace_part(w, at, block, delta);
            self.write(w, at, Block::Air);
        }
        for from in plan.moving {
            self.shift(w, from, offset(from, delta, 1), time);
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
    fn a_chorus_flower_leaves_no_pickup_for_the_next_piston_to_avoid() {
        for age in 0..=5 {
            let (mut w, mut m) = setup();
            let upper = [14, 113, 0];
            w.set(14, 113, 0, Block::StickyPistonEast);
            m.nodes.insert(upper, Node::new(Block::StickyPistonEast));
            w.set(15, 111, 0, Block::EndStone);
            w.set(15, 112, 0, Block::chorus_flower(age));
            for [x, y, z] in [[16, 112, 0], [15, 112, -1], [15, 112, 1]] {
                w.set(x, y, z, Block::Bedrock);
            }
            assert!(m.piston(&mut w, BASE, true, 1, &mut |_, _| true));
            assert!(m.piston(&mut w, upper, true, 1, &mut |_, _| true));
            assert!(w.get(15, 113, 0).is_piston_head());
        }
    }

    #[test]
    fn pending_outlets_only_block_strokes_that_seal_a_live_exit() {
        let (mut w, mut m) = setup();
        let at = [15, 112, 0];
        let upper = [14, 113, 0];
        let beside = [14, 113, 1];
        for [x, y, z] in [upper, beside] {
            w.set(x, y, z, Block::StickyPistonEast);
            m.nodes
                .insert([x, y, z], Node::new(Block::StickyPistonEast));
        }
        w.set(15, 112, 0, Block::RedstoneWire);
        for [x, y, z] in [[16, 112, 0], [15, 111, 0], [15, 112, -1], [15, 112, 1]] {
            w.set(x, y, z, Block::Bedrock);
        }
        assert!(m.piston(&mut w, BASE, true, 1, &mut |_, _| true));
        assert_eq!(
            Machines::drop_outlet(&mut w, at, [1, 0, 0]),
            Some([15, 113, 0])
        );
        assert!(!m.piston(&mut w, upper, true, 1, &mut |_, _| panic!("moved actors")));

        // A separate edit seals the drop. The adjacent stroke can't help
        // or hurt it, so it must still run.
        w.set(15, 113, 0, Block::Bedrock);
        assert_eq!(Machines::drop_outlet(&mut w, at, [1, 0, 0]), None);
        assert!(m.piston(&mut w, beside, true, 1, &mut |_, _| true));
        w.set(15, 113, 0, Block::Air);
        assert!(matches!(
            m.take_effects().as_slice(),
            [Effect::PistonDisplaced { .. }]
        ));
        assert!(m.piston(&mut w, upper, true, 2, &mut |_, _| true));
    }

    #[test]
    fn operator_blocks_pistons_displace_markers_and_move_through_air() {
        for block in [
            Block::Light,
            Block::WetLight0,
            Block::StructureVoid,
            Block::CaveAir,
            Block::VoidAir,
        ] {
            let (mut w, mut m) = setup();
            w.set(15, 112, 0, block);
            assert!(m.piston(&mut w, BASE, true, 1, &mut |_, _| true));
            assert!(w.get(15, 112, 0).is_piston_head());
            assert_eq!(w.get(16, 112, 0), Block::Air);
        }
    }

    #[test]
    fn sticky_pistons_cannot_push_or_pull_immovable_blocks() {
        for block in [
            Block::CryingObsidian,
            Block::ReinforcedDeepslate,
            Block::Barrier,
            Block::WetBarrier,
        ] {
            let (mut w, mut m) = setup();
            w.set(15, 112, 0, block);
            assert!(!m.piston(&mut w, BASE, true, 1, &mut |_, _| true));
            assert_eq!(w.get(15, 112, 0), block);
            w.set(15, 112, 0, Block::TintedGlass);
            assert!(m.piston(&mut w, BASE, true, 2, &mut |_, _| true));
            assert_eq!(w.get(16, 112, 0), Block::TintedGlass);
            w.set(16, 112, 0, block);
            assert!(m.piston(&mut w, BASE, false, 3, &mut |_, _| true));
            assert_eq!(w.get(16, 112, 0), block);
            assert_eq!(w.get(15, 112, 0), Block::Air);
        }
    }

    #[test]
    fn amethyst_source_breaks_on_push_but_never_sticks() {
        use Block::*;
        let (mut w, mut machines) = setup();
        w.set(15, 112, 0, BuddingAmethyst);
        assert!(machines.piston(&mut w, BASE, true, 1, &mut |_, _| true));
        assert_eq!(w.get(16, 112, 0), Air);
        assert!(machines.take_effects().iter().any(|e| matches!(
            e,
            Effect::PistonDisplaced {
                block: BuddingAmethyst,
                ..
            }
        )));
        w.set(16, 112, 0, BuddingAmethyst);
        assert!(machines.piston(&mut w, BASE, false, 2, &mut |_, _| true));
        assert_eq!(w.get(16, 112, 0), BuddingAmethyst);
        assert_eq!(w.get(15, 112, 0), Air);
        for adhesive in [SlimeBlock, HoneyBlock] {
            let (mut w, mut machines) = setup();
            w.set(15, 112, 0, adhesive);
            w.set(15, 112, 1, BuddingAmethyst);
            w.set(15, 112, -1, AmethystBlock);
            assert!(machines.piston(&mut w, BASE, true, 1, &mut |_, _| true));
            assert_eq!(w.get(15, 112, 1), BuddingAmethyst);
            assert_eq!(w.get(16, 112, -1), AmethystBlock);
        }
    }

    #[test]
    fn a_short_sticky_pulse_leaves_the_whole_slime_or_honey_assembly_forward() {
        for glue in [Block::SlimeBlock, Block::HoneyBlock] {
            for width in [1, 2, 3] {
                let (mut w, mut m) = setup();
                w.set(15, 112, 0, glue);
                w.set(15, 112, 1, Block::Stone);
                assert!(m.piston(&mut w, BASE, true, 5, &mut |_, _| true));
                assert_eq!(w.get(16, 112, 0), glue);
                assert_eq!(w.get(16, 112, 1), Block::Stone);
                let mut contacts = 0;
                assert!(m.piston(&mut w, BASE, false, 5 + width, &mut |_, _| {
                    contacts += 1;
                    true
                }));
                let (rest, gap) = if width < 3 { (16, 15) } else { (15, 16) };
                assert_eq!(contacts, i32::from(width >= 3));
                assert_eq!(w.get(rest, 112, 0), glue);
                assert_eq!(w.get(rest, 112, 1), Block::Stone);
                assert_eq!(w.get(gap, 112, 0), Block::Air);
                assert_eq!(w.get(gap, 112, 1), Block::Air);
            }
        }
    }

    #[test]
    fn honey_carries_riders_and_attached_blocks_both_ways_without_launching() {
        let (mut w, mut m) = setup();
        w.set(15, 112, 0, Block::HoneyBlock);
        w.set(15, 112, 1, Block::HoneyBlock);
        w.set(15, 112, 2, Block::Stone);
        w.set(15, 112, -1, Block::SlimeBlock);
        let mut x = 15;
        for (extend, time) in [(true, 1), (false, 4)] {
            let next = if extend { 16 } else { 15 };
            let feet = [x as f32 + 0.5, 112.9375, 1.5];
            assert!(m.piston(&mut w, BASE, extend, time, &mut |w, stroke| {
                let end = stroke.displace(w, feet, 0.29, 1.8).unwrap();
                assert_eq!(end, [next as f32 + 0.5, feet[1], feet[2]]);
                stroke.launch(w, feet, end, PressureBody::Player);
                assert!(w.slime_launch(end).is_none());
                let above = [feet[0], 113., feet[2]];
                assert_eq!(stroke.pickup(w, above), Some(above));
                true
            }));
            assert_eq!(w.get(next, 112, 1), Block::HoneyBlock);
            assert_eq!(w.get(next, 112, 2), Block::Stone);
            assert_eq!(w.get(15, 112, -1), Block::SlimeBlock);
            x = next;
        }
    }

    #[test]
    fn honey_rider_clearance_blocks_the_whole_stroke_and_slime_cannot_pull_honey() {
        let (mut w, mut m) = setup();
        w.set(15, 112, 0, Block::HoneyBlock);
        w.set(16, 114, 0, Block::Stone);
        let feet = [15.5, 112.9375, 0.5];
        assert!(!m.piston(&mut w, BASE, true, 1, &mut |w, stroke| {
            stroke.try_push(
                w,
                [crate::player::PlayerBody::at(feet, false)],
                &mut |_, _| true,
            )
        }));
        assert_eq!(w.after_push(feet), feet);
        assert_eq!(w.get(15, 112, 0), Block::HoneyBlock);
        assert_eq!(w.get(16, 112, 0), Block::Air);

        let (mut w, mut m) = setup();
        w.set(15, 112, 1, Block::HoneyBlock);
        for (extend, time) in [(true, 1), (false, 4)] {
            assert!(m.piston(&mut w, BASE, extend, time, &mut |_, _| true));
            assert_eq!(w.get(15, 112, 1), Block::HoneyBlock);
        }
    }

    #[test]
    fn honey_branches_obey_the_shared_twelve_block_limit() {
        let (mut w, mut m) = setup();
        for x in 15..=26 {
            w.set(x, 112, 0, Block::HoneyBlock);
        }
        w.set(15, 112, 1, Block::Stone);
        assert!(!m.piston(&mut w, BASE, true, 1, &mut |_, _| true));
        assert_eq!(w.get(27, 112, 0), Block::Air);
        w.set(15, 112, 1, Block::Air);
        assert!(m.piston(&mut w, BASE, true, 2, &mut |_, _| true));
        assert_eq!(w.get(27, 112, 0), Block::HoneyBlock);
    }

    #[test]
    fn two_branches_striking_one_straw_bed_displace_it_once() {
        let (mut w, mut m) = setup();
        w.set(15, 112, 1, Block::SlimeBlock);
        w.set(16, 112, 0, Block::StrawBedFootSouth);
        w.set(16, 112, 1, Block::StrawBedHeadSouth);
        assert!(m.piston(&mut w, BASE, true, 1, &mut |_, _| true));
        for z in 0..2 {
            assert_eq!(w.get(16, 112, z), Block::SlimeBlock);
            assert_eq!(w.get(17, 112, z), Block::Air);
        }
        let displaced = m
            .take_effects()
            .into_iter()
            .filter(|e| matches!(e,Effect::PistonDisplaced{block,..} if block.is_straw_bed()))
            .count();
        assert_eq!(displaced, 1);
    }

    #[test]
    fn a_broken_half_does_not_remove_an_unrelated_neighbor() {
        use Block::*;
        for (lower, unrelated) in [(IronDoor, UpperWoodDoor), (Sunflower, LilacUpper)] {
            let (mut w, mut m) = setup();
            w.set(16, 112, 0, lower);
            w.set(16, 113, 0, unrelated);
            assert!(m.piston(&mut w, BASE, true, 1, &mut |_, _| true));
            assert_eq!(w.get(16, 112, 0), SlimeBlock);
            assert_eq!(w.get(16, 113, 0), unrelated);
            assert!(matches!(m.take_effects().as_slice(),
                [Effect::PistonDisplaced { block, .. }] if *block == lower));
        }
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
        assert!(m.piston(&mut w, BASE, false, 5, &mut |_, _| true));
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
        assert!(m.piston(&mut w, BASE, false, 5, &mut |_, _| true));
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
        let mut test = |w: &mut World, s: Stroke| {
            s.try_push(
                w,
                [hole, body].map(|p| crate::player::PlayerBody::at(p, false)),
                &mut |_, _| true,
            )
        };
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
            [p.body(), crate::player::PlayerBody::at(other, false)],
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
