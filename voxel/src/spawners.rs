//! Only configured cages need an active countdown and a miniature. Keep
//! a sparse, derived index instead of scanning terrain or every world edit.
use crate::{Block, ChunkPos, WIDTH, World};
use std::collections::BTreeMap;

#[derive(Default)]
pub(crate) struct Index(BTreeMap<ChunkPos, BTreeMap<u32, Block>>);

impl Index {
    pub(crate) fn set(&mut self, pos: ChunkPos, index: u32, block: Block) {
        if block.configured_spawner() {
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
    /// Visit just the surrounding nine columns. The caller checks precise
    /// distance to the player's feet for activation or display.
    pub fn spawners_near(&self, feet: [f32; 3]) -> impl Iterator<Item = ([i32; 3], Block)> + '_ {
        let center = ChunkPos::at(feet[0].floor() as i32, feet[2].floor() as i32);
        (center.x - 1..=center.x + 1).flat_map(move |x| {
            (center.z - 1..=center.z + 1).flat_map(move |z| {
                self.spawners
                    .0
                    .get(&ChunkPos { x, z })
                    .into_iter()
                    .flat_map(move |entries| {
                        entries.iter().map(move |(&i, &block)| {
                            let i = i as usize;
                            let at = [
                                x * WIDTH as i32 + (i % WIDTH) as i32,
                                self.min_y() + (i / (WIDTH * WIDTH)) as i32,
                                z * WIDTH as i32 + (i / WIDTH % WIDTH) as i32,
                            ];
                            (at, block)
                        })
                    })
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
