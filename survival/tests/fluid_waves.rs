//! Whole footprints and transition times. Each fixture starts at the accepted edit (tick 0).
#[path = "fluid_waves/load.rs"]
mod load;
#[path = "fluid_waves/mixing.rs"]
mod mixing;
#[path = "fluid_waves/paths.rs"]
mod paths;
#[path = "fluid_waves/renewal.rs"]
mod renewal;
#[path = "fluid_waves/residency.rs"]
mod residency;
#[path = "fluid_waves/timing.rs"]
mod timing;
use rustcraft_survival::{
    Stack,
    life::{Aim, Command, Explorer, Life},
};
use rustcraft_voxel::{
    Block::{self, *},
    ChunkPos, Column, Generator, World,
};

const LIQUIDS: [(Generator, Block, u64, i32); 5] = [
    (Generator::Trials, Water, 5, 7),
    (Generator::Trials, Lava, 30, 3),
    (Generator::TallNether, Lava, 10, 7),
    (Generator::End, Water, 5, 7),
    (Generator::End, Lava, 30, 3),
];

struct Basin {
    world: World,
    life: Life,
}

impl Basin {
    fn new(g: Generator) -> Self {
        let mut basin = Self {
            world: World::with_generator(7, g),
            life: Life::default(),
        };
        basin.load();
        for x in -16..=16 {
            for z in -16..=16 {
                basin.world.set(x, 109, z, Stone);
            }
        }
        basin
    }

    fn load(&mut self) {
        let g = self.world.generator();
        for x in -2..=2 {
            for z in -2..=2 {
                self.world.install(ChunkPos { x, z }, Column::empty_for(g));
            }
        }
    }

    fn restart(&mut self) {
        let mut bytes = vec![];
        self.world.snapshot().write_to(&mut bytes).unwrap();
        self.world = World::from_bytes(&bytes).unwrap();
        self.load();
        self.life = serde_json::from_slice(&serde_json::to_vec(&self.life).unwrap()).unwrap();
    }

    fn step(&mut self, ticks: u64) {
        for _ in 0..ticks {
            self.life.time += 1;
            self.life
                .environment
                .tick(&mut self.world, self.life.time, &[[0.5, 111., 0.5]]);
        }
    }

    fn edit(&mut self, p: [i32; 3], b: Block) {
        assert!(self.life.change(&mut self.world, p, b), "{p:?} {b:?}");
    }

    fn scoop(&mut self, [x, y, z]: [i32; 3]) -> Explorer {
        let mut a = Explorer::default();
        a.pack.items.belt[0] = Some(Stack::one(325));
        self.life.act(
            &mut self.world,
            &mut a,
            Aim {
                feet: [x as f32 + 0.5, y as f32 + 1., z as f32 + 0.5],
                direction: [0., -1., 0.],
                slot: 0,
                hit: Some(([x, y, z], [x, y + 1, z])),
                can_place: true,
            },
            false,
            Some(Command::Use),
        );
        a
    }

    fn channel(&mut self, start: i32, end: i32) {
        for x in start..=end {
            for z in [-1, 1] {
                self.world.set(x, 110, z, Stone);
            }
        }
        for x in [start - 1, end + 1] {
            self.world.set(x, 110, 0, Stone);
        }
    }
}

#[test]
fn flat_waves_form_a_diamond_with_one_collectible_center() {
    for (g, source, period, reach) in LIQUIDS {
        let mut b = Basin::new(g);
        b.edit([0, 110, 0], source);
        for wave in 1..=reach + 2 {
            b.step(period - 1);
            for dx in -wave..=wave {
                let dz = wave - dx.abs();
                for z in [dz, -dz] {
                    assert_eq!(b.world.get(dx, 110, z), Air);
                }
            }
            b.step(1);
            let mut wet = 0;
            for x in -16i32..=16 {
                for z in -16i32..=16 {
                    let cell = b.world.get(x, 110, z);
                    let d = x.abs() + z.abs();
                    assert_eq!(
                        cell.is_fluid(),
                        d <= wave.min(reach),
                        "{g:?} {source:?} wave={wave} x={x} z={z}"
                    );
                    assert_eq!(cell == source, d == 0);
                    wet += i32::from(cell.is_fluid());
                }
            }
            let n = wave.min(reach);
            assert_eq!(wet, 1 + 2 * n * (n + 1));
        }
        assert_eq!(
            b.scoop([1, 110, 0]).pack.items.belt[0],
            Some(Stack::one(325))
        );
        assert_eq!(
            b.scoop([0, 110, 0]).pack.items.belt[0],
            Some(Stack::one(if source == Water { 326 } else { 327 }))
        );
    }
}

#[test]
fn two_ends_refill_three_buckets_only_for_water() {
    for (g, source, period, _) in LIQUIDS {
        let mut b = Basin::new(g);
        b.channel(-1, 1);
        for x in [-1, 1] {
            b.edit([x, 110, 0], source);
        }
        for _ in 0..3 {
            b.step(period);
            assert_eq!(b.world.get(0, 110, 0) == source, source == Water);
            assert_eq!(
                b.scoop([0, 110, 0]).pack.items.belt[0],
                Some(Stack::one(if source == Water { 326 } else { 325 }))
            );
        }
        b.step(period);
        assert_eq!(b.world.get(0, 110, 0) == source, source == Water);
    }
}

#[test]
fn a_depth_only_change_is_a_terrain_edit_on_either_side_of_zero() {
    for middle in [0, 1, 7] {
        let mut b = Basin::new(Generator::Trials);
        b.channel(middle - 2, middle + 2);
        b.edit([middle - 2, 110, 0], Lava);
        b.edit([middle + 2, 110, 0], Lava);
        b.step(120);
        let p = [middle - 1, 110, 0];
        assert_eq!(b.world.edited_block(p), Some(LavaFlow2));
        b.life.take_changes();
        b.edit([middle - 2, 110, 0], Air);
        b.step(30);
        assert_eq!(b.world.edited_block(p), Some(LavaFlow6));
        assert!(b.life.take_changes().contains(&p));
        b.restart();
        assert_eq!(b.world.loaded_block(p), Some(LavaFlow6));
        b.step(180);
        assert_eq!(b.world.loaded_block(p), Some(LavaFlow6));
        assert_eq!(b.world.get(middle - 2, 110, 0), Air);
    }
}

#[test]
fn shaft_and_puddle_drain_across_a_checkpoint_with_the_collected_bucket() {
    for (g, source, period, reach) in LIQUIDS {
        let mut b = Basin::new(g);
        for y in 111..=122 {
            for [x, z] in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
                b.world.set(x, y, z, Stone);
            }
        }
        let p = [0, 122, 0];
        b.edit(p, source);
        b.step(12 * period - 1);
        assert_eq!(b.world.get(0, 110, 0), Air);
        b.restart();
        b.step(1);
        assert!(b.world.get(0, 110, 0).is_fluid());
        b.step((reach as u64 + 2) * period);
        assert!(b.world.get(reach, 110, 0).is_fluid());
        assert_eq!(b.world.get(reach + 1, 110, 0), Air);
        for y in 110..122 {
            let cell = b.world.get(0, y, 0);
            assert!(cell.is_fluid() && cell != source);
        }
        let actor = b.scoop(p);
        b.step(period * 3);
        assert_eq!(b.world.get(0, 121, 0), Air);
        assert!(b.world.get(0, 110, 0).is_fluid());
        b.restart();
        let actor: Explorer = serde_json::from_slice(&serde_json::to_vec(&actor).unwrap()).unwrap();
        assert_eq!(
            actor.pack.items.belt[0],
            Some(Stack::one(if source == Water { 326 } else { 327 }))
        );
        b.step(1200);
        for y in 110..=122 {
            for x in -8..=8 {
                for z in -8..=8 {
                    assert!(
                        !b.world.get(x, y, z).is_fluid(),
                        "{g:?} {source:?} {x},{y},{z}"
                    );
                }
            }
        }
    }
}
