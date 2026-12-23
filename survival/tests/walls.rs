use rustcraft_survival::{
    CraftGrid, Inventory, ItemSet, Stack, creative, labels,
    life::{Aim, Body, Command, Explorer, Life},
    placement,
    progress::Mode,
    stonecutting::choices,
};
use rustcraft_voxel::{
    Block, World, lighting,
    machines::Instrument,
    player::{Player, body_contact},
    shape,
};

const P: [i32; 3] = [16, 116, 0];
const HIT: Aim = Aim {
    feet: [16.5, 115., 2.5],
    hit: Some(([16, 116, -1], P)),
    direction: [0., 0., -1.],
    can_place: true,
    slot: 0,
};
const PARENTS: [(u16, u64); 9] = [
    (45, 0),
    (4, 0),
    (133, 0),
    (48, 0),
    (98, 1),
    (112, 0),
    (134, 0),
    (24, 0),
    (98, 0),
];
const NAMES: [&str; 9] = [
    "Brick",
    "Cobblestone",
    "End Stone Brick",
    "Mossy Cobblestone",
    "Mossy Stone Brick",
    "Nether Brick",
    "Red Nether Brick",
    "Sandstone",
    "Stone Brick",
];
fn stack(id: u16, meta: u64) -> Stack {
    Stack { id, meta, count: 1 }
}
fn wall(i: usize) -> Stack {
    stack(150, i as u64)
}

#[test]
fn nine_wall_items_and_their_wet_forms_keep_material_identity_across_reloads() {
    let mut w = World::new(15);
    let temp = tempfile::tempdir().unwrap();
    for (i, &(id, meta)) in PARENTS.iter().enumerate() {
        let s = wall(i);
        let name = format!("{} Wall", NAMES[i]);
        assert_eq!(labels::name(Some(s)), name);
        assert_eq!(
            creative::search(&name)
                .filter(|(_, e, n)| e.id == 150 && e.meta == s.meta && n == &name)
                .count(),
            1
        );
        assert_eq!(s.fuel_ticks(), 0);
        assert!(s.valid());
        assert!(ItemSet::Current.allows(s));
        for client in [
            ItemSet::Original,
            ItemSet::Emeralds,
            ItemSet::Shapes,
            ItemSet::Horses,
            ItemSet::Cutters,
        ] {
            assert!(!client.allows(s));
        }
        let json = serde_json::to_value(s).unwrap();
        assert_eq!(json["meta"]["material"], s.meta);
        assert_eq!(serde_json::from_value::<Stack>(json).unwrap(), s);
        let material = placement::block(s).unwrap();
        for wet in [false, true] {
            let b = material.with_waterlogged(wet);
            assert_eq!(b.wall_source(), placement::block(stack(id, meta)));
            assert_eq!(b.is_waterlogged(), wet);
            assert_eq!(b.water_material() == Block::Water, wet);
            assert_eq!(b.with_waterlogged(false), material);
            assert_eq!(
                b.state_id(),
                Block::BrickWall.state_id() + i as u16 + u16::from(wet) * 9
            );
            assert_eq!(placement::pick(b), Some(s));
            assert_eq!(Instrument::above(b), Instrument::Drum);
            assert_eq!(
                lighting::opacity(b),
                if wet {
                    lighting::opacity(Block::Water)
                } else {
                    0
                }
            );
            w.set(i as i32 + 12, 116, i32::from(wet), b);
        }
    }
    for i in [9, 15, 16, 255, u64::MAX] {
        let s = stack(150, i);
        assert!(!s.valid());
        assert_eq!(placement::block(s), None);
        assert!(serde_json::from_value::<Stack>(serde_json::to_value(s).unwrap()).is_err());
    }
    let f = temp.path().join("masonry.rcvox");
    w.save(&f).unwrap();
    let mut w = World::load(&f).unwrap();
    for i in 0..9 {
        for wet in [false, true] {
            assert_eq!(
                w.get(i as i32 + 12, 116, i32::from(wet)),
                placement::block(wall(i)).unwrap().with_waterlogged(wet)
            );
        }
    }
}

#[test]
fn wall_dispenser_saves_guard_every_material_even_with_a_known_cutter_or_pending_spill() {
    let mut world = World::new(222);
    world.set(P[0], P[1], P[2], Block::Dispenser);
    for meta in 0..9 {
        let mut life = Life::default();
        for (id, variant) in [(35, 4), (149, 0), (150, meta)] {
            assert!(life.machines.load_dispenser(&mut world, P, id, variant, 64));
        }
        for removed in [false, true] {
            if removed {
                life.machines.reconcile_storage(P, Block::Air);
            }
            let mut data = serde_json::to_value(&life).unwrap();
            assert_eq!(
                data["machines"][2],
                serde_json::json!([[149, 0], [150, meta]])
            );
            let mut restored: Life = serde_json::from_value(data.clone()).unwrap();
            restored.machines.reconcile_storage(P, Block::Air);
            assert_eq!(
                restored.machines.take_spills(),
                [(P, 35, 4, 1), (P, 149, 0, 1), (P, 150, meta, 1)]
            );
            assert!(restored.machines.take_spills().is_empty());
            data["machines"][2] = serde_json::json!([[149, 0]]);
            assert!(serde_json::from_value::<Life>(data).is_err());
        }
    }
    let mut life = Life::default();
    assert!(life.machines.load_dispenser(&mut world, P, 150, 9, 64));
    assert!(serde_json::from_value::<Life>(serde_json::to_value(life).unwrap()).is_err());
}

#[test]
fn walls_require_six_matching_blocks_and_the_twelve_exact_cutter_conversions() {
    for (i, &(id, meta)) in PARENTS.iter().enumerate() {
        let source = stack(id, meta);
        let output = Stack {
            count: 6,
            ..wall(i)
        };
        for first in [0, 3] {
            let mut grid = CraftGrid::default();
            let range = first..first + 6;
            grid.slots[range.clone()].fill(Some(source));
            assert_eq!(grid.result(false), None);
            assert_eq!(grid.result(true), Some(output));
            for j in range {
                for &(other, m) in &PARENTS {
                    grid.slots[j] = Some(stack(other, m));
                    assert_eq!(
                        grid.result(true),
                        (source == stack(other, m)).then_some(output)
                    );
                }
                grid.slots[j] = None;
                assert_eq!(grid.result(true), None);
                grid.slots[j] = Some(source);
            }
            let mut bag = Inventory::default();
            assert_eq!(grid.collect(true, &mut bag), Some(output));
            assert_eq!(grid.slots, [None; 9]);
            assert_eq!(bag.belt[0], Some(output));
        }
    }
    let mut edges = 0;
    for id in 0..=514 {
        for meta in 0..18 {
            let actual: Vec<_> = choices(stack(id, meta))
                .filter(|out| out.id == 150)
                .collect();
            let mut expected: Vec<_> = PARENTS
                .iter()
                .enumerate()
                .filter(|&(_, source)| *source == (id, meta))
                .map(|(i, _)| wall(i))
                .collect();
            if (id, meta) == (1, 0) {
                expected.extend([wall(8), wall(1)]);
            }
            if (id, meta) == (121, 0) {
                expected.push(wall(2));
            }
            assert_eq!(actual, expected, "{id}:{meta}");
            edges += actual.len();
        }
    }
    assert_eq!(edges, 12);
}

#[test]
fn wall_target_and_server_commit_agree_for_all_modes_and_actual_sources() {
    let mut world = World::new(71);
    let mut player = Player::in_world(&world);
    let mut life = Life::default();
    let mut a = Explorer::default();
    world.set(16, 116, -1, Block::Stone);
    player.relocate(HIT.feet);
    player.pitch = -0.1;
    player.yaw = 0.;
    for s in (0..9).map(wall).chain(
        [
            246, 4121, 4132, 4133, 4134, 4145, 4146, 4147, 4158, 4162, 4221,
        ]
        .map(Stack::one),
    ) {
        for mode in [Mode::Survival, Mode::Hardcore, Mode::Creative] {
            a.mode = mode;
            for old in [Block::Air, Block::Water, Block::FlowingWater] {
                world.set(16, 116, 0, old);
                a.pack.items.belt[0] = Some(s);
                let aim = placement::target(&mut world, &player, Some(s)).unwrap();
                assert_eq!(aim.hit, HIT.hit.unwrap());
                let placed = placement::block(s)
                    .unwrap()
                    .with_waterlogged(old == Block::Water);
                let model = shape::resolve(placed, P, false, |[x, y, z]| world.get(x, y, z));
                assert_eq!(
                    aim.wall_preview(&player),
                    Some((P, model.bounds().unwrap()))
                );
                let mut other = player;
                other.relocate([16.5, 117.25, 0.5]);
                assert!(!aim.clear_of(&other));
                let outcome = life.act_from(
                    &mut world,
                    &mut a,
                    Aim {
                        direction: player.forward().into(),
                        can_place: aim.clear_of(&player),
                        ..HIT
                    },
                    false,
                    Some(Command::Use),
                    Some(&player),
                );
                assert_eq!(outcome.changed, Some(P));
                assert_eq!(world.get(16, 116, 0), placed);
                assert_eq!(a.pack.items.belt[0], (mode == Mode::Creative).then_some(s));
            }
        }
    }
}

#[test]
fn adding_a_post_cannot_trap_a_player_just_below_the_new_block() {
    let mut w = World::new(7);
    let mut l = Life::default();
    let mut e = Explorer::default();
    for x in 15..=17 {
        w.set(x, 115, 0, Block::BrickWall);
    }
    e.pack.items.belt[0] = Some(wall(1));
    let aim = Aim {
        feet: [16.5, 114.1, 1.015],
        hit: Some(([16, 115, 0], P)),
        ..HIT
    };
    l.act(&mut w, &mut e, aim, false, Some(Command::Use));
    assert_eq!(w.get(16, 116, 0), Block::Air);
    assert_eq!(e.pack.items.belt[0], Some(wall(1)));
    l.act(
        &mut w,
        &mut e,
        Aim {
            feet: HIT.feet,
            ..aim
        },
        false,
        Some(Command::Use),
    );
    assert_eq!(w.get(16, 116, 0), Block::CobblestoneWall);
    assert_eq!(e.pack.items.belt[0], None);
}

#[test]
fn wet_wall_openings_allow_water_contact_and_buckets_but_posts_remain_solid() {
    let mut w = World::new(4);
    for stack in (0..9).map(wall).chain([Stack::one(4121)]) {
        let wet = placement::block(stack).unwrap().with_waterlogged(true);
        w.set(16, 116, 0, wet);
        for (x, z, water) in [(0.05, 0.05, true), (0.5, 0.5, false), (0.96, 0.5, true)] {
            let at = [16. + x, 116.2, z];
            assert_eq!(w.medium(at).is_water(), water);
            assert_eq!(
                body_contact(at, 0.03, 0.2, |[x, y, z]| w.get(x, y, z)).water,
                water
            );
        }
        let mut life = Life::default();
        let mut actor = Explorer::default();
        let hit = Aim {
            hit: Some((P, [16, 116, 1])),
            ..HIT
        };
        actor.pack.items.belt[0] = Some(Stack::one(325));
        for (expected, item) in [(wet.with_waterlogged(false), 326), (wet, 325)] {
            life.act(&mut w, &mut actor, hit, false, Some(Command::Use));
            assert_eq!(w.get(16, 116, 0), expected);
            assert_eq!(actor.pack.items.belt[0], Some(Stack::one(item)));
        }
    }
}

#[test]
fn wall_hardness_and_pick_drops_hold_in_the_world_for_both_water_states() {
    let expected = [
        [201, 30, 15, 10, 8, 5],
        [201, 30, 15, 10, 8, 5],
        [300, 45, 23, 15, 12, 8],
        [201, 30, 15, 10, 8, 5],
        [150, 23, 12, 8, 6, 4],
        [201, 30, 15, 10, 8, 5],
        [201, 30, 15, 10, 8, 5],
        [80, 12, 6, 4, 3, 2],
        [150, 23, 12, 8, 6, 4],
    ];
    let mut world = World::new(71);
    let aim = Aim {
        hit: Some((P, [16, 116, 1])),
        ..HIT
    };
    for (i, row) in expected.into_iter().enumerate() {
        for wet in [false, true] {
            let b = placement::block(wall(i)).unwrap().with_waterlogged(wet);
            for (tool, ticks) in [0, 270, 274, 257, 278, 285].into_iter().zip(row) {
                let mut life = Life::default();
                let mut actor = Explorer::default();
                actor.pack.items.belt[0] = (tool != 0).then(|| Stack::one(tool));
                world.set(16, 116, 0, b);
                for tick in 1..=ticks {
                    life.act(&mut world, &mut actor, aim, true, None);
                    if tick < ticks {
                        assert_eq!(world.get(16, 116, 0), b, "{b:?} {tool} {tick}");
                    }
                }
                assert_eq!(
                    world.get(16, 116, 0),
                    if wet { Block::Water } else { Block::Air },
                    "{b:?} {tool} {ticks}"
                );
                let drops: Vec<_> = life
                    .entities
                    .iter()
                    .filter_map(|e| {
                        if let Body::Drop(s) = e.body {
                            Some(s)
                        } else {
                            None
                        }
                    })
                    .collect();
                assert_eq!(drops.as_slice(), (tool != 0).then(|| wall(i)).as_slice());
            }
        }
    }
}

#[test]
fn a_preview_accounts_for_the_receiving_arm_and_posts_below_other_players() {
    let mut w = World::new(17);
    let mut user = Player::in_world(&w);
    user.relocate(HIT.feet);
    user.pitch = -0.1;
    user.yaw = 0.;
    w.set(16, 116, -1, Block::Stone);
    let mut other = user;
    // On the far side of the chunk edge a straight run widens into
    // a T. The player is clear of both the original run and the new cell.
    for z in -1..=1 {
        w.set(15, 116, z, Block::CobblestoneWall);
    }
    other.relocate([14.97, 116., 0.5]);
    let edit = placement::target(&mut w, &user, Some(wall(0))).unwrap();
    assert!(!edit.clear_of(&other));
    assert_eq!(edit.wall_preview(&other), None);
    other.relocate([14.95, 116., 0.5]);
    assert!(edit.clear_of(&other));

    // The post reaches downward until an intervening post already exists.
    for y in 112..=115 {
        for x in 15..=17 {
            w.set(x, y, 0, Block::MossyStoneBrickWall);
        }
    }
    let edit = placement::target(&mut w, &user, Some(wall(0))).unwrap();
    other.relocate([16.5, 113., 1.015]);
    assert!(!edit.clear_of(&other));
    other.relocate([16.5, 113., 1.05]);
    assert!(edit.clear_of(&other));
}

#[test]
fn turning_a_stair_must_leave_the_new_arm_clear_across_the_diagonal() {
    use Block::*;
    for receiver in [WetCobblestoneWall, WetBambooFence, NetherFence] {
        for (x, allowed) in [(15.71, true), (15.72, false)] {
            let mut w = World::new(65);
            let mut user = Player::in_world(&w);
            let mut guest = user;
            let destination = [15, 116, 1];
            w.set(15, 115, 1, Stone);
            w.set(15, 116, 0, BirchStairsNorth);
            w.set(16, 116, 0, receiver);
            user.relocate([12.5, 115., 1.5]);
            user.yaw = std::f32::consts::FRAC_PI_2;
            user.pitch = (116. - user.eye().y).atan2(3.);
            // The guest stands on the old step and is clear of both stairs.
            // Its east face becomes a full block and brings the barrier closer.
            guest.relocate([x, 117., 0.5]);
            let mut life = Life::default();
            life.tick(&mut w, &[user.feet, guest.feet]);
            let mut actor = Explorer::default();
            let step = Stack::one(140);
            actor.pack.items.belt[0] = Some(step);
            let target = placement::target(&mut w, &user, Some(step)).unwrap();
            assert_eq!(target.hit, ([15, 115, 1], destination));
            assert_eq!(target.clear_of(&guest), allowed, "{receiver:?} at {x}");
            assert_eq!(target.stair_preview(&guest).is_some(), allowed);
            let aim = Aim {
                feet: user.feet,
                hit: Some(target.hit),
                direction: user.forward().into(),
                can_place: target.clear_of(&user),
                slot: 0,
            };
            let result = life.act_from(
                &mut w,
                &mut actor,
                aim,
                false,
                Some(Command::Use),
                Some(&user),
            );
            assert_eq!(result.changed, allowed.then_some(destination));
            assert_eq!(actor.pack.items.belt[0], (!allowed).then_some(step));
            assert_eq!(
                w.get(15, 116, 1),
                if allowed { StoneStairsEast } else { Air }
            );
            assert_eq!(w.get(16, 116, 0), receiver);
        }
    }
}

#[test]
fn disconnecting_the_last_pane_link_can_restore_three_arms() {
    use Block::*;
    let at = [-16, 116, -1];
    let pane = [-15, 116, 0];
    for block in [GlassPane, IronBars] {
        let read = |p: [i32; 3]| match p {
            [-16, 116, 0] => BirchStairsNorth,
            [-16, 116, 1] => StoneStairsEast,
            p if p == pane => block,
            _ => Air,
        };
        // The north neighbor changes the step from an inner corner
        // to an outer one. The pane loses its single west connection.
        let step = StoneStairsWest;
        let before = shape::resolve(block, pane, true, read);
        let after = shape::resolve(block, pane, true, |p| if p == at { step } else { read(p) });
        assert_eq!(before.parts().len(), 2);
        assert_eq!(after.parts().len(), 5);
        let growth = shape::WallGrowth::project(at, step, read);
        for part in after.parts() {
            let added = growth.blocked(at, |p, s| p == pane && s.parts().contains(part));
            assert_eq!(added, !before.parts().contains(part), "{block:?} {part:?}");
        }
    }
}

#[test]
fn a_slab_below_the_guest_must_not_pull_a_pane_into_them() {
    use Block::*;
    for pane in [IronBars, GlassPane, WhiteStainedGlassPane] {
        // A clear pane or bar joins a solid slab. Stained glass needs
        // a complete face. The guest can stand flush on the slab.
        for (x, allowed) in [(15.71, true), (15.72, pane == WhiteStainedGlassPane)] {
            let mut world = World::new(65);
            world.set(15, 115, 0, Stone);
            world.set(16, 116, 0, pane);
            world.set(17, 116, 0, Stone);
            let mut user = Player::in_world(&world);
            let mut guest = user;
            user.relocate([12.5, 115., 0.5]);
            user.yaw = std::f32::consts::FRAC_PI_2;
            user.pitch = (116. - user.eye().y).atan2(3.);
            guest.relocate([x, 116.5, 0.5]);
            let mut life = Life::default();
            life.tick(&mut world, &[user.feet, guest.feet]);
            let mut actor = Explorer::default();
            let slab = Stack::one(44);
            actor.pack.items.belt[0] = Some(slab);
            let target = placement::target(&mut world, &user, Some(slab)).unwrap();
            assert_eq!(target.hit, ([15, 115, 0], [15, 116, 0]));
            assert_eq!(
                target.slab_preview(&guest).is_some(),
                allowed,
                "{pane:?} at {x}"
            );
            let aim = Aim {
                feet: user.feet,
                hit: Some(target.hit),
                direction: user.forward().into(),
                can_place: target.clear_of(&user),
                slot: 0,
            };
            let result = life.act_from(
                &mut world,
                &mut actor,
                aim,
                false,
                Some(Command::Use),
                Some(&user),
            );
            assert_eq!(result.changed, allowed.then_some(target.destination));
            assert_eq!(world.get(15, 116, 0), if allowed { Slab } else { Air });
            assert_eq!(world.get(16, 116, 0), pane);
            assert_eq!(actor.pack.items.belt[0], (!allowed).then_some(slab));
        }
    }
}

#[test]
fn support_edits_cannot_widen_a_run_into_an_occupant() {
    for item in [1, 101, 102, 160, 50, 70, 72, 76, 223] {
        let mut w = World::new(17);
        let mut life = Life::default();
        let mut actor = Explorer::default();
        let feet = if matches!(item, 50 | 70 | 72 | 76 | 223) {
            let wall = if item == 223 {
                Block::WetPrismarineWall
            } else {
                Block::BrickWall
            };
            for x in 15..=17 {
                w.set(x, 115, 0, wall);
            }
            [16.5, 114.1, 1.015]
        } else {
            for z in -1..=1 {
                w.set(15, 116, z, Block::BrickWall);
            }
            w.set(16, 115, 0, Block::Stone);
            [14.97, 116., 0.5]
        };
        let aim = Aim {
            hit: Some(([16, 115, 0], P)),
            feet,
            ..HIT
        };
        actor.pack.items.belt[0] = Some(Stack::one(item));
        life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
        assert_eq!(w.get(16, 116, 0), Block::Air, "item {item}");
        assert_eq!(actor.pack.items.belt[0], Some(Stack::one(item)));
        life.act(
            &mut w,
            &mut actor,
            Aim {
                feet: HIT.feet,
                ..aim
            },
            false,
            Some(Command::Use),
        );
        assert_ne!(w.get(16, 116, 0), Block::Air, "item {item}");
        assert_eq!(actor.pack.items.belt[0], None);
    }
}

#[test]
fn a_wet_wall_feeds_a_channel_until_a_sticky_piston_moves_the_masonry_only() {
    use Block::*;
    for stack in (0..9).map(wall).chain([Stack::one(4121)]) {
        let dry = placement::block(stack).unwrap();
        let wet = dry.with_waterlogged(true);
        let mut w = World::new(64);
        let mut life = Life::default();
        life.rules.spawn_animals = false;
        life.rules.spawn_monsters = false;
        for x in 13..=24 {
            w.set(x, 115, 0, Stone);
            for z in [-1, 1] {
                w.set(x, 116, z, Stone);
            }
        }
        w.set(24, 116, 0, Stone);
        let lever = [14, 116, 0];
        for (p, b) in [([15, 116, 0], StickyPiston), (lever, Lever), (P, wet)] {
            life.change(&mut w, p, b);
            life.machines.edit(&mut w, p, [1., 0., 0.], [0, -1, 0]);
        }
        let advance = |life: &mut Life, w: &mut World| {
            for _ in 0..90 {
                life.tick(w, &[HIT.feet]);
                life.take_changes();
            }
        };
        advance(&mut life, &mut w);
        assert_eq!(w.get(16, 116, 0), wet);
        assert!(w.get(22, 116, 0).is_water());
        assert!(life.machines.interact(&mut w, lever, life.time));
        advance(&mut life, &mut w);
        assert_eq!(w.get(16, 116, 0), PistonHeadEast);
        assert_eq!(w.get(17, 116, 0), dry);
        assert!((18..=23).all(|x| w.get(x, 116, 0) == Air));
        assert!(life.machines.interact(&mut w, lever, life.time));
        advance(&mut life, &mut w);
        assert_eq!(w.get(16, 116, 0), dry);
        assert_eq!(w.get(17, 116, 0), Air);
        for b in [wet, dry] {
            w.set(16, 116, 0, b);
            let blast = life.machines.detonate(&mut w, P, 4, life.time);
            assert_eq!(blast.broken.contains_key(&P), b == dry, "{b:?}");
        }
    }
}
