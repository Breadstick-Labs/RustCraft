//! Destination structures for newly created worlds. The earlier dimensions
//! keep their original plans, including previously unexplored columns.
use super::{Block, Brush, Kind};

pub(super) fn build(b: &mut Brush, kind: Kind) -> bool {
    match kind {
        Kind::NetherFossil => {
            let n = b.variant() % 14 + 1;
            b.stamp(&format!("nether_fossils/fossil_{n}"), [0, 1, 0], 0);
            b.interior(0, 2, 0);
            b.focus(0, 2, 0);
        }
        Kind::NetherRuinedPortal => super::template_land::portal(b),
        Kind::BastionRemnant => treasure(b),
        Kind::EndCity => city(b),
        _ => return false,
    }
    true
}

fn treasure(b: &mut Brush) {
    let v = b.variant();
    // The basin spans -12..=11 along both axes. Mate each inner wall
    // connector with its basin socket, rotating around the half-block center.
    b.fill([-12, -3, -12], [11, 0, 11], Block::Air);
    b.stamp("bastion/treasure/bases/lava_basin", [0, -5, 0], 0);
    let wall = [[-15, -5, 0], [-1, -5, -15], [14, -5, -1], [0, -5, 14]];
    let corner = [[-15, -5, -15], [14, -5, -15], [14, -5, 14], [-15, -5, 14]];
    for turn in 0..4 {
        let index = turn as usize;
        let w = (v >> (turn * 2)) % 4;
        let c = (v >> (turn + 8)) % 2;
        b.stamp(
            &format!("bastion/treasure/walls/bottom/wall_{w}"),
            wall[index],
            turn,
        );
        b.stamp(
            &format!("bastion/treasure/corners/bottom/corner_{c}"),
            corner[index],
            turn,
        );
    }
    let center = (v >> 12) % 4;
    b.stamp(
        &format!("bastion/treasure/bases/centers/center_{center}"),
        [-1, -4, 0],
        0,
    );
    b.stamp("bastion/treasure/stairs/lower_stairs", [0, 6, -8], 0);
    b.interior(-1, 0, 2);
    b.focus(-1, 0, -2);
}

fn city(b: &mut Brush) {
    // The stair runs occupy the lower four layers of the *next* piece.
    // Empty cells in these layers leave the floor and facade below intact.
    b.stamp("end_city/base_floor", [-6, 0, 0], 0);
    b.stamp("end_city/second_floor_1", [-6, 0, 0], 0);
    b.stamp("end_city/third_floor_2", [-6, 4, 0], 0);
    b.stamp("end_city/third_roof", [-6, 12, 0], 0);
    b.stamp("end_city/tower_base", [-6, 9, 0], 0);
    b.stamp("end_city/tower_piece", [-6, 16, 0], 0);
    b.stamp("end_city/tower_floor", [-6, 20, 0], 0);
    b.stamp("end_city/tower_top", [-6, 24, 0], 0);
    b.stamp("end_city/bridge_piece", [2, 7, 0], 1);
    b.stamp("end_city/bridge_end", [5, 7, 0], 1);
    b.fill([-1, 9, -1], [0, 11, 0], Block::Air);
    if b.variant() & 1 == 0 {
        b.stamp("end_city/ship", [14, 8, 0], 0);
        b.focus(14, 12, -7);
    } else {
        b.stamp("end_city/fat_tower_base", [13, 5, 0], 0);
        b.stamp("end_city/fat_tower_middle", [13, 9, 0], 0);
        b.stamp("end_city/fat_tower_top", [13, 17, 0], 0);
        b.focus(13, 18, 0);
    }
    b.interior(-7, 9, -4);
}
