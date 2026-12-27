use super::*;

fn advance(l: &mut Life, w: &mut World, distance: i32) {
    l.time += 1;
    l.wildlife_step(w, &[Observer::at(point(distance, 0))]);
}

fn drops(l: &Life) -> Vec<Stack> {
    l.entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(stack) => Some(stack),
            _ => None,
        })
        .collect()
}

#[test]
fn trampling_at_the_last_cell_only_wakes_streamed_neighbors() {
    use rustcraft_voxel::Generator;
    for crop in [Block::Wheat0, Block::PitcherCrop4] {
        for (loaded, pending) in [(false, false), (true, false), (false, true)] {
            let mut w = World::with_generator(87, Generator::Void);
            let mut l = Life::default();
            l.rules.spawn_animals = false;
            l.rules.spawn_monsters = false;
            l.set_world_time(18_000);
            for x in 0..16 {
                for z in 0..16 {
                    w.set(x, Y - 1, z, Block::Stone);
                }
            }
            w.set(15, Y - 1, 8, Block::Farmland);
            w.set(15, Y, 8, crop);
            if let Some(([x, y, z], partner)) = crop.meadow_partner([15, Y, 8]) {
                w.set(x, y, z, partner);
            }
            if loaded {
                // An unsupported plant across the seam should still hear the edit.
                w.set(16, Y, 8, Block::Wheat0);
            }
            let columns = w.loaded_count();
            add(&mut l, Ravager, 14, 8);
            if pending {
                // This earlier notification must survive even while the
                // neighboring column is absent at the time of harvest.
                l.environment.wake(l.time + 1, [17, Y, 8]);
            }
            l.tick(&mut w, &[point(11, 8)]);
            assert_eq!(w.get(15, Y, 8), Block::Air);
            assert_eq!(w.get(15, Y + 1, 8), Block::Air);
            assert_eq!(w.loaded_count(), columns);
            assert_eq!(drops(&l).len(), 1);
            reload(&mut l);
            if pending {
                w.set(16, Y, 8, Block::Wheat0);
            }
            let columns = w.loaded_count();
            l.tick(&mut w, &[point(11, 8)]);
            assert_eq!(w.loaded_count(), columns, "{crop:?} loaded={loaded}");
            if loaded || pending {
                assert_eq!(w.get(16, Y, 8), Block::Air);
            }
        }
    }
}

#[test]
fn crop_contact_uses_harvest_drops_once_even_with_two_ravagers() {
    use crate::orchard::*;
    for (crop, item) in [
        (Block::Wheat0, 295),
        (Block::Potatoes, POTATO),
        (Block::Carrots, crate::alchemy::CARROT),
        (Block::Beetroots, BEETROOT_SEEDS),
        (Block::PitcherCrop, PITCHER_POD),
        (Block::TorchflowerCrop, TORCHFLOWER_SEEDS),
        (Block::PitcherCrop4, Block::PitcherPlant.launch_id()),
    ] {
        let (mut l, mut w) = arena();
        w.set(0, Y - 1, 0, Block::Farmland);
        w.set(0, Y, 0, crop);
        if let Some(([x, y, z], other)) = crop.meadow_partner([0, Y, 0]) {
            w.set(x, y, z, other);
        }
        add(&mut l, Ravager, 0, 0);
        add(&mut l, Ravager, 0, 0);
        advance(&mut l, &mut w, 1);
        assert_eq!(w.get(0, Y, 0), Block::Air, "{crop:?}");
        assert_eq!(w.get(0, Y + 1, 0), Block::Air);
        assert_eq!(w.get(0, Y - 1, 0), Block::Farmland);
        assert!(l.take_changes().contains(&[0, Y, 0]));
        reload(&mut l);
        advance(&mut l, &mut w, 1);
        assert_eq!(drops(&l), [Stack::one(item)], "{crop:?}");
    }
}

#[test]
fn crops_ignore_other_mobs_distant_watchers_and_peaceful() {
    for (kind, difficulty, watcher) in [
        (Vindicator, Difficulty::Normal, 1),
        (Ravager, Difficulty::Normal, 108),
        (Ravager, Difficulty::Peaceful, 1),
    ] {
        let (mut l, mut w) = arena();
        l.rules.difficulty = difficulty;
        w.set(0, Y, 0, Block::Wheat0);
        add(&mut l, kind, 0, 0);
        advance(&mut l, &mut w, watcher);
        assert_eq!(w.get(0, Y, 0), Block::Wheat0);
        assert!(drops(&l).is_empty());
    }
}

#[test]
fn a_charge_breaks_leaves_on_side_contact_only_and_forgets_the_collision() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, Ravager, 0, 0);
    advance(&mut l, &mut w, 7);
    // Catch its shoulder without hiding the target.
    for (i, b) in [
        Block::PlacedLeaves,
        Block::CherryLeaves,
        Block::Leaves,
        Block::Leaves,
    ]
    .into_iter()
    .enumerate()
    {
        w.set(2, Y + i as i32, 1, b);
    }
    advance(&mut l, &mut w, 7);
    advance(&mut l, &mut w, 7);
    assert_eq!(w.get(2, Y, 1), Block::PlacedLeaves);
    let before = mob(&l, id).at;
    assert!(before[0] > 0.83 && before[0] < 1.03, "{before:?}");
    advance(&mut l, &mut w, 7);
    assert_eq!(mob(&l, id).at, before);
    for i in 0..=2 {
        assert_eq!(w.get(2, Y + i, 1), Block::Air, "{i}");
    }
    assert_eq!(w.get(2, Y + 3, 1), Block::Leaves);
    w.set(2, Y, 1, Block::PlacedLeaves);
    advance(&mut l, &mut w, 108);
    assert_eq!(w.get(2, Y, 1), Block::PlacedLeaves);
    reload(&mut l);
    // No active movement during stun.
    l.brains.get_mut(&id).unwrap().ravager_recovery = Some(70);
    advance(&mut l, &mut w, 1);
    assert_eq!(w.get(2, Y, 1), Block::PlacedLeaves);
}

#[test]
fn only_a_physical_obstruction_reaches_the_extra_leaf_margin() {
    for (wall, pit, hit) in [
        (Block::OakSlab, false, true),
        (Block::UpperOakSlab, false, false),
        (Block::Air, true, false),
        (Block::Glass, false, true),
    ] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, Ravager, 0, 0);
        for _ in 0..2 {
            advance(&mut l, &mut w, 7);
        }
        // A leaf just behind the beast intersects the inflated search
        // area but never the forward sweep.
        l.entities.iter_mut().find(|e| e.id == id).unwrap().at[0] = 1.02;
        w.set(-1, Y, 0, Block::PlacedLeaves);
        w.set(2, Y + 2, 0, wall);
        if pit {
            for y in Y - 4..Y {
                w.set(1, y, 0, Block::Air);
            }
        }
        advance(&mut l, &mut w, 7);
        assert_eq!(w.get(2, Y + 2, 0), wall);
        assert_eq!(mob(&l, id).at[0] == 1.02, hit || pit, "{wall:?}");
        assert_eq!(w.get(-1, Y, 0) == Block::Air, hit, "{wall:?}");
    }
}

#[test]
fn disabled_griefing_and_non_crops_keep_their_plants() {
    let (mut l, mut w) = arena();
    w.set(0, Y, 0, Block::Wheat);
    w.set(0, Y + 2, 0, Block::PlacedLeaves);
    l.ravage(&mut w, point(0, 0), true, false);
    assert_eq!(w.get(0, Y, 0), Block::Wheat);
    assert_eq!(w.get(0, Y + 2, 0), Block::PlacedLeaves);
    assert!(l.take_changes().is_empty());
    assert!(drops(&l).is_empty());
    for b in [
        Block::NetherWart,
        Block::MelonStem,
        Block::PumpkinStem,
        Block::TallGrass,
        Block::SweetBerryBush,
        Block::PitcherPlant,
        Block::Fence,
        Block::Log,
        Block::Glass,
    ] {
        w.set(0, Y, 0, b);
        l.ravage(&mut w, point(0, 0), false, true);
        assert_eq!(w.get(0, Y, 0), b);
        assert_eq!(w.get(0, Y + 2, 0), Block::PlacedLeaves);
    }
    assert!(drops(&l).is_empty());
    w.set(0, Y, 0, Block::Wheat);
    l.ravage(&mut w, point(0, 0), false, true);
    assert!(drops(&l).contains(&Stack::one(296)));
    assert_eq!(w.get(0, Y + 2, 0), Block::PlacedLeaves);
}

#[test]
fn contact_skips_missing_columns_and_does_not_expand_crop_reach() {
    use rustcraft_voxel::ChunkPos;
    let (mut l, mut w) = arena();
    let outer = ChunkPos::at(16, 0);
    let mut at = point(14, 0);
    at[0] = 14.9;
    w.set(16, Y, 0, Block::Wheat0);
    w.set(16, Y + 2, 0, Block::WetAzaleaLeaves);
    w.set(15, Y, 0, Block::Wheat0);
    let column = w.loaded(outer).unwrap().clone();
    w.unload(outer);
    l.ravage(&mut w, at, true, true);
    assert!(w.loaded(outer).is_none());
    assert_eq!(drops(&l), [Stack::one(295)]);
    w.install(outer, column);
    l.ravage(&mut w, at, true, true);
    assert_eq!(w.get(16, Y, 0), Block::Wheat0);
    assert_eq!(w.get(16, Y + 2, 0), Block::Water);
    at[0] = 15.1;
    l.ravage(&mut w, at, false, true);
    assert_eq!(w.get(16, Y, 0), Block::Air);
    assert_eq!(drops(&l).iter().filter(|s| s.id == 295).count(), 2);
}
