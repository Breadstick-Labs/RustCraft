use super::*;
use crate::{mining::harvest_state, placement};
use rustcraft_voxel::{lighting, shape};

const SITE: Cell = [0, 116, -2];
const FLOOR: Cell = [0, 115, -2];
const WAX: Aim = Aim {
    direction: [0., -0.4, -0.9165151],
    hit: Some((SITE, [0, 116, -1])),
    ..AIM
};
const SIDE: Aim = Aim {
    direction: [0., -0.6, -0.8],
    ..WAX
};

fn put(w: &mut World, b: Block) {
    w.set(0, 115, -2, Block::Stone);
    w.set(0, 116, -2, b);
}

#[test]
fn candle_cakes_preserve_both_poses_and_the_original_cake_palette() {
    use Block::*;
    let unlit = [
        CandleCake,
        WhiteCandleCake,
        OrangeCandleCake,
        MagentaCandleCake,
        LightBlueCandleCake,
        YellowCandleCake,
        LimeCandleCake,
        PinkCandleCake,
        GrayCandleCake,
        LightGrayCandleCake,
        CyanCandleCake,
        PurpleCandleCake,
        BlueCandleCake,
        BrownCandleCake,
        GreenCandleCake,
        RedCandleCake,
        BlackCandleCake,
    ];
    let mut w = World::new(17);
    assert_eq!(Block::candle_cake(4199, false), None);
    assert_eq!(Block::candle_cake(4217, true), None);
    assert_eq!(Block::from_launch_id(92), Some(Cake));
    for n in 1..=7 {
        assert!(Block::cake(n).cake_candle().is_none());
    }
    for (i, dark) in unlit.into_iter().enumerate() {
        let id = 4200 + i as u16;
        assert_eq!(Block::candle_cake(id, false), Some(dark));
        for lit in [false, true] {
            let b = Block::candle_cake(id, lit).unwrap();
            assert_eq!(b.cake_candle(), Some((id, lit)));
            assert_eq!(b.cake_slices(), Some(7));
            assert_eq!(b.candle_wicks(), &[(8, 14, 8)]);
            assert!(b.candle().is_none());
            assert_eq!(b.launch_id(), 92);
            assert_eq!(placement::pick(b), Some(Stack::one(354)));
            assert_eq!(b.emission(), if lit { 3 } else { 0 });
            assert_eq!(lighting::opacity(b), 0);
            assert!(!b.is_waterlogged());
            for collision in [false, true] {
                let shape = shape::at(b, [Air; 4], collision);
                assert_eq!(
                    shape.parts(),
                    &[
                        shape::Bounds {
                            min: [1, 0, 1],
                            max: [15, 8, 15]
                        },
                        shape::Bounds {
                            min: [7, 8, 7],
                            max: [9, 14, 9]
                        },
                    ]
                );
            }
            let harvest = harvest_state(b, 0, false, true).unwrap();
            assert_eq!(harvest.ticks, 15);
            assert_eq!(harvest.drop, Some(Stack::one(id)));
            w.set(i as i32, 116, i32::from(lit), b);
        }
    }
    let mut bytes = vec![];
    w.snapshot().write_to(&mut bytes).unwrap();
    let mut restored = World::from_bytes(&bytes).unwrap();
    for i in 0..17 {
        for lit in [false, true] {
            let b = restored.get(i, 116, i32::from(lit));
            assert_eq!(b.cake_candle(), Some((4200 + i as u16, lit)));
        }
    }
}

#[test]
fn candle_cakes_separate_lighting_and_extinguishing_from_a_serving() {
    let mut w = World::new(41);
    for id in 4200..=4216 {
        let mut life = Life::default();
        let mut a = Explorer::default();
        let dark = Block::candle_cake(id, false).unwrap();
        let lit = Block::candle_cake(id, true).unwrap();
        put(&mut w, dark);
        a.vitals.food = 10;
        a.vitals.saturation = 0.;
        a.pack.items.belt[0] = Some(Stack::one(259));
        for expected in [Some(SITE), None] {
            assert_eq!(
                life.act(&mut w, &mut a, SIDE, false, Some(Command::Use))
                    .changed,
                expected
            );
            assert_eq!(at(&mut w, SITE), lit);
            assert_eq!(a.pack.items.belt[0].unwrap().damage(), 1);
        }
        a.pack.items.belt[0] = None;
        assert_eq!(
            life.act(&mut w, &mut a, WAX, false, Some(Command::Use))
                .changed,
            Some(SITE)
        );
        assert_eq!(at(&mut w, SITE), dark);
        assert_eq!(a.vitals.food, 10);
        assert!(life.entities.is_empty());

        for cake in [dark, lit] {
            let mut life = Life::default();
            put(&mut w, cake);
            a.vitals.food = 20;
            assert_eq!(
                life.act(&mut w, &mut a, SIDE, false, Some(Command::Use))
                    .changed,
                None
            );
            assert_eq!(at(&mut w, SITE), cake);
            assert!(life.entities.is_empty());
            a.vitals.food = 6;
            a.vitals.saturation = 0.;
            for n in (0..7).rev() {
                assert_eq!(
                    life.act(&mut w, &mut a, SIDE, false, Some(Command::Use))
                        .changed,
                    Some(SITE)
                );
                assert_eq!(at(&mut w, SITE), Block::cake(n));
                assert_eq!(a.vitals.food, 20 - 2 * n);
                assert!((a.vitals.saturation - 0.4 * f32::from(7 - n)).abs() < 0.001);
                assert_eq!(life.entities.len(), 1);
                assert!(matches!(life.entities[0].body, Body::Drop(s) if s == Stack::one(id)));
            }
        }
    }
}

#[test]
fn the_last_cake_slice_can_start_fractional_regeneration_after_reload() {
    let mut w = World::new(41);
    for cake in [Block::Cake, Block::LitBlueCandleCake] {
        let mut life = Life::default();
        let mut a = Explorer::default();
        put(&mut w, cake);
        a.vitals.health = 16;
        a.vitals.food = 6;
        a.vitals.saturation = 0.;
        for _ in 0..7 {
            assert_eq!(
                life.act(&mut w, &mut a, SIDE, false, Some(Command::Use))
                    .changed,
                Some(SITE)
            );
        }
        assert_eq!(at(&mut w, SITE), Block::Air);
        assert_eq!(a.vitals.food, 20);
        assert!((a.vitals.saturation - 2.8).abs() < 0.001);
        for _ in 0..9 {
            a.vitals
                .tick(crate::Difficulty::Normal, false, false, false, false);
        }
        assert_eq!(a.vitals.exact_health(), 16.);
        let mut restored = reload(&a.vitals);
        restored.tick(crate::Difficulty::Normal, false, false, false, false);
        assert!((restored.exact_health() - (16. + 2.8 / 6.)).abs() < 0.001);
    }
}

#[test]
fn candle_cakes_release_only_the_matching_candle_on_support_loss() {
    let mut w = World::new(19);
    for id in 4200..=4216 {
        for lit in [false, true] {
            let mut env = crate::environment::Environment::default();
            put(&mut w, Block::candle_cake(id, lit).unwrap());
            assert!(env.set(&mut w, 1, FLOOR, Block::Air));
            env.tick(&mut w, 2, &[AIM.feet]);
            env.tick(&mut w, 3, &[AIM.feet]);
            assert_eq!(at(&mut w, SITE), Block::Air);
            assert_eq!(env.detached, [(SITE, Stack::one(id))]);
        }
    }
}

#[test]
fn candle_cakes_accept_each_color_only_once_on_a_whole_supported_cake() {
    let mut w = World::new(63);
    let mut player = Player::new(63);
    player.feet = AIM.feet;
    player.yaw = 0.;
    player.pitch = (-1.35_f32).atan2(2.);
    for id in 4200..=4216 {
        for mode in [Mode::Survival, Mode::Creative] {
            let mut life = Life::default();
            let mut a = Explorer {
                mode,
                ..Default::default()
            };
            let hand = Stack {
                count: 2,
                ..Stack::one(id)
            };
            assert!(hand.valid());
            put(&mut w, Block::Cake);
            let ray = placement::target(&mut w, &player, Some(hand)).unwrap();
            assert_eq!(ray.hit.0, SITE);
            let aim = Aim {
                direction: player.forward().into(),
                hit: Some(ray.hit),
                can_place: ray.clear_of(&player),
                ..AIM
            };
            a.pack.items.belt[0] = Some(hand);
            a.vitals.food = 10;
            life.growth_players.push([0.5, 116.5, -1.5]);
            for expected in [None, Some(SITE)] {
                let out = life.act_from(
                    &mut w,
                    &mut a,
                    aim,
                    false,
                    Some(Command::Use),
                    Some(&player),
                );
                assert_eq!(out.changed, expected);
                assert_eq!(a.vitals.food, 10);
                assert_eq!(
                    a.pack.items.belt[0].unwrap().count,
                    if expected.is_some() && mode == Mode::Survival {
                        1
                    } else {
                        2
                    }
                );
                life.growth_players.clear();
            }
            let b = at(&mut w, SITE);
            assert_eq!(b.cake_candle(), Some((id, false)));
            assert_eq!(a.journal.used.get(&id), Some(&1));
            a.vitals.food = 20;
            a.pack.items.belt[0] = Some(Stack::one(if id == 4200 { 4216 } else { 4200 }));
            let before = a.pack.items.belt[0];
            for cake in [b, Block::CakeSix, Block::CakeFive, Block::CakeOne] {
                put(&mut w, cake);
                assert_eq!(
                    life.act(&mut w, &mut a, SIDE, false, Some(Command::Use))
                        .changed,
                    None
                );
                assert_eq!(at(&mut w, SITE), cake);
                assert_eq!(a.pack.items.belt[0], before);
            }
            assert!(life.entities.is_empty());
            a.vitals.food = 10;
            put(&mut w, Block::CakeFive);
            assert_eq!(
                life.act(&mut w, &mut a, SIDE, false, Some(Command::Use))
                    .changed,
                Some(SITE)
            );
            assert_eq!(at(&mut w, SITE), Block::CakeFour);
            assert_eq!(a.pack.items.belt[0], before);
            assert!(life.entities.is_empty());
        }
    }
}

#[test]
fn candle_cakes_reject_invalid_stacks_missing_support_and_legacy_edits() {
    let mut w = World::new(63);
    let mut a = Explorer::default();
    let mut life = Life::default();
    put(&mut w, Block::Cake);
    for hand in [
        Stack {
            meta: 1,
            ..Stack::one(4200)
        },
        Stack {
            count: 0,
            ..Stack::one(4200)
        },
        Stack::one(4200),
    ] {
        if hand.valid() {
            w.set(0, 115, -2, Block::Air);
        }
        a.pack.items.belt[0] = Some(hand);
        assert_eq!(
            life.act(&mut w, &mut a, SIDE, false, Some(Command::Use))
                .changed,
            None
        );
        assert_eq!(at(&mut w, SITE), Block::Cake);
        assert_eq!(a.pack.items.belt[0], Some(hand));
    }
    a.item_set = crate::ItemSet::Chest;
    a.vitals.food = 10;
    for cake in [Block::RedCandleCake, Block::CakeSix] {
        put(&mut w, cake);
        for hand in [None, Some(Stack::one(259))] {
            a.pack.items.belt[0] = hand;
            assert_eq!(
                life.act(&mut w, &mut a, SIDE, false, Some(Command::Use))
                    .changed,
                None
            );
            assert_eq!(at(&mut w, SITE), cake);
            assert_eq!(a.vitals.food, 10);
            assert_eq!(a.pack.items.belt[0], hand);
        }
    }
}

#[test]
fn candle_cakes_burning_shots_need_a_real_hit_and_water_douses_without_flooding() {
    use crate::alchemy::{Delivery, Formula, Grade, Kind};
    let mut w = World::new(39);
    for (projectile, x, height, hit) in [
        (51, 0.5, 116.7, true),
        (377, 0.5, 116.2, true),
        (377, 0.2, 116.7, false),
    ] {
        let mut life = Life::default();
        put(&mut w, Block::BlueCandleCake);
        life.launch_projectile([x, height, -0.9], [0., 0., -0.8], projectile, None);
        life.step_machines(&mut w, &[AIM.feet]);
        assert_eq!(at(&mut w, SITE).cake_candle(), Some((4212, hit)));
        assert_eq!(life.impacts.len(), usize::from(hit));
        assert_eq!(w.light_at([-1, 116, -2], 0), if hit { 2 } else { 0 });
    }
    for form in [Delivery::Splash, Delivery::Lingering] {
        let mut life = Life::default();
        put(&mut w, Block::LitBlueCandleCake);
        let water = Formula::find(Kind::Water, Grade::Base).unwrap().stack(form);
        life.cast_bottle(AIM.feet, AIM.direction, water, Some(1), [0.; 3]);
        life.impacts.push(Impact {
            projectile: life.next_id,
            item: 373,
            at: center(SITE),
            owner: Some(1),
        });
        life.release_bottles(&mut w);
        assert_eq!(at(&mut w, SITE), Block::BlueCandleCake);
        assert_eq!(w.light_at([-1, 116, -2], 0), 0);
    }
}

#[test]
fn candle_cakes_break_falling_sand_without_losing_wax() {
    for cake in [
        Block::LitBlueCandleCake,
        Block::CandleCake,
        Block::Cake,
        Block::CakeOne,
    ] {
        let mut w = World::new(31);
        let mut env = crate::environment::Environment::default();
        put(&mut w, cake);
        assert!(env.set(&mut w, 1, [0, 120, -2], Block::Sand));
        for t in 2..=25 {
            env.tick(&mut w, t, &[AIM.feet]);
        }
        assert_eq!(at(&mut w, SITE), cake);
        assert_eq!(w.get(0, 117, -2), Block::Air, "{cake:?}");
        assert_eq!(env.detached, [(SITE, Stack::one(12))]);
    }
}

#[test]
fn sneaking_places_sand_on_candle_cakes_without_taking_a_bite() {
    let mut w = World::new(31);
    let mut player = Player::new(31);
    player.feet = AIM.feet;
    player.sneaking = true;
    player.yaw = 0.;
    player.pitch = (-1.1_f32).atan2(2.);
    let mut a = Explorer::default();
    a.vitals.food = 10;
    let mut life = Life::default();
    put(&mut w, Block::LitBlueCandleCake);
    a.pack.items.belt[0] = Some(Stack::one(12));
    let ray = placement::target(&mut w, &player, a.pack.items.belt[0]).unwrap();
    let top = [0, 117, -2];
    assert_eq!(ray.hit, (SITE, top));
    let aim = Aim {
        direction: player.forward().into(),
        hit: Some(ray.hit),
        can_place: ray.clear_of(&player),
        ..AIM
    };
    let out = life.act_from(
        &mut w,
        &mut a,
        aim,
        false,
        Some(Command::Use),
        Some(&player),
    );
    assert_eq!(out.changed, Some(top));
    for t in 1..=20 {
        life.environment.tick(&mut w, t, &[AIM.feet]);
    }
    assert_eq!(at(&mut w, SITE), Block::LitBlueCandleCake);
    assert_eq!(at(&mut w, top), Block::Sand);
    assert_eq!(a.pack.items.belt[0], None);
    assert_eq!(a.vitals.food, 10);
    assert!(life.entities.is_empty() && life.environment.detached.is_empty());
}
