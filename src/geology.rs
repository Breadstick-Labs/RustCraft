//! Materials, bonds, erosion, and the movement and reactions of individual parcels.
use crate::thermal::{DAWN_HEAT, HOT};
use crate::world::{CELL_COUNT, H, W, World};

pub(crate) const EMPTY: u8 = 0;
pub(crate) const ROCK: u8 = 1;
pub(crate) const WATER: u8 = 2;
pub(crate) const SAND: u8 = 3;
pub(crate) const LAVA: u8 = 4;
pub(crate) const STEAM: u8 = 5;
pub(crate) const BASALT: u8 = 6;
pub(crate) const GRAVEL: u8 = 7;
pub(crate) const CLAY: u8 = 8;
pub(crate) const ICE: u8 = 9;
pub(crate) const GLASS: u8 = 10;
pub(crate) const EROSION_LIMIT: u8 = 8;
pub(crate) const LEFT: u8 = 1;
pub(crate) const RIGHT: u8 = 2;
pub(crate) const UP: u8 = 4;
pub(crate) const DOWN: u8 = 8;

pub(crate) fn solid(k: u8) -> bool {
    matches!(k, ROCK | BASALT | CLAY | ICE | GLASS)
}

pub(crate) fn grain(k: u8) -> bool {
    matches!(k, SAND | GRAVEL)
}

pub(crate) fn neighbors(i: usize) -> [(Option<usize>, u8, u8); 4] {
    [
        ((!i.is_multiple_of(W)).then(|| i - 1), LEFT, RIGHT),
        ((i % W + 1 < W).then_some(i + 1), RIGHT, LEFT),
        ((i >= W).then(|| i - W), UP, DOWN),
        ((i + W < CELL_COUNT).then_some(i + W), DOWN, UP),
    ]
}

impl World {
    pub(crate) fn initialize_physics(&mut self) {
        for i in 0..CELL_COUNT {
            self.heat[i] = if self.cells[i] == LAVA {
                HOT
            } else {
                DAWN_HEAT
            };
            self.bonds[i] = 0;
            if solid(self.cells[i]) {
                for (j, bit, _) in neighbors(i) {
                    if j.is_some_and(|j| solid(self.cells[j])) {
                        self.bonds[i] |= bit;
                    }
                }
            }
        }
    }

    pub(crate) fn detach(&mut self, i: usize) {
        for (j, _, opposite) in neighbors(i) {
            if let Some(j) = j {
                self.bonds[j] &= !opposite;
            }
        }
        self.bonds[i] = 0;
    }

    pub(crate) fn replace_material(&mut self, i: usize, k: u8) {
        if self.cells[i] == k {
            return;
        }
        self.detach(i);
        self.cells[i] = k;
        self.erosion[i] = 0;
        if k == LAVA {
            self.heat[i] = HOT;
        }
        if matches!(k, ICE | EMPTY) {
            self.heat[i] = 0;
        }
        if solid(k) {
            for (j, bit, opp) in neighbors(i) {
                if let Some(j) = j
                    && solid(self.cells[j])
                {
                    self.bonds[i] |= bit;
                    self.bonds[j] |= opp;
                }
            }
        }
    }

    pub(crate) fn swap_parcels(&mut self, i: usize, j: usize) {
        self.cells.swap(i, j);
        self.heat.swap(i, j);
        self.erosion.swap(i, j);
        self.bonds.swap(i, j);
    }

    pub(crate) fn move_parcels(&mut self, touched: &mut [bool]) {
        touched.fill(false);
        for y in (0..H).rev() {
            let reverse = self.random() & 1 == 1;
            for col in 0..W {
                let x = if reverse { W - 1 - col } else { col };
                self.move_parcel(x, y, touched);
            }
        }
    }

    fn move_parcel(&mut self, x: usize, y: usize, touched: &mut [bool]) {
        let i = y * W + x;
        let kind = self.cells[i];
        if !matches!(kind, WATER | SAND | LAVA | STEAM | GRAVEL) || touched[i] {
            return;
        }
        let left = (x > 0).then(|| i - 1);
        let right = (x + 1 < W).then_some(i + 1);
        let down = (y + 1 < H).then_some(i + W);
        let up = (y > 0).then(|| i - W);
        let neighbors = [down, left, right, up];
        if kind == SAND
            && neighbors
                .into_iter()
                .flatten()
                .any(|j| self.cells[j] == LAVA)
        {
            self.replace_material(i, GLASS);
            return;
        }
        if kind == WATER
            && let Some(j) = neighbors
                .into_iter()
                .flatten()
                .find(|&j| self.cells[j] == LAVA)
        {
            self.replace_material(j, BASALT);
            self.cells[i] = STEAM;
            return;
        }
        if kind == STEAM && (y == 0 || self.random().is_multiple_of(220)) {
            self.cells[i] = WATER;
            return;
        }
        if kind == LAVA && !self.tick.is_multiple_of(4) {
            return;
        }
        let vertical = if kind == STEAM { up } else { down };
        let sides = if self.random() & 1 == 0 {
            [left, right]
        } else {
            [right, left]
        };
        let diagonal = |side: Option<usize>| side.zip(vertical).map(|(s, v)| v + s - i);
        let granular = grain(kind);
        let fluid = !granular;
        // Gravel rolls off a ledge only if the drop is at least two cells.
        let slope = |side| {
            diagonal(side).filter(|&j| {
                kind != GRAVEL || (j + W < CELL_COUNT && matches!(self.cells[j + W], EMPTY | WATER))
            })
        };
        for j in [
            vertical,
            slope(sides[0]),
            slope(sides[1]),
            sides[0].filter(|_| fluid),
            sides[1].filter(|_| fluid),
        ]
        .into_iter()
        .flatten()
        {
            if !touched[j] && (self.cells[j] == EMPTY || (granular && self.cells[j] == WATER)) {
                if kind == WATER {
                    self.erode_banks(neighbors);
                }
                self.swap_parcels(i, j);
                touched[j] = true;
                break;
            }
        }
    }

    fn erode_banks(&mut self, neighbors: [Option<usize>; 4]) {
        for edge in neighbors.into_iter().flatten() {
            if self.cells[edge] == CLAY {
                self.erosion[edge] += 1;
                if self.erosion[edge] == EROSION_LIMIT {
                    self.replace_material(edge, SAND);
                }
            }
        }
    }
}
