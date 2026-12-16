//! Inventory/world translations shared by Creative picking, repeated
//! placement and authoritative use. Transient machine states stay in-world.
use crate::Stack;
use rustcraft_voxel::{Block, World, player::Player};

type Cell = [i32; 3];

pub fn replaceable(b: Block) -> bool {
    matches!(b.launch_id(), 0 | 8..=11 | 31 | 32 | 51 | 78 | 106)
}
#[derive(Clone, Copy)]
pub struct Target {
    pub hit: (Cell, Cell),
    pub destination: Cell,
    extra: Option<Cell>,
    boat_top: Option<f32>,
}
impl Target {
    pub fn clear_of(self, player: &Player) -> bool {
        if self.boat_top.is_some_and(|top| player.feet[1] >= top) {
            return true;
        }
        !player.overlaps(self.destination.into())
            && self.extra.is_none_or(|cell| !player.overlaps(cell.into()))
    }
}
/// The host repeats this raycast from the authoritative position. Picking a
/// slab's top can change the cell being filled without changing the hit face.
pub fn target(w: &mut World, player: &Player, held: Option<Stack>) -> Option<Target> {
    // A visible current must not let a player reach a different source
    // behind it. Ordinary building and mining still see through fluids.
    let ray = if held.is_some_and(|s| matches!(s.id, 111 | 325 | 333 | 374)) {
        player.target_surface(w)
    } else {
        player.target(w)
    }?;
    let cell = ray.cell.to_array();
    let [x, y, z] = cell;
    let mut adjacent = ray.previous.to_array();
    let material = w.get(x, y, z);
    let building = held.and_then(block);
    if building == Some(Block::LilyPad) && matches!(material, Block::Water | Block::Ice) {
        adjacent = [x, y + 1, z];
    } else if building.is_some() && replaceable(material) {
        adjacent = cell;
    }
    let merge =
        material.launch_id() == 44 && building == Some(material) && adjacent == [x, y + 1, z];

    let boat_top = (held.is_some_and(|s| s.id == 333) && material.is_water())
        .then(|| rustcraft_voxel::vehicles::boat_position(w, cell)[1] + 0.4);
    let destination = if merge || boat_top.is_some() {
        cell
    } else {
        adjacent
    };
    let extra = match building {
        _ if boat_top.is_some() => Some([x, y + 1, z]),
        Some(Block::WoodDoor | Block::IronDoor) => {
            let [x, y, z] = destination;
            Some([x, y + 1, z])
        }
        Some(Block::Bed) => Block::Bed
            .facing(player.forward().into())
            .bed_partner(destination)
            .map(|(cell, _)| cell),
        _ => None,
    };
    Some(Target {
        hit: (cell, adjacent),
        destination,
        extra,
        boat_top,
    })
}

pub fn block(stack: Stack) -> Option<Block> {
    let id = match stack.id {
        59 | 295 => return Some(Block::Wheat0),
        361 => 104,
        362 => 105,
        372 => 115,
        355 => 26,
        331 => 55,
        356 => 93,
        324 => 64,
        330 => 71,
        354 => 92,
        379 => 117,
        380 => 118,
        338 => 83,
        1..=127 => stack.id,
        _ => return None,
    };
    Block::from_item(id, stack.meta)
}
/// Resolve direction and attachment before the world or inventory is changed.
/// The hit cell is also the destination when replacing grass or a snow layer.
pub(crate) fn prepare(
    w: &mut World,
    b: Block,
    (hit, at): (Cell, Cell),
    direction: [f32; 3],
) -> Option<(Block, Cell)> {
    if !(0..rustcraft_voxel::HEIGHT as i32).contains(&at[1])
        || matches!(b.launch_id(), 59 | 104 | 105 | 115)
        || (b == Block::LilyPad
            && (at != [hit[0], hit[1] + 1, hit[2]] || w.get(at[0], at[1], at[2]) != Block::Air))
    {
        return None;
    }
    let offset = if hit == at {
        [0, -1, 0]
    } else {
        std::array::from_fn(|i| hit[i] - at[i])
    };
    let b = b.facing(direction).attached(offset)?.placed();
    if !crate::environment::plant_supported(w, at, b) {
        return None;
    }
    if matches!(b.launch_id(), 69 | 75..=77)
        && !w
            .get(at[0] + offset[0], at[1] + offset[1], at[2] + offset[2])
            .is_solid()
    {
        return None;
    }
    if let Some([dx, dy, dz]) = b.support() {
        let base = w.get(at[0] + dx, at[1] + dy, at[2] + dz);
        if !base.is_solid() || (b.launch_id() == 55 && !wire_floor(base)) {
            return None;
        }
    }
    if matches!(b.launch_id(), 26 | 92) && !w.get(at[0], at[1] - 1, at[2]).is_solid() {
        return None;
    }
    if let Some(([x, y, z], _)) = b.bed_partner(at)
        && (offset != [0, -1, 0] || !replaceable(w.get(x, y, z)) || !w.get(x, y - 1, z).is_solid())
    {
        return None;
    }
    Some((b, offset))
}

// A top face can span the cell even when the block is hollow underneath.
fn wire_floor(floor: Block) -> bool {
    match floor.launch_id() {
        18 => false, // foliage
        88 => true,  // soul sand
        _ => rustcraft_voxel::shape::at(floor, [Block::Air; 4], true)
            .parts()
            .iter()
            .any(|part| part.min[0] == 0 && part.min[2] == 0 && part.max == [16; 3]),
    }
}

pub fn pick(block: Block) -> Option<Stack> {
    let id = match block.launch_id() {
        0 | 8..=11 | 34 | 36 | 51 | 90 | 119 => return None,
        43 => 44,
        63 | 68 => 323,
        26 => 355,
        64 => 324,
        71 => 330,
        93 | 94 => 356,
        55 => 331,
        62 => 61,
        74 => 73,
        75 => 76,
        92 => 354,
        118 => 380,
        117 => 379,
        83 => 338,
        59 => 295,
        104 => 361,
        105 => 362,
        115 => 372,
        b => b,
    };
    crate::item(id)?;
    Some(Stack {
        meta: u64::from(block.variant()),
        ..Stack::one(id)
    })
}

#[test]
fn block_items_round_trip_and_active_states_pick_inactive_items() {
    for (item, id) in [
        (295, 59),
        (361, 104),
        (362, 105),
        (372, 115),
        (355, 26),
        (331, 55),
        (356, 93),
        (324, 64),
        (330, 71),
        (354, 92),
        (379, 117),
        (380, 118),
        (338, 83),
    ] {
        let b = block(Stack::one(item)).unwrap();
        assert_eq!(b.launch_id(), id);
        assert_eq!(pick(b).unwrap().id, item);
    }
    for (b, id) in [
        (Block::LitFurnace, 61),
        (Block::UpperOpenWoodDoor, 324),
        (Block::LitWire, 331),
        (Block::GlowingOre, 73),
        (Block::PoweredRepeater, 356),
    ] {
        assert_eq!(pick(b).unwrap().id, id);
    }
    assert_eq!(pick(Block::RedWool).unwrap().meta, 14);
}
