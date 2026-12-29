//! Springs open into a single dry face. Reserve the source before ores and
//! vegetation, then let ordinary fluid updates take over from the first fall.
//! Each side of a chunk edge can survey the other one without loading it.
use super::{Block, Column, Generator, Habitat, cave_rock::Openings, ground, hash, watershed};

const SIDES: [[i64; 2]; 4] = [[1, 0], [-1, 0], [0, 1], [0, -1]];

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
enum Spring {
    Water,
    Lava,
    Melt,
}

impl Spring {
    fn host(self, b: Block) -> bool {
        use Block::*;
        match b {
            Snow | PackedIce => !matches!(self, Self::Lava),
            Stone | Granite | Diorite | Andesite | Deepslate | Tuff | Calcite | Dirt => {
                !matches!(self, Self::Melt)
            }
            _ => false,
        }
    }

    fn height(self, bits: u64) -> i32 {
        let level = match self {
            Self::Water => bits % 257,
            Self::Lava | Self::Melt => {
                // Each nested range keeps an eight-level floor. This gives
                // the lowest eight levels similar weight instead of a spike
                // against the bedrock.
                let pick = |shift: u32, n: u64| (((bits >> shift) & 0xffff) * n) >> 16;
                pick(32, 8 + pick(16, 8 + pick(0, 368)))
            }
        };
        level as i32 - 64
    }
}

struct Survey<'a> {
    g: Generator,
    seed: u64,
    origin: [i64; 2],
    column: &'a Column,
    openings: &'a Openings,
}

fn local([x, z]: [i64; 2]) -> Option<[usize; 2]> {
    ((0..16).contains(&x) && (0..16).contains(&z)).then_some([x as usize, z as usize])
}

struct Outlet {
    kind: Spring,
    source: [i64; 2],
    mouth: [i64; 2],
    y: i32,
    floor: i32,
    cooled: Option<i32>,
}

impl Outlet {
    fn water(&self) -> bool {
        matches!(self.kind, Spring::Water)
    }

    fn pour(flows: &mut [Self], col: &mut Column) {
        use Block::*;
        // Reserve each mouth before following gravity. In a shared shaft a
        // higher spring can seal a lower outlet before it emits any fluid.
        flows.sort_by_key(|s| -s.y);
        for s in flows.iter() {
            if let Some([x, z]) = local(s.source) {
                col.set_signed(x, s.y, z, if s.water() { Water } else { Lava });
            }
        }
        for s in flows.iter() {
            let Some([x, z]) = local(s.mouth) else {
                continue;
            };
            let block = match (s.water(), col.get_signed(x, s.y, z)) {
                (true, Air) => FlowingWater,
                (false, Air) if s.cooled == Some(s.y) => Cobblestone,
                (false, Air) => LavaFlow2,
                (true, LavaFlow2 | FallingLava) | (false, FlowingWater) => Cobblestone,
                _ => continue,
            };
            col.set_signed(x, s.y, z, block);
        }
        for s in flows {
            let Some([x, z]) = local(s.mouth) else {
                continue;
            };
            let falling = match col.get_signed(x, s.y, z) {
                FlowingWater => FallingWater,
                LavaFlow2 => FallingLava,
                _ => continue,
            };
            for y in (col.min_y()..s.y).rev() {
                let b = match (s.water(), col.get_signed(x, y, z)) {
                    (_, Air | TallGrass) if s.cooled == Some(y) => Cobblestone,
                    (_, Air | TallGrass) => falling,
                    (true, Lava) => Obsidian,
                    (true, LavaFlow2 | FallingLava) => Cobblestone,
                    (false, Water | FlowingWater | FallingWater) => Stone,
                    _ => break,
                };
                col.set_signed(x, y, z, b);
                if b != falling {
                    break;
                }
            }
        }
    }
}

impl Survey<'_> {
    fn ray<T>(&self, p: [i64; 2], f: impl FnOnce(&Column, usize, usize) -> T) -> T {
        if let Some([x, z]) = local(p) {
            return f(self.column, x, z);
        }
        // Sample raw rock beyond an edge without loading the neighbor.
        let mut other = Column::empty_for(self.g);
        ground(
            self.g,
            self.seed,
            &mut other,
            self.origin[0] + p[0],
            self.origin[1] + p[1],
            [0, 0],
            &mut Openings::default(),
        );
        f(&other, 0, 0)
    }

    fn outlet(&self, kind: Spring, source: [i64; 2], y: i32) -> Option<Outlet> {
        if !(-54..=192).contains(&y) {
            return None;
        }
        let [x, z] = source;
        if let Some([lx, lz]) = local(source) {
            if y < 63 && !self.openings.on_wall(lx, y, lz) && !self.openings.cavity(lx, y, lz) {
                return None;
            }
        } else {
            // A neighbor can affect this column only if it pours into it.
            let (tx, tz) = (x.clamp(0, 15), z.clamp(0, 15));
            if (tx - x).abs() + (tz - z).abs() != 1
                || self.column.get_signed(tx as usize, y, tz as usize) != Block::Air
            {
                return None;
            }
        }
        self.candidate(kind, source, y)
    }

    fn candidate(&self, kind: Spring, source: [i64; 2], y: i32) -> Option<Outlet> {
        use Habitat::*;
        let [x, z] = source;
        let (wx, wz) = (x + self.origin[0], z + self.origin[1]);
        if wx.abs().max(wz.abs()) <= self.g.spawn_reserve() + 1 {
            return None;
        }
        if !self.ray(source, |col, lx, lz| {
            let cell = |level| col.get_signed(lx, level, lz);
            kind.host(cell(y + 1))
                && kind.host(cell(y - 1))
                && (kind.host(cell(y)) || cell(y) == Block::Air)
        }) {
            return None;
        }
        let h = watershed(self.seed, wx, wz).at(y);
        if h == DeepDark
            || matches!(kind, Spring::Melt)
                && !matches!(h, FrozenPeaks | Grove | JaggedPeaks | SnowySlopes)
        {
            return None;
        }
        let mut mouth = None;
        for [dx, dz] in SIDES {
            let p = [x + dx, z + dz];
            let b = self.ray(p, |c, lx, lz| c.get_signed(lx, y, lz));
            if b == Block::Air && mouth.is_none() {
                mouth = Some(p);
            } else if !kind.host(b) {
                return None;
            }
        }
        let mouth = mouth?;
        let floor = self.ray(mouth, |c, lx, lz| {
            let mut h = y;
            while h > c.min_y()
                && matches!(c.get_signed(lx, h - 1, lz), Block::Air | Block::TallGrass)
            {
                h -= 1;
            }
            h
        });
        if super::built(self.g, self.seed, [wx, wz], 1, floor - 1..=y + 1)
            || super::basin::reserved(self.g, self.seed, [wx, wz], floor - 1..=y + 1)
        {
            return None;
        }
        Some(Outlet {
            kind,
            source,
            mouth,
            y,
            floor,
            cooled: None,
        })
    }

    fn attempts(&self, [dx, dz]: [i64; 2]) -> impl Iterator<Item = (Spring, [i64; 2], i32)> {
        use Spring::*;
        let cx = self.origin[0].div_euclid(16) + dx;
        let cz = self.origin[1].div_euclid(16) + dz;
        [
            (Water, 0x7461_726e, 25),
            (Lava, 0x6469_6b65, 20),
            (Melt, 0x6669_726e, 20),
        ]
        .into_iter()
        .flat_map(move |(kind, salt, count)| {
            (0..count).map(move |i| {
                let bits = hash(self.seed ^ salt, cx, i, cz);
                let p = [
                    dx * 16 + (bits & 15) as i64,
                    dz * 16 + ((bits >> 4) & 15) as i64,
                ];
                (kind, p, kind.height(bits >> 8))
            })
        })
    }

    // Earlier water attempts have priority. Query candidates around the
    // actual source, even if the other fall is in a different chunk.
    fn settle(&self, s: &mut Outlet) -> bool {
        let [x, z] = s.source;
        let [u, v] = s.mouth;
        let near = |q: i64| (q - 3).div_euclid(16)..=(q + 3).div_euclid(16);
        for cx in near(x) {
            for cz in near(z) {
                for (kind, p, y) in self.attempts([cx, cz]) {
                    let distance = (x - p[0]).abs() + (z - p[1]).abs();
                    let rival = distance + (s.y - y).abs() as i64 <= 1
                        && (kind, p, y) < (s.kind, s.source, s.y);
                    let water =
                        !s.water() && kind == Spring::Water && distance <= 3 && y >= s.floor;
                    if !(rival || water) || !(-54..=192).contains(&y) {
                        continue;
                    }
                    let Some(other) = self.candidate(kind, p, y) else {
                        continue;
                    };
                    if rival {
                        return false;
                    }
                    if water && (other.mouth[0] - u).abs() + (other.mouth[1] - v).abs() == 1 {
                        let first = y.min(s.y);
                        if first >= s.floor.max(other.floor) {
                            s.cooled = s.cooled.max(Some(first));
                        }
                    }
                }
            }
        }
        // A stationary aquifer edge can also meet a descending lava jet.
        if !s.water() {
            for [dx, dz] in SIDES {
                let lo = s.cooled.map_or(s.floor, |h| h + 1);
                let water = self.ray([u + dx, v + dz], |col, a, b| {
                    (lo..=s.y)
                        .rev()
                        .find(|&y| col.get_signed(a, y, b).is_water())
                });
                s.cooled = s.cooled.max(water);
            }
        }
        true
    }

    fn collect(&self) -> Vec<Outlet> {
        let mut result = Vec::new();
        for offset in [[-1, 0], [0, -1], [0, 0], [0, 1], [1, 0]] {
            for (kind, p, y) in self.attempts(offset) {
                if let Some(mut flow) = self.outlet(kind, p, y)
                    && self.settle(&mut flow)
                {
                    result.push(flow);
                }
            }
        }
        result
    }
}

pub(super) fn place(
    g: Generator,
    seed: u64,
    origin: [i64; 2],
    column: &mut Column,
    openings: &Openings,
) {
    let survey = Survey {
        g,
        seed,
        origin,
        column,
        openings,
    };
    Outlet::pour(&mut survey.collect(), column);
}

#[cfg(test)]
mod tests;
