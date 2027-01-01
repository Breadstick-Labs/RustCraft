use crate::{Block, ChunkPos, HEIGHT, WIDTH, World, world::Edits};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{self, BufReader, BufWriter, Read, Write},
    path::Path,
    sync::Arc,
};

include!(concat!(env!("OUT_DIR"), "/saved_states.rs"));

/// The persistent namespace is independent from runtime order and wire tags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SavedState(u16);

impl SavedState {
    const BY_BLOCK: [Self; Block::ALL.len()] = {
        assert!(BY_ID.len() == Block::ALL.len(), "register each saved pose");
        assert!(BY_ID.len() <= u16::MAX as usize + 1);
        let mut inverse = [Self(0); Block::ALL.len()];
        let mut i = 0;
        while i < BY_ID.len() {
            inverse[BY_ID[i] as usize] = Self(i as u16);
            i += 1;
        }
        inverse
    };

    fn encode(block: Block) -> Self {
        Self::BY_BLOCK[block as usize]
    }

    fn decode(self) -> io::Result<Block> {
        BY_ID
            .get(usize::from(self.0))
            .copied()
            .ok_or_else(|| invalid("unknown voxel block"))
    }
}

const MAGIC: &[u8; 8] = b"RCVOXEL\0";
const FORMAT: u16 = 2;
const WIDE: u16 = 3;
const LEGACY_STATES: u16 = 243;

const HEADER: u64 = 28;
const RECORD: usize = 12;
const CHECKSUM: u64 = 32;
// Group whole records into small transfers. Keep memory bounded even for
// large saves, preserving both the on-disk layout and its checksum.
const BATCH: usize = 256;

#[derive(Clone)]
pub struct Snapshot {
    seed: u64,
    generator: crate::Generator,
    edits: Arc<Edits>,
}

impl Snapshot {
    pub(crate) fn new(seed: u64, generator: crate::Generator, edits: Arc<Edits>) -> Self {
        Self {
            seed,
            generator,
            edits,
        }
    }

    /// Encode the same checksummed edits for a file or a browser database.
    pub fn write_to(&self, out: impl Write) -> io::Result<()> {
        self.write_checked(out).map(drop)
    }

    /// Return the verified payload identity used to bind a root to its layers.
    /// One pass, including when writing large edits in a background checkpoint.
    pub fn write_checked(&self, mut out: impl Write) -> io::Result<[u8; 32]> {
        let mut digest = Sha256::new();
        let mut write = |bytes: &[u8]| -> io::Result<()> {
            digest.update(bytes);
            out.write_all(bytes)
        };
        write(MAGIC)?;
        let wide = self.generator.height() > HEIGHT;
        write(&(if wide { WIDE } else { FORMAT }).to_le_bytes())?;
        write(&(self.generator as u16).to_le_bytes())?;
        write(&self.seed.to_le_bytes())?;
        let count: u64 = self.edits.values().map(|v| v.len() as u64).sum();
        write(&count.to_le_bytes())?;
        let width = if wide { RECORD + 2 } else { RECORD };
        let mut buffer = [0u8; (RECORD + 2) * BATCH];
        let mut used = 0;
        for (pos, edits) in self.edits.iter() {
            for (index, block) in edits.iter() {
                let record = &mut buffer[used..used + width];
                record[..4].copy_from_slice(&pos.x.to_le_bytes());
                record[4..8].copy_from_slice(&pos.z.to_le_bytes());
                if wide {
                    record[8..12].copy_from_slice(&index.to_le_bytes());
                    record[12..14].copy_from_slice(&SavedState::encode(*block).0.to_le_bytes());
                } else {
                    record[8..10].copy_from_slice(&(*index as u16).to_le_bytes());
                    record[10..12].copy_from_slice(&SavedState::encode(*block).0.to_le_bytes());
                }
                used += width;
                if used == BATCH * width {
                    write(&buffer[..used])?;
                    used = 0;
                }
            }
        }
        if used > 0 {
            write(&buffer[..used])?;
        }
        let sum: [u8; 32] = digest.finalize().into();
        out.write_all(&sum)?;
        out.flush()?;
        Ok(sum)
    }

    /// Atomically replace a world file. The directory is supplied by the caller.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        self.save_checked(path).map(drop)
    }

    pub fn save_checked(&self, path: &Path) -> io::Result<[u8; 32]> {
        let directory = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut temp = tempfile::NamedTempFile::new_in(directory)?;
        let sum = self.write_checked(BufWriter::new(temp.as_file_mut()))?;
        temp.as_file().sync_all()?;
        temp.persist(path)?;
        #[cfg(unix)]
        File::open(directory)?.sync_all()?;
        Ok(sum)
    }
}

fn invalid(reason: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason)
}

pub(crate) fn load(path: &Path) -> io::Result<World> {
    World::load_checked(path).map(|(world, _)| world)
}

impl World {
    /// Verify each file against its own checksum before using that checksum
    /// to identify a checkpoint. A legacy interleaved file keeps its identity.
    pub fn load_checked(path: &Path) -> io::Result<(World, [u8; 32])> {
        let file = File::open(path)?;
        let size = file.metadata()?.len();
        decode(BufReader::new(file), size)
    }

    pub fn from_bytes(bytes: &[u8]) -> io::Result<Self> {
        Self::from_bytes_checked(bytes).map(|(world, _)| world)
    }

    pub fn from_bytes_checked(bytes: &[u8]) -> io::Result<(World, [u8; 32])> {
        decode(bytes, bytes.len() as u64)
    }
}

fn decode(mut reader: impl Read, size: u64) -> io::Result<(World, [u8; 32])> {
    let mut header = [0u8; HEADER as usize];
    reader.read_exact(&mut header)?;
    let format = u16::from_le_bytes(header[8..10].try_into().unwrap());
    if &header[0..8] != MAGIC || !matches!(format, 1 | FORMAT | WIDE) {
        return Err(invalid("unknown voxel world format or generator"));
    }
    let size_per_edit = match format {
        1 => RECORD - 1,
        WIDE => RECORD + 2,
        _ => RECORD,
    };
    let seed = u64::from_le_bytes(header[12..20].try_into().unwrap());
    let count = u64::from_le_bytes(header[20..28].try_into().unwrap());
    if count
        .checked_mul(size_per_edit as u64)
        .and_then(|n| n.checked_add(HEADER + CHECKSUM))
        != Some(size)
    {
        return Err(invalid("invalid voxel world size"));
    }
    let generator =
        crate::Generator::from_version(u16::from_le_bytes(header[10..12].try_into().unwrap()))
            .ok_or_else(|| invalid("unsupported generator"))?;
    if (format == WIDE) != (generator.height() > HEIGHT) {
        return Err(invalid("generator and index width disagree"));
    }
    if format == 1 && generator as u16 >= crate::Generator::Millwater as u16 {
        return Err(invalid("unsupported legacy generator"));
    }
    let mut world = World::with_generator(seed, generator);
    let edits = Arc::make_mut(&mut world.edits);
    let mut digest = Sha256::new();
    digest.update(header);
    let mut left = count;
    let mut buffer = [0u8; (RECORD + 2) * BATCH];
    while left != 0 {
        let n = left.min(BATCH as u64);
        left -= n;
        let batch = &mut buffer[..n as usize * size_per_edit];
        reader.read_exact(batch)?;
        digest.update(&*batch);
        let mut records = batch.chunks_exact(size_per_edit).peekable();
        // Saves normally group edits by column. Keep accepting older
        // interleaved input, including runs spanning a batch boundary.
        while let Some(&first) = records.peek() {
            let pos = ChunkPos {
                x: i32::from_le_bytes(first[..4].try_into().unwrap()),
                z: i32::from_le_bytes(first[4..8].try_into().unwrap()),
            };
            if [pos.x, pos.z]
                .iter()
                .any(|c| c.checked_mul(WIDTH as i32).is_none())
            {
                return Err(invalid("voxel edit outside addressable terrain"));
            }
            let column = Arc::make_mut(edits.entry(pos).or_default());
            while let Some(record) = records.next_if(|r| r[..8] == first[..8]) {
                let (index, offset) = if format == WIDE {
                    (u32::from_le_bytes(record[8..12].try_into().unwrap()), 12)
                } else {
                    (
                        u32::from(u16::from_le_bytes(record[8..10].try_into().unwrap())),
                        10,
                    )
                };
                let state = if format == 1 {
                    u16::from(record[offset])
                } else {
                    u16::from_le_bytes([record[offset], record[offset + 1]])
                };
                if format == 1 && state >= LEGACY_STATES {
                    return Err(invalid("unknown legacy block"));
                }
                let block = SavedState(state).decode()?;
                if index as usize >= WIDTH * WIDTH * generator.height()
                    || column.insert(index, block).is_some()
                {
                    return Err(invalid("invalid or duplicate voxel edit"));
                }
                if block == Block::WitherRose {
                    world.wither_roses += 1;
                }
                if block.indexed_channel() {
                    world.channels.channel(pos, index, block);
                }
                if block.indexed_device() {
                    world.spawners.set(pos, index, block);
                }
            }
        }
    }
    let mut sum = [0u8; 32];
    reader.read_exact(&mut sum)?;
    if digest.finalize()[..] != sum {
        return Err(invalid("voxel world checksum mismatch"));
    }
    Ok((world, sum))
}

#[test]
fn batched_records_keep_legacy_widths_interleaved_columns_and_duplicate_checks() {
    use crate::Generator;
    for (format, generator) in [
        (1, Generator::Launch),
        (FORMAT, Generator::Cages),
        (WIDE, Generator::Tall),
    ] {
        let mut bytes = MAGIC.to_vec();
        bytes.extend(format.to_le_bytes());
        bytes.extend((generator as u16).to_le_bytes());
        bytes.extend(43_u64.to_le_bytes());
        bytes.extend(((2 * BATCH + 1) as u64).to_le_bytes());
        let base = if format == WIDE { 66_000 } else { 0 };
        for n in 0..=2 * BATCH {
            let x = if n % 11 == 1 { 9_i32 } else { -11 };
            bytes.extend(x.to_le_bytes());
            bytes.extend((-27_i32).to_le_bytes());
            let index = base + n as u32;
            if format == WIDE {
                bytes.extend(index.to_le_bytes());
            } else {
                bytes.extend((index as u16).to_le_bytes());
            }
            if format == 1 {
                bytes.push(Block::Stone.state_id() as u8);
            } else {
                bytes.extend(Block::WitherRose.state_id().to_le_bytes());
            }
        }
        let len = bytes.len();
        bytes.extend(Sha256::digest(&bytes));
        let world = World::from_bytes(&bytes).unwrap();
        let pos = ChunkPos { x: -11, z: -27 };
        assert_eq!(
            world.column_edits(pos).last().unwrap().0,
            base + 2 * BATCH as u32
        );
        if format != 1 {
            assert_eq!(world.wither_roses, 2 * BATCH + 1);
        }
        // Make the last record a second occurrence of the very first cell.
        let width = (len - HEADER as usize) / (2 * BATCH + 1);
        bytes.truncate(len - width);
        bytes.extend_from_within(HEADER as usize..HEADER as usize + width);
        bytes.extend(Sha256::digest(&bytes));
        assert!(
            World::from_bytes(&bytes)
                .err()
                .unwrap()
                .to_string()
                .contains("duplicate")
        );
    }
}

#[test]
fn every_saved_state_maps_to_the_same_historical_pose() {
    use std::fmt::Write;
    let mut names = String::new();
    for (id, &block) in BY_ID.iter().enumerate() {
        let code = SavedState(id as u16);
        assert_eq!(code.decode().unwrap(), block);
        assert_eq!(SavedState::encode(block), code);
        writeln!(names, "{block:?}").unwrap();
    }
    // Names are tied to the table, even when Block::ALL has been reordered.
    assert!(
        names
            .lines()
            .eq(include_str!("../registry/states-v1.txt").lines())
    );
    // Append new rows after this prefix. A rename or swap requires a
    // historical alias in the adapter, never a new expectation here.
    let prefix = names.lines().take(11779).collect::<Vec<_>>().join("\n") + "\n";
    assert_eq!(
        format!("{:x}", Sha256::digest(prefix.as_bytes())),
        "631854f0daa51d770bad863cfa1da87ffc8d4508000c21e36e2ff9e415a2b336"
    );
    for level in 0..=3 {
        let block = Block::cauldron(level);
        assert_eq!(
            SavedState::encode(block).decode().unwrap().cauldron_level(),
            Some(level)
        );
    }
    for count in 1..=7 {
        let block = Block::cake(count);
        assert_eq!(
            SavedState::encode(block).decode().unwrap().cake_slices(),
            Some(count)
        );
    }
}
