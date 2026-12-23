//! A tree is anchored at the northwest sapling. Terrain can clip the same
//! shape against each column independently. Growth can inspect it first.
use crate::Block;

#[derive(Clone, Copy)]
pub struct Tree {
    pub height: i32,
    pub clearance: i32,
    pub radius: i32,
    wood: Block,
    leaves: Block,
    wide: bool,
    bend: [i32; 3],
}

impl Tree {
    pub fn from_sapling(sapling: Block, wide: bool, seed: u64) -> Option<Self> {
        use Block::*;
        // Minimum trunk/crown height, free cells above, radius of the
        // required column. Crowns may extend farther than this column.
        let (base, clearance, radius) = match (sapling, wide) {
            (Sapling, false) => (4, 5, 1),
            (SpruceSapling, false) => (6, 6, 2),
            (SpruceSapling, true) => (14, 14, 2),
            (BirchSapling, false) => (5, 6, 1),
            (JungleSapling, false) => (4, 5, 1),
            (JungleSapling, true) => (11, 11, 2),
            (AcaciaSapling, false) => (6, 6, 2),
            (DarkOakSapling | PaleOakSapling, true) => (7, 7, 1),
            (MangrovePropagule, false) => (6, 6, 2),
            (CherrySapling, false) => (7, 8, 2),
            (PoplarSapling, false) => (7, 7, 1),
            _ => return None,
        };
        let species = u64::from(sapling.variant());
        let shade = if sapling == PoplarSapling {
            species + (seed >> 8) % 3
        } else {
            species
        };
        Some(Self {
            height: base + (seed & 1) as i32,
            clearance,
            radius,
            wood: Block::from_item(17, species)?,
            leaves: Block::from_item(18, shade)?,
            wide,
            bend: [[1, 0, 0], [0, 0, 1], [-1, 0, 0], [0, 0, -1]][(seed >> 1) as usize & 3],
        })
    }

    fn crown(self, depth: i32) -> i32 {
        use Block::*;
        match self.wood {
            SpruceLog if self.wide => [1, 1, 2, 1, 2, 3, 1, 2, 3, 2, 3].get(depth as usize),
            SpruceLog => [1, 1, 2, 1, 2].get(depth as usize),
            PoplarLog => [1, 1, 2, 2, 2, 1].get(depth as usize),
            AcaciaLog => [2, 3].get(depth as usize),
            CherryLog => [2, 3, 3, 2].get(depth as usize),
            JungleLog if self.wide => [2, 3, 3].get(depth as usize),
            DarkOakLog | PaleOakLog | MangroveLog => [1, 2, 3, 2].get(depth as usize),
            _ => [1, 2, 2, 2].get(depth as usize),
        }
        .copied()
        .unwrap_or(0)
    }

    /// Opt in only when generating a natural pale oak. Keep sapling growth
    /// and older terrain on visit(), with no natural hearts.
    pub fn visit_pale(self, bits: u64, mut emit: impl FnMut([i32; 3], Block)) {
        if self.wood != Block::PaleOakLog || !(bits >> 40).is_multiple_of(10) {
            self.visit(emit);
            return;
        }
        let center = self.height - 2;
        self.visit(|p @ [x, y, z], b| {
            let block = match x.abs() + (y - center).abs() + z.abs() {
                0 => Block::creaking_heart(1, 1, true),
                1 => Block::PaleOakLog,
                _ => b,
            };
            emit(p, block);
        });
    }

    /// Emit each occupied cell once. Boughs have cut ends on the exposed
    /// horizontal faces, and the top layer covers the end of the trunk.
    pub fn visit(self, mut emit: impl FnMut([i32; 3], Block)) {
        let [dx, _, dz] = self.bend;
        let extra = i32::from(self.wide);
        for y in 0..=self.height {
            let depth = self.height - y;
            let bent = self.wood == Block::AcaciaLog && depth <= 3;
            let offset = if bent { 1 } else { 0 };
            let r = self.crown(depth);
            let fork = self.wood == Block::CherryLog && depth == 2;
            let horizontal = fork || (bent && depth == 3);
            let reach = r.max(i32::from(horizontal));
            for z in -reach..=reach + extra {
                for x in -reach..=reach + extra {
                    let axis = x * dx + z * dz;
                    let cross = x * dz - z * dx;
                    let a = (x - x.clamp(0, extra)).abs();
                    let b = (z - z.clamp(0, extra)).abs();
                    let block = if depth > 0 && a == 0 && b == 0 {
                        self.wood
                    } else if horizontal
                        && cross == 0
                        && (if fork { axis.abs() <= 2 } else { axis == -1 })
                    {
                        self.wood.attached(self.bend).unwrap()
                    } else if a.max(b) <= r && a + b < r * 2 {
                        self.leaves
                    } else {
                        continue;
                    };
                    emit([x + offset * dx, y, z + offset * dz], block);
                }
            }
        }
    }
}

/// Visit one crooked oak trunk and the two kinds of azalea leaves.
/// Positions are relative to the sapling. Terrain and bone meal use
/// the same branches and neither has to allocate a second tree.
pub fn azalea(seed: u64, mut emit: impl FnMut([i32; 3], Block)) {
    use Block::*;
    let [x, z] = [[1, 0], [-1, 0], [0, 1], [0, -1]][(seed >> 16) as usize % 4];
    for p in [
        [0, 0, 0],
        [0, 1, 0],
        [0, 2, 0],
        [x, 2, z],
        [x, 3, z],
        [x, 4, z],
        [-x, 4, -z],
    ] {
        emit(p, Log);
    }
    for y in 3..=5 {
        let r: i32 = if y == 5 { 1 } else { 2 };
        for dx in -r..=r {
            for dz in -r..=r {
                if dx.abs() + dz.abs() > r + 1
                    || (y <= 4 && [dx, dz] == [x, z])
                    || (y == 4 && [dx, dz] == [-x, -z])
                {
                    continue;
                }
                let fleck = crate::climate::hash(seed ^ 0x5a68, dx.into(), y.into(), dz.into());
                let leaf = if fleck.is_multiple_of(4) {
                    FloweringAzaleaLeaves
                } else {
                    AzaleaLeaves
                };
                emit([dx, y, dz], leaf);
            }
        }
    }
}
