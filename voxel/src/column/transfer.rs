//! One-build, in-process transfer to an isolated browser Worker. This wrapper
//! is deliberately distinct from saves, replication and the live Column.
//! Preserve the generator's sparse indexes, including generated-only origins.
use super::{Block, ChestSource, Column, SECTION_VOLUME, SECTIONS, Section, deep, honey, sources};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};
use std::sync::Arc;

#[derive(Serialize, Deserialize)]
pub struct TerrainSnapshot(#[serde(with = "Transfer")] pub Column);

#[derive(Serialize, Deserialize)]
#[serde(remote = "Column")]
struct Transfer {
    min_y: i32,
    max_y: i32,
    sections: [Section; SECTIONS],
    plants: [u16; SECTIONS],
    liquids: u32,
    sources: sources::Sources,
    chests: Option<Arc<Vec<(u32, ChestSource)>>>,
    chest_cells: Option<Arc<Vec<u32>>>,
    site_banners: Option<Arc<Vec<u32>>>,
    site_pots: Option<Arc<Vec<u32>>>,
    nests: Option<Arc<honey::Nests>>,
    pollen: Option<Arc<Vec<u32>>>,
    cages: Option<Arc<Vec<u32>>>,
    springs: Option<Arc<Vec<u32>>>,
    hearts: Option<Arc<Vec<u32>>>,
    listeners: Option<Arc<Vec<u32>>>,
}

fn write_bytes<S: serde::Serializer>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_bytes(bytes)
}

// Postcard can copy compact pages as one byte string. Keep the deep palettes
// and the implicit empty sections, even on the receiving side.
#[derive(Serialize, Deserialize)]
enum Page<'a> {
    Uniform(u16),
    Compact(#[serde(serialize_with = "write_bytes")] &'a [u8]),
    Deep(#[serde(serialize_with = "write_bytes")] &'a [u8], bool),
    Dense(#[serde(serialize_with = "write_bytes")] &'a [u8]),
    Single(u16, u16),
}

impl Serialize for Section {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let words;
        match self {
            Self::Uniform(b) => Page::Uniform(b.state_id()),
            Self::Single(at, b) => Page::Single(*at, b.state_id()),
            Self::Compact(ids, _) => Page::Compact(ids.as_slice()),
            Self::Deep(page) => Page::Deep(&page.0, page.1),
            Self::Dense(cells, _) => {
                words = cells.map(|cell| cell.state_id().to_le_bytes());
                Page::Dense(words.as_flattened())
            }
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Section {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let invalid = || D::Error::custom("Invalid terrain page");
        let decode = |n| Block::from_state_id(n).ok_or_else(invalid);
        Ok(match Page::deserialize(deserializer)? {
            Page::Uniform(id) => Self::Uniform(decode(id)?),
            Page::Single(at, id) => {
                let block = decode(id)?;
                if usize::from(at) >= SECTION_VOLUME || block == Block::Air {
                    return Err(invalid());
                }
                Self::Single(at, block)
            }
            Page::Compact(bytes) => {
                Self::Compact(Arc::new(bytes.try_into().map_err(|_| invalid())?), 0)
            }
            Page::Deep(bytes, veins) => Self::Deep(Arc::new(deep::Packed(
                bytes.try_into().map_err(|_| invalid())?,
                veins,
            ))),
            Page::Dense(bytes) => {
                let words: &[[u8; 2]; SECTION_VOLUME] =
                    bytes.as_chunks::<2>().0.try_into().map_err(|_| invalid())?;
                if bytes.len() != 2 * SECTION_VOLUME {
                    return Err(invalid());
                }
                let mut cells = [Block::Air; SECTION_VOLUME];
                for (out, word) in cells.iter_mut().zip(words) {
                    *out = decode(u16::from_le_bytes(*word))?;
                }
                Self::Dense(Arc::new(cells), 0)
            }
        })
    }
}

impl Column {
    /// The mesher and light solver only consult the voxel pages. A retained
    /// snapshot forces a copy before a write, so pointer equality is exact.
    pub fn shares_terrain(&self, other: &Self) -> bool {
        self.min_y == other.min_y
            && self.max_y == other.max_y
            && self
                .sections
                .iter()
                .zip(&other.sections)
                .all(|(a, b)| a.shared(b))
    }
}

impl Section {
    fn shared(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Uniform(a), Self::Uniform(b)) => a == b,
            (Self::Single(i, a), Self::Single(j, b)) => i == j && a == b,
            (Self::Compact(a, _), Self::Compact(b, _)) => Arc::ptr_eq(a, b),
            (Self::Deep(a), Self::Deep(b)) => Arc::ptr_eq(a, b),
            (Self::Dense(a, _), Self::Dense(b, _)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl Column {
    /// Test the one changed 16³ section against an immutable snapshot. A
    /// second page or cell makes this unsuitable for a single-cell repair.
    /// Return a signed local x/y/z, before, after. No hash collisions.
    pub fn single_terrain_edit(&self, current: &Column) -> Option<([i32; 3], Block, Block)> {
        if (self.min_y, self.max_y) != (current.min_y, current.max_y) {
            return None;
        }
        let mut pages = self
            .sections
            .iter()
            .zip(&current.sections)
            .enumerate()
            .filter(|(_, (old, new))| !old.shared(new));
        let (section, (old, new)) = pages.next()?;
        if pages.next().is_some() {
            return None;
        }
        let mut result = None;
        for i in 0..SECTION_VOLUME {
            let a = old.get(i);
            let b = new.get(i);
            if a == b {
                continue;
            }
            if result.is_some() {
                return None;
            }
            let y = self.min_y + (section * 16 + i / 256) as i32;
            result = Some(([(i % 16) as i32, y, (i / 16 % 16) as i32], a, b));
        }
        result
    }
}
