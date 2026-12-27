//! Configured cages and chamber devices need nearby player updates. Keep
//! a sparse, derived index instead of scanning terrain or every world edit.
use crate::{Block, ChunkPos, WIDTH, World};
use std::collections::BTreeMap;

#[derive(Default)]
pub(crate) struct Index(BTreeMap<ChunkPos, BTreeMap<u32, Block>>);

impl Block {
    pub(crate) fn indexed_channel(self) -> bool {
        matches!(self.launch_id(), 4380 | 4381) || self.test_status().is_some_and(|s| s > 0)
    }
}

// Keep inert and display-only edits out of the simulation's pulse budget.
// Both indexes are derived from the same sparse writes and save replay.
#[derive(Default)]
pub(crate) struct Channels {
    all: Index,
    candidates: Index,
}

impl Channels {
    pub(crate) fn channel(&mut self, pos: ChunkPos, index: u32, block: Block) {
        self.all.update(pos, index, block, block.indexed_channel());
        let candidate =
            block == Block::WetConduit || (block.launch_id() == 4380 && block != Block::Beacon);
        self.candidates.update(pos, index, block, candidate);
    }
}

impl Index {
    pub(crate) fn set(&mut self, pos: ChunkPos, index: u32, block: Block) {
        self.update(pos, index, block, block.indexed_device());
    }

    fn update(&mut self, pos: ChunkPos, index: u32, block: Block, insert: bool) {
        if insert {
            self.0.entry(pos).or_default().insert(index, block);
        } else if let Some(entries) = self.0.get_mut(&pos) {
            entries.remove(&index);
            if entries.is_empty() {
                self.0.remove(&pos);
            }
        }
    }
}

impl crate::Column {
    pub(crate) fn configure_fortress(&mut self) {
        // One fortress cage per 240-block region, with centers at least
        // 180 blocks apart. A column can intersect at most one.
        let cage = self.cages().find(|(_, block)| *block == Block::Spawner);
        if let Some((key, _)) = cage {
            let i = key as usize;
            self.set(
                i % WIDTH,
                i / (WIDTH * WIDTH),
                i / WIDTH % WIDTH,
                Block::BlazeSpawner,
            );
        }
    }
}

impl World {
    /// Check a candidate checkpoint without visiting new columns. On a fresh
    /// decode this index contains every saved override for a cage or vault.
    pub fn indexed_devices(&self) -> impl Iterator<Item = ([i32; 3], Block)> + '_ {
        self.spawners
            .0
            .iter()
            .flat_map(|(&pos, entries)| self.device_cells(pos, entries))
    }

    /// Visit just the surrounding nine columns. The caller checks precise
    /// distance to the player's feet for activation or display.
    pub fn spawners_near(&self, feet: [f32; 3]) -> impl Iterator<Item = ([i32; 3], Block)> + '_ {
        self.devices_near(feet, &self.spawners, 1, false)
    }

    /// Player-built beacons and conduits in the surrounding six chunks each way.
    pub fn channels_near(&self, feet: [f32; 3]) -> impl Iterator<Item = ([i32; 3], Block)> + '_ {
        self.devices_near(feet, &self.channels.all, 6, false)
            .filter(|(_, block)| block.test_status().is_none())
    }

    /// Resident configured beacons and wet conduits only. Frame checks and
    /// exact range depend on the pulse and stay with the simulation.
    pub fn channel_candidates(
        &self,
        feet: [f32; 3],
    ) -> impl Iterator<Item = ([i32; 3], Block)> + '_ {
        self.devices_near(feet, &self.channels.candidates, 6, true)
    }

    /// Renderer query across the resident world, independent of the
    /// simulation radius. Exclude remote edits for unloaded chunks.
    pub fn loaded_channels(&self) -> impl Iterator<Item = ([i32; 3], Block)> + '_ {
        self.channels
            .all
            .0
            .iter()
            .filter(|(pos, _)| self.loaded(**pos).is_some())
            .flat_map(|(&pos, entries)| self.device_cells(pos, entries))
    }

    fn device_cells<'a>(
        &'a self,
        pos: ChunkPos,
        entries: &'a BTreeMap<u32, Block>,
    ) -> impl Iterator<Item = ([i32; 3], Block)> + 'a {
        entries.iter().map(move |(&i, &block)| {
            let i = i as usize;
            let at = [
                pos.x * WIDTH as i32 + (i % WIDTH) as i32,
                self.min_y() + (i / (WIDTH * WIDTH)) as i32,
                pos.z * WIDTH as i32 + (i / WIDTH % WIDTH) as i32,
            ];
            (at, block)
        })
    }

    fn devices_near<'a>(
        &'a self,
        feet: [f32; 3],
        index: &'a Index,
        radius: i32,
        resident: bool,
    ) -> impl Iterator<Item = ([i32; 3], Block)> + 'a {
        let center = ChunkPos::at(feet[0].floor() as i32, feet[2].floor() as i32);
        (center.x - radius..=center.x + radius)
            .take_while(move |_| !index.0.is_empty())
            .flat_map(move |x| {
                (center.z - radius..=center.z + radius).flat_map(move |z| {
                    let pos = ChunkPos { x, z };
                    index
                        .0
                        .get(&pos)
                        .filter(|_| !resident || self.loaded(pos).is_some())
                        .into_iter()
                        .flat_map(move |entries| self.device_cells(pos, entries))
                })
            })
    }
}

#[test]
fn cage_bars_diffuse_skylight_and_do_not_light_the_chamber_at_night() {
    let mut world = World::new(64);
    for &b in Block::ALL.iter().filter(|b| b.launch_id() == 52) {
        assert_eq!(
            crate::lighting::opacity(b),
            crate::lighting::opacity(Block::Leaves)
        );
        assert_eq!(b.emission(), 0);
        world.set(1, 118, 1, b);
        assert_eq!(world.light_at([1, 118, 1], 15), 14);
        assert_eq!(world.light_at([1, 118, 1], 0), 0);
    }
}

#[test]
fn configured_and_empty_cages_stay_put_when_pushed() {
    for &cage in Block::ALL.iter().filter(|b| b.launch_id() == 52) {
        let mut w = World::new(15);
        let mut machines = crate::machines::Machines::default();
        let lever = [-1, 120, 0];
        w.set(1, 120, 0, cage);
        for (p, b) in [([0, 120, 0], Block::Piston), (lever, Block::Lever)] {
            w.set(p[0], p[1], p[2], b);
            machines.edit(&mut w, p, [1., 0., 0.], [0, -1, 0]);
        }
        machines.interact(&mut w, lever, 0);
        machines.tick(&mut w, 0);
        assert_eq!(w.get(1, 120, 0), cage);
        assert_eq!(w.get(2, 120, 0), Block::Air);
    }
}
