//! End-to-end tests use ordinary host ticks, including the pickup sweep,
//! redstone pulses, the five-tick water delay and persisted terrain edits.
use rustcraft_survival::{
    Stack,
    life::{Aim, Body, Command, Explorer, Life},
};
use rustcraft_voxel::{Block, Generator, World};

const NEAR: [f32; 3] = [15.5, 111., 3.5];

fn advance(life: &mut Life, w: &mut World, ticks: usize) {
    for _ in 0..ticks {
        life.tick(w, &[NEAR]);
        life.take_changes();
    }
}

fn channel() -> (World, Life) {
    let mut w = World::new(64);
    let mut life = Life::default();
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    for x in 10..=21 {
        for z in -1..=1 {
            for y in 109..=113 {
                let wall = y == 109 || (y == 110 && (z != 0 || x == 11 || x == 20));
                w.set(x, y, z, if wall { Block::Stone } else { Block::Air });
            }
        }
    }
    (w, life)
}

fn drops(life: &Life, id: u16) -> Vec<[f32; 3]> {
    life.entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(stack) if stack.id == id => Some(e.at),
            _ => None,
        })
        .collect()
}

fn use_at(
    w: &mut World,
    life: &mut Life,
    farmer: &mut Explorer,
    feet: [f32; 3],
    point: [f32; 3],
    slot: usize,
) {
    let mut player = rustcraft_voxel::player::Player::in_world(w);
    player.relocate(feet);
    let eye = player.eye().to_array();
    let [dx, dy, dz] = std::array::from_fn(|i| point[i] - eye[i]);
    player.yaw = dx.atan2(-dz);
    player.pitch = dy.atan2(dx.hypot(dz));
    let hand = farmer.pack.items.belt[slot];
    let target = rustcraft_survival::placement::target(w, &player, hand).expect("within reach");
    let aim = Aim {
        feet,
        slot,
        direction: player.forward().into(),
        hit: Some(target.hit),
        can_place: target.clear_of(&player),
    };
    life.act_from(w, farmer, aim, false, Some(Command::Use), Some(&player));
}

#[test]
fn waterlogged_panes_keep_their_color_and_supply_the_channel_across_a_save() {
    use rustcraft_survival::placement::pick;
    use rustcraft_voxel::lighting::opacity;

    assert!(Block::from_item(160, 16).is_none());
    for meta in 0..16 {
        let (mut w, mut life) = channel();
        let cell = [12, 110, 0];
        let mut player = Explorer::default();
        let dry = Block::from_item(160, meta).unwrap();
        let wet = dry.with_pane_water(true);
        let stack = Stack {
            meta,
            ..Stack::one(160)
        };
        assert!(life.change(&mut w, cell, Block::Water));
        player.pack.items.belt[0] = Some(stack);
        let feet = [12.5, 111., 1.5];
        use_at(&mut w, &mut life, &mut player, feet, [12.5, 110., 0.5], 0);
        assert_eq!(player.pack.items.belt[0], None);
        assert_eq!(w.get(12, 110, 0), wet);
        assert!(wet.is_solid() && wet.is_waterlogged());
        assert_eq!(opacity(wet), opacity(Block::Water));
        assert_eq!(pick(wet), Some(stack));
        assert_eq!(w.medium([12.75, 110.5, 0.75]), Block::Water);
        assert_eq!(w.medium([12.75, 110.99, 0.75]), Block::Air);
        advance(&mut life, &mut w, 4);
        assert_eq!(w.get(13, 110, 0), Block::Air);
        let mut bytes = vec![];
        w.snapshot().write_to(&mut bytes).unwrap();
        let mut w = World::from_bytes(&bytes).unwrap();
        let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        advance(&mut life, &mut w, 31);
        assert_eq!(w.get(12, 110, 0), wet);
        for x in 13..=19 {
            assert_eq!(w.get(x, 110, 0), Block::water((x - 12) as u8));
        }

        player.pack.items.belt[0] = Some(Stack::one(325));
        use_at(&mut w, &mut life, &mut player, feet, [12.5, 110.5, 0.5], 0);
        assert_eq!(player.pack.items.belt[0], Some(Stack::one(326)));
        assert_eq!(w.get(12, 110, 0), dry);
        advance(&mut life, &mut w, 100);
        assert!((13..=19).all(|x| w.get(x, 110, 0) == Block::Air));
        use_at(&mut w, &mut life, &mut player, feet, [12.5, 110.5, 0.5], 0);
        assert_eq!(player.pack.items.belt[0], Some(Stack::one(325)));
        assert_eq!(w.get(12, 110, 0), wet);
        assert_eq!(w.get(12, 111, 0), Block::Air);
        assert!(drops(&life, 160).is_empty());
    }
}

#[test]
fn pane_water_requires_a_source_and_evaporates_on_a_nether_pour() {
    let mut player = Explorer::default();
    let (mut w, mut life) = channel();
    let feet = [12.5, 111., 1.5];
    life.change(&mut w, [12, 110, 0], Block::FlowingWater);
    player.pack.items.belt[0] = Some(Stack::one(160));
    use_at(&mut w, &mut life, &mut player, feet, [12.5, 110., 0.5], 0);
    assert_eq!(w.get(12, 110, 0), Block::WhiteStainedGlassPane);
    player.pack.items.belt[0] = Some(Stack::one(325));
    use_at(&mut w, &mut life, &mut player, feet, [12.5, 110.5, 0.5], 0);
    assert_eq!(player.pack.items.belt[0], Some(Stack::one(325)));
    let mut w = World::with_generator(64, Generator::Nether);
    let mut life = Life::default();
    for y in 110..=113 {
        for z in 0..=1 {
            w.set(12, y, z, Block::Air);
        }
    }
    w.set(12, 110, 0, Block::WhiteStainedGlassPane);
    player.pack.items.belt[0] = Some(Stack::one(326));
    use_at(&mut w, &mut life, &mut player, feet, [12.5, 110.5, 0.5], 0);
    assert_eq!(player.pack.items.belt[0], Some(Stack::one(325)));
    assert_eq!(w.get(12, 110, 0), Block::WhiteStainedGlassPane);
    assert_eq!(w.get(12, 111, 0), Block::Air);
}

#[test]
fn waterlogged_panes_feed_and_release_dispenser_buckets_before_a_sticky_stroke() {
    assert_eq!(
        Block::BlueStainedGlassPane.with_waterlogged(true),
        Block::BlueStainedGlassPaneWaterlogged
    );
    bucket_and_stroke(Block::BlueStainedGlassPane, true);
}
#[test]
fn waterlogged_bars_and_grates_cycle_buckets_and_move_without_their_sources() {
    for finish in 0..8 {
        for id in [226, 227] {
            bucket_and_stroke(Block::from_item(id, finish).unwrap(), id == 226);
        }
    }
}
#[test]
fn copper_chain_axes_survive_buckets_and_a_sticky_stroke() {
    for axis in 0..3 {
        let link = Block::WaxedWeatheredCopperChain
            .with_chain_axis(axis)
            .unwrap();
        bucket_and_stroke(link, true);
    }
}

fn bucket_and_stroke(dry: Block, feeds_channel: bool) {
    use Block::*;
    let (mut w, mut life) = channel();
    let device = [11, 110, 0];
    let button = [10, 110, 0];
    for (p, b) in [
        (device, Dispenser),
        (button, StoneButton),
        ([12, 110, 0], dry),
    ] {
        life.change(&mut w, p, b);
        life.machines.edit(&mut w, p, [1., 0., 0.], [0, -1, 0]);
    }
    assert!(life.machines.load_dispenser(&mut w, device, 326, 0, 1));
    let wet = dry.with_waterlogged(true);
    for expected in [wet, dry, wet] {
        assert!(life.machines.interact(&mut w, button, life.time));
        advance(&mut life, &mut w, 100);
        assert_eq!(w.get(12, 110, 0), expected);
        assert_eq!(
            w.get(19, 110, 0).is_water(),
            feeds_channel && expected.is_waterlogged(),
            "{expected:?}"
        );
        assert!(drops(&life, 325).is_empty() && drops(&life, 326).is_empty());
    }
    for (p, b) in [(device, StickyPiston), (button, Lever)] {
        life.change(&mut w, p, b);
        life.machines.edit(&mut w, p, [1., 0., 0.], [0, -1, 0]);
    }
    assert!(life.machines.interact(&mut w, button, life.time));
    advance(&mut life, &mut w, 100);
    assert_eq!(w.get(12, 110, 0), PistonHeadEast);
    assert_eq!(w.get(13, 110, 0), dry);
    assert!((14..=19).all(|x| w.get(x, 110, 0) == Air));
    assert!(life.machines.interact(&mut w, button, life.time));
    advance(&mut life, &mut w, 8);
    assert_eq!(w.get(12, 110, 0), dry);
    assert_eq!(w.get(13, 110, 0), Air);
    assert!(drops(&life, dry.launch_id()).is_empty());
}

#[test]
fn neighboring_wet_panes_feed_cane_and_renew_a_missing_source() {
    let (mut w, mut life) = channel();
    for (p, b) in [
        ([12, 110, 0], Block::CyanStainedGlassPaneWaterlogged),
        ([12, 110, 1], Block::Dirt),
        ([12, 111, 1], Block::SugarCane),
        ([14, 110, 0], Block::RedStainedGlassPaneWaterlogged),
    ] {
        life.change(&mut w, p, b);
    }
    advance(&mut life, &mut w, 10);
    assert_eq!(w.get(13, 110, 0), Block::Water);
    assert_eq!(w.get(12, 111, 1), Block::SugarCane);
    life.change(&mut w, [12, 110, 0], Block::CyanStainedGlassPane);
    advance(&mut life, &mut w, 2);
    assert_eq!(w.get(12, 111, 1), Block::Air);
    assert_eq!(drops(&life, 338).len(), 1);
}

#[test]
fn waterlogged_panes_resist_blasts_and_lava_and_harden_adjacent_powder() {
    use Block::*;
    let (mut w, mut life) = channel();
    let pane = [12, 110, 0];
    life.change(&mut w, pane, RedStainedGlassPaneWaterlogged);
    life.change(&mut w, [13, 110, 0], Lava);
    life.change(&mut w, [12, 111, 0], Lava);
    life.change(&mut w, [12, 110, 1], BlueConcretePowder);
    advance(&mut life, &mut w, 35);
    assert_eq!(w.get(12, 110, 0), RedStainedGlassPaneWaterlogged);
    assert_eq!(w.get(13, 110, 0), Obsidian);
    assert_eq!(w.get(12, 110, 1), BlueConcrete);
    for (block, broken) in [
        (RedStainedGlassPaneWaterlogged, false),
        (RedStainedGlassPane, true),
    ] {
        w.set(12, 110, 0, block);
        let blast = life.machines.detonate(&mut w, pane, 4, life.time);
        assert_eq!(blast.broken.contains_key(&pane), broken);
    }
}

#[test]
fn carpets_need_a_base_but_can_cover_water_fences_and_other_layers() {
    use Block::*;
    for base in [Water, Fence, RedCarpet, Glowstone] {
        let (mut w, mut life) = channel();
        let mut actor = Explorer::default();
        w.set(12, 110, 0, base);
        let rug = Stack {
            meta: 11,
            ..Stack::one(171)
        };
        actor.pack.items.belt[0] = Some(rug);
        if base == Water {
            // The adjacent solid face gives a valid target above water.
            w.set(11, 111, 0, Stone);
            use_at(
                &mut w,
                &mut life,
                &mut actor,
                [13.5, 110., 0.5],
                [12., 111.5, 0.5],
                0,
            );
        } else {
            use_at(
                &mut w,
                &mut life,
                &mut actor,
                [12.5, 111., 1.5],
                [12.5, 110.5, 0.5],
                0,
            );
        }
        assert_eq!(w.get(12, 110, 0), base);
        assert_eq!(w.get(12, 111, 0), BlueCarpet, "support {base:?}");
        assert_eq!(actor.pack.items.belt[0], None);
        life.change(&mut w, [12, 110, 0], Air);
        advance(&mut life, &mut w, 2);
        assert_eq!(w.get(12, 111, 0), Air);
        assert_eq!(drops(&life, 171).len(), 1);
        assert!(
            life.entities
                .iter()
                .any(|e| matches!(e.body,Body::Drop(s) if s==rug))
        );
    }
    let (mut w, mut life) = channel();
    let mut actor = Explorer::default();
    for plant in [GrassTuft, Fern, Vines] {
        w.set(12, 110, 0, plant);
        actor.pack.items.belt[0] = Some(Stack::one(171));
        use_at(
            &mut w,
            &mut life,
            &mut actor,
            [12.5, 111., 1.5],
            [12.5, 110., 0.5],
            0,
        );
        assert_eq!(w.get(12, 110, 0), WhiteCarpet);
    }
    w.set(12, 110, 0, Air);
    w.set(12, 109, 0, Air);
    actor.pack.items.belt[0] = Some(Stack::one(171));
    let aim = Aim {
        feet: [12.5, 111., 1.5],
        direction: [0., -0.5, -0.866],
        slot: 0,
        hit: Some(([11, 110, 0], [12, 110, 0])),
        can_place: true,
    };
    life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
    assert_eq!(w.get(12, 110, 0), Air);
    assert_eq!(actor.pack.items.belt[0], Some(Stack::one(171)));
}

#[test]
fn carpet_washes_away_once_breaks_falling_blocks_and_burns() {
    use Block::*;
    for meta in 0..16 {
        let (mut w, mut life) = channel();
        let carpet = Block::from_item(171, meta).unwrap();
        life.change(&mut w, [13, 110, 0], carpet);
        life.change(&mut w, [12, 110, 0], Water);
        advance(&mut life, &mut w, 8);
        assert_eq!(w.get(13, 110, 0), FlowingWater);
        assert_eq!(drops(&life, 171).len(), 1);
        assert!(
            life.entities
                .iter()
                .any(|e| matches!(e.body,Body::Drop(s) if s.id==171 && s.meta==meta && s.count==1))
        );
    }
    let (mut w, mut life) = channel();
    for (x, b) in [(12, Sand), (13, Gravel)] {
        life.change(&mut w, [x, 110, 0], OrangeCarpet);
        life.change(&mut w, [x, 113, 0], b);
    }
    advance(&mut life, &mut w, 30);
    for (x, id) in [(12, 12), (13, 13)] {
        assert_eq!(w.get(x, 110, 0), OrangeCarpet);
        assert_eq!(w.get(x, 111, 0), Air);
        assert_eq!(drops(&life, id).len(), 1);
    }
    life.change(&mut w, [11, 109, 0], Netherrack);
    life.change(&mut w, [11, 110, 0], Fire);
    advance(&mut life, &mut w, 2000);
    assert_ne!(w.get(12, 110, 0), OrangeCarpet);
    assert!(drops(&life, 171).is_empty());
}

#[test]
fn lava_sparks_need_exposed_air_above_a_carpet() {
    let (mut w, mut life) = channel();
    life.change(&mut w, [11, 110, 0], Block::Lava);
    life.change(&mut w, [12, 110, 0], Block::LimeCarpet);
    life.change(&mut w, [12, 111, 0], Block::Stone);
    advance(&mut life, &mut w, 75);
    assert_eq!(w.get(12, 110, 0), Block::LimeCarpet);
    life.change(&mut w, [12, 111, 0], Block::Air);
    for _ in 0..1_000 {
        advance(&mut life, &mut w, 1);
        if w.get(12, 111, 0) == Block::Fire {
            return;
        }
    }
    panic!("exposed carpet never caught a spark");
}

#[test]
fn pulling_a_carpet_downward_releases_its_stack_above_the_base() {
    let (mut w, mut life) = channel();
    let lever = [12, 108, 0];
    w.set(12, 107, 0, Block::Stone);
    for (p, b) in [
        ([12, 110, 0], Block::PurpleCarpet),
        ([12, 109, 0], Block::StickyPiston),
        (lever, Block::Lever),
    ] {
        life.change(&mut w, p, b);
        life.machines.edit(&mut w, p, [0., 1., 0.], [0, -1, 0]);
    }
    assert!(life.machines.interact(&mut w, lever, life.time));
    advance(&mut life, &mut w, 3);
    assert_eq!(w.get(12, 111, 0), Block::PurpleCarpet);
    assert!(life.machines.interact(&mut w, lever, life.time));
    advance(&mut life, &mut w, 3);
    assert_eq!(w.get(12, 111, 0), Block::Air);
    assert_eq!(w.get(12, 110, 0), Block::Air);
    assert_eq!(drops(&life, 171).len(), 1);
    assert!(life.entities.iter().any(|e| matches!(
        e.body,
        Body::Drop(Stack {
            id: 171,
            meta: 10,
            count: 1
        })
    )));
}

#[test]
fn a_pushed_carpet_releases_only_after_crossing_a_gap() {
    use Block::*;
    for floor in [Air, Stone] {
        let (mut w, mut life) = channel();
        w.set(13, 109, 0, floor);
        let lever = [10, 110, 0];
        for (p, b) in [
            ([12, 110, 0], MagentaCarpet),
            ([11, 110, 0], StickyPiston),
            (lever, Lever),
        ] {
            life.change(&mut w, p, b);
            life.machines.edit(&mut w, p, [1., 0., 0.], [0, -1, 0]);
        }
        assert!(life.machines.interact(&mut w, lever, life.time));
        advance(&mut life, &mut w, 3);
        let moved = if floor == Air { Air } else { MagentaCarpet };
        assert_eq!(w.get(13, 110, 0), moved);
        assert!(life.machines.interact(&mut w, lever, life.time));
        advance(&mut life, &mut w, 3);
        assert_eq!(w.get(12, 110, 0), moved);
        assert_eq!(drops(&life, 171).len(), usize::from(floor == Air));
    }
}

#[test]
fn two_dispenser_pulses_harvest_a_cross_chunk_field_and_recover_the_source() {
    let (mut w, mut life) = channel();
    let device = [11, 110, 0];
    let button = [10, 110, 0];
    for (p, b) in [(device, Block::Dispenser), (button, Block::StoneButton)] {
        life.change(&mut w, p, b);
        life.machines.edit(&mut w, p, [1., 0., 0.], [0, -1, 0]);
    }
    let mut farmer = Explorer::default();
    farmer.pack.items.belt[0] = Some(Stack::one(326));
    let aim = Aim {
        feet: [11.5, 111., 2.5],
        direction: [0., -0.5, -0.866],
        slot: 0,
        hit: Some((device, [11, 110, 1])),
        can_place: true,
    };
    life.act(&mut w, &mut farmer, aim, false, Some(Command::Use));
    assert!(farmer.pack.items.belt[0].is_none());
    for x in 13..=19 {
        w.set(x, 109, 0, Block::Farmland);
        assert!(life.environment.plant(&mut w, 0, [x, 110, 0], Block::Wheat));
        if x % 2 == 1 {
            for _ in 0..4 {
                assert!(life.environment.fertilize(&mut w, [x, 110, 0]));
                if w.get(x, 110, 0) == Block::Wheat {
                    break;
                }
            }
            assert_eq!(w.get(x, 110, 0), Block::Wheat);
        }
    }
    assert!(life.machines.interact(&mut w, button, 0));
    advance(&mut life, &mut w, 4);
    assert_eq!(w.get(12, 110, 0), Block::Air);
    advance(&mut life, &mut w, 1);
    assert_eq!(w.get(12, 110, 0), Block::Water);
    advance(&mut life, &mut w, 37);
    for x in 13..=19 {
        assert_eq!(w.get(x, 109, 0), Block::Farmland);
        assert_eq!(w.get(x, 110, 0), Block::water((x - 12) as u8));
    }
    // The seven plants yield 2+1+3+1+3+1+2 seeds for this seed and
    // schedule. Moving piles can combine before the last plant washes out.
    let harvest = |life: &Life, id| {
        life.entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(s) if s.id == id => Some(usize::from(s.count)),
                _ => None,
            })
            .sum::<usize>()
    };
    assert_eq!((harvest(&life, 295), harvest(&life, 296)), (13, 4));
    // Pause with the current still carrying the earliest drops. Rejoin with
    // the saved velocities, growth states, and empty bucket in the dispenser.
    let mut bytes = vec![];
    w.snapshot().write_to(&mut bytes).unwrap();
    let mut w = World::from_bytes(&bytes).unwrap();
    let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    advance(&mut life, &mut w, 150);
    for id in [295, 296] {
        for pos in drops(&life, id) {
            assert!((19.8..20.).contains(&pos[0]), "drop {id} stuck at {pos:?}");
        }
    }
    assert!(life.machines.interact(&mut w, button, life.time));
    advance(&mut life, &mut w, 100);
    assert!((12..=19).all(|x| w.get(x, 110, 0) == Block::Air));
    assert_eq!((harvest(&life, 295), harvest(&life, 296)), (13, 4));
    assert_eq!((drops(&life, 295).len(), drops(&life, 296).len()), (1, 1));
    assert!(drops(&life, 325).is_empty() && drops(&life, 326).is_empty());
    assert!(life.machines.interact(&mut w, button, life.time));
    advance(&mut life, &mut w, 5);
    assert_eq!(w.get(12, 110, 0), Block::Water);
}

#[test]
fn a_loose_stack_floats_in_a_still_pool_and_a_falling_block_settles_at_the_bottom() {
    let (mut w, mut life) = channel();
    for x in 12..=19 {
        for y in 110..=111 {
            for z in [-1, 1] {
                w.set(x, y, z, Block::Stone);
            }
            w.set(x, y, 0, Block::Water);
        }
    }
    for x in [11, 20] {
        w.set(x, 111, 0, Block::Stone);
    }
    life.drop_stack([15.5, 112., 0.5], Stack::one(4));
    life.change(&mut w, [17, 112, 0], Block::Gravel);
    advance(&mut life, &mut w, 60);
    let stacks = drops(&life, 4);
    assert_eq!(stacks.len(), 1);
    let [x, y, z] = stacks[0];
    assert_eq!((x, z), (15.5, 0.5));
    // Still water floats the stack near the waterline, not on the floor.
    assert!((111.6..=112.1).contains(&y));
    assert_eq!(w.get(17, 110, 0), Block::Gravel);
    assert!(drops(&life, 13).is_empty());
}

#[test]
fn the_last_shallow_cell_pushes_an_item_onto_dry_ground_but_no_farther() {
    // Java 26.4. With the first release, the trailing edge of the box is
    // still wet after its center crosses x=20 and it picks up another push.
    for (release, stop) in [(19.2, 20.50153), (19.3, 20.40510)] {
        let (mut w, mut life) = channel();
        w.set(20, 110, 0, Block::Air);
        life.change(&mut w, [12, 110, 0], Block::Water);
        advance(&mut life, &mut w, 60);
        assert_eq!(w.get(19, 110, 0), Block::WaterFlow7);
        assert_eq!(w.get(20, 110, 0), Block::Air);
        life.drop_stack([release, 110., 0.5], Stack::one(1));
        life.drop_stack([20.5, 110., 0.5], Stack::one(3));
        advance(&mut life, &mut w, 60);
        let x = drops(&life, 1)[0][0];
        assert!((x - stop).abs() < 0.001, "release={release} x={x}");
        assert_eq!(drops(&life, 3), [[20.5, 110., 0.5]]);
    }
}

#[test]
fn torch_and_wire_wash_off_once_but_a_sign_holds_the_water_back() {
    let (mut w, mut life) = channel();
    w.set(13, 110, 0, Block::Torch);
    w.set(14, 110, 0, Block::RedstoneWire);
    w.set(15, 110, 0, Block::StandingSign);
    life.machines
        .edit(&mut w, [14, 110, 0], [1., 0., 0.], [0, -1, 0]);
    life.change(&mut w, [12, 110, 0], Block::Water);
    advance(&mut life, &mut w, 100);
    assert_eq!(w.get(14, 110, 0), Block::WaterFlow2);
    assert_eq!(w.get(15, 110, 0), Block::StandingSign);
    assert_eq!(w.get(16, 110, 0), Block::Air);
    assert_eq!(drops(&life, 50).len(), 1);
    assert_eq!(drops(&life, 331).len(), 1);
}

#[test]
fn a_second_flood_cannot_harvest_a_torch_powered_wire_or_wheat_again() {
    use Block::*;
    for fragile in [Torch, RedstoneWire, Wheat] {
        let (mut w, mut life) = channel();
        if fragile == Wheat {
            w.set(15, 109, 0, Farmland);
        }
        w.set(15, 110, 0, fragile);
        if fragile == RedstoneWire {
            // The wire bridges the two solid walls of the channel.
            for (z, material) in [(-1, RedstoneBlock), (0, RedstoneWire), (1, RedstoneLamp)] {
                w.set(15, 110, z, material);
                life.machines
                    .edit(&mut w, [15, 110, z], [1., 0., 0.], [0, -1, 0]);
            }
            advance(&mut life, &mut w, 2);
            assert_eq!(w.get(15, 110, 1), LitRedstoneLamp);
        }
        let mut previous = None;
        for _ in 0..2 {
            assert!(life.change(&mut w, [12, 110, 0], Water));
            advance(&mut life, &mut w, 60);
            assert_eq!(w.get(15, 110, 0), WaterFlow3);
            if fragile == RedstoneWire {
                assert_eq!(w.get(15, 110, 1), RedstoneLamp);
                assert_eq!(life.machines.signal([15, 110, 0]), 0);
            }
            assert!(life.change(&mut w, [12, 110, 0], Air));
            advance(&mut life, &mut w, 60);
            assert!((12..=19).all(|x| w.get(x, 110, 0) == Air));
            let harvest = [50, 331, 295, 296].map(|id| {
                life.entities
                    .iter()
                    .filter_map(|e| match e.body {
                        Body::Drop(s) if s.id == id => Some(usize::from(s.count)),
                        _ => None,
                    })
                    .sum::<usize>()
            });
            match fragile {
                Torch => assert_eq!(harvest, [1, 0, 0, 0]),
                RedstoneWire => assert_eq!(harvest, [0, 1, 0, 0]),
                Wheat => assert!(matches!(harvest, [0, 0, 1..=4, 1])),
                _ => unreachable!(),
            }
            if let Some(first) = previous.replace(harvest) {
                assert_eq!(harvest, first);
            }
        }
    }
}

#[test]
fn a_step_renews_the_range_and_carries_the_harvest_onto_a_second_terrace() {
    let (mut w, mut life) = channel();
    for x in 19..=27 {
        for z in -1..=1 {
            w.set(x, 108, z, Block::Stone);
            w.set(
                x,
                109,
                z,
                if z == 0 && x < 27 {
                    Block::Air
                } else {
                    Block::Stone
                },
            );
            w.set(x, 110, z, Block::Air);
        }
    }
    life.change(&mut w, [12, 110, 0], Block::Water);
    advance(&mut life, &mut w, 100);
    assert_eq!(w.get(19, 110, 0), Block::WaterFlow7);
    assert_eq!(w.get(19, 109, 0), Block::FallingWater);
    for x in 20..=26 {
        assert_eq!(w.get(x, 110, 0), Block::Air);
        assert_eq!(w.get(x, 109, 0), Block::water((x - 19) as u8));
    }
    life.drop_stack([12.5, 112., 0.5], Stack::one(338));
    advance(&mut life, &mut w, 290);
    let [x, y, _] = drops(&life, 338)[0];
    assert!(x > 26.75 && y == 109., "stuck on the step at {x} {y}");
    life.change(&mut w, [12, 110, 0], Block::Air);
    advance(&mut life, &mut w, 160);
    for x in 12..=26 {
        for y in 109..=110 {
            assert!(!w.get(x, y, 0).is_water(), "still wet at {x} {y}");
        }
    }
}

#[test]
fn water_chooses_the_closest_open_drop_and_splits_on_a_tie() {
    for (left, right, expected) in [
        (2, 4, [true, false]),
        (4, 2, [false, true]),
        (3, 3, [true, true]),
        (5, 6, [true, false]),
        (6, 7, [true, true]),
    ] {
        let (mut w, mut life) = channel();
        for x in 7..=23 {
            for z in -1..=1 {
                w.set(x, 108, z, Block::Stone);
                w.set(
                    x,
                    109,
                    z,
                    if z == 0 && (x == 15 - left || x == 15 + right) {
                        Block::Air
                    } else {
                        Block::Stone
                    },
                );
                w.set(x, 110, z, if z == 0 { Block::Air } else { Block::Stone });
            }
        }
        life.change(&mut w, [15, 110, 0], Block::Water);
        advance(&mut life, &mut w, 5);
        let wet = [14, 16].map(|x| w.get(x, 110, 0).is_water());
        assert_eq!(wet, expected, "left {left}, right {right}");
    }
}

#[test]
fn only_traversable_paths_count_toward_the_nearest_drop() {
    let (mut w, mut life) = channel();
    w.set(14, 109, 0, Block::Air);
    w.set(14, 110, 0, Block::StandingSign);
    w.set(18, 109, 0, Block::Air);
    w.set(18, 108, 0, Block::Stone);
    life.change(&mut w, [15, 110, 0], Block::Water);
    advance(&mut life, &mut w, 25);
    assert_eq!(w.get(18, 109, 0), Block::FallingWater);
    assert_eq!(w.get(14, 110, 0), Block::StandingSign);
    assert_eq!(w.get(14, 109, 0), Block::Air);
}

#[test]
fn a_sticky_piston_harvests_a_cane_tip_into_a_stream_and_the_root_regrows() {
    let (mut w, mut life) = channel();
    let piston = [15, 112, -2];
    let button = [15, 112, -3];
    life.change(&mut w, [12, 110, 0], Block::Water);
    advance(&mut life, &mut w, 45);
    for (p, b) in [
        ([15, 110, -1], Block::Grass),
        ([15, 111, -1], Block::SugarCane),
        ([15, 112, -1], Block::SugarCane),
        ([15, 111, -3], Block::Stone),
        (piston, Block::StickyPiston),
        (button, Block::StoneButton),
    ] {
        life.change(&mut w, p, b);
        life.machines.edit(&mut w, p, [0., 0., 1.], [0, -1, 0]);
    }
    assert!(life.machines.interact(&mut w, button, life.time));
    advance(&mut life, &mut w, 5);
    assert_eq!(w.get(15, 112, -1), Block::PistonHeadSouth);
    assert_eq!(w.get(15, 112, 0), Block::Air);
    assert_eq!(drops(&life, 338).len(), 1);
    advance(&mut life, &mut w, 110);
    assert_eq!(w.get(15, 112, -1), Block::Air);
    assert_eq!(w.get(15, 111, -1), Block::SugarCane);
    assert!((19.75..20.).contains(&drops(&life, 338)[0][0]));
    for t in life.time + 1..=100_000 {
        life.environment.tick_phase(&mut w, t, 6000, &[NEAR]);
    }
    assert_eq!(w.get(15, 112, -1), Block::SugarCane);
    assert_eq!(w.get(15, 113, -1), Block::SugarCane);
    assert_eq!(w.get(15, 114, -1), Block::Air);
}

#[test]
fn a_piston_can_cut_off_irrigation_without_pulling_water_on_retraction() {
    let (mut w, mut life) = channel();
    let lever = [10, 110, 0];
    for (p, b) in [
        ([12, 110, 0], Block::Water),
        ([12, 110, 1], Block::Dirt),
        ([12, 111, 1], Block::SugarCane),
        ([11, 110, 0], Block::StickyPiston),
        (lever, Block::Lever),
    ] {
        life.change(&mut w, p, b);
        life.machines.edit(&mut w, p, [1., 0., 0.], [0, -1, 0]);
    }
    assert!(life.machines.interact(&mut w, lever, life.time));
    advance(&mut life, &mut w, 8);
    assert_eq!(w.get(12, 110, 0), Block::PistonHeadEast);
    assert_eq!(w.get(12, 111, 1), Block::Air);
    assert_eq!(drops(&life, 338).len(), 1);
    life.change(&mut w, [13, 110, 0], Block::Water);
    assert!(life.machines.interact(&mut w, lever, life.time));
    advance(&mut life, &mut w, 3);
    assert_eq!(w.get(13, 110, 0), Block::Water);
    assert_eq!(w.get(12, 110, 0), Block::Air);
}

#[test]
fn a_cactus_tip_grows_into_a_fence_and_falls_into_the_collection_channel() {
    let (mut w, mut life) = channel();
    life.change(&mut w, [12, 110, 0], Block::Water);
    advance(&mut life, &mut w, 45);
    life.change(&mut w, [15, 110, 1], Block::Sand);
    life.change(&mut w, [15, 111, 1], Block::Cactus);
    life.change(&mut w, [15, 112, 2], Block::Fence);
    // Wait for an actual random selection to finish the new segment.
    while life.time < 100_000 && w.get(15, 112, 1) == Block::Air {
        life.time += 1;
        life.environment
            .tick_phase(&mut w, life.time, 6000, &[NEAR]);
    }
    assert_eq!(w.get(15, 112, 1), Block::Cactus);
    advance(&mut life, &mut w, 125);
    assert_eq!(w.get(15, 111, 1), Block::Cactus);
    assert_eq!(w.get(15, 112, 1), Block::Air);
    assert_eq!(w.get(15, 112, 2), Block::Fence);
    let collected = drops(&life, 81);
    assert_eq!(collected.len(), 1);
    let [x, y, z] = collected[0];
    assert!(
        x > 19.75 && y == 110. && (0.0..1.0).contains(&z),
        "missed channel at {x} {y} {z}"
    );
}

#[test]
fn every_bed_bridges_one_sign_but_only_ice_carries_a_drop_across_two() {
    // Java 26.4 at 20 Hz, released from rest on a fully settled stream.
    // The old stone control expected x < 20.3, but the drop reaches
    // x=20.398 on turn 25 and enters the next source two turns later.
    // Keep the material contrast with a longer gap and an open exit.
    for (bed, wall_tick) in [
        (Block::Stone, [None, Some(48), None]),
        (Block::PackedIceBricks, [None, Some(48), None]),
        (Block::Ice, [Some(58), Some(42), Some(43)]),
        (Block::PackedIce, [Some(58), Some(42), Some(43)]),
        (Block::BlueIce, [Some(52), Some(42), Some(43)]),
    ] {
        for (gap, expected_wall) in wall_tick.into_iter().enumerate() {
            let gap = gap as i32;
            let (mut w, mut life) = channel();
            for x in 12..=29 {
                w.set(x, 109, 0, bed);
                for z in -1..=1 {
                    let block = if z == 0 && x < 29 {
                        Block::Air
                    } else {
                        Block::Stone
                    };
                    w.set(x, 110, z, block);
                }
            }
            for x in 20..20 + gap {
                w.set(x, 110, 0, Block::StandingSign);
            }
            life.change(&mut w, [12, 110, 0], Block::Water);
            if gap > 0 {
                life.change(&mut w, [20 + gap, 110, 0], Block::Water);
            }
            advance(&mut life, &mut w, 70);
            assert_eq!(w.get(19, 110, 0), Block::WaterFlow7);
            if gap > 0 {
                assert!((20..20 + gap).all(|x| w.get(x, 110, 0) == Block::StandingSign));
                assert_eq!(w.get(20 + gap, 110, 0), Block::Water);
            } else {
                assert!((20..29).all(|x| w.get(x, 110, 0) == Block::Air));
            }
            life.drop_stack([13.5, 110., 0.5], Stack::one(3));
            let mut arrival = None;
            let mut entered = None;
            for tick in 1..=170 {
                advance(&mut life, &mut w, 1);
                let [x, y, _] = drops(&life, 3)[0];
                if tick == 25 {
                    assert!((x - 20.39781).abs() < 0.001, "{bed:?} gap={gap} x={x}");
                    assert!((y - 110.01855).abs() < 0.001, "{bed:?} gap={gap} y={y}");
                }
                if gap > 0 && entered.is_none() && x >= (20 + gap) as f32 {
                    assert!(w.loaded_medium([x, y, 0.5]).is_water());
                    entered = Some(tick);
                }
                if x == 28.875 {
                    arrival.get_or_insert(tick);
                }
            }
            let expected_entry = match gap {
                1 => Some(27),
                2 if expected_wall.is_some() => Some(29),
                _ => None,
            };
            assert_eq!(entered, expected_entry, "{bed:?} gap={gap}");
            assert_eq!(arrival, expected_wall, "{bed:?} gap={gap}");
            let x = drops(&life, 3)[0][0];
            let expected = if expected_wall.is_some() {
                28.875
            } else {
                21.51281
            };
            assert!((x - expected).abs() < 0.001, "{bed:?} gap={gap} x={x}");
        }
    }
}

#[test]
fn a_stream_lifts_a_drop_over_the_farmland_lip_but_cannot_cross_a_wall() {
    for direction in [-1, 1] {
        let (mut w, mut life) = channel();
        let (source, end) = if direction > 0 { (12, 19) } else { (19, 12) };
        w.set(15, 109, 0, Block::Farmland);
        life.change(&mut w, [source, 110, 0], Block::Water);
        advance(&mut life, &mut w, 50);
        life.drop_stack([15.5, 110.2, 0.5], Stack::one(296));
        advance(&mut life, &mut w, 130);
        let [x, y, _] = drops(&life, 296)[0];
        assert_eq!(x, end as f32 + 0.5 + direction as f32 * 0.375);
        assert_eq!(y, 110.);
    }
}

#[test]
fn renewable_water_requires_two_sources_and_support() {
    for (floor, expected) in [
        (Block::Stone, true),
        (Block::Water, true),
        (Block::Air, false),
    ] {
        let (mut w, mut life) = channel();
        w.set(13, 109, 0, floor);
        life.change(&mut w, [12, 110, 0], Block::Water);
        advance(&mut life, &mut w, 5);
        assert_eq!(w.get(13, 110, 0), Block::FlowingWater);
        life.change(&mut w, [14, 110, 0], Block::Water);
        advance(&mut life, &mut w, 5);
        assert_eq!(w.get(13, 110, 0) == Block::Water, expected);
    }
}

#[test]
fn a_lava_source_and_a_stream_cool_differently_from_an_overhead_pour() {
    for (lava, product) in [
        (Block::Lava, Block::Obsidian),
        (Block::FlowingLava, Block::Cobblestone),
    ] {
        let (mut w, mut life) = channel();
        life.change(&mut w, [12, 110, 0], Block::Water);
        life.change(&mut w, [13, 110, 0], lava);
        advance(&mut life, &mut w, 36);
        assert_eq!(w.get(12, 110, 0), Block::Water);
        assert_eq!(w.get(13, 110, 0), product);
    }
    for water in [Block::Water, Block::WaterFlow6] {
        let (mut w, mut life) = channel();
        // Keep the stream fed until the lava attempts its downward step.
        // The measured Overworld contact is tick 30, after five water waves.
        if water != Block::Water {
            life.change(&mut w, [13, 110, 0], Block::Water);
        }
        life.change(&mut w, [12, 110, 0], water);
        life.change(&mut w, [12, 111, 0], Block::Lava);
        advance(&mut life, &mut w, 29);
        assert!(w.get(12, 110, 0).is_water());
        advance(&mut life, &mut w, 1);
        assert_eq!(w.get(12, 110, 0), Block::Stone);
        assert_eq!(w.get(12, 111, 0), Block::Lava);
    }
}

#[test]
fn cutting_the_supply_never_refills_the_intake_or_rewets_the_field() {
    let (mut w, mut life) = channel();
    life.change(&mut w, [12, 110, 0], Block::Water);
    advance(&mut life, &mut w, 55);
    assert_eq!(w.get(19, 110, 0), Block::WaterFlow7);
    life.change(&mut w, [12, 110, 0], Block::Air);
    let mut dry = [false; 8];
    dry[0] = true;
    for _ in 0..60 {
        advance(&mut life, &mut w, 1);
        for (i, was_dry) in dry.iter_mut().enumerate() {
            let b = w.get(12 + i as i32, 110, 0);
            if *was_dry {
                assert_eq!(b, Block::Air, "rewet cell {i} at tick {}", life.time);
            }
            *was_dry = b == Block::Air;
        }
    }
    assert!(dry.into_iter().all(|b| b));
}

#[test]
fn a_live_branch_replaces_the_cut_supply_across_the_center_of_the_channel() {
    let (mut w, mut life) = channel();
    for x in [12, 19] {
        life.change(&mut w, [x, 110, 0], Block::Water);
    }
    advance(&mut life, &mut w, 55);
    assert_eq!(w.get(13, 110, 0), Block::FlowingWater);
    life.change(&mut w, [12, 110, 0], Block::Air);
    advance(&mut life, &mut w, 60);
    for x in 12..=19 {
        assert_eq!(w.get(x, 110, 0), Block::water((19 - x) as u8));
    }
}

#[test]
fn supported_cane_holds_back_a_flood_and_drops_once_when_its_own_ditch_drains() {
    let (mut w, mut life) = channel();
    for (p, b) in [
        ([15, 109, 0], Block::Dirt),
        ([15, 109, -1], Block::Water),
        ([15, 108, -1], Block::Stone),
        ([15, 109, -2], Block::Stone),
        ([15, 110, 0], Block::SugarCane),
        ([12, 110, 0], Block::Water),
    ] {
        life.change(&mut w, p, b);
    }
    advance(&mut life, &mut w, 50);
    assert_eq!(w.get(15, 110, 0), Block::SugarCane);
    assert_eq!(w.get(16, 110, 0), Block::Air);
    assert!(drops(&life, 338).is_empty());
    life.change(&mut w, [15, 109, -1], Block::Air);
    advance(&mut life, &mut w, 110);
    assert_eq!(w.get(15, 110, 0), Block::WaterFlow3);
    assert_eq!(drops(&life, 338).len(), 1);
    assert!(drops(&life, 338)[0][0] > 19.75);
}

#[test]
fn failed_bucket_pulses_eject_the_original_item_and_breaking_never_pours_it() {
    // Empty buckets cannot collect a stream. Solid targets bar a pour.
    for (bucket, target) in [
        (325, Block::WaterFlow7),
        (326, Block::Stone),
        (327, Block::Stone),
    ] {
        let (mut w, mut life) = channel();
        let device = [11, 110, 0];
        let button = [10, 110, 0];
        for (p, b) in [(device, Block::Dispenser), (button, Block::StoneButton)] {
            life.change(&mut w, p, b);
            life.machines.edit(&mut w, p, [1., 0., 0.], [0, -1, 0]);
        }
        assert!(life.machines.load_dispenser(&mut w, device, bucket, 0, 1));
        assert!(life.machines.interact(&mut w, button, 0));
        advance(&mut life, &mut w, 4);
        w.set(12, 110, 0, target);
        advance(&mut life, &mut w, 1);
        assert_eq!(w.get(12, 110, 0), target);
        let items = drops(&life, bucket);
        assert_eq!(items.len(), 1);
        let [x, y, z] = items[0].map(|v| v.floor() as i32);
        assert!(
            !w.get(x, y, z).is_solid(),
            "bucket clipped into wall at {items:?}"
        );
        assert!(life.machines.load_dispenser(&mut w, device, 326, 0, 1));
        life.change(&mut w, device, Block::Air);
        life.machines.edit(&mut w, device, [1., 0., 0.], [0, -1, 0]);
        advance(&mut life, &mut w, 1);
        assert_eq!(drops(&life, 326).len(), 1 + usize::from(bucket == 326));
        assert_eq!(w.get(11, 110, 0), Block::Air);
    }
}

#[test]
fn nether_dispenser_keeps_an_empty_bucket_without_creating_water() {
    let mut w = World::with_generator(64, Generator::Nether);
    let mut life = Life::default();
    let device = [11, 110, 0];
    let button = [10, 110, 0];
    for x in 9..=13 {
        for y in 110..=112 {
            w.set(x, y, 0, Block::Air);
        }
        w.set(x, 109, 0, Block::Stone);
    }
    for (p, b) in [(device, Block::Dispenser), (button, Block::StoneButton)] {
        life.change(&mut w, p, b);
        life.machines.edit(&mut w, p, [1., 0., 0.], [0, -1, 0]);
    }
    assert!(life.machines.load_dispenser(&mut w, device, 326, 0, 1));
    assert!(life.machines.interact(&mut w, button, 0));
    advance(&mut life, &mut w, 6);
    assert_eq!(w.get(12, 110, 0), Block::Air);
    assert!(drops(&life, 325).is_empty());
    life.change(&mut w, device, Block::Air);
    life.machines.edit(&mut w, device, [1., 0., 0.], [0, -1, 0]);
    advance(&mut life, &mut w, 1);
    assert_eq!(drops(&life, 325).len(), 1);
    assert!(drops(&life, 326).is_empty());
}

#[test]
fn flooding_breaks_stems_and_preserves_the_fruit_beside_the_row() {
    let (mut w, mut life) = channel();
    // Mature stems can yield no seeds. At this phase both rows give a stack.
    life.time = 1;
    for (x, stem, fruit) in [
        (14, Block::MelonStem, Block::Melon),
        (15, Block::PumpkinStem, Block::Pumpkin),
    ] {
        w.set(x, 109, 0, Block::Farmland);
        w.set(x, 110, -1, fruit);
        assert!(life.environment.plant(&mut w, 0, [x, 110, 0], stem));
        for _ in 0..4 {
            assert!(life.environment.fertilize(&mut w, [x, 110, 0]));
            if w.get(x, 110, 0) == stem.attached_stem(0) {
                break;
            }
        }
        assert_eq!(w.get(x, 110, 0), stem.attached_stem(0));
    }
    life.change(&mut w, [12, 110, 0], Block::Water);
    advance(&mut life, &mut w, 190);
    for (x, seed, fruit) in [(14, 362, Block::Melon), (15, 361, Block::Pumpkin)] {
        assert!(w.get(x, 110, 0).is_water());
        assert_eq!(w.get(x, 110, -1), fruit);
        assert_eq!(drops(&life, seed).len(), 1);
        assert!(drops(&life, seed)[0][0] > 19.75);
    }
    life.change(&mut w, [12, 110, 0], Block::Air);
    advance(&mut life, &mut w, 110);
    assert!(!life.environment.fertilize(&mut w, [14, 110, 0]));
    assert!(!life.environment.fertilize(&mut w, [15, 110, 0]));
}

#[test]
fn a_short_pulse_survives_a_reload_and_retriggering_during_the_delay_is_ignored() {
    let (mut w, mut life) = channel();
    let lever = [10, 110, 0];
    let device = [11, 110, 0];
    for (p, b) in [(lever, Block::Lever), (device, Block::Dispenser)] {
        life.change(&mut w, p, b);
        life.machines.edit(&mut w, p, [1., 0., 0.], [0, -1, 0]);
    }
    assert!(life.machines.load_dispenser(&mut w, device, 326, 0, 1));
    for _ in 0..4 {
        assert!(life.machines.interact(&mut w, lever, life.time));
        advance(&mut life, &mut w, 1);
    }
    assert_eq!(w.get(12, 110, 0), Block::Air);
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    let mut w = World::from_bytes(&bytes).unwrap();
    let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    assert_eq!(w.get(11, 110, 0).device_front(), Some([1, 0, 0]));
    advance(&mut life, &mut w, 1);
    assert_eq!(w.get(12, 110, 0), Block::Water);
    advance(&mut life, &mut w, 10);
    assert_eq!(w.get(12, 110, 0), Block::Water);
    assert!(life.machines.interact(&mut w, lever, life.time));
    advance(&mut life, &mut w, 5);
    assert_eq!(w.get(12, 110, 0), Block::Air);
}

#[test]
fn a_moving_harvest_keeps_its_despawn_clock() {
    let (mut w, mut life) = channel();
    life.drop_stack([14.5, 110., 0.5], Stack::one(338));
    advance(&mut life, &mut w, 5980);
    life.change(&mut w, [12, 110, 0], Block::Water);
    advance(&mut life, &mut w, 19);
    assert!(drops(&life, 338)[0][0] > 14.5);
    advance(&mut life, &mut w, 1);
    assert!(drops(&life, 338).is_empty());
}

// Exercise the field guide using a real placement ray for every action.
// Only the empty trough, supplies and player's position are fixtures.
#[test]
fn a_survival_player_can_build_pulse_collect_and_replant_the_guide_row() {
    let (mut w, mut life) = channel();
    let mut farmer = Explorer::default();
    w.set(9, 109, 0, Block::Stone);
    w.set(11, 110, 0, Block::Air);
    for x in 13..=19 {
        w.set(x, 109, 0, Block::Dirt);
    }
    for (slot, id, count, meta) in [
        (0, 23, 1, 0),
        (1, 77, 1, 0),
        (2, 326, 1, 0),
        (3, 290, 1, 0),
        (4, 295, 7, 0),
        (5, 351, 28, 15),
    ] {
        farmer.pack.items.belt[slot] = Some(Stack { id, count, meta });
    }
    let behind = [9.5, 110., 0.5];
    use_at(&mut w, &mut life, &mut farmer, behind, [11.5, 110., 0.5], 0);
    assert_eq!(w.get(11, 110, 0).device_front(), Some([1, 0, 0]));
    use_at(&mut w, &mut life, &mut farmer, behind, [10.5, 110., 0.5], 1);
    assert_eq!(w.get(10, 110, 0), Block::StoneButton);
    use_at(
        &mut w,
        &mut life,
        &mut farmer,
        [11.5, 111., 1.5],
        [11.5, 110.5, 0.5],
        2,
    );
    assert!(farmer.pack.items.belt[2].is_none());
    for x in 13..=19 {
        let center = x as f32 + 0.5;
        let bank = [center, 111., 1.5];
        use_at(&mut w, &mut life, &mut farmer, bank, [center, 110., 0.5], 3);
        assert_eq!(w.get(x, 109, 0), Block::Farmland);
        use_at(
            &mut w,
            &mut life,
            &mut farmer,
            bank,
            [center, 109.9375, 0.5],
            4,
        );
        assert_eq!(w.get(x, 110, 0), Block::Wheat0);
        for _ in 0..4 {
            use_at(
                &mut w,
                &mut life,
                &mut farmer,
                bank,
                [center, 110.04, 0.5],
                5,
            );
            if w.get(x, 110, 0) == Block::Wheat {
                break;
            }
        }
        assert_eq!(w.get(x, 110, 0), Block::Wheat);
    }
    let button = [10.5, 110.06, 0.5];
    use_at(&mut w, &mut life, &mut farmer, behind, button, 6);
    advance(&mut life, &mut w, 200);
    assert_eq!(w.get(19, 110, 0), Block::WaterFlow7);
    use_at(&mut w, &mut life, &mut farmer, behind, button, 6);
    advance(&mut life, &mut w, 100);
    assert!((12..=19).all(|x| w.get(x, 110, 0) == Block::Air));
    let seeds: u8 = life
        .entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) if s.id == 295 => Some(s.count),
            _ => None,
        })
        .sum();
    assert!((7..=28).contains(&seeds));
    life.tick_actor(&mut w, &mut farmer, [19.5, 109.9375, 0.5], false);
    for (id, count) in [(295, seeds), (296, 7)] {
        assert!(
            farmer
                .pack
                .items
                .belt
                .iter()
                .flatten()
                .any(|s| s.id == id && s.count == count)
        );
        assert!(drops(&life, id).is_empty());
    }
    let slot = farmer
        .pack
        .items
        .belt
        .iter()
        .position(|s| s.is_some_and(|s| s.id == 295))
        .unwrap();
    use_at(
        &mut w,
        &mut life,
        &mut farmer,
        [19.5, 111., 1.5],
        [19.5, 109.9375, 0.5],
        slot,
    );
    assert_eq!(w.get(19, 110, 0), Block::Wheat0);
}

#[test]
fn waterlogged_slab_sources_follow_only_open_faces_and_drain_after_reload() {
    use Block::*;
    for dry in [BirchSlab, UpperNetherBrickSlab] {
        let (mut w, mut l) = channel();
        let mut a = Explorer::default();
        let p = [12, 110, 0];
        let wet = dry.with_waterlogged(true);
        w.set(12, 110, 0, dry);
        w.set(12, 109, 0, Air);
        w.set(12, 108, 0, Stone);
        let feet = [12.5, 111., 1.5];
        a.pack.items.belt[0] = Some(Stack::one(326));
        use_at(&mut w, &mut l, &mut a, feet, [12.5, 110.5, 0.5], 0);
        assert_eq!(w.get(12, 110, 0), wet);
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(325)));
        let mut bytes = Vec::new();
        w.snapshot().write_to(&mut bytes).unwrap();
        let mut w = World::from_bytes(&bytes).unwrap();
        let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        for (height, top) in [(0.25, false), (0.75, true)] {
            let sample = [12.5, 110. + height, 0.5];
            let water = top == dry.is_lower_slab();
            assert_eq!(w.medium(sample).is_water(), water, "{wet:?} {sample:?}");
            let body =
                rustcraft_voxel::player::body_contact(sample, 0.1, 0.1, |[x, y, z]| w.get(x, y, z));
            assert_eq!(body.water, water);
        }
        advance(&mut l, &mut w, 5);
        if dry.is_lower_slab() {
            assert_eq!(w.get(12, 109, 0), Air);
            assert_eq!(w.get(13, 110, 0), FlowingWater);
        } else {
            assert_eq!(w.get(12, 109, 0), FallingWater);
            assert_eq!(w.get(13, 110, 0), Air);
        }
        use_at(&mut w, &mut l, &mut a, feet, [12.5, 110.5, 0.5], 0);
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(326)));
        assert_eq!(w.get(p[0], p[1], p[2]), dry);
        advance(&mut l, &mut w, 100);
        assert_eq!(w.get(12, 109, 0), Air);
        assert_eq!(w.get(13, 110, 0), Air);
    }
}

#[test]
fn falling_sand_breaks_on_lower_slabs_and_lands_on_upper_or_double_slabs() {
    use Block::*;
    for base in [NetherBrickSlab, UpperBirchSlab, DoubleMossyStoneBrickSlab] {
        let (mut w, mut l) = channel();
        l.change(&mut w, [12, 110, 0], base);
        l.change(&mut w, [12, 113, 0], Sand);
        advance(&mut l, &mut w, 30);
        assert_eq!(w.get(12, 110, 0), base);
        assert_eq!(
            w.get(12, 111, 0),
            if base.is_lower_slab() { Air } else { Sand }
        );
        assert_eq!(drops(&l, 12).len(), usize::from(base.is_lower_slab()));
    }
}

#[test]
fn stair_water_uses_only_open_faces_and_resumes_when_a_corner_changes() {
    use Block::*;
    for upper in [false, true] {
        for facing in 0..4 {
            let (mut w, mut life) = channel();
            let b = OakStairs.stair().unwrap().block(facing, upper, true);
            life.change(&mut w, [12, 110, 0], b);
            advance(&mut life, &mut w, 4);
            assert_eq!(w.get(13, 110, 0), Air);
            advance(&mut life, &mut w, 6);
            assert_eq!(w.get(13, 110, 0).is_water(), facing != 1, "{b:?}");
            w.set(12, 108, 0, Stone);
            life.change(&mut w, [12, 109, 0], Air);
            advance(&mut life, &mut w, 10);
            assert_eq!(w.get(12, 109, 0).is_water(), upper, "{b:?}");
        }
    }
    let (mut w, mut life) = channel();
    life.change(&mut w, [12, 110, 1], BrickStairsEast);
    life.change(&mut w, [12, 110, 0], WetStoneStairsNorth);
    advance(&mut life, &mut w, 11);
    assert_eq!(w.get(13, 110, 0), Air);
    life.change(&mut w, [12, 110, 1], Stone);
    advance(&mut life, &mut w, 11);
    assert!(w.get(13, 110, 0).is_water());
    let mut player = Explorer::default();
    player.pack.items.belt[0] = Some(Stack::one(325));
    use_at(
        &mut w,
        &mut life,
        &mut player,
        [12.5, 111., 1.5],
        [12.5, 110.7, 0.75],
        0,
    );
    assert_eq!(w.get(12, 110, 0), StoneStairsNorth);
    assert_eq!(player.pack.items.belt[0], Some(Stack::one(326)));
    advance(&mut life, &mut w, 100);
    assert_eq!(w.get(13, 110, 0), Air);
}

#[test]
fn a_sticky_stroke_rechecks_corner_faces_and_drops_only_the_unseated_button() {
    use Block::*;
    let (mut w, mut life) = channel();
    let switch = [14, 116, 1];
    for (p, b, face) in [
        ([14, 115, 1], Stone, [0, -1, 0]),
        (switch, Lever, [0, -1, 0]),
        ([15, 116, 1], StickyPiston, [0, -1, 0]),
        ([16, 116, 1], WetBrickStairsEast, [0, -1, 0]),
        ([16, 116, 0], StoneStairsNorth, [0, -1, 0]),
        ([16, 116, -1], StoneButton, [0, 0, 1]),
        ([17, 116, 0], StoneButton, [-1, 0, 0]),
    ] {
        life.change(&mut w, p, b);
        life.machines.edit(&mut w, p, [1., 0., 0.], face);
    }
    advance(&mut life, &mut w, 1);
    assert_eq!(w.get(17, 116, 0), StoneButton);
    assert_eq!(w.get(16, 116, -1), StoneButton);
    assert!(drops(&life, 77).is_empty());
    for extended in [true, false, true, false] {
        assert!(life.machines.interact(&mut w, switch, life.time));
        advance(&mut life, &mut w, 12);
        assert_eq!(
            w.get(if extended { 17 } else { 16 }, 116, 1),
            BrickStairsEast
        );
        assert_eq!(w.get(17, 116, 0), Air);
        assert_eq!(w.get(16, 116, -1), StoneButton);
        assert_eq!(drops(&life, 77).len(), 1);
        assert!(drops(&life, 108).is_empty());
        assert!(life.machines.take_lost_supports().is_empty());
    }
}

#[test]
fn placing_a_dry_rail_or_coral_restarts_only_the_blocked_outlet() {
    use Block::*;
    check_placed_outlets(&[Stone, Rail, DeadTubeCoral, DeadBrainCoralFan, Torch]);
}

#[test]
fn pressure_plates_signs_ladders_and_reeds_hold_back_a_pending_wave() {
    use Block::*;
    check_placed_outlets(&[
        StonePlate,
        WoodPlate,
        SprucePressurePlate,
        PolishedBlackstonePressurePlate,
        LightWeightedPressurePlate,
        HeavyWeightedPressurePlate,
        StandingSign,
        WallSign,
        Ladder,
        SugarCane,
        Sunreed,
        MangrovePropagule,
        SmallDripleaf,
        CopperTorch,
    ]);
}

fn check_placed_outlets(blocks: &[Block]) {
    use Block::*;
    let mut arrivals = Vec::new();
    for &block in blocks {
        for reopen in [false, true] {
            let (mut w, mut life) = channel();
            let mut builder = Explorer::default();
            if block == SugarCane {
                w.set(16, 109, 0, Dirt);
                w.set(16, 109, 1, Water);
            } else if matches!(block, MangrovePropagule | SmallDripleaf) {
                w.set(16, 109, 0, Clay);
            }
            assert!(life.change(&mut w, [15, 110, 0], Water));
            advance(&mut life, &mut w, 2);
            // Both outlets have a wave due at 5. Place across the chunk
            // edge, leaving the opposite outlet undisturbed.
            let target = if matches!(block, Ladder | WallSign) {
                [16.5, 110.5, -0.1]
            } else {
                [16.5, 110., 0.5]
            };
            builder.pack.items.belt[0] = Some(rustcraft_survival::placement::pick(block).unwrap());
            use_at(
                &mut w,
                &mut life,
                &mut builder,
                [16.5, 111., 1.5],
                target,
                0,
            );
            assert_eq!(builder.pack.items.belt[0], None, "{block:?}");
            let placed = w.get(16, 110, 0);
            if block == Rail {
                assert_eq!(placed, RailNorthSouth);
            } else if matches!(block, Ladder | WallSign | StandingSign | SmallDripleaf) {
                assert_eq!(placed.launch_id(), block.launch_id(), "{block:?}");
                assert!(!placed.is_waterlogged());
            } else {
                assert_eq!(placed, block);
            }
            advance(&mut life, &mut w, 1);
            assert_eq!(w.get(16, 110, 0), placed);
            if reopen {
                assert!(life.change(&mut w, [16, 110, 0], Air));
            }
            // A torch washes away. It never obstructed the first wave.
            let due = match (block, reopen) {
                (Torch | CopperTorch, _) => Some(5),
                (_, true) => Some(8),
                (_, false) => None,
            };
            let mut first = None;
            while life.time < 9 {
                advance(&mut life, &mut w, 1);
                assert_eq!(w.get(14, 110, 0).is_water(), life.time >= 5);
                let outlet = w.get(16, 110, 0);
                if outlet.is_water() {
                    first.get_or_insert(life.time);
                } else {
                    assert_eq!(outlet, if reopen { Air } else { placed });
                }
            }
            if first != due {
                arrivals.push((block, reopen, first, due));
            }
        }
    }
    assert!(
        arrivals.is_empty(),
        "block, reopen, arrival, due {arrivals:?}"
    );
}

#[test]
fn mining_a_plate_on_the_last_tick_before_a_wave_restarts_the_delay() {
    use Block::*;
    use rustcraft_survival::placement::{pick, target};
    use rustcraft_voxel::player::Player;

    let outlet = [16, 110, 0];
    let mut failures = Vec::new();
    for (plate, tool) in [
        (StonePlate, 278),
        (LightWeightedPressurePlate, 278),
        (HeavyWeightedPressurePlate, 278),
        (PolishedBlackstonePressurePlate, 278),
        (WoodPlate, 279),
        (SprucePressurePlate, 279),
    ] {
        // A late removal leaves the plate intact across the original
        // deadline. Its ordinary refill checks the control path first.
        for first_swing in [6_u64, 3] {
            let (mut w, mut life) = channel();
            let mut actor = Explorer::default();
            let mut player = Player::in_world(&w);
            player.relocate([16.5, 111., 1.5]);
            player.slot = 0;
            let item = pick(plate).unwrap();
            let tool_stack = Stack::one(tool);
            actor.pack.items.belt[0] = Some(item);
            actor.pack.items.belt[1] = Some(tool_stack);
            assert!(life.machines.is_empty());
            // This is the only host-injected change. Both placement
            // and removal below go through the ordinary player actions.
            assert!(life.change(&mut w, [15, 110, 0], Water));
            let _ = life.take_changes();
            let removed_at = first_swing + 1;
            let due = removed_at + 5;
            let mut first = None;
            for tick in 1..=due + 1 {
                player.step(&mut w, Default::default(), false, 0.05);
                assert!(player.grounded(), "{plate:?} t{tick}");
                let _ = life.tick_players(&mut w, [(&actor, &player)]);
                assert_eq!(life.time, tick);
                assert_eq!(w.get(14, 110, 0).is_water(), tick >= 5, "{plate:?} t{tick}");
                if tick == 2 || tick == first_swing || tick == removed_at {
                    let mining = tick != 2;
                    player.slot = usize::from(mining);
                    let [x, y, z] = player.eye().to_array();
                    let (dx, dy, dz) = (16.5 - x, 110. - y, 0.5 - z);
                    player.yaw = dx.atan2(-dz);
                    player.pitch = dy.atan2(dx.hypot(dz));
                    let hand = actor.pack.items.belt[player.slot];
                    let ray = target(&mut w, &player, hand).expect("channel in reach");
                    if mining {
                        assert_eq!(ray.hit.0, outlet, "{plate:?} t{tick}");
                        assert_eq!(hand, Some(tool_stack));
                    } else {
                        assert_eq!(ray.destination, outlet);
                        assert_eq!(hand, Some(item));
                    }
                    let aim = Aim {
                        feet: player.feet,
                        direction: player.forward().into(),
                        slot: player.slot,
                        hit: Some(ray.hit),
                        can_place: ray.clear_of(&player),
                    };
                    let cmd = if mining {
                        (tick == first_swing).then_some(Command::Attack)
                    } else {
                        Some(Command::Use)
                    };
                    let action = life.act_from(&mut w, &mut actor, aim, mining, cmd, Some(&player));
                    if tick == first_swing {
                        assert_eq!(action.changed, None);
                        assert_eq!(actor.mining_cell(), Some(outlet));
                        assert!(actor.progress > 0. && actor.progress < 1.);
                    } else {
                        assert_eq!(action.changed, Some(outlet), "{plate:?} t{tick}");
                    }
                    assert_eq!(actor.pack.items.belt[0], None);
                    if tick == removed_at {
                        assert_eq!(actor.mining_cell(), None);
                        assert_eq!(actor.journal.mined.get(&plate.launch_id()), Some(&1));
                        assert_eq!(
                            actor.pack.items.belt[1],
                            Some(Stack {
                                meta: 1,
                                ..tool_stack
                            })
                        );
                        let loose: Vec<_> = life
                            .entities
                            .iter()
                            .filter_map(|e| match e.body {
                                Body::Drop(s) => Some(s),
                                _ => None,
                            })
                            .collect();
                        assert_eq!(loose, [item]);
                    }
                }
                let _ = life.take_changes();
                let seen = w.get(16, 110, 0);
                if (2..removed_at).contains(&tick) {
                    assert_eq!(seen, plate, "{plate:?} t{tick}");
                    assert!(!life.machines.is_empty());
                    assert_eq!(life.machines.signal(outlet), 0);
                } else {
                    assert!(life.machines.is_empty(), "{plate:?} t{tick}");
                    if seen.is_water() {
                        assert!(tick > removed_at);
                        first.get_or_insert(tick);
                    } else {
                        assert_eq!(seen, Air, "{plate:?} t{tick}");
                    }
                }
            }
            if first_swing == 6 {
                assert_eq!(first, Some(12), "late {plate:?}");
            } else if first != Some(due) {
                failures.push((plate, removed_at, first, due));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "mined plate, removed, arrival, due {failures:?}"
    );
}
