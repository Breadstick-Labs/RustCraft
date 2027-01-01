//! Set up outside the timer. Once started, devices, growth, AI, and blasts
//! advance through the normal world tick, without any remote fixture commands.
use super::*;
use rustcraft_survival::life::{Body, Cell, Creature};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub(super) enum Scenario {
    Control,
    Burst,
    Chain,
    Clock,
    Harvest,
    Spawners,
    Mixed,
}

#[derive(Default, serde::Serialize)]
pub(super) struct Work {
    pub tnt: usize,
    pub blasts: usize,
    pub last_blast: usize,
    pub peak_blasts: usize,
    pub pistons: usize,
    pub extensions: usize,
    pub melons_harvested: usize,
    pub melon_slices: usize,
    pub spawned: usize,
    pub seeded: usize,
}

pub(super) struct Build {
    pub scenario: Scenario,
    pub scale: i32,
    pub work: Work,
    pub ticks: usize,
    heads: Vec<(Cell, bool, u32)>,
    cuts: Vec<Cell>,
    fruit: BTreeSet<Cell>,
    crowd: usize,
}

const Y: i32 = 114;
const CAVE: i32 = 25;

impl Build {
    pub fn prepare(scenario: Scenario, scale: i32, ticks: usize) -> (Layer, Self) {
        let mut world = World::with_generator(SEED, TERRAIN);
        let mut life = Life::default();
        life.rules.spawn_animals = false;
        life.rules.spawn_monsters = matches!(scenario, Scenario::Spawners | Scenario::Mixed);
        let mut build = Self {
            scenario,
            scale,
            work: Work::default(),
            ticks,
            heads: Vec::new(),
            cuts: Vec::new(),
            fruit: BTreeSet::new(),
            crowd: 0,
        };
        match scenario {
            Scenario::Control => {}
            Scenario::Burst | Scenario::Chain => build.tnt(&mut world, &mut life, scale),
            Scenario::Clock | Scenario::Harvest => build.rows(&mut world, &mut life, scale),
            Scenario::Spawners => build.chambers(&mut world, &mut life, scale),
            Scenario::Mixed => {
                build.chambers(&mut world, &mut life, scale);
                build.rows(&mut world, &mut life, scale);
                build.tnt(&mut world, &mut life, scale);
            }
        }
        world.set(0, build.floor(), 0, Block::Obsidian);
        (Layer::new(world, life), build)
    }

    pub fn floor(&self) -> i32 {
        if self.crowd > 0 { CAVE - 1 } else { 122 }
    }

    fn tnt(&mut self, w: &mut World, life: &mut Life, scale: i32) {
        let chain = self.scenario == Scenario::Chain;
        let mixed = self.scenario == Scenario::Mixed;
        let height = if mixed { Y - 14 } else { Y };
        let radius = if chain { 8 } else { 16 } * scale;
        for x in -radius..radius {
            for z in -radius..radius {
                for y in height - 2..height {
                    w.set(x, y, z, Block::Dirt);
                }
                for y in height..height + if chain { 4 } else { 1 } {
                    let at = [x, y, z];
                    w.set(x, y, z, Block::Tnt);
                    life.machines.edit(w, at, [0., 0., 1.], [0, -1, 0]);
                    if !chain || at == [0, height + 1, 0] {
                        // Stagger the same volume in waves of 100 every four ticks.
                        let delay = if mixed {
                            4 * (self.work.tnt as u64 / 100)
                        } else {
                            0
                        };
                        assert!(life.machines.prime(w, at, life.time + delay));
                    }
                    self.work.tnt += 1;
                }
            }
        }
    }

    // Each tile has its own pulse. Four eight-tick repeaters circulate a
    // twenty-tick button press. Twelve dust cells drive twelve sticky pistons.
    fn rows(&mut self, w: &mut World, life: &mut Life, scale: i32) {
        let farm = self.scenario == Scenario::Harvest;
        for i in -2 * scale..2 * scale {
            for j in -4 * scale..4 * scale {
                // Leave space for the first row to push three cells north
                // without moving its payload outside the observer's view.
                let (x, z) = (16 * i, (8 * j + 2).max(3 - 16 * VIEW));
                let mut place = |a: i32, b: i32, h: i32, block: Block, look: [f32; 3]| {
                    let cell = [x + a, Y + h, z + b];
                    if h == 0 {
                        w.set(x + a, Y - 1, z + b, Block::Stone);
                    }
                    w.set(x + a, Y + h, z + b, block);
                    life.machines.edit(w, cell, look, [0, -1, 0]);
                    if block == Block::Repeater {
                        for _ in 0..3 {
                            assert!(life.machines.interact(w, cell, life.time));
                        }
                    }
                    if block == Block::StoneButton {
                        assert!(life.machines.interact(w, cell, life.time));
                    }
                };
                let east = [1., 0., 0.];
                place(0, -1, 0, Block::StoneButton, east);
                place(0, 0, 0, Block::RedstoneWire, east);
                place(1, 0, 0, Block::Repeater, east);
                place(2, 0, 0, Block::RedstoneWire, east);
                if farm {
                    // Step up beside the crop so the piston still pushes
                    // the same fruit without drawing power from dust below.
                    place(2, -1, 0, Block::Stone, east);
                    place(2, -1, 1, Block::RedstoneWire, east);
                } else {
                    place(2, 1, 0, Block::Repeater, [0., 0., 1.]);
                    place(2, 2, 0, Block::RedstoneWire, east);
                    place(1, 2, 0, Block::Repeater, [-1., 0., 0.]);
                    place(0, 2, 0, Block::RedstoneWire, east);
                    place(0, 1, 0, Block::Repeater, [0., 0., -1.]);
                    self.cuts.push([x, Y, z + 1]);
                }
                // Parallel dust powers the stone beneath it. Each stone
                // carries that signal sideways to its neighboring piston.
                let (row, height) = if farm { (-1, 1) } else { (0, 0) };
                for k in 3..=14 {
                    place(k, row, height, Block::Stone, east);
                    place(k, row, height + 1, Block::RedstoneWire, east);
                    let head = if farm {
                        place(k, 0, 1, Block::Piston, [0., 1., 0.]);
                        [x + k, Y + 2, z]
                    } else {
                        place(k, -1, 0, Block::StickyPiston, [0., 0., -1.]);
                        [x + k, Y, z - 2]
                    };
                    self.heads.push((head, false, 0));
                }
                for a in x + 3..=x + 14 {
                    if farm {
                        // These pistons aren't soil. Preload a quarter of the row
                        // for a reproducible pulse, independent of growth timing.
                        let load = if a % 4 == 0 { Block::Melon } else { Block::Air };
                        w.set(a, Y + 2, z, load);
                        w.set(a, Y + 2, z + 1, Block::Air);
                        w.set(a, Y + 3, z, Block::Air);
                        w.set(a, Y + 1, z + 1, Block::Farmland);
                        let stem = [a, Y + 2, z + 1];
                        assert!(life.environment.plant(w, life.time, stem, Block::MelonStem));
                        for _ in 0..4 {
                            assert!(life.environment.fertilize(w, stem));
                            if w.get(a, Y + 2, z + 1).young_stem_age().is_none() {
                                break;
                            }
                        }
                        assert_eq!(
                            w.get(a, Y + 2, z + 1),
                            if load == Block::Melon {
                                Block::AttachedMelonStem
                            } else {
                                Block::MelonStem
                            }
                        );
                    } else {
                        w.set(a, Y, z - 2, Block::Stone);
                        w.set(a, Y, z - 3, Block::Air);
                    }
                }
            }
        }
        self.work.pistons = self.heads.len();
    }

    fn chambers(&mut self, w: &mut World, life: &mut Life, scale: i32) {
        life.set_world_time(16_000);
        self.crowd = 512 * scale as usize;
        for x in -16i32..=16 {
            for z in -16i32..=16 {
                for y in CAVE - 5..=CAVE + 7 {
                    let wall = x.abs() == 16 || z.abs() == 16 || (y + 1 - CAVE) % 4 == 0;
                    w.set(x, y, z, if wall { Block::Stone } else { Block::Air });
                }
                if x.abs() % 4 == 2 && z.abs() % 4 == 2 {
                    for y in [CAVE - 4, CAVE, CAVE + 4] {
                        w.set(x, y, z, Block::Spawner);
                    }
                }
            }
        }
    }

    pub fn observe(&mut self, layer: &mut Layer, tick: usize) {
        let (w, life) = (&mut layer.world, &mut layer.life);
        if !life.blasts().is_empty() {
            self.work.blasts += life.blasts().len();
            self.work.last_blast = tick;
            self.work.peak_blasts = self.work.peak_blasts.max(life.blasts().len());
        }
        let harvesting =
            self.scenario == Scenario::Harvest && self.work.extensions < self.heads.len();
        for ([x, y, z], extended, strokes) in &mut self.heads {
            let block = w.get(*x, *y, *z);
            if harvesting && *strokes == 0 && block == Block::Melon {
                self.fruit.insert([*x, *y + 1, *z]);
            }
            let now = block.is_piston_head();
            if now && !*extended {
                self.work.extensions += 1;
                *strokes += 1;
                if self.scenario != Scenario::Harvest {
                    assert_eq!(w.get(*x, *y, *z - 1), Block::Stone);
                } else {
                    assert_eq!(w.get(*x, *y + 1, *z), Block::Air);
                }
            }
            *extended = now;
        }
        // Measure the actual crop before the pulse. Each fruit must leave
        // exactly one stack above its piston, including outside client view.
        if harvesting && self.work.extensions == self.heads.len() {
            for e in &life.entities {
                if let Body::Drop(stack) = e.body
                    && stack.id == 360
                {
                    let cell = e.at.map(|v| v.floor() as i32);
                    assert!(
                        self.fruit.remove(&cell),
                        "unexpected melon drop at {cell:?}"
                    );
                    assert!(stack.valid() && (3..=7).contains(&stack.count));
                    self.work.melons_harvested += 1;
                    self.work.melon_slices += usize::from(stack.count);
                }
            }
            assert!(self.fruit.is_empty(), "missed {} melons", self.fruit.len());
        }
        // Break the return path, then allow every delayed transition and
        // every client's patch queue to settle before comparing saves.
        if tick + 64 == self.ticks {
            for &cell in &self.cuts {
                assert!(life.change(w, cell, Block::Air));
                life.machines.edit(w, cell, [0., 0., 1.], [0, -1, 0]);
            }
        }
        if tick == 1 && self.crowd > 0 {
            // The nearest dark cages surround the observer at (0, 0).
            // Their choice can vary on ties. A natural cave spawn is at
            // least six cells away and must not count as cage activity.
            self.work.spawned = life
                .entities
                .iter()
                .filter(|e| {
                    let [x, y, z] = e.at.map(|n| n.floor() as i32);
                    matches!(
                        e.body,
                        Body::Creature(Creature::Zombie | Creature::Skeleton)
                    ) && y == CAVE
                        && x.abs().max(z.abs()) <= 4
                        && w.get(x, y, z) == Block::Air
                        && w.get(x, y - 1, z).is_solid()
                        && [-2, 2].into_iter().any(|u| {
                            [-2, 2].into_iter().any(|v| {
                                x.abs_diff(u) + z.abs_diff(v) <= 2
                                    && w.get(u, y, v) == Block::Spawner
                            })
                        })
                })
                .count();
            for n in 0..self.crowd as i32 {
                let x = n % 28 - 14;
                let z = n / 28 % 28 - 14;
                let y = CAVE + 4 * (n % 3 - 1);
                let x = x + i32::from(w.get(x, y, z) == Block::Spawner);
                life.entity(
                    [x as f32 + 0.5, y as f32, z as f32 + 0.5],
                    Body::Creature(Creature::Zombie),
                    20,
                );
                self.work.seeded += 1;
            }
        }
    }

    pub fn verify(&self, w: &mut World) {
        let stats = &self.work;
        if stats.tnt > 0 {
            assert_eq!(stats.blasts, stats.tnt);
            let height = if self.scenario == Scenario::Mixed {
                Y - 14
            } else {
                Y
            };
            assert_eq!(w.get(0, height - 1, 0), Block::Air);
            if self.scenario == Scenario::Chain {
                assert!(stats.last_blast > 80);
            }
        }
        if !self.cuts.is_empty() {
            for &([x, y, z], _, strokes) in &self.heads {
                assert!(strokes >= 2, "stalled clock at {x},{y},{z}");
                assert_eq!(w.get(x, y, z), Block::Stone);
                assert_eq!(w.get(x, y, z - 1), Block::Air);
            }
        }
        if self.scenario == Scenario::Harvest {
            assert!(
                self.heads
                    .iter()
                    .all(|&(_, extended, n)| n == 1 && !extended)
            );
            assert_eq!(stats.melons_harvested * 4, stats.pistons);
        }
        if self.crowd > 0 {
            assert_eq!(stats.spawned, 1, "expected a single occupied cage exit");
            assert_eq!(stats.seeded, self.crowd);
        }
        assert_eq!(w.get(0, self.floor(), 0), Block::Obsidian);
    }
}
