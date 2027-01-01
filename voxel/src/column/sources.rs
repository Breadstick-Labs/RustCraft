//! Sparse client effects stay with the loaded voxels. Generation, player
//! edits and snapshot replay all use the same column writes. A clone can
//! share its sorted positions with a mesh worker until an emitter changes.
use super::{ChunkPos, WIDTH};
use crate::{Block, World};
use std::sync::Arc;

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Sources(Option<Arc<Vec<u32>>>);

// Local y/z/x occupies 17 bits. Sort each kind by height within one list.
const BLOSSOM: u32 = 1 << 17;
const BUBBLE: u32 = 2 << 17;
const HEARTH: u32 = 3 << 17;
const HYDRATING: u32 = 4 << 17;
const POSITION: u32 = (1 << 17) - 1;
const LAYER: usize = WIDTH * WIDTH;
const _: () = assert!(crate::Generator::Tall.height() * LAYER <= BLOSSOM as usize);

pub(super) fn source(b: Block) -> Option<u32> {
    match b {
        b if b.campfire_lit() => Some(HEARTH),
        b if matches!(b.dried_ghast_state(), Some((_, _, true))) => Some(HYDRATING),
        Block::SporeBlossom => Some(BLOSSOM),
        Block::BubbleColumn | Block::BubbleColumnDown => Some(BUBBLE),
        Block::PaleHangingMoss | Block::PaleHangingMossPlant | Block::FireflyBush => Some(0),
        _ => None,
    }
}

impl Sources {
    #[inline]
    pub(super) fn update(&mut self, x: usize, y: usize, z: usize, old: Block, new: Block) {
        let from = source(old);
        let to = source(new);
        if from == to {
            return;
        }
        let at = (y * LAYER + z * WIDTH + x) as u32;
        let entries = Arc::make_mut(self.0.get_or_insert_with(Arc::default));
        if let Some(kind) = from {
            let i = entries
                .binary_search(&(kind | at))
                .expect("indexed particle source");
            entries.remove(i);
        }
        if let Some(kind) = to {
            let key = kind | at;
            let i = entries.partition_point(|&v| v < key);
            entries.insert(i, key);
        } else if entries.is_empty() {
            self.0 = None;
        }
    }

    fn slice(&self, first: u32, last: u32) -> &[u32] {
        let Some(list) = &self.0 else { return &[] };
        let start = list.partition_point(|&v| v < first);
        let end = list.partition_point(|&v| v <= last);
        &list[start..end]
    }
}

impl World {
    // A one-column radius covers the 16-block audible range and nearby
    // blossoms. Include higher ceilings for long falling particles.
    fn garden_sources(
        &self,
        feet: [f32; 3],
        kind: u32,
        above: i32,
    ) -> impl Iterator<Item = [i32; 3]> + '_ {
        let center = ChunkPos::at(feet[0].floor() as i32, feet[2].floor() as i32);
        let y = feet[1].floor() as i32;
        let layer = |offset| {
            (y.saturating_add(offset)
                .clamp(self.min_y(), self.max_y() - 1)
                - self.min_y()) as usize
                * LAYER
        };
        let below = if kind == HEARTH { 40 } else { 16 };
        let first = kind | layer(-below) as u32;
        let last = kind | (layer(above) + LAYER - 1) as u32;
        // Smoke signals remain visible beyond the crackle's audible range.
        let radius = if kind == HEARTH { 2 } else { 1 };
        (center.x - radius..=center.x + radius).flat_map(move |x| {
            (center.z - radius..=center.z + radius)
                .filter_map(move |z| {
                    let c = self.loaded(ChunkPos { x, z })?;
                    Some(c.sources.slice(first, last).iter().map(move |&key| {
                        let i = (key & POSITION) as usize;
                        [
                            x * WIDTH as i32 + (i % WIDTH) as i32,
                            self.min_y() + (i / LAYER) as i32,
                            z * WIDTH as i32 + (i / WIDTH % WIDTH) as i32,
                        ]
                    }))
                })
                .flatten()
        })
    }

    /// The top of a hanging strand is the only part touching the tree.
    /// Check its current support so removing a log silences it immediately.
    pub fn pale_moss_near(&self, feet: [f32; 3]) -> impl Iterator<Item = [i32; 3]> + '_ {
        self.garden_sources(feet, 0, 16).filter(|&[x, y, z]| {
            self.loaded_block([x, y, z]) != Some(Block::FireflyBush)
                && self.loaded_block([x, y + 1, z]).is_some_and(|b| {
                    matches!(b, Block::PaleOakLeaves | Block::PlacedPaleOakLeaves)
                        || matches!(b.launch_id(), 17 | 151..=153)
                            && b.wood_kind().is_some_and(|k| k.origin == Block::PaleOakLog)
                })
        })
    }

    /// Shares the short-range moss index. Resolve the current source from
    /// loaded terrain, so no extra bits or per-column allocation are required.
    pub fn firefly_bushes_near(&self, feet: [f32; 3]) -> impl Iterator<Item = [i32; 3]> + '_ {
        self.garden_sources(feet, 0, 16)
            .filter(|&p| self.loaded_block(p) == Some(Block::FireflyBush))
    }

    /// Both directions share one index. Reversals therefore need no writes
    /// to the particle list and only loaded sections can emit bubbles.
    pub fn bubble_columns_near(&self, feet: [f32; 3]) -> impl Iterator<Item = [i32; 3]> + '_ {
        self.garden_sources(feet, BUBBLE, 16)
    }

    /// All wet stages share one entry. Drying or hatching removes the source.
    pub fn hydrating_ghasts_near(&self, feet: [f32; 3]) -> impl Iterator<Item = [i32; 3]> + '_ {
        self.garden_sources(feet, HYDRATING, 16)
    }

    /// Include a full signal plume below the listener. The same lit source
    /// supplies nearby sound, including empty and generated campfires.
    pub fn lit_campfires_near(&self, feet: [f32; 3]) -> impl Iterator<Item = [i32; 3]> + '_ {
        self.garden_sources(feet, HEARTH, 16)
    }

    pub fn blossoms_near(&self, feet: [f32; 3]) -> impl Iterator<Item = [i32; 3]> + '_ {
        self.garden_sources(feet, BLOSSOM, 86)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Block::*;
    #[test]
    fn meadow_fireflies_share_moss_storage_without_cross_reporting() {
        let mut w = World::with_generator(42, crate::Generator::End);
        let feet = [0.5, 54., -0.5];
        assert_eq!(w.firefly_bushes_near(feet).next(), None);
        assert_eq!(w.loaded_count(), 0);
        let p = [-1, 56, 0];
        w.set(-1, 57, 0, PaleOakLog);
        for b in [FireflyBush, PaleHangingMoss, FireflyBush, Air] {
            w.set(-1, 56, 0, b);
            let mut bytes = Vec::new();
            w.snapshot().write_to(&mut bytes).unwrap();
            let mut restored = World::from_bytes(&bytes).unwrap();
            restored.get(-1, 56, 0);
            for world in [&w, &restored] {
                assert!(
                    world
                        .firefly_bushes_near(feet)
                        .eq((b == FireflyBush).then_some(p))
                );
                assert!(
                    world
                        .pale_moss_near(feet)
                        .eq((b == PaleHangingMoss).then_some(p))
                );
                assert_eq!(world.blossoms_near(feet).next(), None);
            }
        }
    }
    #[test]
    fn source_positions_follow_changes_snapshots_and_eviction_without_generating_terrain() {
        let mut w = World::with_generator(42, crate::Generator::End);
        let feet = [0.5, 54., -0.5];
        assert_eq!(w.blossoms_near(feet).next(), None);
        assert_eq!(w.pale_moss_near(feet).next(), None);
        assert_eq!(w.loaded_count(), 0);
        let p = [-1, 56, 0];
        w.set(-1, 56, 0, PaleHangingMossPlant);
        w.set(-1, 55, 0, PaleHangingMoss);
        w.set(-1, 123, 0, SporeBlossom);
        for &b in Block::ALL {
            if matches!(b.launch_id(), 17 | 18 | 151..=153 | 5) {
                w.set(-1, 57, 0, b);
                let eligible = matches!(
                    b,
                    PaleOakLeaves
                        | PlacedPaleOakLeaves
                        | PaleOakLog
                        | PaleOakLogX
                        | PaleOakLogZ
                        | PaleOakWood
                        | PaleOakWoodX
                        | PaleOakWoodZ
                        | StrippedPaleOakLog
                        | StrippedPaleOakLogX
                        | StrippedPaleOakLogZ
                        | StrippedPaleOakWood
                        | StrippedPaleOakWoodX
                        | StrippedPaleOakWoodZ
                );
                assert_eq!(
                    w.pale_moss_near(feet).collect::<Vec<_>>(),
                    if eligible { vec![p] } else { vec![] },
                    "{b:?}"
                );
            }
        }
        w.set(-1, 57, 0, PaleOakLog);
        let pos = ChunkPos::at(-1, 0);
        let saved = w.loaded(pos).unwrap().clone();
        w.set(-1, 56, 0, SporeBlossom);
        assert_eq!(w.pale_moss_near(feet).next(), None);
        assert_eq!(w.blossoms_near(feet).collect::<Vec<_>>(), [p, [-1, 123, 0]]);
        assert_eq!(saved.get(15, 56, 0), PaleHangingMossPlant);
        assert_eq!(saved.sources.slice(BLOSSOM, BUBBLE - 1).len(), 1);
        w.set(-1, 56, 0, PaleHangingMoss);
        w.set(-1, 55, 0, Air);
        let mut bytes = Vec::new();
        w.snapshot().write_to(&mut bytes).unwrap();
        let mut w = World::from_bytes(&bytes).unwrap();
        for _ in 0..2 {
            w.column(pos);
            assert_eq!(w.pale_moss_near(feet).collect::<Vec<_>>(), [p]);
            assert_eq!(w.blossoms_near(feet).collect::<Vec<_>>(), [[-1, 123, 0]]);
            w.unload(pos);
            assert_eq!(w.pale_moss_near(feet).next(), None);
            assert_eq!(w.blossoms_near(feet).next(), None);
            assert_eq!(w.loaded_count(), 0);
        }
    }
}

#[test]
fn vertical_fills_match_individual_writes_for_every_saved_state() {
    use super::Column;
    let mut filled = Column::empty_for(crate::Generator::Tall);
    let mut serial = filled.clone();
    let bottom = filled.min_y();
    let top = filled.max_y();
    for states in Block::ALL.chunks((top - bottom) as usize) {
        let state = |y: i32| {
            states
                .get((y - bottom) as usize)
                .copied()
                .unwrap_or(Block::Air)
        };
        filled.fill_vertical(3, 5, top as usize, state);
        for y in bottom..top {
            serial.set_signed(3, y, 5, state(y));
        }
        assert_eq!(filled.plants, serial.plants);
        assert_eq!(filled.sources.0, serial.sources.0);
    }
}
