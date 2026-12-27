//! A full nest is a sparse visual source on both clients and servers.
//! The same trajectory determines when the decorative drop actually lands.
//! No particles enter the save, fluid queue, item list or network snapshot.
use super::{Block, ChunkPos, WIDTH};
use crate::{World, shape};
use std::{collections::BTreeSet, sync::Arc};

#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Nests {
    pub(super) wild: Vec<u32>,
    full: BTreeSet<u32>,
}

pub(super) fn update(nests: &mut Option<Arc<Nests>>, local: u32, from: Block, to: Block) {
    let ripe = to.honey() == Some(5);
    if ripe == (from.honey() == Some(5)) {
        return;
    }
    if ripe {
        Arc::make_mut(nests.get_or_insert_with(Arc::default))
            .full
            .insert(local);
    } else if let Some(sites) = nests {
        let sites = Arc::make_mut(sites);
        sites.full.remove(&local);
        if sites.wild.is_empty() && sites.full.is_empty() {
            *nests = None;
        }
    }
}

const RANGE: i32 = 8;
const LAYER: usize = WIDTH * WIDTH;

type Cell = [i32; 3];
type Position = [f32; 3];

/// A hit uses the center of the air cell containing the drop, just as
/// DeviceEvent::gain does. The particle continues down to the real surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HoneyDrop {
    pub at: Position,
    pub impact: Option<Cell>,
}

fn columns(feet: Position) -> impl Iterator<Item = ChunkPos> {
    let [x, _, z] = feet.map(|v| v.floor() as i32);
    let min = ChunkPos::at(x.saturating_sub(RANGE), z.saturating_sub(RANGE));
    let max = ChunkPos::at(x.saturating_add(RANGE), z.saturating_add(RANGE));
    (min.x..=max.x).flat_map(move |x| (min.z..=max.z).map(move |z| ChunkPos { x, z }))
}

impl World {
    /// Four loaded-column probes cover the entire sound radius. The upper
    /// sources can drip into the listener's range even on a tall overhang.
    pub fn honey_drops(&self, feet: Position, tick: u64) -> impl Iterator<Item = HoneyDrop> + '_ {
        let low = (feet[1] - RANGE as f32 - self.min_y() as f32)
            .clamp(0., self.generator.height() as f32) as usize;
        columns(feet)
            .filter_map(move |pos| {
                let sites = self.loaded(pos)?.nests.as_deref()?;
                Some((pos, sites))
            })
            .flat_map(move |(pos, sites)| {
                sites
                    .full
                    .range((low * LAYER) as u32..)
                    .filter_map(move |&code| {
                        let q = code as usize;
                        let x = pos.x * WIDTH as i32 + (q % WIDTH) as i32;
                        let y = self.min_y() + (q / LAYER) as i32;
                        let z = pos.z * WIDTH as i32 + (q / WIDTH % WIDTH) as i32;
                        let dx = x as f32 + 0.5 - feet[0];
                        let dz = z as f32 + 0.5 - feet[2];
                        if !(dx.abs() < RANGE as f32
                            && dz.abs() < RANGE as f32
                            && feet[1].is_finite())
                        {
                            return None;
                        }
                        let drop = self.honey_trace([x, y, z], tick)?;
                        let dy = drop.at[1].floor() + 0.5 - feet[1];
                        (dx * dx + dy * dy + dz * dz < (RANGE * RANGE) as f32).then_some(drop)
                    })
            })
    }

    fn honey_trace(&self, [x, y, z]: Cell, tick: u64) -> Option<HoneyDrop> {
        // Resolve can inspect a stair one cell beyond a connecting neighbor.
        if x.abs_diff(0) > i32::MAX as u32 - 2 || z.abs_diff(0) > i32::MAX as u32 - 2 {
            return None;
        }
        let phase = [x, y, z].into_iter().fold(self.seed(), |s, c| {
            s.wrapping_add(c as u64)
                .rotate_left(17)
                .wrapping_mul(0xd6e8_feb8_6659_fd93)
        });
        let age = tick.wrapping_add(phase) % (99 + phase % 43);
        let t = age.saturating_sub(3) as f32;
        let height = |time: f32| y as f32 - 0.06 - 0.025 * time * (time + 1.);
        let bottom = height(t);
        let last = height((t - 1.).max(0.));
        if last < self.min_y() as f32 {
            return None;
        }
        let pos = |h: f32| [x as f32 + 0.5, h, z as f32 + 0.5];
        // The next lower cell can hold a tall fence. Include exact face
        // contacts too, before the trace advances through the next cell.
        for level in ((bottom.floor() as i32 - 1).max(self.min_y())..y).rev() {
            let p = [x, level, z];
            let block = self.loaded_block(p)?;
            if block == Block::Air {
                continue;
            }
            if block.is_fluid() || block.is_waterlogged() {
                if bottom < (level + 1) as f32 {
                    return None;
                }
                continue;
            }
            let shape = shape::resolve(block, p, true, |n| {
                self.loaded_block(n).unwrap_or(Block::Air)
            });
            let top = shape
                .parts()
                .iter()
                .filter(|b| b.min[0] <= 8 && b.max[0] > 8 && b.min[2] <= 8 && b.max[2] > 8)
                .map(|b| b.max[1])
                .max();
            if let Some(h) = top {
                let at = level as f32 + f32::from(h) / 16.;
                if at >= last {
                    return None;
                }
                if bottom <= at {
                    let position = pos(at);
                    return Some(HoneyDrop {
                        at: position,
                        impact: Some(position.map(|n| n.floor() as i32)),
                    });
                }
            }
        }
        (bottom >= 0.).then(|| HoneyDrop {
            at: pos(bottom),
            impact: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Column, Generator,
        machines::{ApiarySound, DeviceEvent, DeviceSound},
    };

    const FEET: Position = [-0.5, 112.5, 16.5];

    fn field() -> World {
        let mut w = World::with_generator(52, Generator::End);
        w.set(-1, 111, 16, Block::Stone);
        w
    }

    fn drops(w: &World) -> Vec<(u64, HoneyDrop)> {
        (0..300)
            .flat_map(|tick| w.honey_drops(FEET, tick).map(move |d| (tick, d)))
            .collect()
    }

    #[test]
    fn apiary_sparse_honey_index_shares_one_cow_pointer_and_reads_no_cold_columns() {
        assert_eq!(
            size_of::<Option<Arc<Nests>>>(),
            size_of::<Option<Arc<Vec<u32>>>>()
        );
        let mut c = Column::empty();
        assert!(c.nests.is_none());
        let pos = ChunkPos::at(-1, 16);
        c.place_nest(15, 114, 0);
        let dry = c.clone();
        assert!(Arc::ptr_eq(
            dry.nests.as_ref().unwrap(),
            c.nests.as_ref().unwrap()
        ));
        c.set(15, 114, 0, Block::BeeNestSouth5);
        assert_eq!(dry.nests.as_ref().unwrap().full.len(), 0);
        assert_eq!(c.nests.as_ref().unwrap().full.len(), 1);
        c.set(15, 114, 0, Block::Beehive5);
        assert_eq!(c.nests.as_ref().unwrap().full.len(), 1);
        c.set(15, 114, 0, Block::Air);
        assert!(c.nests.as_ref().unwrap().full.is_empty());
        assert_eq!(c.bee_nests(pos).collect::<Vec<_>>(), [[-1, 114, 16]]);
        let w = World::with_generator(7, Generator::End);
        for x in -17..=17 {
            for z in -17..=17 {
                let f = [x as f32 + 0.5, 115., z as f32 + 0.5];
                assert_eq!(columns(f).count(), 4);
                assert!(w.honey_drops(f, 99).next().is_none());
            }
        }
        assert_eq!(w.loaded_count(), 0);
    }

    #[test]
    fn apiary_drops_require_full_home_open_space_dry_impact_and_loaded_source() {
        let mut w = field();
        for root in [Block::Beehive, Block::BeeNestSouth] {
            for level in 0..5 {
                w.set(-1, 114, 16, root.with_honey(level).unwrap());
                assert!(drops(&w).is_empty());
            }
            w.set(-1, 114, 16, root.with_honey(5).unwrap());
            let sample = drops(&w);
            let hits: Vec<_> = sample.iter().filter(|(_, d)| d.impact.is_some()).collect();
            assert!(hits.len() >= 2);
            assert!(
                hits.windows(2)
                    .all(|ab| (99..=141).contains(&(ab[1].0 - ab[0].0)))
            );
            for &(tick, d) in hits {
                assert_eq!(d.at, [-0.5, 112., 16.5]);
                assert_eq!(d.impact, Some([-1, 112, 16]));
                let event = DeviceEvent {
                    tick,
                    at: d.impact.unwrap(),
                    sound: DeviceSound::Apiary(ApiarySound::Drip),
                };
                assert_eq!(event.radius(), 8.);
                for (distance, visible) in [(0., true), (7.999, true), (8., false), (8.5, false)] {
                    let f = [FEET[0] + distance, FEET[1], FEET[2]];
                    assert_eq!(event.gain(f).is_some(), visible);
                    assert_eq!(w.honey_drops(f, tick).next().is_some(), visible);
                }
            }
            w.set(-1, 113, 16, Block::Stone);
            assert!(drops(&w).is_empty());
            w.set(-1, 113, 16, Block::Slab);
            assert!(
                drops(&w)
                    .iter()
                    .any(|(_, d)| d.at[1] == 113.5 && d.impact == Some([-1, 113, 16]))
            );
            w.set(-1, 113, 16, Block::Water);
            assert!(drops(&w).is_empty());
            w.set(-1, 113, 16, Block::Air);
            assert_eq!(drops(&w), sample);
            let mut bytes = Vec::new();
            w.snapshot().write_to(&mut bytes).unwrap();
            let mut cold = World::from_bytes(&bytes).unwrap();
            let pos = ChunkPos::at(-1, 16);
            cold.unload(pos);
            assert!(drops(&cold).is_empty());
            assert_eq!(cold.loaded_count(), 0);
            cold.column(pos);
            assert_eq!(drops(&cold), sample);
            assert_eq!(cold.loaded_count(), 1);
            cold.set(-1, 114, 16, Block::Stone);
            assert!(drops(&cold).is_empty());
            assert!(cold.loaded(pos).unwrap().nests.is_none());
        }
        assert_eq!(w.loaded_count(), 1);
    }
}
