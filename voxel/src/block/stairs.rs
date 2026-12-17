//! Stair items identify the material. The world also stores facing,
//! half and water. The corner depends only on neighboring stair states.
use super::Block;
use Block::*;

struct Material {
    source: Block,
    meta: u8,
    lower: Block,
    north: Block,
    upper: Block,
    wet: Block,
    wet_upper: Block,
}

macro_rules! materials {
    ($(($source:ident, $meta:literal, $lower:ident, $north:ident, $upper:ident, $wet:ident, $wet_upper:ident)),+ $(,)?) => {
        &[$(Material {
            source: $source, meta: $meta, lower: $lower, north: $north,
            upper: $upper, wet: $wet, wet_upper: $wet_upper,
        }),+]
    };
}

const MATERIALS: &[Material] = materials![
    (
        Planks,
        0,
        WoodStairs,
        WoodStairsNorth,
        UpperWoodStairs,
        WetWoodStairs,
        WetUpperWoodStairs
    ),
    (
        Cobblestone,
        0,
        CobbleStairs,
        CobbleStairsNorth,
        UpperCobbleStairs,
        WetCobbleStairs,
        WetUpperCobbleStairs
    ),
    (
        Bricks,
        0,
        BrickStairs,
        BrickStairsNorth,
        UpperBrickStairs,
        WetBrickStairs,
        WetUpperBrickStairs
    ),
    (
        StoneBricks,
        0,
        StoneBrickStairs,
        StoneBrickStairsNorth,
        UpperStoneBrickStairs,
        WetStoneBrickStairs,
        WetUpperStoneBrickStairs
    ),
    (
        NetherBricks,
        0,
        NetherStairs,
        NetherStairsNorth,
        UpperNetherStairs,
        WetNetherStairs,
        WetUpperNetherStairs
    ),
    (
        Stone,
        0,
        StoneStairs,
        StoneStairsNorth,
        UpperStoneStairs,
        WetStoneStairs,
        WetUpperStoneStairs
    ),
    (
        MossyCobblestone,
        1,
        MossyCobblestoneStairs,
        MossyCobblestoneStairsNorth,
        UpperMossyCobblestoneStairs,
        WetMossyCobblestoneStairs,
        WetUpperMossyCobblestoneStairs
    ),
    (
        MossyStoneBricks,
        2,
        MossyStoneBrickStairs,
        MossyStoneBrickStairsNorth,
        UpperMossyStoneBrickStairs,
        WetMossyStoneBrickStairs,
        WetUpperMossyStoneBrickStairs
    ),
    (
        Sandstone,
        3,
        SandstoneStairs,
        SandstoneStairsNorth,
        UpperSandstoneStairs,
        WetSandstoneStairs,
        WetUpperSandstoneStairs
    ),
    (
        SmoothSandstone,
        4,
        SmoothSandstoneStairs,
        SmoothSandstoneStairsNorth,
        UpperSmoothSandstoneStairs,
        WetSmoothSandstoneStairs,
        WetUpperSmoothSandstoneStairs
    ),
    (
        EndStoneBricks,
        5,
        EndStoneBrickStairs,
        EndStoneBrickStairsNorth,
        UpperEndStoneBrickStairs,
        WetEndStoneBrickStairs,
        WetUpperEndStoneBrickStairs
    ),
    (
        RedNetherBricks,
        6,
        RedNetherBrickStairs,
        RedNetherBrickStairsNorth,
        UpperRedNetherBrickStairs,
        WetRedNetherBrickStairs,
        WetUpperRedNetherBrickStairs
    ),
    (
        Planks,
        0,
        OakStairs,
        OakStairsNorth,
        UpperOakStairs,
        WetOakStairs,
        WetUpperOakStairs
    ),
    (
        SprucePlanks,
        1,
        SpruceStairs,
        SpruceStairsNorth,
        UpperSpruceStairs,
        WetSpruceStairs,
        WetUpperSpruceStairs
    ),
    (
        BirchPlanks,
        2,
        BirchStairs,
        BirchStairsNorth,
        UpperBirchStairs,
        WetBirchStairs,
        WetUpperBirchStairs
    ),
];

/// Facing is the high side, clockwise from north. The top half is
/// solid on inverted stairs. Either half can hold a water source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stair {
    kind: u8,
    pub facing: u8,
    pub upper: bool,
    pub wet: bool,
}

impl Stair {
    pub const fn source(self) -> Block {
        MATERIALS[self.kind as usize].source
    }

    pub const fn item(self) -> Block {
        MATERIALS[self.kind as usize].lower
    }

    pub const fn meta(self) -> u8 {
        MATERIALS[self.kind as usize].meta
    }

    pub const fn block(self, facing: u8, upper: bool, wet: bool) -> Block {
        let material = &MATERIALS[self.kind as usize];
        let turn = [1, 2, 0, 3][facing as usize];
        let start = match (upper, wet) {
            (false, false) if turn == 0 => return material.lower,
            (false, false) => return Block::ALL[material.north as usize + turn - 1],
            (true, false) => material.upper,
            (false, true) => material.wet,
            (true, true) => material.wet_upper,
        };
        Block::ALL[start as usize + turn]
    }

    /// The low nibble covers the bottom layer, the high one the top.
    pub fn octants(self, neighbors: [Block; 4]) -> u8 {
        let quarters = self.quadrants(neighbors);
        if self.upper {
            0xf0 | quarters
        } else {
            0x0f | (quarters << 4)
        }
    }

    /// Quadrants of the partial layer, in NW, NE, SW, SE bit order.
    /// Side guards avoid notching a straight run. A turn at the high
    /// end removes a quarter before any turn at the low end adds one.
    pub fn quadrants(self, neighbors: [Block; 4]) -> u8 {
        const HALVES: [u8; 4] = [0b0011, 0b1010, 0b1100, 0b0101];
        // Neighbor order in shape::at is west, east, north, south.
        let same_half = |turn: u8| {
            neighbors[[2, 1, 3, 0][turn as usize]]
                .stair()
                .filter(|s| s.upper == self.upper)
                .map(|s| s.facing)
        };
        let side = self.facing;
        let straight = HALVES[side as usize];
        for (end, outer) in [(side, true), (side ^ 2, false)] {
            if let Some(turn) = same_half(end)
                && (turn ^ side) & 1 == 1
                && same_half(if outer { turn ^ 2 } else { turn }) != Some(side)
            {
                let other = HALVES[turn as usize];
                return if outer {
                    straight & other
                } else {
                    straight | other
                };
            }
        }
        straight
    }
}

// Build once, including the five sparse legacy groups. World queries
// never scan the material list, even in a column full of stairs.
const STAIRS: [Option<Stair>; Block::ALL.len()] = {
    let mut table = [None; Block::ALL.len()];
    let mut i = 0;
    while i < MATERIALS.len() * 16 {
        let stair = Stair {
            kind: (i / 16) as u8,
            facing: (i % 4) as u8,
            upper: i & 4 != 0,
            wet: i & 8 != 0,
        };
        let block = stair.block(stair.facing, stair.upper, stair.wet);
        assert!(block.launch_id() == stair.item().launch_id());
        assert!(table[block as usize].is_none());
        table[block as usize] = Some(stair);
        i += 1;
    }
    table
};

impl Block {
    pub const fn stair(self) -> Option<Stair> {
        STAIRS[self as usize]
    }

    pub const fn is_upper_stair(self) -> bool {
        matches!(self.stair(), Some(s) if s.upper)
    }

    pub const fn is_lower_stair(self) -> bool {
        matches!(self.stair(), Some(s) if !s.upper)
    }
}

#[test]
fn all_neighborhoods_rotate_consistently_and_only_join_matching_halves() {
    let material = OakStairs.stair().unwrap();
    let step = BrickStairs.stair().unwrap();
    let rotate = |q: u8| ((q & 1) << 1) | ((q & 2) << 2) | ((q & 8) >> 1) | ((q & 4) >> 2);
    for upper in [true, false] {
        for dir in 0..4 {
            let center = material.block(dir, upper, false).stair().unwrap();
            let turned = material.block((dir + 1) % 4, upper, true).stair().unwrap();
            let mut counts = [0; 5];
            for mut code in 0..9usize.pow(4) {
                let mut sides = [Air; 4];
                let mut next = [Air; 4];
                for (i, j) in [(2, 1), (1, 3), (3, 0), (0, 2)] {
                    let kind = (code % 9) as u8;
                    code /= 9;
                    if kind < 8 {
                        sides[i] = step.block(kind % 4, kind >= 4, true);
                        next[j] = step.block((kind + 1) % 4, kind >= 4, false);
                    }
                }
                let q = center.quadrants(sides);
                assert_eq!(turned.quadrants(next), rotate(q));
                let high = [3, 10, 12, 5][dir as usize];
                let right = rotate(high);
                let left = 15 ^ right;
                let choices = [high, high | right, high | left, high & right, high & left];
                counts[choices.iter().position(|&m| m == q).unwrap()] += 1;
            }
            // 9^4 assignments = absent, four aligned and four opposite half
            // orientations for each neighbor. Side guards veto straight runs.
            assert_eq!(counts, [4241, 512, 512, 648, 648]);
        }
    }
}
