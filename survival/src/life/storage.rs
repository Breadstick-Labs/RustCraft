use super::*;
use crate::environment::{Chest, mix};
use rustcraft_voxel::{ChunkPos, WIDTH};

fn adjacent([x, y, z]: Cell) -> [Cell; 4] {
    [[x - 1, y, z], [x + 1, y, z], [x, y, z - 1], [x, y, z + 1]]
}

// Structure chests use the existing floor material to select the room's spoils.
fn initial_contents(w: &mut World, [x, y, z]: Cell) -> Chest {
    let mut chest = [None; 27];
    let ix = ((y as usize * WIDTH + z.rem_euclid(WIDTH as i32) as usize) * WIDTH
        + x.rem_euclid(WIDTH as i32) as usize) as u16;
    if w.column_edits(ChunkPos::at(x, z)).any(|(i, _)| i == ix) {
        return chest;
    }
    let loot: &[(u16, u8)] = match w.get(x, y - 1, z) {
        Block::MossyCobblestone | Block::Cobblestone => &[
            (329, 1),
            (265, 4),
            (297, 1),
            (296, 4),
            (289, 4),
            (287, 4),
            (325, 1),
            (331, 4),
            (2256, 1),
            (341, 1),
        ],
        Block::Planks => &[
            (265, 5),
            (266, 3),
            (331, 8),
            (351, 6),
            (264, 2),
            (263, 8),
            (297, 3),
            (257, 1),
            (66, 8),
            (361, 4),
            (362, 4),
        ],
        _ => &[
            (267, 1),
            (265, 5),
            (266, 3),
            (331, 8),
            (297, 3),
            (260, 3),
            (264, 2),
            (368, 1),
        ],
    };
    let mut r = mix(w.seed()
        ^ mix(x as u64)
        ^ mix(y as u64).rotate_left(17)
        ^ mix(z as u64).rotate_left(33));
    for _ in 0..(2 + r % 4) {
        r = mix(r.wrapping_add(1));
        let (id, max) = loot[(r % loot.len() as u64) as usize];
        let mut slot = (r.rotate_left(31) % 27) as usize;
        while chest[slot].is_some() {
            slot = (slot + 1) % 27;
        }
        chest[slot] = Some(Stack {
            id,
            meta: if id == 351 { 4 } else { 0 },
            count: 1 + ((r >> 32) % u64::from(max)) as u8,
        });
    }
    chest
}

impl Life {
    pub(super) fn open_storage(&mut self, w: &mut World, p: Cell) -> bool {
        let mate = adjacent(p).into_iter().find(|&n| at(w, n) == Block::Chest);
        for cell in [Some(p), mate].into_iter().flatten() {
            if w.get(cell[0], cell[1] + 1, cell[2]).is_solid() {
                return false;
            }
            self.environment
                .chests
                .entry(cell)
                .or_insert_with(|| initial_contents(w, cell));
        }
        true
    }

    fn halves(&self, p: Cell) -> [Option<Cell>; 2] {
        let mate = adjacent(p)
            .into_iter()
            .find(|n| self.environment.chests.contains_key(n));
        match mate {
            Some(other) if other < p => [Some(other), Some(p)],
            _ => [Some(p), mate],
        }
    }

    pub fn chest_view(&self, p: Cell) -> Option<Vec<Option<Stack>>> {
        self.environment.chests.get(&p)?;
        Some(
            self.halves(p)
                .into_iter()
                .flatten()
                .flat_map(|p| self.environment.chests[&p])
                .collect(),
        )
    }

    pub(super) fn storage_slot(&mut self, p: Cell, i: u8) -> Option<&mut Option<Stack>> {
        let at = self.halves(p).get(usize::from(i / 27)).copied().flatten()?;
        self.environment
            .chests
            .get_mut(&at)?
            .get_mut(usize::from(i % 27))
    }

    pub(super) fn can_pair(w: &mut World, p: Cell) -> bool {
        let mut mates = adjacent(p)
            .into_iter()
            .filter(|&n| at(w, n) == Block::Chest);
        let Some(mate) = mates.next() else {
            return true;
        };
        mates.next().is_none() && adjacent(mate).into_iter().all(|n| at(w, n) != Block::Chest)
    }

    pub(super) fn spill_storage(&mut self, w: &mut World, p: Cell) {
        let store = self
            .environment
            .chests
            .remove(&p)
            .unwrap_or_else(|| initial_contents(w, p));
        for stack in store.into_iter().flatten() {
            self.drop_stack(center(p), stack);
        }
    }
}
