//! Keep connected edits together before choosing which groups fit this frame.
use super::{ChunkPos, MAX_UPLOADS, TerrainStream};
use smallvec::SmallVec;
use std::collections::{BTreeSet, VecDeque};

type Contact = SmallVec<[ChunkPos; 4]>;
pub(super) type Batch = SmallVec<[ChunkPos; MAX_UPLOADS]>;

/// Only columns whose one-cell geometry apron touches the edit.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Footprint {
    min: ChunkPos,
    max: ChunkPos,
}

impl Footprint {
    pub(super) fn at(x: i32, z: i32) -> Self {
        Self {
            min: ChunkPos::at(x.saturating_sub(1), z.saturating_sub(1)),
            max: ChunkPos::at(x.saturating_add(1), z.saturating_add(1)),
        }
    }

    pub(super) fn columns(self) -> impl Iterator<Item = ChunkPos> {
        (self.min.x..=self.max.x)
            .flat_map(move |x| (self.min.z..=self.max.z).map(move |z| ChunkPos { x, z }))
    }
}

#[derive(Default)]
pub(super) struct Groups(VecDeque<Contact>);

impl Groups {
    // Keep groups disjoint. Join an overlapping pair at the earlier
    // position so later, unrelated edits cannot push it back in the queue.
    fn connect(&mut self, mut contact: Contact) {
        debug_assert!(contact.len() >= 2);
        let mut at = self.0.len();
        let mut i = 0;
        while i < self.0.len() {
            let other = &self.0[i];
            let shared = contact.iter().filter(|p| other.contains(p)).count();
            if shared == contact.len() {
                return;
            } else if shared == 0 {
                i += 1;
            } else if contact.len() + other.len() - shared <= MAX_UPLOADS {
                at = at.min(i);
                contact.extend(self.0.remove(i).unwrap());
                contact.sort_unstable();
                contact.dedup();
            } else {
                // A connected build can span more than a frame. Keep the
                // earlier group intact and only queue its extension here.
                contact.retain(|p| !other.contains(p));
                i += 1;
            }
        }
        // In the over-budget case even a single remaining column must
        // wait for earlier work, not race it as an ordinary upload.
        self.0.insert(at, contact);
    }

    fn batch(&self) -> Batch {
        let mut next = Batch::new();
        for group in &self.0 {
            if next.len() + group.len() > MAX_UPLOADS {
                break;
            }
            next.extend_from_slice(group);
        }
        next.sort_unstable();
        next
    }

    pub(super) fn contains(&self, p: ChunkPos) -> bool {
        self.0.iter().any(|group| group.contains(&p))
    }

    pub(super) fn published(&mut self, count: usize) {
        let mut n = 0;
        while n < count {
            n += self.0.pop_front().unwrap().len();
        }
        debug_assert_eq!(n, count);
    }
}

impl TerrainStream {
    pub(super) fn queue_seam(&mut self, footprint: Footprint) {
        if footprint.min == footprint.max {
            return;
        }
        let contact: Contact = footprint
            .columns()
            .filter(|p| self.invalid.contains(p))
            .collect();
        if contact.len() >= 2 {
            self.groups.connect(contact);
            self.select_seam();
        }
    }

    // Dense edits still need wide lighting invalidation, but a wall with
    // hundreds of cells can share one edge. Queue each visible seam once.
    pub(super) fn dense_seams(&mut self, cells: impl Iterator<Item = [i32; 2]>) {
        if self.invalid.is_empty() {
            return;
        }
        let mut unique = BTreeSet::new();
        for [x, z] in cells {
            let shape = Footprint::at(x, z);
            if shape.min != shape.max && shape.columns().any(|p| self.invalid.contains(&p)) {
                unique.insert(shape);
            }
        }
        for shape in unique {
            self.queue_seam(shape);
        }
    }

    pub(super) fn keep_visible_seams(&mut self) {
        self.groups.0.retain_mut(|group| {
            let extension = group.len() == 1;
            group.retain(|p| self.resident.contains_key(p));
            group.len() >= 2 || (extension && !group.is_empty())
        });
        self.select_seam();
    }

    pub(super) fn select_seam(&mut self) {
        if self.groups.0.is_empty() && self.seam.is_empty() {
            return;
        }
        let next = self.groups.batch();
        // Another corner may have enlarged a group after work started.
        // Revoke tickets for displaced meshes, including staged results.
        for p in std::mem::replace(&mut self.seam, next) {
            if !self.seam.contains(&p) {
                self.mark(p);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::streaming::{ColumnLighting, ColumnMesh, ReadyMesh, World};

    #[test]
    fn a_long_wall_drains_in_bounded_batches_even_when_its_last_column_is_alone() {
        let mut groups = Groups::default();
        for _ in 0..3 {
            for x in 1..=MAX_UPLOADS {
                groups.connect(Footprint::at(x as i32 * 16, 8).columns().collect());
            }
        }
        let first = groups.batch();
        assert_eq!(first.len(), MAX_UPLOADS);
        assert!(first.iter().enumerate().all(|(i, p)| p.x == i as i32));
        groups.published(first.len());
        let last = groups.batch();
        assert_eq!(
            last.as_slice(),
            &[ChunkPos {
                x: MAX_UPLOADS as i32,
                z: 0
            }]
        );
        groups.published(last.len());
        assert!(groups.batch().is_empty());
    }

    #[test]
    fn an_edit_bridging_two_existing_groups_keeps_their_earlier_queue_position() {
        let mut groups = Groups::default();
        for x in [0, -64, 32, 16] {
            groups.connect(Footprint::at(x, 0).columns().collect());
        }
        let first = groups.batch();
        assert_eq!(first.len(), MAX_UPLOADS);
        assert!(first.iter().all(|p| (-1..=2).contains(&p.x)));
        groups.published(first.len());
        assert_eq!(groups.batch().len(), 4);
    }

    #[test]
    fn recentering_publishes_a_corner_when_only_finished_columns_remain() {
        use crate::streaming::MeshUpdate;

        let mut stream = TerrainStream::new(1);
        let mut world = World::new(64);
        let edge = ChunkPos {
            x: stream.radius,
            z: 0,
        };
        let before = ChunkPos {
            x: edge.x - 1,
            z: 0,
        };
        stream.recenter(&mut world, before, &mut |_| {});
        for p in Footprint::at(0, 0).columns() {
            stream.resident.insert(p, 1);
        }
        stream.invalidate(0, 0);
        assert_eq!(stream.seam.len(), 4);
        // The two eastern meshes finished last frame. Moving one column
        // east evicts both unfinished neighbors. No worker will report
        // another mesh for this seam until its tickets are retired.
        let east = [ChunkPos::at(0, -1), ChunkPos::at(0, 0)];
        for p in east {
            stream.pending_mesh.insert(p, stream.next_ticket);
            stream.next_ticket += 1;
            stream.staged.push(ReadyMesh {
                pos: p,
                quads: ColumnMesh::default(),
                light: ColumnLighting::default(),
            });
        }
        let mut drawn = Vec::new();
        stream.advance(&mut world, edge, |event| {
            if let MeshUpdate::Upload(p, _, _) = event {
                drawn.push(p);
            }
        });
        drawn.sort_unstable();
        assert_eq!(drawn, east);
        assert_eq!(stream.metrics.uploads, 2);
        assert!(stream.seam.is_empty() && stream.staged.is_empty());
        for p in east {
            assert!(stream.mesh_current(p));
            assert!(!stream.pending_mesh.contains_key(&p));
            assert!(!stream.groups.contains(p));
        }
    }

    #[test]
    fn grouping_revokes_a_displaced_ticket_and_recentring_keeps_the_visible_corner() {
        let mut stream = TerrainStream::new(1);
        for x in [-64, 0, 16] {
            for p in Footprint::at(x, 0).columns() {
                stream.resident.insert(p, 1);
            }
        }
        stream.invalidate(-64, 0);
        stream.invalidate(0, 0);
        let p = ChunkPos::at(-1, -1);
        assert_eq!(stream.seam.len(), MAX_UPLOADS);
        assert!(stream.seam.contains(&p));
        stream.pending_mesh.insert(p, 7);
        stream.staged.push(ReadyMesh {
            pos: p,
            quads: ColumnMesh::default(),
            light: ColumnLighting::default(),
        });
        // p is beyond the new edit's lighting radius. The group moving out
        // of the active batch is the only reason to revoke its ticket.
        stream.invalidate(16, 0);
        assert_eq!(stream.seam.len(), 4);
        assert!(!stream.seam.contains(&p));
        assert!(stream.groups.contains(p));
        assert!(stream.staged.is_empty());
        assert!(stream.pending_mesh.is_empty());
        assert!(stream.invalid.contains(&p));
        let center = ChunkPos {
            x: stream.radius - 1,
            z: 0,
        };
        stream.recenter(&mut World::new(64), center, &mut |_| {});
        assert_eq!(stream.seam.len(), 6);
        assert!(stream.seam.contains(&p));
        assert!(stream.seam.iter().all(|p| stream.invalid.contains(p)));
    }
}
