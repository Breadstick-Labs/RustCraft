//! A Worker owns a second Wasm heap. Transfer immutable changes to the nine
//! voxel inputs in FIFO order, never Arc addresses or references to gameplay.
use super::{ChunkPos, Column, ColumnLighting, ColumnMesh, Finished, Job, neighbors};
use crate::terrain::{Draws, column_quads};
use rustcraft_voxel::{Generator, TerrainSnapshot};
use serde::{Deserialize, Serialize};
use web_time::Instant;

// A 3x3 neighborhood never aliases one of these slots. The same algorithm on
// both ends makes eviction deterministic and bounds retained snapshots.
const SLOTS: usize = 64;
pub(super) const MAX_INPUT: usize = 2 * 1024 * 1024;
pub(super) const MAX_OUTPUT: usize = 16 * 1024 * 1024;

// Postcard must stop extending the packet as soon as it hits the cap.
// Oversize jobs run through the cooperative fallback on the live column.
struct Buffer<const LIMIT: usize>(Vec<u8>);
impl<const LIMIT: usize> postcard::ser_flavors::Flavor for Buffer<LIMIT> {
    type Output = Vec<u8>;
    fn try_push(&mut self, byte: u8) -> postcard::Result<()> {
        if self.0.len() == LIMIT {
            return Err(postcard::Error::SerializeBufferFull);
        }
        self.0.push(byte);
        Ok(())
    }
    fn try_extend(&mut self, bytes: &[u8]) -> postcard::Result<()> {
        if bytes.len() > LIMIT - self.0.len() {
            return Err(postcard::Error::SerializeBufferFull);
        }
        self.0.extend_from_slice(bytes);
        Ok(())
    }
    fn finalize(self) -> postcard::Result<Self::Output> {
        Ok(self.0)
    }
}

fn write_bytes<S: serde::Serializer>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_bytes(bytes)
}

pub(super) struct Cache {
    columns: Box<[Option<(ChunkPos, Column)>]>,
}
impl Default for Cache {
    fn default() -> Self {
        Self {
            columns: vec![None; SLOTS].into_boxed_slice(),
        }
    }
}

fn key(pos: ChunkPos) -> usize {
    (pos.z.rem_euclid(8) * 8 + pos.x.rem_euclid(8)) as usize
}

fn neighborhood(p: ChunkPos) -> impl Iterator<Item = ChunkPos> {
    std::iter::once(p).chain(neighbors(p))
}

type Position = [i32; 2];

#[derive(Serialize, Deserialize)]
enum Request {
    Generate(Generator, u64, Position),
    Mesh(u64, Position, Vec<(u8, TerrainSnapshot)>),
}

#[derive(Serialize, Deserialize)]
enum Reply<'a> {
    Generated(Position, Box<TerrainSnapshot>),
    Meshed(
        u64,
        Position,
        Draws,
        #[serde(serialize_with = "write_bytes")] &'a [u8],
        #[serde(serialize_with = "write_bytes")] &'a [u8],
    ),
}

impl Cache {
    // An encoding or transport error discards both caches and replays the
    // original jobs. No packet after a failed transfer can use this state.
    pub(super) fn encode(&mut self, serial: u32, job: &Job) -> Option<Vec<u8>> {
        let request = match job {
            Job::Generate(generator, seed, positions) => {
                let [p] = positions.as_slice() else {
                    return None;
                };
                Request::Generate(*generator, *seed, [p.x, p.z])
            }
            Job::Mesh {
                ticket,
                pos,
                columns,
            } => {
                let mut changes = Vec::new();
                for (i, (p, column)) in neighborhood(*pos).zip(columns.iter()).enumerate() {
                    let slot = &mut self.columns[key(p)];
                    if slot
                        .as_ref()
                        .is_some_and(|(q, prev)| *q == p && prev.shares_terrain(column))
                    {
                        continue;
                    }
                    changes.push((i as u8, TerrainSnapshot(column.clone())));
                    *slot = Some((p, column.clone()));
                }
                Request::Mesh(*ticket, [pos.x, pos.z], changes)
            }
        };
        postcard::serialize_with_flavor(&(serial, request), Buffer::<MAX_INPUT>(Vec::new())).ok()
    }

    pub(super) fn execute(&mut self, bytes: &[u8]) -> Option<Vec<u8>> {
        if bytes.len() > MAX_INPUT {
            return None;
        }
        let start = Instant::now();
        let ((serial, request), rest) = postcard::take_from_bytes::<(u32, Request)>(bytes).ok()?;
        if !rest.is_empty() {
            return None;
        }
        let mesh;
        let reply = match request {
            Request::Generate(generator, seed, [x, z]) => {
                let generated = generator.column(seed, ChunkPos { x, z });
                Reply::Generated([x, z], Box::new(TerrainSnapshot(generated)))
            }
            Request::Mesh(ticket, [x, z], changes) => {
                let pos = ChunkPos { x, z };
                for (i, TerrainSnapshot(column)) in changes {
                    let p = neighborhood(pos).nth(i as usize)?;
                    self.columns[key(p)] = Some((p, column));
                }
                let load = |q: ChunkPos| {
                    let (p, col) = self.columns[key(q)].as_ref()?;
                    (*p == q).then_some(col)
                };
                let center = load(pos)?;
                let sides = neighbors(pos).map(load);
                if sides.iter().any(Option::is_none) {
                    return None;
                }
                mesh = column_quads(pos, center, sides);
                Reply::Meshed(ticket, [x, z], mesh.0.draws, &mesh.0.bytes, &mesh.1.cells)
            }
        };
        let us = start.elapsed().as_micros() as u64;
        postcard::serialize_with_flavor(&(serial, us, reply), Buffer::<MAX_OUTPUT>(Vec::new())).ok()
    }
}

pub(super) fn decode(serial: u32, job: &Job, bytes: &[u8]) -> Option<(Finished, u64)> {
    if bytes.len() > MAX_OUTPUT {
        return None;
    }
    let ((id, us, reply), tail) = postcard::take_from_bytes::<(u32, u64, Reply<'_>)>(bytes).ok()?;
    if serial != id || !tail.is_empty() {
        return None;
    }
    let finished = match (job, reply) {
        (Job::Generate(g, _, positions), Reply::Generated([x, z], snapshot)) => {
            let TerrainSnapshot(column) = *snapshot;
            let p = ChunkPos { x, z };
            if positions.as_slice() != [p]
                || column.min_y() != g.min_y()
                || column.max_y() != g.max_y()
            {
                return None;
            }
            Finished::Generated(vec![(p, column, us)])
        }
        (
            Job::Mesh {
                ticket,
                pos,
                columns,
            },
            Reply::Meshed(id, [x, z], draws, bytes, cells),
        ) => {
            let c = &columns[0];
            let count = draws
                .leading
                .checked_add(draws.full)?
                .checked_add(draws.rectangles)?;
            let extra = if draws.leading > 0 || draws.rectangles > 0 {
                32
            } else {
                0
            };
            if *ticket != id
                || [pos.x, pos.z] != [x, z]
                || draws.ends[5] != count
                || !draws.ends.is_sorted()
                || bytes.len() as u64 != draws.origin_offset() + extra
                || cells.len() > (c.max_y() - c.min_y()) as usize * 256
            {
                return None;
            }
            Finished::Meshed(
                id,
                *pos,
                ColumnMesh {
                    draws,
                    bytes: bytes.to_vec(),
                },
                ColumnLighting::new(c, cells.into()),
            )
        }
        _ => return None,
    };
    Some((finished, us))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_voxel::{Block, World};

    #[test]
    fn packet_limits_reject_oversize_without_emitting_a_partial_page() {
        let page = [0u8; 16];
        assert!(postcard::serialize_with_flavor(&page, Buffer::<15>(Vec::new())).is_err());
        assert_eq!(
            postcard::serialize_with_flavor(&page, Buffer::<16>(Vec::new())).unwrap(),
            page
        );
    }

    #[test]
    fn generation_preserves_every_page_and_generated_cage_then_replays_pending_edits() {
        let p = ChunkPos::at(-42, 39);
        for version in 1..=Generator::WILDERNESS as u16 {
            let generator = Generator::from_version(version).expect("registered terrain generator");
            let seed = 3905553;
            let job = Job::Generate(generator, seed, smallvec::smallvec![p]);
            let packet = Cache::default().encode(8, &job).unwrap();
            let response = Cache::default().execute(&packet).unwrap();
            assert!(decode(9, &job, &response).is_none());
            assert!(decode(8, &job, &response[..response.len() - 1]).is_none());
            let (Finished::Generated(mut generated), _) = decode(8, &job, &response).unwrap()
            else {
                panic!()
            };
            let (_, column, _) = generated.pop().unwrap();
            let expected = generator.column(seed, p);
            assert_eq!(
                postcard::to_allocvec(&TerrainSnapshot(expected.clone())).unwrap(),
                postcard::to_allocvec(&TerrainSnapshot(column.clone())).unwrap()
            );
            let mut world = World::with_generator(seed, generator);
            let feet = [-42., -39., 39.];
            world.install(p, column.clone());
            if generator == Generator::Watersheds {
                assert!(
                    world
                        .spawners_near(feet)
                        .any(|(cell, b)| cell == [-42, -39, 39] && b == Block::SpiderSpawner)
                );
                world.unload(p);
                let i = ((-39 - generator.min_y()) * 256 + 7 * 16 + 6) as u32;
                assert!(world.apply_edits(p, &[(i, Block::Air)]));
                world.install(p, column);
                assert!(
                    world
                        .spawners_near(feet)
                        .all(|(cell, _)| cell != [-42, -39, 39])
                );
                assert!(world.get(-42, -39, 39).is_air());
            }
        }
    }

    #[test]
    fn sparse_indexes_and_high_id_states_round_trip_with_their_signed_cells() {
        let mut world = World::with_generator(54, Generator::Tall);
        let pos = ChunkPos::at(0, 0);
        let blocks = [
            Block::Wheat,
            Block::Water,
            Block::Campfire,
            Block::Flower,
            Block::BeeNest5,
            Block::Chest,
            Block::CreakingHeart,
            Block::PotentSulfur,
            Block::CalibratedSculkSensor,
            Block::SpiderSpawner,
        ];
        for (x, block) in blocks.into_iter().enumerate() {
            world.set(x as i32, 291, 0, block);
        }
        let expected = world.column(pos).clone();
        let data = postcard::to_allocvec(&TerrainSnapshot(expected.clone())).unwrap();
        let TerrainSnapshot(decoded) = postcard::from_bytes(&data).unwrap();
        for (x, block) in blocks.into_iter().enumerate() {
            assert_eq!(decoded.get_signed(x, 291, 0), block);
        }
        assert!(expected.plant_sections().eq(decoded.plant_sections()));
        assert!(expected.liquid_sections().eq(decoded.liquid_sections()));
        assert!(decoded.chest_cells(pos).any(|p| p == [5, 291, 0]));
        assert!(decoded.creaking_hearts(pos).any(|p| p == [6, 291, 0]));
        assert!(decoded.potent_sulfur(pos).any(|p| p == [7, 291, 0]));
        assert!(decoded.flowers(pos).any(|p| p == [3, 291, 0]));
        assert_eq!(
            data,
            postcard::to_allocvec(&TerrainSnapshot(decoded)).unwrap()
        );
    }

    #[test]
    fn worker_reuses_unchanged_pages_without_stale_geometry_after_aliased_evictions() {
        let mut input = Cache::default();
        let mut output = Cache::default();
        let mut world = World::with_generator(64, Generator::Tall);
        for (ticket, (x, y, z, b)) in [
            (-1, -63, -1, Block::Glowstone),
            (-1, -63, -1, Block::Glowstone),
            (0, -63, 0, Block::Water),
            (-1, 300, -1, Block::WoodStairs),
            (128, 300, 128, Block::Stone),
            (-1, 300, -1, Block::Air),
        ]
        .into_iter()
        .enumerate()
        {
            world.set(x, y, z, b);
            let pos = ChunkPos::at(x, z);
            let mut order = neighborhood(pos);
            let columns = Box::new(std::array::from_fn(|_| {
                world.column(order.next().unwrap()).clone()
            }));
            let job = Job::Mesh {
                ticket: ticket as u64,
                pos,
                columns,
            };
            let packet = input.encode(11, &job).unwrap();
            if ticket == 1 {
                assert!(packet.len() < 32);
            }
            let response = output.execute(&packet).unwrap();
            let (Finished::Meshed(_, q, mesh, light), _) = decode(11, &job, &response).unwrap()
            else {
                panic!()
            };
            let Finished::Meshed(_, _, reference, lighting) = super::super::run(job) else {
                panic!()
            };
            assert_eq!(pos, q);
            assert_eq!(mesh.draws.ends, reference.draws.ends);
            assert!(mesh.bytes == reference.bytes);
            assert!(light.cells == lighting.cells);
            assert_eq!(light.top, lighting.top);
        }
    }
}
