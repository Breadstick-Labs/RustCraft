use super::*;

#[test]
fn one_way_platform_supports_falls_and_jumps_but_never_lifts_a_body_from_below() {
    let mut world = World::new(42);
    world.set(8, 115, 8, Block::Stone);
    let mut p = Player::new(42);
    let top = [8.5, 121.125, 8.5];
    p.relocate([8.5, 135., 8.5]);
    p.set_platform(Some(top), 2.);
    for _ in 0..100 {
        p.step(&mut world, Vec2::ZERO, false, 1. / 60.);
    }
    assert_eq!(p.feet, top);
    assert!(p.grounded());
    let descent = p.take_descent();
    assert_eq!(descent.touchdown, Some((top[1], false)));
    assert!(descent.peak.unwrap() >= 135.);
    p.step(&mut world, Vec2::ZERO, true, 1. / 60.);
    assert!(!p.grounded() && p.feet[1] > top[1]);
    for _ in 0..80 {
        p.step(&mut world, Vec2::ZERO, false, 1. / 60.);
    }
    assert!(p.grounded());
    p.set_platform(None, 2.);
    p.step(&mut world, Vec2::ZERO, true, 1. / 60.);
    assert!(!p.grounded() && p.feet[1] < top[1]);
    p.relocate([8.5, 121., 8.5]);
    p.set_platform(Some(top), 2.);
    for _ in 0..60 {
        p.step(&mut world, Vec2::ZERO, false, 1. / 60.);
    }
    assert_eq!(p.feet[1], 116.);
    p.set_platform(Some([8.5, 116.6, 8.5]), 2.);
    for t in 0..60 {
        p.step(&mut world, Vec2::ZERO, t == 0, 1. / 60.);
    }
    assert_eq!(p.feet[1], 116.6);
}

#[test]
fn a_sneaking_walker_can_cross_the_platform_and_stops_at_the_lip() {
    let mut world = World::new(42);
    world.set(8, 115, 8, Block::Stone);
    let mut p = Player::new(42);
    p.relocate([8.5, 121., 8.5]);
    p.set_platform(Some(p.feet), 2.);
    p.yaw = 0.;
    p.sneaking = true;
    for _ in 0..160 {
        p.step(&mut world, Vec2::X, false, 1. / 60.);
    }
    assert!(p.grounded());
    assert!((10.76..10.79).contains(&p.feet[0]), "{:?}", p.feet);
    p.sneaking = false;
    p.step(&mut world, Vec2::X, false, 1. / 60.);
    assert!(!p.grounded() && p.feet[1] < 121.);
}

#[test]
fn a_platform_over_an_unloaded_column_never_loads_or_supports() {
    let mut world = World::new(42);
    world.set(14, 115, 8, Block::Stone);
    let mut p = Player::new(42);
    let home = [14.5, 121., 8.5];
    p.relocate(home);
    let center = [16.5, 121., 8.5];
    p.set_platform(Some(center), 2.);
    let before = world.loaded_count();
    p.step(&mut world, Vec2::ZERO, false, 1. / 60.);
    assert_eq!(world.loaded_count(), before);
    assert!(!p.grounded() && p.feet[1] < 121.);
    world.set(16, 115, 8, Block::Stone);
    p.relocate(home);
    p.set_platform(Some(center), 2.);
    p.step(&mut world, Vec2::ZERO, false, 1. / 60.);
    assert!(p.grounded());
    p.relocate(home);
    p.step(&mut world, Vec2::ZERO, false, 1. / 60.);
    assert!(!p.grounded() && p.feet[1] < 121.);
}
