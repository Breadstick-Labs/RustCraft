mod physics;
mod save;
mod worldgen;

use worldgen::Terrain;

use std::cell::RefCell;
use std::collections::VecDeque;

const W: usize = 640;
const H: usize = 256;
const EMPTY: u8 = 0;
const ROCK: u8 = 1;
const WATER: u8 = 2;
const SAND: u8 = 3;
const LAVA: u8 = 4;
const STEAM: u8 = 5;
const BASALT: u8 = 6;
const GRAVEL: u8 = 7;
const CLAY: u8 = 8;
const ICE: u8 = 9;
const GLASS: u8 = 10;
const EROSION_LIMIT: u8 = 8;
const DAY_TICKS: u32 = 3600;
const WINDOW: u32 = 300; // Ten seconds at 30 ticks per second.
const INTERVAL: u32 = 10;

#[cfg(test)]
fn surface(x: usize) -> usize {
    const POINTS: &[(usize, usize)] = &[
        (0, 72),
        (18, 64),
        (34, 70),
        (49, 51),
        (62, 48),
        (76, 31),
        (86, 36),
        (99, 61),
        (109, 55),
        (121, 74),
        (134, 90),
        (153, 94),
        (178, 92),
        (190, 83),
        (204, 69),
        (217, 53),
        (226, 56),
        (241, 36),
        (252, 43),
        (266, 60),
        (281, 53),
        (298, 64),
        (319, 70),
        (341, 84),
        (363, 112),
        (386, 117),
        (413, 109),
        (437, 77),
        (458, 66),
        (484, 46),
        (503, 49),
        (525, 20),
        (550, 23),
        (564, 32),
        (589, 27),
        (606, 47),
        (639, 61),
    ];
    let i = POINTS.partition_point(|&(px, _)| px < x).max(1);
    let (a, lo) = POINTS[i - 1];
    let (b, hi) = POINTS[i];
    (lo * (b - x) + hi * (x - a)) / (b - a) + ((x * 13 / 7) ^ (x / 3)) % 3
}

#[derive(Clone, PartialEq, Debug)]
struct World {
    cells: Vec<u8>,
    erosion: Vec<u8>,
    bonds: Vec<u8>,
    heat: Vec<u8>,
    tick: u32,
    rng: u32,
    terrain: std::rc::Rc<Terrain>,
}

impl World {
    #[cfg(test)]
    fn island() -> Self {
        let mut cells = vec![EMPTY; W * H];
        for x in 0..W {
            let ground = surface(x);
            for y in 0..H {
                let dx = x as f64 - 162.0;
                let dy = y as f64 - 124.0;
                let wave = (x as f64 * 0.16).sin() * 2.4 + (x as f64 * 0.34).sin();
                let chamber = dx * dx / (71. * 71.) + (dy + wave).powi(2) / (25. * 25.) < 1.;
                cells[y * W + x] = if y < ground {
                    if ((111..203).contains(&x) && y >= 75) || ((331..435).contains(&x) && y >= 94)
                    {
                        WATER
                    } else {
                        EMPTY
                    }
                } else if (330..436).contains(&x) && y - ground < 8 {
                    CLAY
                } else if (446..503).contains(&x) && y - ground < 8 {
                    GRAVEL
                } else if (503..610).contains(&x) && y - ground < 12 {
                    ICE
                } else if x > 246
                    && x % 48 >= 6
                    && ((x as f64 - 428.) / 153.).powi(2)
                        + ((y as f64 - 182. - (x as f64 * 0.057).sin() * 8.) / 29.).powi(2)
                        < 1.
                {
                    if y > 202 { LAVA } else { EMPTY }
                } else if chamber && !(124..129).contains(&x) && !(191..196).contains(&x) {
                    if y >= 133 { LAVA } else { EMPTY }
                } else if (23..52).contains(&x) && y - ground < 4 {
                    SAND
                } else {
                    ROCK
                };
            }
        }
        let mut world = Self {
            bonds: vec![0; W * H],
            heat: vec![0; W * H],
            cells,
            erosion: vec![0; W * H],
            tick: 0,
            rng: 0x37b4_816f,
            terrain: Terrain::new("caldera fixture").into(),
        };
        world.initialize_physics();
        world
    }

    fn random(&mut self) -> u32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        x
    }

    fn paint(&mut self, stroke: Stroke) {
        let r = stroke.radius;
        for y in (stroke.y - r).max(0)..=(stroke.y + r).min(H as i32 - 1) {
            for x in (stroke.x - r).max(0)..=(stroke.x + r).min(W as i32 - 1) {
                if (x - stroke.x).pow(2) + (y - stroke.y).pow(2) <= r * r {
                    let index = y as usize * W + x as usize;
                    self.replace_material(index, stroke.kind);
                }
            }
        }
    }

    fn advance(&mut self, touched: &mut [bool]) {
        touched.fill(false);
        for y in (0..H).rev() {
            let reverse = self.random() & 1 == 1;
            for col in 0..W {
                let x = if reverse { W - 1 - col } else { col };
                let i = y * W + x;
                let kind = self.cells[i];
                if !matches!(kind, WATER | SAND | LAVA | STEAM | GRAVEL) || touched[i] {
                    continue;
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
                    continue;
                }
                if kind == WATER
                    && let Some(j) = neighbors
                        .into_iter()
                        .flatten()
                        .find(|&j| self.cells[j] == LAVA)
                {
                    self.replace_material(j, BASALT);
                    self.cells[i] = STEAM;
                    continue;
                }
                if kind == STEAM && (y == 0 || self.random().is_multiple_of(220)) {
                    self.cells[i] = WATER;
                    continue;
                }
                if kind == LAVA && !self.tick.is_multiple_of(4) {
                    continue;
                }
                let vertical = if kind == STEAM { up } else { down };
                let sides = if self.random() & 1 == 0 {
                    [left, right]
                } else {
                    [right, left]
                };
                let diagonal = |side: Option<usize>| side.zip(vertical).map(|(s, v)| v + s - i);
                let granular = matches!(kind, SAND | GRAVEL);
                let fluid = !granular;
                // Gravel rolls off a ledge only if the drop is at least two cells.
                let slope = |side| {
                    diagonal(side).filter(|&j| {
                        kind != GRAVEL
                            || (j + W < W * H && matches!(self.cells[j + W], EMPTY | WATER))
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
                    if !touched[j]
                        && (self.cells[j] == EMPTY || (granular && self.cells[j] == WATER))
                    {
                        if kind == WATER {
                            for edge in neighbors.into_iter().flatten() {
                                if self.cells[edge] == CLAY {
                                    self.erosion[edge] += 1;
                                    if self.erosion[edge] == EROSION_LIMIT {
                                        self.replace_material(edge, SAND);
                                    }
                                }
                            }
                        }
                        self.swap_parcels(i, j);
                        touched[j] = true;
                        break;
                    }
                }
            }
        }
        self.resolve_structure();
        self.diffuse_heat();
        self.tick += 1;
    }
}

#[derive(Clone, Copy)]
struct Stroke {
    x: i32,
    y: i32,
    radius: i32,
    kind: u8,
}

struct Lab {
    world: World,
    frames: VecDeque<World>, // Captured before this tick's brush input.
    edits: VecDeque<(u32, Stroke)>,
    touched: Vec<bool>,
    latest: u32,
}

impl Lab {
    fn from_world(world: World) -> Self {
        let latest = world.tick;
        Self {
            frames: VecDeque::from([world.clone()]),
            world,
            edits: VecDeque::new(),
            touched: vec![false; W * H],
            latest,
        }
    }

    fn paint(&mut self, stroke: Stroke) {
        let now = self.world.tick;
        if now < self.latest {
            self.frames.retain(|f| f.tick <= now);
            self.edits.retain(|&(t, _)| t <= now);
            self.latest = now;
        }
        self.world.paint(stroke);
        self.edits.push_back((now, stroke));
    }

    fn replay_edits(&mut self) {
        let now = self.world.tick;
        for &(_, stroke) in self.edits.iter().filter(|(t, _)| *t == now) {
            self.world.paint(stroke);
        }
    }

    fn step(&mut self) {
        if self.world.tick == u32::MAX {
            return;
        }
        self.world.advance(&mut self.touched);
        if self.world.tick <= self.latest {
            self.replay_edits();
            return;
        }
        self.latest = self.world.tick;
        if self.latest.is_multiple_of(INTERVAL) {
            self.frames.push_back(self.world.clone());
            let oldest = self.latest.saturating_sub(WINDOW);
            while self.frames.front().is_some_and(|f| f.tick < oldest) {
                self.frames.pop_front();
            }
            while self.edits.front().is_some_and(|(t, _)| *t < oldest) {
                self.edits.pop_front();
            }
        }
    }

    fn seek(&mut self, tick: u32) {
        let target = tick.clamp(
            self.latest.saturating_sub(WINDOW).max(self.frames[0].tick),
            self.latest,
        );
        let frame = self.frames.iter().rev().find(|f| f.tick <= target).unwrap();
        self.world.clone_from(frame);
        self.replay_edits();
        while self.world.tick < target {
            self.step();
        }
    }
}

thread_local! { static LAB: RefCell<Lab> = RefCell::new(Lab::from_world(World::generate("Faultglass"))); }

#[unsafe(no_mangle)]
pub extern "C" fn advance() {
    LAB.with_borrow_mut(Lab::step);
}
#[unsafe(no_mangle)]
pub extern "C" fn seek(tick: u32) {
    LAB.with_borrow_mut(|lab| lab.seek(tick));
}
#[unsafe(no_mangle)]
pub extern "C" fn reset() {
    LAB.with_borrow_mut(|lab| *lab = Lab::from_world(World::generate(&lab.world.terrain.seed)));
}
#[unsafe(no_mangle)]
pub extern "C" fn tick() -> u32 {
    LAB.with_borrow(|lab| lab.world.tick)
}
#[unsafe(no_mangle)]
pub extern "C" fn day_phase() -> f64 {
    f64::from(tick() % DAY_TICKS) / f64::from(DAY_TICKS)
}
#[unsafe(no_mangle)]
pub extern "C" fn latest() -> u32 {
    LAB.with_borrow(|lab| lab.latest)
}
#[unsafe(no_mangle)]
pub extern "C" fn oldest() -> u32 {
    LAB.with_borrow(|lab| lab.frames[0].tick.max(lab.latest.saturating_sub(WINDOW)))
}
#[unsafe(no_mangle)]
pub extern "C" fn cells() -> *const u8 {
    LAB.with_borrow(|lab| lab.world.cells.as_ptr())
}
#[unsafe(no_mangle)]
pub extern "C" fn bonds() -> *const u8 {
    LAB.with_borrow(|lab| lab.world.bonds.as_ptr())
}
#[unsafe(no_mangle)]
pub extern "C" fn heat() -> *const u8 {
    LAB.with_borrow(|lab| lab.world.heat.as_ptr())
}
#[unsafe(no_mangle)]
pub extern "C" fn width() -> usize {
    W
}
#[unsafe(no_mangle)]
pub extern "C" fn height() -> usize {
    H
}
#[unsafe(no_mangle)]
pub extern "C" fn ground(x: usize) -> usize {
    LAB.with_borrow(|lab| lab.world.terrain.ground[x.min(W - 1)] as usize)
}
#[unsafe(no_mangle)]
pub extern "C" fn spawn_x() -> usize {
    LAB.with_borrow(|lab| lab.world.terrain.spawn)
}
#[unsafe(no_mangle)]
pub extern "C" fn spawn_y() -> usize {
    ground(spawn_x()) - 1
}
#[unsafe(no_mangle)]
pub extern "C" fn paint(x: i32, y: i32, radius: i32, kind: u8) {
    if (0..W as i32).contains(&x)
        && (0..H as i32).contains(&y)
        && matches!(kind, EMPTY..=LAVA | GRAVEL..=GLASS)
    {
        LAB.with_borrow_mut(|lab| {
            lab.paint(Stroke {
                x,
                y,
                radius: radius.clamp(1, 16),
                kind,
            })
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contact_makes_basalt_and_steam() {
        let mut w = World::island();
        w.cells.fill(ROCK);
        w.initialize_physics();
        let p = W * 5 + 10;
        w.cells[p] = WATER;
        w.cells[p + W] = LAVA;
        w.advance(&mut vec![false; W * H]);
        assert_eq!((w.cells[p], w.cells[p + W]), (STEAM, BASALT));
    }

    #[test]
    fn breach_rewind_and_branch() {
        let mut lab = Lab::from_world(World::island());
        for _ in 0..17 {
            lab.step();
        }
        let before = lab.world.clone();
        lab.step();
        lab.paint(Stroke {
            x: 154,
            y: 97,
            radius: 9,
            kind: EMPTY,
        });
        for _ in 0..85 {
            lab.step();
        }
        let after = lab.world.clone();
        assert!(after.cells.contains(&BASALT));
        lab.seek(17);
        assert_eq!(lab.world, before);
        for _ in 0..86 {
            lab.step();
        }
        assert_eq!(lab.world, after);
        lab.seek(17);
        lab.paint(Stroke {
            x: 174,
            y: 97,
            radius: 9,
            kind: EMPTY,
        });
        for _ in 0..86 {
            lab.step();
        }
        assert_ne!(lab.world, after);
        assert!(lab.world.cells.contains(&BASALT));
    }

    fn chamber() -> World {
        let mut w = World::island();
        w.cells.fill(ROCK);
        w.initialize_physics();
        w.tick = 1;
        w
    }

    #[test]
    fn gravel_needs_a_deeper_drop_and_sinks_in_water() {
        let p = W * 12 + 9;
        for (kind, drop, expected) in [(SAND, 1, p + W + 1), (GRAVEL, 1, p), (GRAVEL, 2, p + W + 1)]
        {
            let mut w = chamber();
            w.cells[p] = kind;
            w.cells[p + W + 1] = EMPTY;
            if drop == 2 {
                w.cells[p + 2 * W + 1] = EMPTY;
            }
            w.advance(&mut vec![false; W * H]);
            assert_eq!(w.cells[expected], kind);
        }
        let mut w = chamber();
        w.cells[p] = GRAVEL;
        w.cells[p + W] = WATER;
        w.advance(&mut vec![false; W * H]);
        assert_eq!(w.cells[p + W], GRAVEL);
    }

    #[test]
    fn ice_melts_and_sand_vitrifies() {
        let mut w = chamber();
        let p = W * 10 + 8;
        w.cells[p - 1] = ICE;
        w.cells[p] = LAVA;
        w.cells[p + 1] = SAND;
        w.initialize_physics();
        w.advance(&mut vec![false; W * H]);
        assert_eq!((w.cells[p - 1], w.cells[p + 1]), (ICE, GLASS));
        for _ in 0..40 {
            w.advance(&mut vec![false; W * H]);
            if w.cells[p] == BASALT {
                break;
            }
        }
        assert_eq!((w.cells[p - 1], w.cells[p]), (STEAM, BASALT));
    }

    #[test]
    fn clay_records_only_flowing_water_and_replays_erosion() {
        let mut lab = Lab::from_world(World::island());
        let p = W * 20 + 22;
        lab.world = chamber();
        lab.world.tick = 0;
        lab.world.cells[p] = WATER;
        lab.world.cells[p + 1] = CLAY;
        lab.frames[0] = lab.world.clone();
        for _ in 0..12 {
            lab.step();
        }
        assert_eq!(lab.world.erosion[p + 1], 0);
        // Water shuttles along a two-cell trough, wearing down its bank.
        lab.paint(Stroke {
            x: 21,
            y: 20,
            kind: EMPTY,
            radius: 0,
        });
        for _ in 0..10 {
            lab.step();
        }
        let partial = lab.world.clone();
        assert!(partial.erosion[p + 1] > 0);
        for _ in 0..10 {
            lab.step();
        }
        let eroded = lab.world.clone();
        assert_eq!(eroded.cells[p + 1], SAND);
        lab.seek(partial.tick);
        assert_eq!(lab.world, partial);
        for _ in 0..10 {
            lab.step();
        }
        assert_eq!(lab.world, eroded);
        lab.seek(partial.tick);
        lab.paint(Stroke {
            x: 21,
            y: 20,
            kind: ROCK,
            radius: 0,
        });
        for _ in 0..10 {
            lab.step();
        }
        assert_eq!(lab.world.cells[p + 1], CLAY);
    }

    #[test]
    fn history_expires_and_clamps_after_a_branch() {
        let mut lab = Lab::from_world(World::island());
        for _ in 0..325 {
            lab.step();
        }
        lab.seek(0);
        assert_eq!(lab.world.tick, 25);
        lab.paint(Stroke {
            x: 12,
            y: 20,
            radius: 2,
            kind: SAND,
        });
        lab.seek(0);
        assert_eq!(lab.world.tick, 20);
    }
}
