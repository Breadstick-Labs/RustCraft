//! Opt-in fresh-player fixture for scripts/interaction/bridge.mjs.
use super::{ChunkPos, Explorer, Layer, Player};
use rustcraft_voxel::Block;

pub(super) fn bridge(layer: &mut Layer, player: &mut Player, actor: &mut Explorer, first: bool) {
    if first {
        for x in 13..=17 {
            for z in -4..=4 {
                for y in 116..=123 {
                    let floor = y == 116 || (y == 119 && z != -1);
                    // The lintel stops a sprint on the new block even when
                    // the key release takes another round trip. It leaves
                    // the target face exposed and cannot support the feet.
                    let lintel = [x, y, z] == [15, 121, -2];
                    let block = if floor || lintel {
                        Block::Stone
                    } else {
                        Block::Air
                    };
                    layer.world.set(x, y, z, block);
                }
                layer.revision += 1;
                layer.revisions.insert(ChunkPos::at(x, z), layer.revision);
            }
        }
    }
    // The north runway ends at the corner of four columns. Both players
    // see the south face across a one-cell gap. The first sprints to it.
    // The sprint ends at the sneak limit (z near -0.25). Aim both
    // players at the center of the exposed face from their final stance.
    let (dx, start, forward): (f32, f32, f32) = if first {
        (0., 2.5, 0.75)
    } else {
        (1., 0.4, 1.4)
    };
    player.relocate([15.5 - dx, 120., start]);
    player.yaw = dx.atan2(forward);
    player.pitch = -2.12_f32.atan2(dx.hypot(forward));
    player.slot = 0;
    actor.reset_fall();
    actor.pack.items.belt[0] = rustcraft_survival::placement::pick(Block::Dirt);
}
