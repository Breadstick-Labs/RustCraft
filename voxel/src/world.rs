use crate::{Block, ChunkPos, Column, HEIGHT, Snapshot, WIDTH};
use std::{
    collections::{BTreeMap, HashMap},
    io,
    path::Path,
    sync::Arc,
};

pub(crate) type Edits = BTreeMap<ChunkPos, Arc<BTreeMap<u16, Block>>>;

pub struct World {
    pub(crate) seed: u64,
    pub(crate) generator: crate::Generator,
    pub(crate) edits: Arc<Edits>,
    columns: HashMap<ChunkPos, Column>,
    light_cache: HashMap<ChunkPos, Box<[u8]>>,
}

impl World {
    pub fn new(seed: u64) -> Self {
        Self::with_generator(seed, crate::Generator::Launch)
    }
    pub fn with_generator(seed: u64, generator: crate::Generator) -> Self {
        Self {
            seed,
            generator,
            edits: Arc::default(),
            columns: HashMap::new(),
            light_cache: Default::default(),
        }
    }

    pub fn generator(&self) -> crate::Generator {
        self.generator
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn loaded(&self, pos: ChunkPos) -> Option<&Column> {
        self.columns.get(&pos)
    }

    pub fn loaded_positions(&self) -> impl Iterator<Item = ChunkPos> + '_ {
        self.columns.keys().copied()
    }

    pub fn loaded_count(&self) -> usize {
        self.columns.len()
    }

    /// Install freshly generated terrain, replaying edits made before or during generation.
    pub fn install(&mut self, pos: ChunkPos, mut column: Column) {
        self.columns.entry(pos).or_insert_with(|| {
            if let Some(edits) = self.edits.get(&pos) {
                for (&index, &block) in edits.iter() {
                    let i = usize::from(index);
                    column.set(i % WIDTH, i / (WIDTH * WIDTH), i / WIDTH % WIDTH, block);
                }
            }
            column
        });
    }

    pub fn column(&mut self, pos: ChunkPos) -> &Column {
        if !self.columns.contains_key(&pos) {
            self.install(pos, self.generator.column(self.seed, pos));
        }
        &self.columns[&pos]
    }

    pub fn unload(&mut self, pos: ChunkPos) {
        self.columns.remove(&pos);
        self.light_cache.remove(&pos);
    }

    pub fn get(&mut self, x: i32, y: i32, z: i32) -> Block {
        if !(0..HEIGHT as i32).contains(&y) {
            return Block::Air;
        }
        self.column(ChunkPos::at(x, z))
            .get(local(x), y as usize, local(z))
    }

    pub fn set(&mut self, x: i32, y: i32, z: i32, block: Block) -> bool {
        if !(0..HEIGHT as i32).contains(&y) {
            return false;
        }
        let pos = ChunkPos::at(x, z);
        self.column(pos);
        let (x, y, z) = (local(x), y as usize, local(z));
        let column = self.columns.get_mut(&pos).expect("column loaded");
        let old = column.get(x, y, z);
        if !column.set(x, y, z, block) {
            return false;
        }
        if !self.light_cache.is_empty()
            && (old.emission() != block.emission()
                || crate::lighting::opacity(old) != crate::lighting::opacity(block))
        {
            self.invalidate_lighting(pos);
        }
        let edits = Arc::make_mut(&mut self.edits).entry(pos).or_default();
        Arc::make_mut(edits).insert(((y * WIDTH + z) * WIDTH + x) as u16, block);
        true
    }

    fn invalidate_lighting(&mut self, pos: ChunkPos) {
        for dz in -1..=1 {
            for dx in -1..=1 {
                self.light_cache.remove(&ChunkPos {
                    x: pos.x.saturating_add(dx),
                    z: pos.z.saturating_add(dz),
                });
            }
        }
    }

    /// Sky and emitted light at a cell. Cache only the center column of each solve.
    pub fn light_at(&mut self, [x, y, z]: [i32; 3], sky_strength: u8) -> u8 {
        if y >= HEIGHT as i32 {
            return sky_strength.min(15);
        }
        if y < 0 {
            return 0;
        }
        let pos = ChunkPos::at(x, z);
        if !self.light_cache.contains_key(&pos) {
            let column = self.column(pos).clone();
            let ring = [
                (-1, 0),
                (1, 0),
                (0, -1),
                (0, 1),
                (-1, -1),
                (1, -1),
                (-1, 1),
                (1, 1),
            ]
            .map(|(dx, dz)| {
                self.column(ChunkPos {
                    x: pos.x + dx,
                    z: pos.z + dz,
                })
                .clone()
            });
            let field = crate::lighting::ColumnLight::build(&column, ring.each_ref().map(Some));
            let mut values = Vec::with_capacity(HEIGHT * WIDTH * WIDTH);
            for cy in 0..HEIGHT as i32 {
                for cz in 0..WIDTH as i32 {
                    for cx in 0..WIDTH as i32 {
                        values.push(field.sample([cx, cy, cz]));
                    }
                }
            }
            self.light_cache.insert(pos, values.into_boxed_slice());
        }
        let packed = self.light_cache[&pos][(y as usize * WIDTH + local(z)) * WIDTH + local(x)];
        (packed & 15).max((packed >> 4).saturating_sub(15u8.saturating_sub(sky_strength)))
    }

    /// Cheap immutable save input for a serialized background writer.
    pub fn snapshot(&self) -> Snapshot {
        Snapshot::new(self.seed, self.generator, self.edits.clone())
    }
    pub fn save(&self, path: &Path) -> io::Result<()> {
        self.snapshot().save(path)
    }
    pub fn load(path: &Path) -> io::Result<Self> {
        crate::save::load(path)
    }
}

fn local(coord: i32) -> usize {
    coord.rem_euclid(WIDTH as i32) as usize
}
#[path = "overlay.rs"]
mod overlay;
