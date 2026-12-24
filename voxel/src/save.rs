use crate::{Block, ChunkPos, HEIGHT, WIDTH, World, world::Edits};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{self, BufReader, BufWriter, Read, Write},
    path::Path,
    sync::Arc,
};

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
    pub fn write_to(&self, mut out: impl Write) -> io::Result<()> {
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
                    record[12..14].copy_from_slice(&block.state_id().to_le_bytes());
                } else {
                    record[8..10].copy_from_slice(&(*index as u16).to_le_bytes());
                    record[10..12].copy_from_slice(&block.state_id().to_le_bytes());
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
        out.write_all(&digest.finalize())?;
        out.flush()
    }

    /// Atomically replace a world file. The directory is supplied by the caller.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let directory = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut temp = tempfile::NamedTempFile::new_in(directory)?;
        self.write_to(BufWriter::new(temp.as_file_mut()))?;
        temp.as_file().sync_all()?;
        temp.persist(path)?;
        #[cfg(unix)]
        File::open(directory)?.sync_all()?;
        Ok(())
    }
}

fn invalid(reason: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason)
}

pub(crate) fn load(path: &Path) -> io::Result<World> {
    let file = File::open(path)?;
    let size = file.metadata()?.len();
    decode(BufReader::new(file), size)
}

impl World {
    pub fn from_bytes(bytes: &[u8]) -> io::Result<Self> {
        decode(bytes, bytes.len() as u64)
    }
}

fn decode(mut reader: impl Read, size: u64) -> io::Result<World> {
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
                let block =
                    Block::from_state_id(state).ok_or_else(|| invalid("unknown voxel block"))?;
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
    Ok(world)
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
