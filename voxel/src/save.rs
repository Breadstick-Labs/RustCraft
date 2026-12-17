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
const LEGACY_STATES: u16 = 243;

const HEADER: u64 = 28;
const RECORD: usize = 12;
const CHECKSUM: u64 = 32;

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
        write(&FORMAT.to_le_bytes())?;
        write(&(self.generator as u16).to_le_bytes())?;
        write(&self.seed.to_le_bytes())?;
        let count: u64 = self.edits.values().map(|v| v.len() as u64).sum();
        write(&count.to_le_bytes())?;
        for (pos, edits) in self.edits.iter() {
            for (index, block) in edits.iter() {
                write(&pos.x.to_le_bytes())?;
                write(&pos.z.to_le_bytes())?;
                write(&index.to_le_bytes())?;
                write(&block.state_id().to_le_bytes())?;
            }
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
    if &header[0..8] != MAGIC || !matches!(format, 1 | FORMAT) {
        return Err(invalid("unknown voxel world format or generator"));
    }
    let size_per_edit = if format == 1 { RECORD - 1 } else { RECORD };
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
    if format == 1 && generator as u16 >= crate::Generator::Millwater as u16 {
        return Err(invalid("unsupported legacy generator"));
    }
    let mut world = World::with_generator(seed, generator);
    let edits = Arc::make_mut(&mut world.edits);
    let mut digest = Sha256::new();
    digest.update(header);
    for _ in 0..count {
        let mut record = [0u8; RECORD];
        reader.read_exact(&mut record[..size_per_edit])?;
        digest.update(&record[..size_per_edit]);
        let pos = ChunkPos {
            x: i32::from_le_bytes(record[0..4].try_into().unwrap()),
            z: i32::from_le_bytes(record[4..8].try_into().unwrap()),
        };
        let index = u16::from_le_bytes(record[8..10].try_into().unwrap());
        let state = u16::from_le_bytes([record[10], record[11]]);
        if format == 1 && state >= LEGACY_STATES {
            return Err(invalid("unknown legacy block"));
        }
        let block = Block::from_state_id(state).ok_or_else(|| invalid("unknown voxel block"))?;
        if usize::from(index) >= WIDTH * WIDTH * HEIGHT
            || Arc::make_mut(edits.entry(pos).or_default())
                .insert(index, block)
                .is_some()
        {
            return Err(invalid("invalid or duplicate voxel edit"));
        }
        if block.configured_spawner() {
            world.spawners.set(pos, index, block);
        }
    }
    let mut sum = [0u8; 32];
    reader.read_exact(&mut sum)?;
    if digest.finalize()[..] != sum {
        return Err(invalid("voxel world checksum mismatch"));
    }
    Ok(world)
}
