//! Visual subdivisions of the shared collision and picking bounds.
//! World, inventory and carried meshes use the same model-space grid.
use rustcraft_voxel::{
    Block,
    shape::{Bounds, Shape},
};

pub(crate) fn visual_parts(block: Block, shape: &Shape) -> &[Bounds] {
    match block.launch_id() {
        // A portable portal needs a thin edge to remain visible while
        // turning. Placed apertures are double-sided planes (portals.rs).
        90 => {
            const GATE: [Bounds; 1] = [piece([0, 0, 7], [16, 16, 9])];
            &GATE
        }
        119 => {
            const POOL: [Bounds; 1] = [piece([0; 3], [16, 1, 16])];
            &POOL
        }
        4309..=4316 => super::statues::cast(block.copper_statue().unwrap()),
        26 | 4173 if let Some(turn) = block.bed_turn() => bedding(block, turn),
        // Glass last, so the slot painter sees the lamp behind the highlights.
        4380 => {
            const BEACON: [Bounds; 3] = [
                piece([1, 1, 1], [15, 3, 15]),
                piece([3; 3], [13; 3]),
                piece([0; 3], [16; 3]),
            ];
            &BEACON
        }
        4320..=4326 => super::heads::parts(block),
        4304 => {
            // Three steps narrow towards the fruiting edge. The flat
            // back sits flush with its log in each of the eight poses.
            const fn bracket(turn: u8, large: bool) -> [Bounds; 3] {
                let (w, y, z) = if large { (0, 4, 2) } else { (2, 6, 8) };
                [
                    rotate(piece([w, y, z + 3], [16 - w, 10, 16]), turn),
                    rotate(piece([w + 1, y, z + 1], [15 - w, 10, z + 3]), turn),
                    rotate(piece([w + 3, y + 1, z], [13 - w, 10, z + 1]), turn),
                ]
            }
            const SHELVES: [[Bounds; 3]; 8] = [
                bracket(0, false),
                bracket(1, false),
                bracket(2, false),
                bracket(3, false),
                bracket(0, true),
                bracket(1, true),
                bracket(2, true),
                bracket(3, true),
            ];
            let (turn, large) = block.shelf().unwrap();
            &SHELVES[turn as usize + 4 * usize::from(large)]
        }
        107 => gate(block, shape),
        50 | 75 | 76 | 223 | 4176 => {
            let mount = match shape.parts()[0].min {
                [_, 4, 0] => 0,
                [_, 4, 12] => 1,
                [0, 4, _] => 2,
                [12, 4, _] => 3,
                _ => 4,
            };
            let torches = if matches!(block.launch_id(), 75 | 76) {
                &REDSTONE_TORCHES
            } else {
                &TORCHES
            };
            &torches[mount]
        }

        92 if block.cake_candle().is_some() => super::candles::parts(block),
        4200..=4216 => super::candles::parts(block),
        4284 => {
            const BOARDS: [[Bounds; 7]; 8] = [
                comparator(0, false),
                comparator(1, false),
                comparator(2, false),
                comparator(3, false),
                comparator(0, true),
                comparator(1, true),
                comparator(2, true),
                comparator(3, true),
            ];
            let turn = crate::textures::sensors::turn(block.comparator_output_face().unwrap());
            &BOARDS[turn as usize + 4 * usize::from(block.comparator_subtracts())]
        }
        4288 => bell_parts(block, shape),
        4299 => grinding_wheel(block),

        4290 => {
            // The narrow stop catches the book on the low side. The same
            // shear applies to its bottom, the desktop and the book.
            const fn desk(turn: u8) -> [Bounds; 5] {
                let lip = match turn {
                    0 => piece([0, 13, 0], [16, 14, 2]),
                    1 => piece([14, 13, 0], [16, 14, 16]),
                    2 => piece([0, 13, 14], [16, 14, 16]),
                    _ => piece([0, 13, 0], [2, 14, 16]),
                };
                let book = if turn.is_multiple_of(2) {
                    piece([1, 13, 3], [15, 14, 13])
                } else {
                    piece([3, 13, 1], [13, 14, 15])
                };
                [
                    piece([0; 3], [16, 2, 16]),
                    piece([4, 2, 4], [12, 10, 12]),
                    piece([0, 10, 0], [16, 13, 16]),
                    lip,
                    book,
                ]
            }
            const DESKS: [[Bounds; 5]; 4] = [desk(0), desk(1), desk(2), desk(3)];
            let (turn, book, _) = block.lectern_state().unwrap();
            &DESKS[turn as usize][..4 + usize::from(book)]
        }

        117 => super::brewing::parts(block),
        118 => {
            // Same two-texel rim, basin floor and fill heights as the
            // collision model. The shadow below separates four cast feet.
            const KETTLE: [Bounds; 9] = [
                piece([0, 0, 0], [4, 3, 4]),
                piece([12, 0, 0], [16, 3, 4]),
                piece([0, 0, 12], [4, 3, 16]),
                piece([12, 0, 12], [16, 3, 16]),
                piece([0, 3, 0], [16, 5, 16]),
                piece([0, 5, 0], [2, 16, 16]),
                piece([2, 5, 0], [14, 16, 2]),
                piece([2, 5, 14], [14, 16, 16]),
                piece([14, 5, 0], [16, 16, 16]),
            ];
            &KETTLE
        }
        4354..=4366 => super::shelves::parts(block),
        4246 | 4247 => super::hearth::parts(block),
        4329 => &CALIBRATED,
        4332 => &SENSOR,
        4333 => &SHRIEKER,
        214 | 254 => &CHAINS[block.chain_axis().unwrap()],
        4174 | 4175 | 4179..=4186 => {
            if block.lantern_hanging() == Some(true) {
                &HANGING
            } else {
                &LANTERN
            }
        }
        221 | 4177 => {
            let (rods, dir) = if let Some(facing) = block.end_rod_facing() {
                (&END_RODS, facing.map(|d| -d))
            } else {
                (&RODS, block.rod_facing().unwrap())
            };
            match dir {
                [1, 0, 0] => &rods[0],
                [-1, 0, 0] => &rods[1],
                [0, 1, 0] => &rods[2],
                [0, -1, 0] => &rods[3],
                [0, 0, 1] => &rods[4],
                _ => &rods[5],
            }
        }

        236 | 237 => entrance(block),
        4301 => &COROLLA,
        4328 => &POT,
        122 => &EGG,
        4373 | 4376 => super::incubation::parts(block),
        149 => super::stonecutter::parts(block),
        65 => {
            const LADDERS: [[Bounds; 14]; 5] = [
                ladder(false, 7),
                ladder(false, 0),
                ladder(false, 14),
                ladder(true, 0),
                ladder(true, 14),
            ];
            let sheet = shape.parts()[0];
            let index = match sheet.min {
                [0, _, 7] => 0, // centered portable sheet
                [14, _, _] => 4,
                [_, _, 14] => 2,
                _ if sheet.max[0] == 2 => 3,
                _ => 1,
            };
            &LADDERS[index]
        }
        _ => shape.parts(),
    }
}

pub(super) const fn piece(min: [u8; 3], max: [u8; 3]) -> Bounds {
    Bounds { min, max }
}

// The lower half is the shared picking surface. Feelers taper out and
// bone hooks curl inward over the throat. Draw the front corner last in
// the slot so it overlaps the prism without needing a depth buffer.

const fn sculk_rim(profile: [[u8; 4]; 3]) -> [Bounds; 13] {
    let mut parts = [piece([0, 0, 0], [16, 8, 16]); 13];
    let mut i = 0;
    while i < 12 {
        let [near, far, base, tip] = profile[i % 3];
        let w = far - near;
        let x = if i / 3 % 2 == 0 { near } else { 16 - far };
        let z = if i < 6 { near } else { 16 - far };
        parts[i + 1] = piece([x, base, z], [x + w, tip, z + w]);
        i += 1;
    }
    parts
}
const SENSOR: [Bounds; 13] = sculk_rim([[2, 5, 8, 10], [2, 4, 10, 13], [2, 3, 13, 15]]);
const SHRIEKER: [Bounds; 13] = sculk_rim([[1, 5, 8, 10], [2, 4, 10, 14], [3, 6, 14, 16]]);
const CALIBRATED: [Bounds; 19] = [
    SENSOR[0],
    SENSOR[1],
    SENSOR[2],
    SENSOR[3],
    SENSOR[4],
    SENSOR[5],
    SENSOR[6],
    SENSOR[7],
    SENSOR[8],
    SENSOR[9],
    piece([6, 8, 5], [8, 12, 6]),
    piece([5, 8, 7], [6, 13, 9]),
    piece([6, 8, 6], [10, 14, 10]),
    piece([7, 14, 7], [9, 16, 9]),
    piece([8, 8, 10], [10, 12, 11]),
    piece([10, 8, 6], [11, 13, 8]),
    SENSOR[10],
    SENSOR[11],
    SENSOR[12],
];

// Only the body fills the collision box. The hollow neck rises three
// texels above the shoulder, allowing another pot to nest over it.
// Far strips first for the inventory painter, which has no depth test.
const POT: [Bounds; 9] = [
    piece([1, 0, 1], [15, 16, 15]),
    piece([5, 16, 5], [11, 17, 6]),
    piece([5, 16, 6], [6, 17, 10]),
    piece([10, 16, 6], [11, 17, 10]),
    piece([5, 16, 10], [11, 17, 11]),
    piece([4, 17, 4], [12, 19, 6]),
    piece([4, 17, 6], [6, 19, 10]),
    piece([10, 17, 6], [12, 19, 10]),
    piece([4, 17, 10], [12, 19, 12]),
];

// Only the plate is pickable. Keep the adjustable lamp last, so that
// the two fixed lamps are behind it in the portable isometric view.
const fn comparator(turn: u32, subtract: bool) -> [Bounds; 7] {
    let mut parts = [piece([0; 3], [16, 2, 16]); 7];
    let mut i = 0;
    while i < 3 {
        let (mut x, mut z) = [(4, 4), (12, 4), (8, 12)][i];
        let mut n = 0;
        while n < turn {
            (x, z) = (z, 16 - x);
            n += 1;
        }
        let h = if i != 2 {
            6
        } else if subtract {
            5
        } else {
            3
        };
        parts[1 + i * 2] = piece([x - 1, 2, z - 1], [x + 1, h, z + 1]);
        parts[2 + i * 2] = piece([x - 1, h, z - 1], [x + 1, h + 2, z + 1]);
        i += 1;
    }
    parts
}

// Turn a box clockwise about the cell center, keeping all shared edges
// on the same integer grid even when the model rests on a wall.
pub(super) const fn rotate(mut part: Bounds, mut turn: u8) -> Bounds {
    while turn > 0 {
        let [x, y, z] = part.min;
        let [a, b, c] = part.max;
        part = piece([16 - c, y, x], [16 - z, b, a]);
        turn -= 1;
    }
    part
}

// Rotate each finished assembly as a unit. The older single-cell bed
// has no turn or partner and keeps its original picking shape.
fn bedding(block: Block, turn: usize) -> &'static [Bounds] {
    const fn frame(turn: u8, head: bool) -> [Bounds; 6] {
        let z = if head { 0 } else { 13 };
        [
            rotate(piece([0, 0, z], [3, 3, z + 3]), turn),
            rotate(piece([13, 0, z], [16, 3, z + 3]), turn),
            // A narrow wooden lip below the overhanging cover.
            rotate(piece([1, 3, 0], [15, 5, 16]), turn),
            piece([0, 5, 0], [16, 9, 16]),
            rotate(piece([1, 9, 1], [15, 10, 8]), turn),
            rotate(piece([0, 9, 8], [16, 10, 11]), turn),
        ]
    }
    const fn mat(turn: u8) -> [Bounds; 6] {
        [
            rotate(piece([1, 0, 0], [15, 6, 16]), turn),
            // Reeds stick out between the bindings at different heights.
            rotate(piece([0, 2, 1], [1, 5, 8]), turn),
            rotate(piece([0, 1, 9], [1, 3, 15]), turn),
            rotate(piece([15, 1, 0], [16, 4, 5]), turn),
            rotate(piece([15, 3, 6], [16, 5, 14]), turn),
            rotate(piece([1, 6, 1], [15, 8, 8]), turn),
        ]
    }
    const FRAMES: [[Bounds; 6]; 8] = [
        frame(0, false),
        frame(0, true),
        frame(1, false),
        frame(1, true),
        frame(2, false),
        frame(2, true),
        frame(3, false),
        frame(3, true),
    ];
    const MATS: [[Bounds; 6]; 4] = [mat(0), mat(1), mat(2), mat(3)];
    let head = block.is_bed_head();
    if block.is_straw_bed() {
        &MATS[turn][..if head { 6 } else { 5 }]
    } else {
        &FRAMES[turn * 2 + usize::from(head)][..if head { 6 } else { 4 }]
    }
}

// The opening is recessed on the outward face only. Its floor
// continues out to the lip. When ready, honey rises to one pixel
// behind the rim. The casing still fills the other five faces.
fn entrance(block: Block) -> &'static [Bounds] {
    // Run the four sides of the rim all the way to the back. Only
    // the center changes depth, keeping every exterior seam fixed
    // without a second, hidden entrance behind the honey.
    const fn home(turn: u8, margin: u8, floor: u8, depth: u8) -> [Bounds; 5] {
        // The slot shows the south-facing pose with no depth buffer.
        // Paint across its opening from west to east, then add the lid.
        [
            rotate(piece([0; 3], [16, floor, 16]), turn),
            rotate(piece([16 - margin, floor, 0], [16, floor + 2, 16]), turn),
            rotate(
                piece([margin, floor, depth], [16 - margin, floor + 2, 16]),
                turn,
            ),
            rotate(piece([0, floor, 0], [margin, floor + 2, 16]), turn),
            rotate(piece([0, floor + 2, 0], [16; 3]), turn),
        ]
    }
    const fn homes(margin: u8, floor: u8, depth: u8) -> [[Bounds; 5]; 4] {
        [
            home(0, margin, floor, depth),
            home(1, margin, floor, depth),
            home(2, margin, floor, depth),
            home(3, margin, floor, depth),
        ]
    }
    const HIVES: [[[Bounds; 5]; 4]; 4] = [
        homes(5, 9, 2),
        homes(5, 9, 1),
        homes(3, 11, 2),
        homes(3, 11, 1),
    ];

    let turn = match block.hive_face().unwrap() {
        [0, 0, -1] => 0,
        [1, 0, 0] => 1,
        [0, 0, 1] => 2,
        _ => 3,
    };
    let kind = 2 * usize::from(block.launch_id() == 237) + usize::from(block.honey() == Some(5));
    &HIVES[kind][turn]
}

// Each leaf carries its two rails and tie through a quarter turn. The
// support shape supplies the wall drop. Picking and collision keep using
// the original bounds, including the full-height movement barrier.
fn gate(block: Block, shape: &Shape) -> &'static [Bounds] {
    const fn build(pose: u8) -> [Bounds; 8] {
        let dip = if pose & 8 != 0 { 3 } else { 0 };
        let mut parts = [
            piece([0, 3, 6], [2, 15, 10]),
            piece([14, 3, 6], [16, 15, 10]),
            piece([2, 4, 7], [14, 7, 9]),
            piece([2, 11, 7], [14, 14, 9]),
            piece([6, 7, 7], [10, 11, 9]),
            piece([0; 3], [0; 3]),
            piece([0; 3], [0; 3]),
            piece([0; 3], [0; 3]),
        ];
        if pose & 4 != 0 {
            let mut i = 0;
            while i < 2 {
                let x = i as u8 * 14;
                parts[2 + 3 * i] = piece([x, 4, 0], [x + 2, 7, 6]);
                parts[3 + 3 * i] = piece([x, 11, 0], [x + 2, 14, 6]);
                parts[4 + 3 * i] = piece([x, 7, 0], [x + 2, 11, 2]);
                i += 1;
            }
        }
        let mut i = 0;
        while i < if pose & 4 != 0 { 8 } else { 5 } {
            parts[i].min[1] -= dip;
            parts[i].max[1] -= dip;
            parts[i] = rotate(parts[i], pose & 3);
            i += 1;
        }
        parts
    }
    const GATES: [[Bounds; 8]; 16] = {
        let mut all = [[piece([0; 3], [0; 3]); 8]; 16];
        let mut i = 0;
        while i < 16 {
            all[i] = build(i as u8);
            i += 1;
        }
        all
    };
    let turn = match block.fixture_side().unwrap() {
        [1, _, _] => 1,
        [_, _, 1] => 2,
        [-1, _, _] => 3,
        _ => 0,
    };
    let open = block.is_open_gate();
    let lowered = shape.parts()[0].max[1] == 13;
    &GATES[turn + usize::from(open) * 4 + usize::from(lowered) * 8][..if open { 8 } else { 5 }]
}

// Stand the sandstone disk between two wooden yokes. Stop the bearings
// at the cheeks, with an iron pin proud of each cap. The far trestle is
// first for the slot painter, which has no depth buffer.
fn grinding_wheel(block: Block) -> &'static [Bounds] {
    const fn build(pose: u8) -> [Bounds; 11] {
        let mut parts = [
            piece([2, 0, 6], [4, 7, 10]),
            piece([1, 7, 5], [4, 13, 11]),
            piece([0, 9, 7], [1, 11, 9]),
            piece([4, 4, 5], [12, 5, 11]),
            piece([4, 5, 3], [12, 7, 13]),
            piece([4, 7, 2], [12, 13, 14]),
            piece([4, 13, 3], [12, 15, 13]),
            piece([4, 15, 5], [12, 16, 11]),
            piece([12, 0, 6], [14, 7, 10]),
            piece([12, 7, 5], [15, 13, 11]),
            piece([15, 9, 7], [16, 11, 9]),
        ];
        let mut i = 0;
        while i < parts.len() {
            let [x, y, z] = parts[i].min;
            let [a, b, c] = parts[i].max;
            let upright = match pose / 4 {
                1 => piece([x, z, 16 - b], [a, c, 16 - y]),
                2 => piece([x, 16 - b, z], [a, 16 - y, c]),
                _ => parts[i],
            };
            parts[i] = rotate(upright, pose % 4);
            i += 1;
        }
        parts
    }
    static MODELS: [[Bounds; 11]; 12] = {
        let mut models = [build(0); 12];
        let mut i = 1;
        while i < 12 {
            models[i] = build(i as u8);
            i += 1;
        }
        models
    };
    let (mount, turn) = block.workshop_pose().unwrap();
    &MODELS[usize::from(mount * 4 + turn)]
}

// Keep the pickable supports and draw the nearer one last in the slot.

// The clapper, flared lip and stepped crown rotate together around the yoke.
fn bell_parts(block: Block, shape: &Shape) -> &'static [Bounds] {
    use std::sync::OnceLock;
    static BELLS: [OnceLock<Vec<Bounds>>; 16] = [const { OnceLock::new() }; 16];
    let (turn, mount, _) = block.bell_state().unwrap();
    BELLS[turn as usize + 4 * mount as usize].get_or_init(|| {
        let mut parts = vec![
            piece([7, 2, 7], [9, 4, 9]),
            piece([4, 4, 4], [12, 6, 12]),
            piece([5, 6, 5], [11, 12, 11]),
            piece([6, 12, 6], [10, 13, 10]),
        ];

        for &part in &shape.parts()[2..] {
            let mut part = part;
            // Ease the stone piers back one unit for daylight on
            // either side of the skirt. Keep the yoke in contact.
            let axis = 2 * usize::from(turn % 2);
            if part.min[1] == 0 {
                if part.min[axis] == 0 {
                    part.max[axis] = 3;
                } else {
                    part.min[axis] = 13;
                }
            } else if part.min[axis] == 4 && part.max[axis] == 12 {
                part.min[axis] = 3;
                part.max[axis] = 13;
            }
            if part.min[1] == 0 && part.min[axis] == 0 {
                parts.insert(0, part);
            } else {
                parts.push(part);
            }
        }
        parts
    })
}

// Shear the reading desk and the very top of its post together. The
// low edge faces the reader. The cover stays inside the block above it.
pub(crate) fn lectern_rise(block: Block, x: f32, y: f32, z: f32) -> f32 {
    let Some((turn, _, _)) = block.lectern_state() else {
        return 0.;
    };
    if y < 10. {
        return 0.;
    }
    let depth = match turn {
        0 => z,
        1 => 16. - x,
        2 => 16. - z,
        _ => x,
    };
    depth * 2. / 16.
}
// A cut branch retains short stubs. Placed plants instead use the
// actual neighbors and full-length arms from the collision resolver.
pub(crate) fn portable_parts(block: Block, shape: &Shape) -> &[Bounds] {
    const CUTTING: [Bounds; 5] = [
        piece([1, 4, 4], [3, 12, 12]),
        piece([4, 4, 1], [12, 12, 3]),
        piece([3, 1, 3], [13, 15, 13]),
        piece([4, 4, 13], [12, 12, 15]),
        piece([13, 4, 4], [15, 12, 12]),
    ];
    if block == Block::ChorusPlant {
        &CUTTING
    } else {
        visual_parts(block, shape)
    }
}

// Each flower has six raised petals. The center reaches both vertical
// boundaries. Far petals precede the core for the depthless slot painter.
const COROLLA: [Bounds; 5] = [
    piece([0, 2, 2], [2, 14, 14]),
    piece([2, 2, 0], [14, 14, 2]),
    piece([2, 0, 2], [14, 16, 14]),
    piece([2, 2, 14], [14, 14, 16]),
    piece([14, 2, 2], [16, 14, 14]),
];

// The shoulder and glass follow the picking boxes exactly. A freely
// standing lamp has a small bail. A suspended one hangs by two linked
// loops with perpendicular openings up to the underside of its support.
const LANTERN: [Bounds; 5] = [
    piece([5, 0, 5], [11, 7, 11]),
    piece([6, 7, 6], [10, 9, 10]),
    piece([6, 9, 7], [7, 10, 8]),
    piece([9, 9, 7], [10, 10, 8]),
    piece([6, 10, 7], [10, 11, 8]),
];
const HANGING: [Bounds; 9] = [
    piece([5, 1, 5], [11, 8, 11]),
    piece([6, 8, 6], [10, 10, 10]),
    piece([6, 10, 7], [7, 13, 8]),
    piece([9, 10, 7], [10, 13, 8]),
    piece([6, 13, 7], [10, 14, 8]),
    piece([7, 12, 6], [8, 13, 10]),
    piece([7, 13, 6], [8, 16, 7]),
    piece([7, 13, 9], [8, 16, 10]),
    piece([7, 15, 7], [8, 16, 9]),
];

// The lightning rod ends in a substantial copper terminal. The end rod
// has a thin ceramic foot at the opposite end of its axis.
const RODS: [[Bounds; 2]; 6] = rods(4);
const END_RODS: [[Bounds; 2]; 6] = rods(2);
const fn rods(depth: u8) -> [[Bounds; 2]; 6] {
    [
        rod(0, true, depth),
        rod(0, false, depth),
        rod(1, true, depth),
        rod(1, false, depth),
        rod(2, true, depth),
        rod(2, false, depth),
    ]
}
const fn rod(axis: usize, positive: bool, depth: u8) -> [Bounds; 2] {
    let (base, end, edge) = if positive {
        (0, 16 - depth, 16)
    } else {
        (depth, 16, 0)
    };

    let mut stem = piece([7; 3], [9; 3]);
    stem.min[axis] = base;
    stem.max[axis] = end;
    let mut cap = piece([6; 3], [10; 3]);
    cap.min[axis] = if positive { end } else { edge };
    cap.max[axis] = if positive { edge } else { base };
    [stem, cap]
}

// The middle loop passes through both end loops. Each occupies a
// separate set of texels within the four-pixel collision column.
const CHAINS: [[Bounds; 12]; 3] = [chain(0), chain(1), chain(2)];
const fn chain(axis: usize) -> [Bounds; 12] {
    let mut parts = [
        piece([6, 0, 7], [10, 1, 8]),
        piece([6, 1, 7], [7, 5, 8]),
        piece([9, 1, 7], [10, 5, 8]),
        piece([6, 5, 7], [10, 6, 8]),
        piece([7, 4, 6], [8, 5, 10]),
        piece([7, 5, 6], [8, 11, 7]),
        piece([7, 5, 9], [8, 11, 10]),
        piece([7, 11, 6], [8, 12, 10]),
        piece([6, 10, 7], [10, 11, 8]),
        piece([6, 11, 7], [7, 15, 8]),
        piece([9, 11, 7], [10, 15, 8]),
        piece([6, 15, 7], [10, 16, 8]),
    ];
    let mut i = 0;
    while i < parts.len() {
        parts[i].min.swap(1, axis);
        parts[i].max.swap(1, axis);
        i += 1;
    }
    parts
}

// In perspective the far lattice is visible through the near one. Keep
// its inward faces one texel clear of the ground and adjoining blocks.
// The small inventory projection only needs the outer silhouette.
pub(crate) fn mesh_parts(block: Block, parts: &[Bounds]) -> impl Iterator<Item = (&Bounds, bool)> {
    const LINING: Bounds = piece([1; 3], [15; 3]);
    parts
        .iter()
        .map(|part| (part, false))
        .chain(matches!(block.launch_id(), 52 | 227 | 4318 | 4319).then_some((&LINING, true)))
}

// Rounded stair steps at the shoulders and crown. Draw disjoint strips
// from back to front so the slot painter can use the same ordering.
const EGG: [Bounds; 39] = {
    // Bottom, top, edge inset and corner radius, in sixteenths of a block.
    let bands = [
        (0, 1, 4, 2),
        (1, 3, 2, 3),
        (3, 8, 1, 3),
        (8, 11, 2, 3),
        (11, 13, 3, 2),
        (13, 15, 4, 2),
        (15, 16, 6, 1),
    ];
    let mut result = [piece([0; 3], [0; 3]); 39];
    let mut row = 0;
    let mut i = 0;
    while i < bands.len() {
        let (base, top, inset, cut) = bands[i];
        let rim: u8 = inset + cut;
        let mut z = inset;
        while z < 16 - inset {
            let start = inset + rim.saturating_sub(z) + rim.saturating_sub(15 - z);
            let next = if z == rim { 16 - rim } else { z + 1 };
            result[row] = piece([start, base, z], [16 - start, top, next]);
            row += 1;
            z = next;
        }
        i += 1;
    }
    result
};

// The foot steps back to touch the wall. Fire tapers to a single
// offset texel. The wider redstone gem has a flat two-by-two crown.

const TORCHES: [[Bounds; 5]; 5] = torches(false);
const REDSTONE_TORCHES: [[Bounds; 5]; 5] = torches(true);
const fn torches(gem: bool) -> [[Bounds; 5]; 5] {
    [
        torch(8, 4, 2, 8, 1, gem),
        torch(8, 4, 14, 8, 15, gem),
        torch(2, 4, 8, 1, 8, gem),
        torch(14, 4, 8, 15, 8, gem),
        torch(8, 0, 8, 8, 8, gem),
    ]
}
const fn torch(x: u8, y: u8, z: u8, foot_x: u8, foot_z: u8, gem: bool) -> [Bounds; 5] {
    let edge = gem as u8;
    let shoulder = 1 + edge;
    [
        piece([foot_x - 1, y, foot_z - 1], [foot_x + 1, y + 4, foot_z + 1]),
        piece([x - 1, y + 4, z - 1], [x + 1, y + 7, z + 1]),
        piece([x - 1, y + 7, z - 1], [x + 1, y + 8, z + 1]),
        piece(
            [x - shoulder, y + 8, z - shoulder],
            [x + shoulder, y + 10, z + shoulder],
        ),
        piece([x - 1, y + 10, z - edge], [x + edge, y + 11, z + 1]),
    ]
}

// The rungs project one texel through both rails. Split them at the
// mortises so every exposed face has a single owner.
const fn ladder(along_z: bool, offset: u8) -> [Bounds; 14] {
    let mut result = [piece([0; 3], [0; 3]); 14];
    let mut i = 0;
    while i < 14 {
        let (x0, x1, y0, y1) = if i < 2 {
            let start = 1 + 12 * i;
            (start, start + 2, 0, 16)
        } else {
            let y = (i - 2) / 3 * 4 + 1;
            let (a, b) = match (i - 2) % 3 {
                0 => (0, 1),
                1 => (3, 13),
                _ => (15, 16),
            };
            (a, b, y, y + 2)
        };

        result[i as usize] = if along_z {
            Bounds {
                min: [offset, y0, x0],
                max: [offset + 2, y1, x1],
            }
        } else {
            Bounds {
                min: [x0, y0, offset],
                max: [x1, y1, offset + 2],
            }
        };
        i += 1;
    }
    result
}

// Thin exposed ends need the edge material, not a narrow slice
// through the holes of a broad panel. This applies after rotation.
pub(crate) fn part_face(block: Block, part: &Bounds, axis: usize, positive: bool) -> u32 {
    let span = if axis == 1 {
        16
    } else {
        part.max[2 - axis] - part.min[2 - axis]
    };
    match block.launch_id() {
        // The head's local rim is four texels wide on every axis. The
        // narrow rod samples the middle four texels of the collar instead.
        34 => {
            let d = block.head_direction().unwrap_or([0, 1, 0]);
            if part.min.iter().filter(|&&lo| lo == 6).count() == 2 {
                2
            } else {
                u32::from(d[axis] == 0)
            }
        }
        4380 => match part.min[1] {
            0 => 0,
            3 => 1,
            _ => 2,
        },
        4254 if part.min[1] >= 12 => 3,
        4284 => {
            // The top sheet carries the board traces and all three caps.
            if axis == 1 {
                if part.min[1] == 0 && !positive { 3 } else { 1 }
            } else if part.min[1] == 0
                || part.min[0] + part.max[0] == 16
                || part.min[2] + part.max[2] == 16
            {
                0
            } else {
                2
            }
        }
        4288 => match part.min[1] {
            0 => 1,
            13 => 2,
            _ => 0,
        },
        4289 if axis == 1 => {
            if positive && part.min[1] == 0 {
                2
            } else {
                1
            }
        }
        4289 => 0,
        4290 if axis == 1 => {
            if positive && part.min[1] >= 10 {
                1
            } else {
                2
            }
        }
        4290 => 0,
        4296..=4298 if axis == 1 => {
            if positive && part.max[1] == 16 {
                1
            } else {
                2
            }
        }
        4299 => {
            let axle = usize::from(block.workshop_pose().unwrap().1 % 2) * 2;
            if part.max[axle] - part.min[axle] == 8 {
                u32::from(axis != axle)
            } else {
                2
            }
        }
        // The two nostrils sit on the eye row. Use the back of the
        // skull for their upright ends to avoid a second pair of eyes.
        4321 if part.min[1] == 5 && axis == 2 => 3,
        // The exposed jaw lining should not repeat the nostrils above it.
        4321 if part.min == [5, 2, 9] && axis == 1 => 4,
        // Only the drum bears the input stripe. Animate the feelers on
        // the input side in sync with the other three sides.
        4329 if axis != 1 && part.min[1] >= 8 => 2,
        4329 if axis == 1 && !positive && part.min[1] == 0 => 3,
        // Keep the inward steps on the horns separate from the exposed
        // drumhead. Otherwise every hook paints a square onto the throat.
        4333 if axis == 1 && part.min[1] >= 8 => 3,
        // Chain links have distinct projected planes along all three axes.
        214 | 254 => axis as u32,
        4354..=4366 => super::shelves::face(block, part, axis, positive),
        4246 | 4247 => super::hearth::face(part, axis, positive),
        // The icon samples the collar on face two. Reserve the fourth
        // selector for the underside in world and carried meshes.
        4328 if axis != 1 && part.min[1] >= 16 => {
            // The inside of the mouth samples the dark strip below the
            // panel so the bright glaze only catches the exposed rim.
            if (positive && part.max[axis] == 6) || (!positive && part.min[axis] == 10) {
                0
            } else {
                2
            }
        }
        4177 => {
            // The purple foot is the wide end. The opposite terminal
            // is white, even when the shaft points sideways or down.
            let facing = block.end_rod_facing().unwrap();
            if part.max.iter().zip(part.min).all(|(hi, lo)| *hi - lo <= 4) {
                2
            } else {
                u32::from(facing[axis] == if positive { 1 } else { -1 })
            }
        }
        221 => {
            let facing = block.rod_facing().unwrap();
            if part.max.iter().zip(part.min).any(|(hi, lo)| *hi - lo > 4) {
                0
            } else if facing[axis] == if positive { 1 } else { -1 } {
                1
            } else {
                2
            }
        }
        50 | 75 | 76 | 223 | 4176 => match part.min[1] {
            0 | 4 => 0,
            8 if part.max[1] == 11 => 0,
            7 | 11 => 2,
            _ => 1,
        },
        // The azalea stem uses the bark tile on all sides. The canopy
        // has matching upper and lower leaf faces.
        191 | 192 if part.min[1] == 0 => 2,
        191 | 192 => u32::from(axis == 1),

        117 if axis == 1 && !super::brewing::bottle(part) => {
            if positive {
                1
            } else {
                2
            }
        }
        117 if part.min[1] == 9 => 2,
        // The height marks belong inside the kettle. Keep the outer
        // casting unbroken, including its narrow feet.
        118 if axis != 1
            && part.min[1] == 5
            && ((part.max[axis] == 2 && positive) || (part.min[axis] == 14 && !positive)) =>
        {
            2
        }

        64 | 71 | 228 if span == 3 || axis == 1 => 2,
        96 | 229 | 4275 if block.is_open_trapdoor() => {
            if span == 3 || axis == 1 {
                return 2;
            }
            // A lower hatch folds up, placing its top against the mount.
            // An upper hatch folds down, exposing the opposite face.
            let toward_mount = (block.hatch_side().unwrap()[axis] > 0) == positive;
            u32::from(toward_mount == block.is_upper_hatch())
        }
        65 if axis != 1 => {
            if part.max[axis] - part.min[axis] == 2 && matches!(part.min[axis], 0 | 7 | 14) {
                0
            } else {
                2
            }
        }
        // The middle of a glass run is part of the clear span. Slice
        // through its side instead of painting a solid end cap down
        // each joint, including the single unconnected stained pane.
        102 | 160 if span == 2 && part.max[axis] - part.min[axis] == 2 => 0,
        101 | 102 | 160 | 226 if span == 2 => 2,
        _ => super::face_index(block, axis, positive),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_voxel::shape;

    #[test]
    fn pane_joints_transmit_the_side_texture_and_keep_the_external_caps() {
        for block in [Block::GlassPane, Block::BlueStainedGlassPane] {
            for neighbors in [[Block::Air; 4], [block; 4]] {
                let cut = shape::at(block, neighbors, false);
                let parts = visual_parts(block, &cut);
                for part in parts {
                    for axis in [0, 2] {
                        let side = part.max[axis] - part.min[axis] == 2;
                        let face = part_face(block, part, axis, true);
                        assert_eq!(face, if side { 0 } else { 2 });
                    }
                }
            }
        }
    }

    #[test]
    fn detailed_silhouettes_are_solid_inside_and_stay_within_one_cell() {
        for block in Block::ALL.iter().copied().filter(|b| {
            matches!(
                b.launch_id(),
                26 | 50 | 75 | 76 | 117 | 118 | 122 | 221 | 223 | 4173 | 4176 | 4177
            )
        }) {
            let shape = shape::at(block, [Block::Air; 4], false);
            let parts = visual_parts(block, &shape);
            let mut filled = [[[false; 16]; 16]; 16];
            for p in parts {
                for i in 0..3 {
                    assert!(p.min[i] < p.max[i] && p.max[i] <= 16);
                }
                for x in p.min[0]..p.max[0] {
                    for y in p.min[1]..p.max[1] {
                        for z in p.min[2]..p.max[2] {
                            let cell = &mut filled[usize::from(y)][usize::from(x)][usize::from(z)];
                            assert!(!*cell, "{block:?} overlap at {x},{y},{z}");
                            *cell = true;
                        }
                    }
                }
            }
            let area = |y: usize| filled[y].iter().flatten().filter(|&&b| b).count();
            match block.launch_id() {
                26 if block.bed_turn().is_some() => {
                    assert_eq!(area(0), 18);
                    assert_eq!(area(4), 14 * 16);
                    assert_eq!(area(8), 16 * 16);
                    let cover = if block.is_bed_head() {
                        14 * 7 + 16 * 3
                    } else {
                        0
                    };
                    assert_eq!(area(9), cover);
                    assert_eq!(area(10), 0);
                    for part in parts {
                        let material = super::super::part_material(block, part);
                        if material == Block::Wool {
                            assert!(block.is_bed_head());
                            assert!(shape.parts().contains(part));
                        }
                    }
                }
                4173 => {
                    assert_eq!(area(0), 14 * 16);
                    assert!(area(3) > area(0));
                    assert_eq!(area(7), if block.is_bed_head() { 14 * 7 } else { 0 });
                    assert_eq!(area(8), 0);
                }
                122 => {
                    assert!(
                        area(0) < area(3)
                            && area(3) > area(9)
                            && area(9) > area(13)
                            && area(13) > area(15)
                    );
                    assert!(filled.iter().all(|row| row[8][8]));
                }
                118 => {
                    assert_eq!(area(0), 4 * 4 * 4);
                    assert_eq!(area(4), 16 * 16);
                    assert_eq!(area(5), 16 * 16 - 12 * 12);
                }
                117 => {
                    let mask = block.brewing_wells().unwrap();
                    for (slot, (x, z)) in [(8, 13), (13, 8), (8, 3)].into_iter().enumerate() {
                        assert!(filled[11][x][z]);
                        assert_eq!(filled[4][x][z], mask & (1 << slot) != 0);
                    }
                }
                _ => {
                    let envelope = shape.parts()[0];
                    for p in parts {
                        for i in 0..3 {
                            assert!(p.min[i] >= envelope.min[i] && p.max[i] <= envelope.max[i]);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn mounted_wheels_and_sloping_desks_keep_contact_without_overlapping() {
        for &b in Block::ALL {
            if !matches!(b.launch_id(), 4290 | 4299) {
                continue;
            }
            let shape = shape::item(b);
            let model = visual_parts(b, &shape);
            for (i, part) in model.iter().enumerate() {
                for axis in 0..3 {
                    assert!(part.min[axis] < part.max[axis] && part.max[axis] <= 16);
                }
                for neighbor in &model[..i] {
                    assert!(
                        (0..3).any(|axis| part.max[axis] <= neighbor.min[axis]
                            || neighbor.max[axis] <= part.min[axis]),
                        "{b:?} {part:?} {neighbor:?}"
                    );
                }
            }
            if b.lectern_state().is_some() {
                let lip = model[3];
                for [x, y, z] in [lip.min, lip.max].map(|p| p.map(f32::from)) {
                    assert!(lectern_rise(b, x, y, z) <= 0.25);
                }
            } else {
                let axis = usize::from(b.workshop_pose().unwrap().1 % 2) * 2;
                let a = model[1];
                let drum = model[5];
                assert!(a.max[axis] == drum.min[axis] || a.min[axis] == drum.max[axis]);
                assert_eq!(part_face(b, &drum, axis, true), 0);
                assert_eq!(part_face(b, &a, axis, true), 2);
            }
        }
    }

    #[test]
    fn fixtures_keep_their_mounts_and_contact_faces_in_world_and_portable_models() {
        use crate::terrain::{face_tile, partial_block, tile_index};
        use crate::textures::fixtures;
        let mut counts = [0; 3];
        for &b in Block::ALL {
            let id = b.launch_id();
            if !matches!(id, 4174..=4177 | 4179..=4186) {
                continue;
            }
            assert!(partial_block(b), "{b:?}");
            let shape = shape::at(b, [Block::Air; 4], false);
            let parts = visual_parts(b, &shape);
            let hanging = b.lantern_hanging();
            for face in 0..3 {
                let expected = if hanging == Some(true) && face == 0 {
                    fixtures::hanging(id)
                } else {
                    fixtures::selector(id, face)
                };
                assert_eq!(Some(tile_index(face_tile(b, face))), expected, "{b:?}");
            }
            if let Some(hung) = hanging {
                counts[0] += 1;
                assert_eq!(&parts[..2], shape.parts());
                assert_eq!(parts[0].min[1], u8::from(hung));
                let top = parts.iter().map(|p| p.max[1]).max().unwrap();
                assert_eq!(top, if hung { 16 } else { 11 }, "{b:?}");
                for layer in u8::from(hung)..top {
                    assert!(parts.iter().any(|p| p.min[1] <= layer && layer < p.max[1]));
                }
                for (i, p) in parts.iter().enumerate() {
                    for earlier in &parts[..i] {
                        assert!(
                            (0..3)
                                .any(|k| p.max[k] <= earlier.min[k] || p.min[k] >= earlier.max[k]),
                            "{b:?} overlap"
                        );
                    }
                }
            } else if let Some(dir) = b.end_rod_facing() {
                counts[1] += 1;
                let axis = dir.iter().position(|&x| x != 0).unwrap();
                let high = dir[axis] > 0;
                let [shaft, collar] = parts else {
                    panic!("missing collar on {b:?}")
                };
                assert_eq!(part_face(b, shaft, axis, high), 1);
                assert_eq!(part_face(b, shaft, (axis + 1) % 3, true), 0);
                assert_eq!(part_face(b, collar, axis, !high), 2);
                assert_eq!(collar.min[axis], if high { 0 } else { 14 });
                assert_eq!(shaft.min[axis], if high { 2 } else { 0 });
            } else {
                counts[2] += 1;
                let torch = Block::Torch.attached(b.support().unwrap()).unwrap();
                let other = shape::at(torch, [Block::Air; 4], false);
                assert_eq!(parts, visual_parts(torch, &other));
                assert_eq!(part_face(b, parts.last().unwrap(), 1, true), 1);
            }
        }
        assert_eq!(counts, [40, 6, 5]);
    }

    #[test]
    fn hanging_lanterns_share_a_face_with_the_bottom_link_of_a_vertical_chain() {
        // A shared edge can look connected head-on but leaves the loop open.
        assert!(HANGING.iter().any(|bail| {
            bail.max[1] == 16
                && CHAINS[1].iter().any(|link| {
                    link.min[1] == 0
                        && [0, 2]
                            .into_iter()
                            .all(|i| bail.min[i] < link.max[i] && link.min[i] < bail.max[i])
                })
        }));
    }

    #[test]
    fn torch_feet_touch_their_support_on_every_face() {
        for support in [[0, -1, 0], [0, 0, -1], [0, 0, 1], [-1, 0, 0], [1, 0, 0]] {
            let block = Block::Torch.attached(support).unwrap();
            let shape = shape::at(block, [Block::Air; 4], false);
            let foot = visual_parts(block, &shape)[0];
            let axis = support.iter().position(|&d| d != 0).unwrap();
            if support[axis] < 0 {
                assert_eq!(foot.min[axis], 0, "{block:?}");
            } else {
                assert_eq!(foot.max[axis], 16, "{block:?}");
            }
        }
    }

    #[test]
    fn ladder_rails_and_rungs_stay_in_the_sheet_at_every_attachment() {
        for &b in Block::ALL.iter().filter(|b| b.launch_id() == 65) {
            for s in [shape::item(b), shape::at(b, [Block::Air; 4], false)] {
                let envelope = s.parts()[0];
                let parts = visual_parts(b, &s);
                assert_eq!(parts.len(), 14);
                for p in parts {
                    for axis in 0..3 {
                        assert!(p.min[axis] >= envelope.min[axis]);
                        assert!(p.max[axis] <= envelope.max[axis]);
                        assert!(p.min[axis] < p.max[axis]);
                    }
                }
                let axis = if envelope.max[0] - envelope.min[0] == 2 {
                    0
                } else {
                    2
                };
                assert_eq!(part_face(b, &parts[0], axis, true), 0);
                assert_eq!(part_face(b, &parts[0], 2 - axis, true), 2);
            }
        }
    }

    #[test]
    fn earthen_pot_has_an_open_neck_and_a_solid_inset_body_in_every_pose() {
        use rustcraft_voxel::shape;
        for &block in Block::ALL.iter().filter(|b| b.launch_id() == 4328) {
            let shape = shape::at(block, [Block::Air; 4], false);
            assert_eq!(shape.parts(), &POT[..1]);
            assert_eq!(visual_parts(block, &shape), POT);
            for (part, axis, inside) in [(5, 2, true), (6, 0, true), (7, 0, false), (8, 2, false)] {
                assert_eq!(part_face(block, &POT[part], axis, inside), 0);
                assert_eq!(part_face(block, &POT[part], axis, !inside), 2);
            }
            let mut filled = [[[false; 16]; 16]; 19];
            for part in POT {
                for y in part.min[1]..part.max[1] {
                    for z in part.min[2]..part.max[2] {
                        for x in part.min[0]..part.max[0] {
                            let cell = &mut filled[y as usize][z as usize][x as usize];
                            assert!(!*cell);
                            *cell = true;
                        }
                    }
                }
            }
            for (y, layer) in filled.iter().enumerate() {
                assert_eq!(
                    layer.iter().flatten().filter(|&&b| b).count(),
                    match y {
                        0..=15 => 14 * 14,
                        16 => 6 * 6 - 4 * 4,
                        _ => 8 * 8 - 4 * 4,
                    }
                );
                assert_eq!(layer[8][8], y < 16);
            }
        }
    }
}

#[test]
fn both_gate_leaves_have_openings_through_every_turn_and_wall_offset() {
    use rustcraft_voxel::shape;
    let mut count = 0;
    for &b in Block::ALL.iter().filter(|b| b.launch_id() == 107) {
        count += 1;
        for wall in [Block::Air, Block::CobblestoneWall] {
            let shape = shape::at(b, [wall; 4], false);
            let model = visual_parts(b, &shape);
            let open = b.is_open_gate();
            let dip = if wall.is_air() { 0 } else { 3 };
            assert_eq!(model.len(), if open { 8 } else { 5 });
            let mut filled = [false; 4096];
            for p in model {
                for axis in 0..3 {
                    assert!(p.min[axis] < p.max[axis] && p.max[axis] <= 16);
                }
                for x in p.min[0]..p.max[0] {
                    for y in p.min[1]..p.max[1] {
                        for z in p.min[2]..p.max[2] {
                            let index = usize::from(x) + 16 * usize::from(z) + 256 * usize::from(y);
                            assert!(!filled[index], "{b:?} overlap");
                            filled[index] = true;
                        }
                    }
                }
            }
            let band = |y: usize| {
                filled[256 * y..256 * (y + 1)]
                    .iter()
                    .filter(|p| **p)
                    .count()
            };
            assert_eq!(band(14 - dip), 16);
            assert_eq!(band(15 - dip), 0);
            assert_eq!(band(12 - dip), 16 + 24);
            assert_eq!(band(9 - dip), 16 + 8);
            assert_eq!(filled[8 + 16 * 8 + 256 * (9 - dip)], !open);
        }
    }
    assert_eq!(count, 8 * rustcraft_voxel::wood::ALL.len());
}

#[test]
fn only_the_inward_pocket_of_the_hive_opening_is_empty() {
    let mut checked = 0;
    for &home in Block::ALL {
        let Some(normal) = home.hive_face() else {
            continue;
        };
        let axis = if normal[0] == 0 { 2 } else { 0 };
        let dry = entrance(home.with_honey(0).unwrap());
        let filled = entrance(home);
        assert_eq!(filled.len(), 5);
        assert_eq!(filled[..2], dry[..2]);
        assert_eq!(filled[3..], dry[3..]);
        let mut pocket = dry[2];
        if home.honey() == Some(5) {
            if normal[axis] < 0 {
                pocket.min[axis] -= 1;
            } else {
                pocket.max[axis] += 1;
            }
        }
        assert_eq!(filled[2], pocket);
        if normal == [0, 0, 1] {
            // In the slot the pocket must sit behind the near wall and cap.
            assert_eq!(filled[1].max[0], pocket.min[0]);
            assert_eq!(filled[3].min[0], pocket.max[0]);
            assert_eq!(filled[4].min[1], pocket.max[1]);
        }
        let depth = if home.honey() == Some(5) { 1 } else { 2 };
        let (margin, floor) = if home.launch_id() == 236 {
            (5, 9)
        } else {
            (3, 11)
        };
        let mut occupied = [false; 4096];
        for b in visual_parts(home, &rustcraft_voxel::shape::item(home)) {
            for x in b.min[0]..b.max[0] {
                for y in b.min[1]..b.max[1] {
                    for z in b.min[2]..b.max[2] {
                        let at = usize::from(x) + 16 * usize::from(y) + 256 * usize::from(z);
                        assert!(!occupied[at]);
                        occupied[at] = true;
                    }
                }
            }
        }
        for (i, full) in occupied.into_iter().enumerate() {
            let p = [i % 16, i / 16 % 16, i / 256];
            let d = if normal[axis] < 0 {
                p[axis]
            } else {
                15 - p[axis]
            };
            let entry = d < depth
                && (floor..floor + 2).contains(&p[1])
                && (margin..16 - margin).contains(&p[2 - axis]);
            assert_ne!(full, entry, "{home:?} at {p:?}");
        }
        checked += 1;
    }
    assert_eq!(checked, 48);
}
