use super::*;
use crate::{CraftGrid, Inventory, ItemSet, creative, item, mining::harvest_state, placement};
use rustcraft_voxel::{lighting, shape};

const SITE: Cell = [0, 116, -2];
const FLOOR: Cell = [0, 115, -2];
const CLICK: Aim = Aim {
    hit: Some((SITE, [0, 117, -2])),
    can_place: true,
    ..AIM
};
const PLACE: Aim = Aim {
    hit: Some((FLOOR, SITE)),
    can_place: true,
    ..AIM
};

const KEYS: [&str; 17] = [
    "candle",
    "white_candle",
    "orange_candle",
    "magenta_candle",
    "light_blue_candle",
    "yellow_candle",
    "lime_candle",
    "pink_candle",
    "gray_candle",
    "light_gray_candle",
    "cyan_candle",
    "purple_candle",
    "blue_candle",
    "brown_candle",
    "green_candle",
    "red_candle",
    "black_candle",
];

fn put(w: &mut World, [x, y, z]: Cell, b: Block) {
    w.set(x, y, z, b);
}

#[test]
fn candles_have_one_portable_stack_and_twelve_world_poses_per_color() {
    let mut world = World::new(17);
    let mut placed = Vec::new();
    for (i, key) in KEYS.into_iter().enumerate() {
        let id = 4200 + i as u16;
        let one = Stack::one(id);
        let def = item(id).unwrap();
        assert_eq!((def.item_key, def.block_key), (Some(key), Some(key)));
        let full = Stack { count: 64, ..one };
        let slots = creative::search(key)
            .filter(|(slot, _, _)| creative::key(*slot as usize) == Some(key))
            .collect::<Vec<_>>();
        assert_eq!(slots.len(), 1);
        assert_eq!(slots[0].1, full);
        assert_eq!(ItemSet::Current.palette(slots[0].0 as usize), Some(full));
        assert!(!ItemSet::Chest.allows(one));
        let base = placement::block(one).unwrap();
        assert_eq!(base.candle(), Some((1, false)));
        assert_eq!(placement::block(Stack { meta: 1, ..one }), None);
        assert_eq!(base.with_candles(0, false, false), None);
        assert_eq!(base.with_candles(5, false, false), None);
        assert_eq!(base.with_candles(1, true, true), None);
        let mut poses = Block::ALL.iter().copied().filter(|b| b.launch_id() == id);
        for (lit, wet) in [(false, false), (true, false), (false, true)] {
            for count in 1..=4 {
                let b = poses.next().unwrap();
                let cell = [i as i32, 116, (placed.len() % 12) as i32];
                put(&mut world, cell, b);
                placed.push((cell, b));
                assert_eq!(base.with_candles(count, lit, wet), Some(b));
                assert_eq!(b.candle(), Some((count, lit)));
                assert_eq!(b.is_waterlogged(), wet);
                assert_eq!(b.emission(), if lit { 3 * count } else { 0 });
                assert_eq!(lighting::opacity(b), if wet { 3 } else { 0 });
                assert_eq!(placement::pick(b), Some(one));
                for tool in [0, 278] {
                    let mined = harvest_state(b, tool, false, true).unwrap();
                    assert_eq!((mined.ticks, mined.drop), (3, Some(Stack { count, ..one })));
                }
                let hull = shape::at(b, [Block::Air; 4], true).bounds().unwrap();
                assert_eq!(shape::at(b, [Block::Air; 4], false).bounds(), Some(hull));
                assert_eq!((hull.min[1], hull.max[1]), (0, 6));
                assert_eq!(b.candle_wicks().len(), usize::from(count));
                for (n, &(x, y, z)) in b.candle_wicks().iter().enumerate() {
                    assert!(x > hull.min[0] && x < hull.max[0]);
                    assert!(z > hull.min[2] && z < hull.max[2]);
                    assert!((3..=6).contains(&y));
                    assert!(
                        b.candle_wicks()[..n]
                            .iter()
                            .all(|&(a, _, c)| a.abs_diff(x) >= 2 || c.abs_diff(z) >= 2)
                    );
                }
            }
        }
        assert_eq!(poses.next(), None);
        record(
            "candle",
            key,
            json!({"launch":id, "slot":slots[0].0, "first_state":base.state_id(),
                    "last_state":base.with_candles(4, false, true).unwrap().state_id()}),
        );
    }
    // The light gray poses span the boundary between 13- and 14-bit IDs.
    let mut bytes = Vec::new();
    world.snapshot().write_to(&mut bytes).unwrap();
    let mut restored = World::from_bytes(&bytes).unwrap();
    for (cell, b) in placed {
        assert_eq!(at(&mut restored, cell), b);
    }
}

#[test]
fn candles_require_string_over_honeycomb_and_only_undyed_wax_takes_dye() {
    let mut g = CraftGrid::default();
    g.slots[0] = Some(Stack::one(603));
    g.slots[3] = Some(Stack::one(287));
    assert_eq!(g.result(false), None);
    g.slots.swap(0, 3);
    assert_eq!(
        g.collect(false, &mut Inventory::default()),
        Some(Stack::one(4200))
    );
    assert!(g.slots.iter().all(Option::is_none));
    for meta in 0..=15 {
        g.slots[0] = Some(Stack {
            meta,
            ..Stack::one(351)
        });
        g.slots[4] = Some(Stack::one(4201));
        assert_eq!(g.result(true), None);
        g.slots[4] = Some(Stack::one(4200));
        let id = 4216 - meta as u16;
        assert_eq!(
            g.collect(false, &mut Inventory::default()),
            Some(Stack::one(id))
        );
        assert!(g.slots.iter().all(Option::is_none));
    }
}

#[test]
fn candles_stack_only_with_matching_wax_and_recover_every_count_and_source() {
    let mut w = World::new(31);
    put(&mut w, FLOOR, Block::Stone);
    for id in 4200..=4216 {
        for wet in [false, true] {
            let mut life = Life::default();
            let mut a = Explorer::default();
            let one = Stack::one(id);
            let source = if wet { Block::Water } else { Block::Air };
            put(&mut w, SITE, source);
            a.pack.items.belt[0] = Some(one);
            assert_eq!(
                life.act(&mut w, &mut a, PLACE, false, Some(Command::Use))
                    .changed,
                Some(SITE)
            );
            assert_eq!(a.pack.items.belt[0], None);
            assert_eq!(at(&mut w, SITE).is_waterlogged(), wet);
            let wrong = Stack::one(if id == 4200 { 4201 } else { 4200 });
            a.pack.items.belt[0] = Some(wrong);
            assert_eq!(
                life.act(&mut w, &mut a, CLICK, false, Some(Command::Use))
                    .changed,
                None
            );
            assert_eq!(a.pack.items.belt[0], Some(wrong));
            a.pack.items.belt[0] = Some(Stack::one(259));
            let lit = life.act(&mut w, &mut a, CLICK, false, Some(Command::Use));
            assert_eq!(lit.changed, (!wet).then_some(SITE));
            assert_eq!(a.pack.items.belt[0].unwrap().meta, u64::from(!wet));
            a.pack.items.belt[0] = Some(Stack { count: 4, ..one });
            for count in 2..=4 {
                assert_eq!(
                    life.act(&mut w, &mut a, CLICK, false, Some(Command::Use))
                        .changed,
                    Some(SITE)
                );
                let b = at(&mut w, SITE);
                assert_eq!(b.candle(), Some((count, !wet)));
                assert_eq!(b.is_waterlogged(), wet);
            }
            assert_eq!(
                life.act(&mut w, &mut a, CLICK, false, Some(Command::Use))
                    .changed,
                None
            );
            assert_eq!(a.pack.items.belt[0], Some(one));
            a.pack.items.belt[0] = None;
            for tick in 1..=3 {
                let out = life.act(&mut w, &mut a, CLICK, true, None);
                assert_eq!(out.changed, (tick == 3).then_some(SITE));
            }
            assert_eq!(at(&mut w, SITE), source);
            assert_eq!(life.entities.len(), 1);
            let expected = Stack { count: 4, ..one };
            assert!(matches!(life.entities[0].body, Body::Drop(s) if s == expected));
        }
    }
}

#[test]
fn candles_douse_drain_and_relight_at_a_column_edge_without_spending_failed_uses() {
    let mut w = World::new(31);
    let mut life = Life::default();
    let mut a = Explorer::default();
    put(&mut w, FLOOR, Block::Stone);
    for id in 4200..=4216 {
        let dark = Block::from_launch_id(id)
            .unwrap()
            .with_candles(4, false, false)
            .unwrap();
        put(&mut w, SITE, dark);
        for (hand, changed, result, lit, wet) in [
            (259, true, 259, true, false),
            (259, false, 259, true, false),
            (0, true, 0, false, false),
            (259, true, 259, true, false),
            (326, true, 325, false, true),
            (259, false, 259, false, true),
            (325, true, 326, false, false),
            (259, true, 259, true, false),
        ] {
            a.pack.items.belt[0] = (hand != 0).then_some(Stack::one(hand));
            let out = life.act(&mut w, &mut a, CLICK, false, Some(Command::Use));
            assert_eq!(out.changed, changed.then_some(SITE));
            assert_eq!(a.pack.items.belt[0].map_or(0, |s| s.id), result);
            if hand == 259 {
                assert_eq!(a.pack.items.belt[0].unwrap().meta, u64::from(changed));
            }
            assert_eq!(at(&mut w, SITE), dark.with_candles(4, lit, wet).unwrap());
            assert_eq!(w.light_at([-1, 116, -2], 0), if lit { 11 } else { 0 });
            assert_eq!(w.get(0, 117, -2), Block::Air);
        }
    }
}

#[test]
fn candles_target_the_hit_cluster_except_when_sneaking_and_reject_blocked_growth() {
    let mut w = World::new(31);
    let mut life = Life::default();
    let mut a = Explorer {
        mode: Mode::Creative,
        ..Default::default()
    };
    let mut player = Player::new(31);
    player.feet = AIM.feet;
    player.yaw = 0.;
    player.pitch = (-1.42_f32).atan2(2.);
    put(&mut w, FLOOR, Block::Stone);
    put(&mut w, SITE, Block::Candle);
    let hand = Some(Stack::one(4200));
    a.pack.items.belt[0] = hand;
    player.sneaking = true;
    assert_ne!(
        placement::target(&mut w, &player, hand)
            .unwrap()
            .destination,
        SITE
    );
    player.sneaking = false;
    let ray = placement::target(&mut w, &player, hand).unwrap();
    assert_eq!(ray.hit, (SITE, SITE));
    let aim = Aim {
        direction: player.forward().into(),
        hit: Some(ray.hit),
        can_place: ray.clear_of(&player),
        ..AIM
    };
    // The second candle extends into a player standing beside the first.
    life.growth_players.push([0.96, 116., -1.5]);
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
        assert_eq!(a.pack.items.belt[0], hand);
        life.growth_players.clear();
    }
    assert_eq!(at(&mut w, SITE), Block::TwoCandle);
    a.item_set = ItemSet::Chest;
    a.pack.items.belt[0] = Some(Stack::one(259));
    assert_eq!(
        life.act(&mut w, &mut a, CLICK, false, Some(Command::Use))
            .changed,
        None
    );
    assert_eq!(at(&mut w, SITE), Block::TwoCandle);
}

#[test]
fn candles_require_a_center_support_and_detach_as_one_portable_stack() {
    let mut w = World::new(31);
    for floor in [
        Block::Air,
        Block::Chest,
        Block::Slab,
        Block::Fence,
        Block::Stone,
    ] {
        put(&mut w, FLOOR, floor);
        put(&mut w, SITE, Block::Air);
        let pose = placement::prepare(
            &mut w,
            Block::Candle,
            (FLOOR, SITE),
            AIM.direction,
            [0.5; 3],
        );
        assert_eq!(
            pose.is_some(),
            matches!(floor, Block::Fence | Block::Stone),
            "{floor:?}"
        );
    }
    for id in 4200..=4216 {
        for (lit, wet) in [(true, false), (false, true)] {
            let mut env = crate::environment::Environment::default();
            let pose = Block::from_launch_id(id)
                .unwrap()
                .with_candles(3, lit, wet)
                .unwrap();
            put(&mut w, FLOOR, Block::Stone);
            put(&mut w, SITE, pose);
            assert!(env.set(&mut w, 1, FLOOR, Block::Air));
            env.tick(&mut w, 2, &[AIM.feet]);
            env.tick(&mut w, 3, &[AIM.feet]);
            assert_eq!(
                at(&mut w, SITE),
                if wet { Block::Water } else { Block::Air }
            );
            assert_eq!(
                env.detached,
                [(
                    SITE,
                    Stack {
                        count: 3,
                        ..Stack::one(id)
                    }
                )]
            );
        }
    }
}

#[test]
fn thrown_water_douses_candles_without_flooding_or_changing_color() {
    use crate::alchemy::{Delivery, Formula, Grade, Kind};
    for form in [Delivery::Splash, Delivery::Lingering] {
        let mut w = World::new(61);
        let mut life = Life::default();
        put(&mut w, SITE, Block::LitThreePinkCandle);
        let water = Formula::find(Kind::Water, Grade::Base).unwrap().stack(form);
        life.cast_bottle(AIM.feet, AIM.direction, water, Some(1), [0.; 3]);
        life.impacts.push(Impact {
            projectile: life.next_id,
            item: 373,
            at: center(SITE),
            owner: Some(1),
        });
        life.release_bottles(&mut w);
        assert_eq!(at(&mut w, SITE), Block::ThreePinkCandle);
    }
}

#[test]
fn burning_shots_ignite_only_dry_candles_on_a_direct_hit() {
    let mut w = World::new(31);
    put(&mut w, FLOOR, Block::Stone);
    for (item, y, before, after) in [
        (51, 116.2, Block::FourCandle, Block::LitFourCandle),
        (377, 116.2, Block::RedCandle, Block::LitRedCandle),
        (377, 116.2, Block::WetRedCandle, Block::WetRedCandle),
        (51, 116.8, Block::Candle, Block::Candle),
        (262, 116.2, Block::Candle, Block::Candle),
    ] {
        let mut life = Life::default();
        put(&mut w, SITE, before);
        life.launch_projectile([0.5, y, -0.9], [0., 0., -0.8], item, None);
        life.step_machines(&mut w, &[AIM.feet]);
        assert_eq!(at(&mut w, SITE), after);
        assert_eq!(life.impacts.len(), usize::from(y < 116.5));
    }
}

#[test]
fn moving_a_candle_support_releases_all_four_and_leaves_the_water() {
    let mut w = World::new(31);
    let mut life = Life::default();
    let lever = [-2, 115, -2];
    for (p, b) in [([-1, 115, -2], Block::Piston), (lever, Block::Lever)] {
        put(&mut w, p, b);
        life.machines.edit(&mut w, p, [1., 0., 0.], [0, -1, 0]);
    }
    put(&mut w, FLOOR, Block::Stone);
    put(&mut w, SITE, Block::WetFourBrownCandle);
    assert!(life.machines.interact(&mut w, lever, 0));
    life.step_machines(&mut w, &[AIM.feet]);
    assert_eq!(at(&mut w, SITE), Block::Water);
    assert_eq!(life.entities.len(), 1);
    let expected = Stack {
        count: 4,
        ..Stack::one(4213)
    };
    assert!(matches!(life.entities[0].body, Body::Drop(s) if s == expected));
}

#[test]
fn candles_use_the_actual_cluster_when_the_placer_overlaps_the_cell_edge() {
    let mut w = World::new(31);
    let mut life = Life::default();
    let mut a = Explorer::default();
    let mut player = Player::new(31);
    player.yaw = 0.;
    put(&mut w, FLOOR, Block::Stone);
    put(&mut w, SITE, Block::Air);
    for (z, old, expected) in [
        (-0.8, Block::Air, Block::Candle),
        (-0.8, Block::Candle, Block::TwoCandle),
        (-1.1, Block::TwoCandle, Block::TwoCandle),
    ] {
        player.feet = [0.5, 116., z];
        let height = if old == Block::Air { 0. } else { 0.3 };
        player.pitch = (height - 1.62_f32).atan2(z + 1.5);
        assert!(player.overlaps(SITE.into()));
        let hand = Some(Stack::one(4200));
        a.pack.items.belt[0] = hand;
        let ray = placement::target(&mut w, &player, hand).unwrap();
        assert_eq!(ray.destination, SITE);
        let aim = Aim {
            feet: player.feet,
            direction: player.forward().into(),
            hit: Some(ray.hit),
            can_place: ray.clear_of(&player),
            ..AIM
        };
        let placed = old != expected;
        assert_eq!(aim.can_place, placed, "{old:?}");
        let out = life.act_from(
            &mut w,
            &mut a,
            aim,
            false,
            Some(Command::Use),
            Some(&player),
        );
        assert_eq!(out.changed, placed.then_some(SITE));
        assert_eq!(at(&mut w, SITE), expected);
        assert_eq!(a.pack.items.belt[0], if placed { None } else { hand });
    }
}
