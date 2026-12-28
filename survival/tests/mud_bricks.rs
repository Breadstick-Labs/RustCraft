use rustcraft_survival::{
    CraftGrid, Inventory, Stack, creative, item,
    life::{Aim, Body, Explorer, Life},
    placement,
    stonecutting::choices,
};
use rustcraft_voxel::{Block, World, lighting, machines::Instrument, maps::Atlas, shape};

fn pile(id: u16, count: u8) -> Stack {
    Stack { id, count, meta: 0 }
}

#[test]
fn mud_and_wheat_make_packed_mud_in_either_order() {
    for [a, b] in [[156, 296], [296, 156]] {
        let mut grid = CraftGrid::default();
        grid.slots[0] = Some(Stack::one(a));
        grid.slots[4] = Some(Stack::one(b));
        let mut pack = Inventory::default();
        assert_eq!(grid.collect(false, &mut pack), Some(Stack::one(242)));
        assert_eq!(grid.slots, [None; 9]);
        assert_eq!(pack.belt[0], Some(Stack::one(242)));
    }
}

#[test]
fn only_matching_mud_masonry_crafts_and_cuts_into_its_own_family() {
    let mut grid = CraftGrid::default();
    for i in [0, 1, 3, 4] {
        grid.slots[i] = Some(Stack::one(242));
    }
    assert_eq!(
        grid.collect(false, &mut Inventory::default()),
        Some(pile(243, 4))
    );
    assert_eq!(grid.slots, [None; 9]);
    grid.slots[..6].fill(Some(Stack::one(243)));
    assert_eq!(grid.result(true), Some(pile(246, 6)));
    grid.slots[3] = Some(Stack::one(45));
    assert_eq!(grid.result(true), None);
    assert!(choices(Stack::one(242)).next().is_none());
    assert!(choices(Stack::one(45)).all(|stack| !matches!(stack.id, 242..=246)));
    assert!(choices(Stack::one(243)).eq([Stack::one(245), pile(244, 2), Stack::one(246)]));
}

#[test]
fn five_portable_mud_stacks_keep_their_keys_and_guard_saved_metadata() {
    use Block::*;
    assert_eq!(Mud.state_id(), 1812);
    assert_eq!(Bricks.state_id(), 45);
    assert_eq!(CopperChestPose95.state_id(), 7468);
    assert_eq!(TrialZombieSpawner.state_id(), 7469);
    assert_eq!(TrialBreezeSpawner.state_id(), 7482);
    for (i, (block, key)) in [
        (PackedMud, "packed_mud"),
        (MudBricks, "mud_bricks"),
        (MudBrickSlab, "mud_brick_slab"),
        (MudBrickStairs, "mud_brick_stairs"),
        (MudBrickWall, "mud_brick_wall"),
    ]
    .into_iter()
    .enumerate()
    {
        let id = 242 + i as u16;
        let stack = pile(id, 64);
        assert_eq!(block.state_id(), 7483 + i as u16);
        assert_eq!(creative::key(1292 + i), Some(key));
        assert_eq!(creative::stack(1292 + i), Some(stack));
        let def = item(id).unwrap();
        assert_eq!((def.block_key, def.item_key), (Some(key), Some(key)));
        assert_eq!(placement::block(stack), Some(block));
        let data = serde_json::to_value(stack).unwrap();
        assert_eq!(data["meta"]["material"], 0);
        assert_eq!(serde_json::from_value::<Stack>(data).unwrap(), stack);
        for meta in [1, 16, u64::MAX] {
            let invalid = Stack { meta, ..stack };
            assert!(!invalid.valid());
            assert_eq!(placement::block(invalid), None);
            assert!(
                serde_json::from_value::<Stack>(serde_json::to_value(invalid).unwrap()).is_err()
            );
        }
    }
}

#[test]
fn mud_mining_preserves_water_and_only_packed_mud_drops_by_hand() {
    let mut world = World::new(71);
    let mut atlas = Atlas::default();
    let mut map = 0;
    let aim = Aim {
        feet: [4.5, 116., 6.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some(([4, 116, 4], [4, 116, 5])),
        can_place: true,
    };
    let mut counts = [0; 5];
    for &b in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 242..=246))
    {
        let id = b.launch_id();
        counts[usize::from(id - 242)] += 1;
        let packed = b == Block::PackedMud;
        world.set(4, 116, 4, b);
        let survey = atlas.survey(&world, &mut map, [4, 4]);
        assert_eq!(survey[survey.len() / 2], if packed { 190 } else { 152 });
        assert_eq!(
            Instrument::above(b),
            if packed {
                Instrument::Harp
            } else {
                Instrument::Drum
            }
        );
        assert_eq!(placement::pick(b), Some(Stack::one(id)));
        let times = if packed { [30, 30, 15] } else { [150, 150, 23] };
        for (tool, ticks) in [0, 269, 270].into_iter().zip(times) {
            let mut life = Life::default();
            let mut actor = Explorer::default();
            actor.pack.items.belt[0] = (tool != 0).then(|| Stack::one(tool));
            world.set(4, 116, 4, b);
            for _ in 0..ticks {
                assert_eq!(world.get(4, 116, 4), b);
                life.act(&mut world, &mut actor, aim, true, None);
            }
            assert_eq!(
                world.get(4, 116, 4),
                if b.is_waterlogged() {
                    Block::Water
                } else {
                    Block::Air
                },
                "{b:?} {tool}"
            );
            let drops = life.entities.iter().filter_map(|e| match e.body {
                Body::Drop(stack) => Some(stack),
                _ => None,
            });
            let count = if b == Block::DoubleMudBrickSlab { 2 } else { 1 };
            assert!(
                drops.eq((packed || tool == 270).then_some(pile(id, count))),
                "{b:?} {tool}"
            );
        }
    }
    assert_eq!(counts, [1, 1, 5, 16, 2]);
}

#[test]
fn mud_wall_joins_recompute_after_reload_and_cover_changes() {
    use Block::*;
    let mut w = World::new(41);
    w.set(15, 116, 0, BrickWall);
    w.set(16, 116, 0, WetMudBrickWall);
    w.set(17, 116, 0, PackedMud);
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    let mut w = World::from_bytes(&bytes).unwrap();
    let wall = w.get(16, 116, 0);
    assert_eq!(wall, WetMudBrickWall);
    assert_eq!(wall.wall_source(), Some(MudBricks));
    assert_eq!(lighting::opacity(wall), lighting::opacity(Water));
    assert_eq!(lighting::opacity(MudBrickWall), 0);
    let bounds = |w: &mut World| {
        shape::resolve(wall, [16, 116, 0], false, |[x, y, z]| w.get(x, y, z))
            .bounds()
            .unwrap()
    };
    assert_eq!(bounds(&mut w).max, [16, 14, 11]);
    let collision = shape::resolve(wall, [16, 116, 0], true, |[x, y, z]| w.get(x, y, z));
    assert_eq!(collision.bounds().unwrap().max[1], 24);
    w.set(16, 117, 0, MudBricks);
    assert_eq!(bounds(&mut w).max, [16, 16, 11]);
    w.set(16, 117, 0, Air);
    w.set(17, 116, 0, MudBrickSlab);
    assert_eq!(bounds(&mut w).max, [12, 16, 12]);
}

#[test]
fn mud_stair_turn_across_a_chunk_corner_changes_wall_shape_and_water_contact() {
    use Block::*;
    let mut w = World::new(8);
    w.set(-2, 116, -1, MudBricks);
    w.set(-1, 116, -1, WetMudBrickWall);
    w.set(0, 116, -1, WetMudBrickStairsNorth);
    // An inner corner gives the north stair a full west face against the wall.
    for (turn, joined) in [
        (Air, false),
        (MudBrickStairsWest, true),
        (UpperMudBrickStairsWest, false),
        (WetMudBrickStairsWest, true),
        (Air, false),
    ] {
        w.set(0, 116, 0, turn);
        let wall = shape::resolve(WetMudBrickWall, [-1, 116, -1], false, |[x, y, z]| {
            w.get(x, y, z)
        });
        let expected = if joined { [16, 14, 11] } else { [12, 16, 12] };
        assert_eq!(wall.bounds().unwrap().max, expected, "{turn:?}");
        assert_eq!(
            w.medium([-0.1, 116.4, -0.5]).is_water(),
            !joined,
            "{turn:?}"
        );
        assert!(w.medium([-0.1, 116.4, -0.1]).is_water());
    }
}
