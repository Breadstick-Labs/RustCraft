//! Generator opt-in only. Run before replaying edits. The Nether pass
//! precedes template placement; flooded halls are resolved after stamping.
use super::{Block, ChunkPos, Column, Section, WIDTH};
use crate::{
    climate::{SEA_LEVEL, field, hash},
    realms,
};
use Block::*;

impl Column {
    pub(crate) fn nether_currents(&mut self, seed: u64, pos: ChunkPos, fortified: bool) {
        for z in 0..WIDTH {
            for x in 0..WIDTH {
                let wx = i64::from(pos.x) * WIDTH as i64 + x as i64;
                let wz = i64::from(pos.z) * WIDTH as i64 + z as i64;
                if fortified && realms::protected(seed, wx, wz) {
                    continue;
                }
                let floor = realms::nether_floor(seed, wx, wz);
                if self.get_signed(x, floor, z) == SoulSand
                    && self.get_signed(x, floor + 1, z) == Air
                    && field(seed ^ 0x5011, wx, wz, 7) > 0
                {
                    self.set_signed(x, floor, z, SoulSoil);
                    if hash(seed, wx, i64::from(floor), wz).is_multiple_of(32) {
                        self.set_signed(x, floor + 1, z, SoulFire);
                    }
                }
                // Cluster near the lava sea. World coordinates make
                // outcrops continuous across negative chunk boundaries.
                if field(seed ^ 0x6a61, wx, wz, 4) > 480 {
                    let y = 27 + (hash(seed, wx.div_euclid(4), 31, wz.div_euclid(4)) % 8) as i32;
                    for h in y..=y + 2 {
                        if self.get_signed(x, h, z) == Netherrack {
                            self.set_signed(x, h, z, MagmaBlock);
                        }
                    }
                }
            }
        }
    }

    pub fn configure_currents(&mut self, seed: u64, pos: ChunkPos, nether: bool) {
        if nether {
            self.nether_currents(seed, pos, true);
            return;
        }
        for section in 0..self.sections.len() {
            let relevant = match &self.sections[section] {
                Section::Uniform(b) | Section::Single(_, b) => {
                    matches!(b, Sponge | SoulSand | MagmaBlock)
                }
                Section::Deep(_) => false,
                Section::Compact(ids, _) => {
                    ids.contains(&(Sponge as u8)) || ids.contains(&(SoulSand as u8))
                }
                Section::Dense(cells, _) => {
                    cells.contains(&Sponge)
                        || cells.contains(&SoulSand)
                        || cells.contains(&MagmaBlock)
                }
            };
            if !relevant {
                continue;
            }
            for dy in 0..WIDTH {
                let y = self.min_y() + (section * WIDTH + dy) as i32;
                for z in 0..WIDTH {
                    for x in 0..WIDTH {
                        let block = self.get_signed(x, y, z);
                        if block == Sponge && y < SEA_LEVEL {
                            // The monument garden hangs one or two cells
                            // deep. A dry site must keep its original state.
                            let below = self.get_signed(x, y - 1, z);
                            if below == Water
                                || (below == WetSponge && self.get_signed(x, y - 2, z) == Water)
                            {
                                self.set_signed(x, y, z, WetSponge);
                            }
                        } else if matches!(block, MagmaBlock | SoulSand) {
                            let mut h = y + 1;
                            while self.get_signed(x, h, z) == Water {
                                self.set_signed(x, h, z, block.bubbles_above().unwrap());
                                h += 1;
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn currents_preserve_dry_sites_and_stop_at_a_partial_column() {
    let mut c = Column::empty_for(crate::Generator::Tall);
    let p = ChunkPos::at(-1, 15);
    for (x, base) in [(0, MagmaBlock), (1, SoulSand), (2, SoulSoil)] {
        c.set_signed(x, -18, 0, base);
        for y in -17..=-11 {
            c.set_signed(x, y, 0, if y == -13 { FlowingWater } else { Water });
        }
    }
    for (x, b) in [(3, Water), (4, Stone)] {
        c.set_signed(x, 14, 3, b);
        c.set_signed(x, 15, 3, Sponge);
        c.set_signed(x, 16, 3, Sponge);
    }
    c.compact();
    c.configure_currents(42, p, false);
    for (x, current) in [(0, BubbleColumnDown), (1, BubbleColumn), (2, Water)] {
        for y in -17..=-14 {
            assert_eq!(c.get_signed(x, y, 0), current);
        }
        assert_eq!(c.get_signed(x, -13, 0), FlowingWater);
        assert_eq!(c.get_signed(x, -12, 0), Water);
    }
    for y in [15, 16] {
        assert_eq!(c.get_signed(3, y, 3), WetSponge);
        assert_eq!(c.get_signed(4, y, 3), Sponge);
    }
}

#[test]
fn currents_nether_changes_only_natural_exposed_soil_and_low_netherrack() {
    let mut found = [false; 3];
    for i in -10..10 {
        let pos = ChunkPos { x: i, z: -4 };
        let old = crate::Generator::TallNether.column(42, pos);
        let mut c = old.clone();
        c.configure_currents(42, pos, true);
        for z in 0..WIDTH {
            for x in 0..WIDTH {
                for y in 0..old.max_y() {
                    match (old.get_signed(x, y, z), c.get_signed(x, y, z)) {
                        (Netherrack, MagmaBlock) if (27..=36).contains(&y) => found[0] = true,
                        (SoulSand, SoulSoil) if old.get_signed(x, y + 1, z) == Air => {
                            found[1] = true
                        }
                        (Air, SoulFire) if c.get_signed(x, y - 1, z) == SoulSoil => found[2] = true,
                        (a, b) => assert_eq!(a, b),
                    }
                }
            }
        }
        if found == [true; 3] {
            return;
        }
    }
    panic!("missing Nether materials {found:?}");
}
