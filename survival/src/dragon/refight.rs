//! The fight keeps the actual fountain site. Older worlds can recover it
//! from a click on the ring, even if a build pushed the exit off center.
use super::*;
use rustcraft_voxel::realms::fountain_disk;
type Cell = [i32; 3];
type Point = [f32; 3];

const FIRST_PILLAR: u16 = 103;
const FINISH: u16 = 604;
const SIDES: [[i32; 2]; 4] = [[3, 0], [0, 3], [-3, 0], [0, -3]];

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct Rematch {
    center: Cell,
    victories: u8,
    // A two-block-wide crystal may also overlap the adjacent side cell.
    offsets: [Option<i8>; 4],
    elapsed: u16,
    broken: u8,
}

#[derive(Debug)]
pub(crate) enum Burst {
    Pillar(Point),
    Broken(Point),
    Consume(Point),
}

fn site([x, y, z]: Cell) -> bool {
    x.unsigned_abs() <= 32
        && z.unsigned_abs() <= 32
        && x % 8 == 0
        && z % 8 == 0
        && (1..=4096).contains(&y)
}

pub(super) fn restore<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Rematch>, D::Error> {
    let saved = Option::<Rematch>::deserialize(d)?;
    if let Some(r) = saved
        && (!site(r.center)
            || !(1..=21).contains(&r.victories)
            || r.elapsed >= FINISH
            || r.broken > 15
            || r.offsets.iter().enumerate().any(|(i, o)| match o {
                Some(v) => v.unsigned_abs() > 1,
                None => r.elapsed != 0 || r.broken & (1 << i) != 0,
            }))
    {
        return Err(serde::de::Error::custom("invalid dragon rematch"));
    }
    Ok(saved)
}

fn field(center: Cell) -> impl Iterator<Item = Cell> {
    fountain_disk(center)
        .filter(|&(_, _, d)| (1..7).contains(&d))
        .map(move |(x, z, _)| [x, center[1], z])
}

fn block(w: &mut World, [x, y, z]: Cell) -> Block {
    w.get(x, y, z)
}
fn write(w: &mut World, changes: &mut Vec<Cell>, [x, y, z]: Cell, b: Block) {
    if w.set(x, y, z, b) {
        changes.push([x, y, z]);
    }
}

impl Rematch {
    fn first(center: Cell) -> Self {
        Self {
            center,
            victories: 1,
            offsets: [None; 4],
            elapsed: 0,
            broken: 0,
        }
    }
    fn active(self) -> bool {
        self.broken == 0 && self.offsets.iter().all(Option::is_some)
    }
    fn lights(self) -> impl Iterator<Item = (usize, Point)> {
        let [x, y, z] = self.center;
        self.offsets
            .into_iter()
            .enumerate()
            .filter_map(move |(i, o)| {
                let v = i32::from(o?);
                let [dx, dz] = SIDES[i];
                let ax = x + dx + if dx == 0 { v } else { 0 };
                let az = z + dz + if dz == 0 { v } else { 0 };
                (self.broken & (1 << i) == 0)
                    .then_some((i, [ax as f32 + 0.5, y as f32 + 1.8, az as f32 + 0.5]))
            })
    }
    fn open(self, w: &mut World, changes: &mut Vec<Cell>) {
        for cell in field(self.center) {
            if block(w, cell) == Block::Air {
                write(w, changes, cell, Block::EndPortal);
            }
        }
    }
}

impl Dragon {
    pub(crate) fn victories(&self) -> u8 {
        self.rematch.map_or(0, |r| r.victories)
    }
    pub fn summoning_crystals(&self) -> impl Iterator<Item = Point> {
        self.rematch
            .into_iter()
            .flat_map(Rematch::lights)
            .map(|(_, p)| p)
    }
    pub fn ritual_target(&self, seed: u64) -> Option<Point> {
        let r = self.rematch.filter(|r| r.active())?;
        Some(match r.elapsed {
            FIRST_PILLAR..=503 => {
                Self::crystal_positions(seed)[usize::from((r.elapsed - FIRST_PILLAR) / 40).min(9)]
            }
            _ => [0., 128., 0.],
        })
    }
    pub fn restoring_spike(&self, index: usize) -> bool {
        self.rematch.is_some_and(|r| {
            r.active()
                && index < usize::from(r.elapsed.saturating_sub(FIRST_PILLAR - 1) / 40).min(10)
        })
    }
    pub(crate) fn place_crystal(&mut self, w: &mut World, [x, y, z]: Cell) -> Option<Vec<Cell>> {
        if self.phase != Phase::Finished
            || !(w.min_y() + 1..w.max_y() - 4).contains(&y)
            || !matches!(w.get(x, y, z), Block::Bedrock | Block::Obsidian)
            || w.get(x, y + 1, z) != Block::Air
            || w.get(x, y + 2, z) != Block::Air
        {
            return None;
        }
        let (i, center, offset) = SIDES.iter().enumerate().find_map(|(i, &[dx, dz])| {
            (-1..=1).find_map(|v| {
                let c = [
                    x - dx - if dx == 0 { v } else { 0 },
                    y,
                    z - dz - if dz == 0 { v } else { 0 },
                ];
                site(c).then_some((i, c, v as i8))
            })
        })?;
        let mut r = self.rematch.unwrap_or_else(|| Rematch::first(center));
        let [cx, _, cz] = center;
        if center != r.center
            || r.offsets[i].is_some()
            || r.broken != 0
            || !(0..=3).all(|h| w.get(cx, y + h, cz) == Block::Bedrock)
            // A broken ritual can reopen around a temporary obstruction.
            // Cleared cells at a known fountain must not lock out a retry.
            || !field(center).all(|p| match block(w,p) {
                Block::EndPortal => true,
                Block::Air => self.rematch.is_some(),
                _ => false,
            })
        {
            return None;
        }
        r.offsets[i] = Some(offset);
        let mut changes = Vec::new();
        if r.active() {
            for p in field(center) {
                write(w, &mut changes, p, Block::Air);
            }
            if w.get(cx, y + 4, cz) == Block::DragonEgg {
                write(w, &mut changes, [cx, y + 4, cz], Block::Air);
            }
        }
        self.rematch = Some(r);
        Some(changes)
    }
    pub(super) fn break_summoner(&mut self, point: Point) -> bool {
        if let Some(r) = &mut self.rematch
            && let Some((i, _)) = r.lights().find(|(_, p)| dist(*p, point) < 1.2)
        {
            r.broken |= 1 << i;
            return true;
        }
        false
    }
    pub(super) fn victory(
        &mut self,
        w: &mut World,
        players: &[Point],
        out: &mut Outcome,
    ) -> Option<(Point, u32)> {
        if let Some(r) = &mut self.rematch {
            let [x, y, z] = r.center;
            // A rebuild must not consume a container or teleport a visitor.
            if !(w.min_y() + 1..w.max_y() - 4).contains(&y)
                || !field(r.center).all(|p| block(w, p) == Block::Air)
                || players.iter().any(|&[a, b, c]| {
                    (a - x as f32 - 0.5).abs() < 2.8
                        && (c - z as f32 - 0.5).abs() < 2.8
                        && b < y as f32 + 1.
                        && b + 1.8 > y as f32
                })
            {
                return None;
            }
            r.open(w, &mut out.changes);
            r.victories = (r.victories + 1).min(21);
            Some(([x as f32 + 0.5, y as f32 + 1., z as f32 + 0.5], 500))
        } else {
            let pos = exit::build(w, players, &mut out.changes)?;
            let [x, y, z] = pos.map(|v| v.floor() as i32);
            self.rematch = Some(Rematch::first([x, y - 1, z]));
            Some((pos, 12_000))
        }
    }
    pub(super) fn renew(&mut self, w: &mut World, players: &[Point], out: &mut Outcome) {
        let Some(mut r) = self.rematch else { return };
        if r.broken != 0 {
            let broken = std::mem::take(&mut r.broken);
            if r.active() {
                r.open(w, &mut out.changes);
            }
            r.elapsed = 0;
            for (i, p) in r.lights() {
                if broken & (1 << i) != 0 {
                    out.bursts.push(Burst::Broken(p));
                    r.offsets[i] = None;
                }
            }
        } else if r.active() {
            r.elapsed += 1;
            self.age = self.age.wrapping_add(1);
            if (142..=502).contains(&r.elapsed) && (r.elapsed - 142).is_multiple_of(40) {
                let i = usize::from((r.elapsed - 142) / 40);
                repair(w, players, pillars(w.seed())[i], &mut out.changes);
                self.crystals |= 1 << i;
                out.bursts
                    .push(Burst::Pillar(Self::crystal_positions(w.seed())[i]));
            } else if r.elapsed == FINISH {
                out.bursts
                    .extend(r.lights().map(|(_, p)| Burst::Consume(p)));
                r.offsets = [None; 4];
                r.elapsed = 0;
                *self = Self::new(w.seed());
                out.respawned = true;
                self.position = [0., 128., 0.];
            }
        }
        self.rematch = Some(r);
    }
}

// The generated spires are solid between 55 and the cap. Repair excavated
// cells without overwriting builds, inventories or an occupied tunnel.
fn repair(w: &mut World, players: &[Point], [x, y, z, r]: [i32; 4], changes: &mut Vec<Cell>) {
    for i in x - r..=x + r {
        for j in z - r..=z + r {
            if (i - x).pow(2) + (j - z).pow(2) > r * r {
                continue;
            }
            for h in 55..=y {
                if w.edited_block([i, h, j]) != Some(Block::Air)
                    || players.iter().any(|&[a, b, c]| {
                        (a - i as f32 - 0.5).abs() < 0.8
                            && (c - j as f32 - 0.5).abs() < 0.8
                            && b < h as f32 + 1.
                            && b + 1.8 > h as f32
                    })
                {
                    continue;
                }
                let cap = [i, h, j] == [x, y, z];
                write(
                    w,
                    changes,
                    [i, h, j],
                    if cap { Block::Bedrock } else { Block::Obsidian },
                );
            }
        }
    }
}
