//! A frozen track can mix raw ice and masonry across a column seam.
//! Only the raw blocks slide, and a bucket must leave the original cut intact.
use rustcraft_survival::{
    Stack,
    life::{Aim, Command, Explorer, Life},
    placement,
};
use rustcraft_voxel::{Block, Block::*, World, lighting, shape};

#[test]
fn frozen_track_keeps_traction_light_and_water_pockets_after_reload() {
    let mut world = World::new(71);
    let mut track = Vec::new();
    for &block in Block::ALL {
        if matches!(block.launch_id(), 4154..=4162 | 4171 | 4172) {
            let x = track.len() as i32 - 16;
            world.set(x, 116, 0, block);
            track.push((x, block));
        }
    }
    assert_eq!(track.len(), 51);
    let mut bytes = Vec::new();
    world.snapshot().write_to(&mut bytes).unwrap();
    let mut world = World::from_bytes(&bytes).unwrap();
    let mut pockets = 0;
    for (x, original) in track {
        let block = world.get(x, 116, 0);
        assert_eq!(block, original);
        let friction = match block {
            PackedIce => Some(0.98),
            BlueIce => Some(0.989),
            _ => None,
        };
        assert_eq!(block.ice_friction(), friction, "{block:?}");
        let full = matches!(
            block,
            PackedIce
                | BlueIce
                | ChiseledPackedIce
                | PackedIceBricks
                | SnowBricks
                | DoubleSnowBrickSlab
                | DoublePackedIceBrickSlab
        );
        let collision = shape::at(block, [Air; 4], true);
        assert_eq!(collision.full(), full, "{block:?}");
        assert_eq!(block.can_waterlog(), !full, "{block:?}");
        let wet = block.is_waterlogged();
        assert_eq!(
            lighting::opacity(block),
            if full {
                15
            } else if wet {
                lighting::opacity(Block::Water)
            } else {
                0
            },
            "{block:?}"
        );
        if !wet {
            continue;
        }
        pockets += 1;
        let aim = Aim {
            feet: [x as f32 + 0.5, 116., 2.5],
            direction: [0., 0., -1.],
            slot: 0,
            hit: Some(([x, 116, 0], [x, 116, 1])),
            can_place: true,
        };
        let mut life = Life::default();
        let mut actor = Explorer::default();
        actor.pack.items.belt[0] = Some(Stack::one(325));
        for (expected, bucket) in [(block.with_waterlogged(false), 326), (block, 325)] {
            life.act(&mut world, &mut actor, aim, false, Some(Command::Use));
            let actual = world.get(x, 116, 0);
            assert_eq!(actual, expected, "{block:?}");
            assert_eq!(actual.is_waterlogged(), bucket == 325);
            assert_eq!(shape::at(actual, [Air; 4], true).parts(), collision.parts());
            assert_eq!(placement::pick(actual), Some(Stack::one(block.launch_id())));
            assert_eq!(actor.pack.items.belt[0], Some(Stack::one(bucket)));
            assert_eq!(world.get(x, 116, 1), Air);
        }
    }
    assert_eq!(pockets, 22);
}
