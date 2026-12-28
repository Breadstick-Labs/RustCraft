use super::*;

fn pad() -> World {
    let mut w = World::with_generator(57, rustcraft_voxel::Generator::Void);
    for x in 0..16 {
        for z in 0..16 {
            w.set(x, 115, z, Block::Stone);
        }
    }
    w
}

fn plan(w: &mut World, x: f32, d: f32, dy: f32) -> Option<Leap> {
    let mut nav = Navigation::default();
    let me = Mob::unowned(Creature::Breeze, [x, 116., 8.5], false);
    nav.leap_toward(w, me, [x + d, 116. + dy, 8.5], 1.);
    nav.leap
}

#[test]
fn breeze_hop_uses_the_open_three_dimensional_range_and_four_cells_of_headroom() {
    let mut w = pad();
    for (d, dy, hop) in [
        (3., 0., false),
        (4., 0., false),
        (4., 0.5, true),
        (4.001, 0., true),
        (15.5, 0., true),
        (23.99, 0., true),
        (24., 0., false),
        (24.01, 0., false),
    ] {
        assert_eq!(plan(&mut w, 2.5, d, dy).is_some(), hop, "{d} {dy}");
    }
    for (level, block, hop) in [
        (1, Block::Stone, false),
        (2, Block::Stone, false),
        (3, Block::Stone, false),
        (4, Block::Stone, false),
        (5, Block::Stone, true),
        (3, Block::Torch, false),
        (3, Block::PowderSnow, false),
        (3, Block::Water, true),
    ] {
        w.set(2, 116 + level, 8, block);
        assert_eq!(
            plan(&mut w, 2.5, 6., 0.).is_some(),
            hop,
            "{level} {block:?}"
        );
        w.set(2, 116 + level, 8, Block::Air);
    }
    for b in [
        Block::Lava,
        Block::FlowingLava,
        Block::LavaFlow6,
        Block::FallingLava,
        Block::HoneyBlock,
    ] {
        w.set(2, 116, 8, b);
        assert!(plan(&mut w, 2.5, 6., 0.).is_none());
    }
    w.set(2, 116, 8, Block::Air);
    w.set(2, 115, 8, Block::Air);
    assert!(plan(&mut w, 2.5, 6., 0.).is_none());
}

#[test]
fn breeze_hop_rechecks_the_saved_landing_before_touching_down() {
    let mut w = pad();
    let first = plan(&mut w, 2.5, 6., 0.).unwrap();
    let me = Mob::unowned(Creature::Breeze, first.start, false);
    let leap: Leap = serde_json::from_slice(&serde_json::to_vec(&first).unwrap()).unwrap();
    assert_eq!(leap.end, [13.5, 116., 4.5]);
    assert!(leap.clear(&mut w, me, Leap::STEPS));
    for block in [Block::MagmaBlock, Block::Cactus, Block::Air] {
        w.set(13, 115, 4, block);
        assert!(!leap.clear(&mut w, me, Leap::STEPS), "{block:?}");
        assert_eq!(plan(&mut w, 2.5, 6., 0.).unwrap().end, [13.5, 116., 12.5]);
        w.set(13, 115, 12, block);
        assert!(plan(&mut w, 2.5, 6., 0.).is_none());
        w.set(13, 115, 12, Block::Stone);
    }
    w.set(13, 115, 4, Block::Stone);
    w.set(13, 117, 4, Block::IronBars);
    assert!(!leap.clear(&mut w, me, Leap::STEPS));
}

#[test]
fn breeze_hop_does_not_generate_a_destination_or_recreate_a_retired_column() {
    let mut w = pad();
    assert!(plan(&mut w, 6.5, 6., 0.).is_none());
    assert_eq!(w.loaded_count(), 1);
    w.set(17, 115, 4, Block::Stone);
    let leap = plan(&mut w, 6.5, 6., 0.).unwrap();
    let me = Mob::unowned(Creature::Breeze, leap.start, false);
    assert!(leap.clear(&mut w, me, Leap::STEPS));
    let mut w = pad();
    assert!(!leap.clear(&mut w, me, Leap::STEPS));
    assert_eq!(w.loaded_count(), 1);
}
