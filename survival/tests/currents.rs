use rustcraft_survival::{
    CraftGrid, Furnace, Stack, environment::Environment, harvest, item, placement,
};
use rustcraft_voxel::{Block::*, Generator, World};

fn ticks(env: &mut Environment, world: &mut World, first: u64, last: u64) {
    for t in first..=last {
        env.tick(world, t, &[[8.5, -35., 8.5]]);
    }
}

#[test]
fn currents_grow_from_the_correct_base_resume_on_reload_and_collapse_from_a_cut() {
    for (base, current) in [
        (SoulSand, BubbleColumn),
        (MagmaBlock, BubbleColumnDown),
        (SoulSoil, Water),
    ] {
        let mut world = World::with_generator(42, Generator::Tall);
        for y in -40..=-29 {
            for [x, z] in [[7, 8], [9, 8], [8, 7], [8, 9]] {
                world.set(x, y, z, Stone);
            }
            world.set(
                8,
                y,
                8,
                match y {
                    -40 | -29 => Stone,
                    -32 => WetPurpurSlab,
                    _ => Water,
                },
            );
        }
        let mut env = Environment::default();
        assert!(env.set(&mut world, 0, [8, -40, 8], base));
        ticks(&mut env, &mut world, 1, 19);
        assert_eq!(world.get(8, -39, 8), Water);
        let mut env: Environment =
            serde_json::from_slice(&serde_json::to_vec(&env).unwrap()).unwrap();
        ticks(&mut env, &mut world, 20, 20);
        let mut bytes = vec![];
        world.snapshot().write_to(&mut bytes).unwrap();
        let mut world = World::from_bytes(&bytes).unwrap();
        for y in -39..=-33 {
            assert_eq!(world.get(8, y, 8), current, "{base:?} at {y}");
        }
        assert_eq!(world.get(8, -32, 8), WetPurpurSlab);
        assert_eq!(world.get(8, -31, 8), Water);
        assert!(env.set(&mut world, 20, [8, -36, 8], Glass));
        ticks(&mut env, &mut world, 21, 24);
        assert_eq!(world.get(8, -35, 8), current);
        ticks(&mut env, &mut world, 25, 25);
        assert_eq!(world.get(8, -33, 8), Water);
        assert_eq!(world.get(8, -37, 8), current);
        assert!(env.set(&mut world, 25, [8, -40, 8], Stone));
        ticks(&mut env, &mut world, 26, 30);
        assert_eq!(world.get(8, -37, 8), Water);
    }
}

#[test]
fn currents_sponge_requires_a_connected_water_path_preserves_fittings_and_has_a_cap() {
    let mut world = World::with_generator(42, Generator::TallEnd);
    let mut env = Environment::default();
    let p = [15, 180, 0];
    assert!(env.set(&mut world, 0, p, Sponge));
    assert_eq!(world.get(15, 180, 0), Sponge);
    for x in 17..=22 {
        world.set(
            x,
            180,
            0,
            match x {
                17 => WetUpperPurpurSlab,
                18 => FlowingWater,
                19 => BubbleColumnDown,
                _ => Water,
            },
        );
    }
    world.set(13, 180, 0, Water);
    assert!(env.set(&mut world, 1, [16, 180, 0], Water));
    assert_eq!(world.get(15, 180, 0), WetSponge);
    assert_eq!(world.get(13, 180, 0), Water);
    assert_eq!(world.get(17, 180, 0), UpperPurpurSlab);
    for x in 18..=21 {
        assert_eq!(world.get(x, 180, 0), Air);
    }
    assert_eq!(world.get(22, 180, 0), Water);
    for x in 0..=8 {
        for y in 180..=188 {
            for z in 0..=8 {
                world.set(x, y, z, Water);
            }
        }
    }
    env.set(&mut world, 2, [4, 184, 4], Sponge);
    let mut drained = 0;
    for x in 0..=8 {
        for y in 180..=188 {
            for z in 0..=8 {
                drained += usize::from(world.get(x, y, z) == Air);
            }
        }
    }
    assert_eq!(drained, 118);
    let mut nether = World::with_generator(42, Generator::TallNether);
    assert!(env.set(&mut nether, 3, [0, 180, 0], WetSponge));
    assert_eq!(nether.get(0, 180, 0), Sponge);
}

#[test]
fn currents_sources_harvest_and_drying_preserve_the_block_identity() {
    for b in [BubbleColumn, BubbleColumnDown, SoulFire] {
        assert_eq!(placement::pick(b), None);
        assert!(item(b.launch_id()).is_none());
    }
    assert!(harvest(4229, 278, true, true).is_none());
    assert!(harvest(4233, 0, false, true).unwrap().drop.is_none());
    assert!(harvest(4230, 0, false, true).unwrap().drop.is_none());
    for (b, tool) in [(MagmaBlock, 270), (SoulSoil, 269), (WetSponge, 290)] {
        let id = b.launch_id();
        let expected = Some(Stack::one(id));
        assert_eq!(placement::pick(b), expected);
        let work = harvest(id, tool, false, true).unwrap();
        assert_eq!(work.drop, expected);
        assert!(work.ticks < harvest(id, 0, false, true).unwrap().ticks);
        assert!(work.ticks < harvest(id, tool, true, true).unwrap().ticks);
    }
    let mut grid = CraftGrid::default();
    for i in [0, 1, 3, 4] {
        grid.slots[i] = Some(Stack::one(378));
    }
    assert_eq!(grid.result(false), Some(Stack::one(4230)));
    let mut grid = CraftGrid::default();
    for (i, id) in [(0, 263), (3, 280), (6, 4231)] {
        grid.slots[i] = Some(Stack::one(id));
    }
    assert_eq!(
        grid.result(true),
        Some(Stack {
            id: 4176,
            count: 4,
            meta: 0
        })
    );
    let mut furnace = Furnace {
        input: Some(Stack::one(4232)),
        fuel: Some(Stack::one(327)),
        ..Default::default()
    };
    for _ in 0..199 {
        furnace.tick();
    }
    assert_eq!(furnace.output, None);
    assert_eq!(furnace.fuel, Some(Stack::one(325)));
    furnace.tick();
    assert_eq!(furnace.output, Some(Stack::one(19)));
    assert_eq!(furnace.fuel, Some(Stack::one(326)));
}

#[test]
fn currents_soul_fire_never_spreads_and_basalt_needs_soil() {
    assert_eq!(SoulFire.emission(), 10);
    assert_eq!(MagmaBlock.emission(), 3);
    assert!(!SoulFire.is_solid());
    for base in [SoulSand, SoulSoil] {
        let mut world = World::with_generator(42, Generator::Tall);
        let mut env = Environment::default();
        world.set(8, -36, 8, base);
        world.set(9, -35, 8, Planks);
        env.set(&mut world, 0, [8, -35, 8], Fire);
        assert_eq!(world.get(8, -35, 8), SoulFire);
        ticks(&mut env, &mut world, 1, 120);
        assert_eq!(world.get(8, -35, 8), SoulFire);
        assert_eq!(world.get(9, -35, 8), Planks);
        env.set(&mut world, 120, [8, -36, 8], Stone);
        ticks(&mut env, &mut world, 121, 121);
        assert_eq!(world.get(8, -35, 8), Air);
        world.set(8, -36, 8, base);
        world.set(9, -35, 8, BlueIce);
        env.set(&mut world, 121, [8, -35, 8], Lava);
        ticks(&mut env, &mut world, 122, 151);
        assert_eq!(
            world.get(8, -35, 8),
            if base == SoulSoil { Basalt } else { Lava }
        );
    }
}

#[test]
fn currents_player_ignites_extinguishes_and_buckets_the_live_state() {
    use rustcraft_survival::life::{Aim, Command, Explorer, Life};
    let mut world = World::with_generator(42, Generator::Tall);
    let mut actor = Explorer::default();
    let mut life = Life::default();
    let aim = |hit, adjacent| Aim {
        feet: [8.5, -35., 10.5],
        direction: [0., -0.5, -0.866],
        slot: 0,
        hit: Some((hit, adjacent)),
        can_place: true,
    };
    let base = [8, -36, 8];
    let p = [8, -35, 8];
    world.set(8, -36, 8, SoulSand);
    world.set(8, -35, 8, Air);
    actor.pack.items.belt[0] = Some(Stack::one(259));
    let out = life.act(
        &mut world,
        &mut actor,
        aim(base, p),
        false,
        Some(Command::Use),
    );
    assert_eq!(out.changed, Some(p));
    assert_eq!(world.get(8, -35, 8), SoulFire);
    actor.pack.items.belt[0] = Some(Stack::one(359));
    let out = life.act(&mut world, &mut actor, aim(p, [8, -35, 9]), true, None);
    assert_eq!(out.changed, Some(p));
    assert_eq!(world.get(8, -35, 8), Air);
    assert_eq!(actor.pack.items.belt[0], Some(Stack::one(359)));
    for bubble in [BubbleColumn, BubbleColumnDown] {
        world.set(8, -35, 8, bubble);
        actor.pack.items.belt[0] = Some(Stack::one(325));
        let out = life.act(
            &mut world,
            &mut actor,
            aim(p, [8, -35, 9]),
            false,
            Some(Command::Use),
        );
        assert_eq!(out.changed, Some(p));
        assert_eq!(world.get(8, -35, 8), Air);
        assert_eq!(actor.pack.items.belt[0], Some(Stack::one(326)));
    }
}

#[test]
fn currents_only_soul_bases_light_soul_fire_and_blocked_uses_preserve_the_igniter() {
    use rustcraft_survival::life::{Aim, Command, Explorer, Life};
    for id in [259, 385] {
        for (base, above, result) in [
            (SoulSand, Air, Some(SoulFire)),
            (SoulSoil, Air, Some(SoulFire)),
            (Stone, Air, Some(Fire)),
            (Slab, Air, None),
            (SoulSand, Water, None),
        ] {
            let mut world = World::with_generator(42, Generator::TallEnd);
            let mut actor = Explorer::default();
            let mut life = Life::default();
            let p = [8, 180, 8];
            world.set(8, 179, 8, base);
            world.set(8, 180, 8, above);
            actor.pack.items.belt[0] = Some(Stack::one(id));
            let aim = Aim {
                feet: [8.5, 180., 10.5],
                direction: [0., -0.5, -0.866],
                slot: 0,
                hit: Some(([8, 179, 8], p)),
                can_place: true,
            };
            let out = life.act(&mut world, &mut actor, aim, false, Some(Command::Use));
            assert_eq!(out.changed, result.map(|_| p), "{id} on {base:?}/{above:?}");
            assert_eq!(world.get(8, 180, 8), result.unwrap_or(above));
            assert_eq!(world.get(8, 179, 8), base);
            let hand = actor.pack.items.belt[0];
            if result.is_none() {
                assert_eq!(hand, Some(Stack::one(id)));
            } else if id == 259 {
                assert_eq!(hand.unwrap().damage(), 1);
            } else {
                assert_eq!(hand, None);
            }
        }
    }
}
