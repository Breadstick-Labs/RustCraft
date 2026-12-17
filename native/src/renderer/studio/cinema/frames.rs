//! A prepared preview and a reproducible take share the same disk index.
//! Shots advance in simulation order, which can wrap at the film's start.
//! A fixed-width index maps dense output ordinals to variable-length rows.
//! No space is reserved for frames we have not reached.
use super::*;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de, ser};
use std::cell::RefCell;
use std::io::{Read, Seek, SeekFrom};

struct Files {
    index: fs::File,
    data: fs::File,
}

pub(super) struct Rows {
    files: RefCell<Files>,
    pub count: u32,
}

impl Rows {
    pub fn new() -> Result<Self> {
        Ok(Self {
            files: RefCell::new(Files {
                index: tempfile::tempfile()?,
                data: tempfile::tempfile()?,
            }),
            count: 0,
        })
    }

    pub fn push(&mut self, ordinal: u32, row: &Exposure, png: &[u8]) -> Result<()> {
        let Files { index, data } = self.files.get_mut();
        let bytes = serde_json::to_vec(row)?;
        let offset = data.seek(SeekFrom::End(0))?;
        data.write_all(&bytes)?;
        data.write_all(png)?;
        index.seek(SeekFrom::Start(u64::from(ordinal) * 24))?;
        for n in [offset, bytes.len() as u64, png.len() as u64] {
            index.write_all(&n.to_le_bytes())?;
        }
        self.count = self
            .count
            .checked_add(1)
            .context("too many output frames")?;
        Ok(())
    }

    pub fn get(&self, ordinal: u32) -> Result<(Exposure, Vec<u8>)> {
        ensure!(ordinal < self.count, "no such output frame");
        let Files { index, data } = &mut *self.files.borrow_mut();
        index.seek(SeekFrom::Start(u64::from(ordinal) * 24))?;
        let mut read = || -> Result<u64> {
            let mut bytes = [0; 8];
            index.read_exact(&mut bytes)?;
            Ok(u64::from_le_bytes(bytes))
        };
        let offset = read()?;
        let len = usize::try_from(read()?)?;
        let size = usize::try_from(read()?)?;
        data.seek(SeekFrom::Start(offset))?;
        let mut bytes = vec![0; len];
        data.read_exact(&mut bytes)?;
        let row = serde_json::from_slice(&bytes)?;
        let mut png = vec![0; size];
        data.read_exact(&mut png)?;
        Ok((row, png))
    }
}

// Keep format 1 readable by existing consumers, including the JSON frames
// array, without keeping the whole array or all decoded rows in memory.
impl Serialize for Rows {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use ser::SerializeSeq;
        let mut seq = serializer.serialize_seq(Some(self.count as usize))?;
        for i in 0..self.count {
            let (row, _) = self.get(i).map_err(ser::Error::custom)?;
            seq.serialize_element(&row)?;
        }
        seq.end()
    }
}

impl<'de> Deserialize<'de> for Rows {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visitor;
        impl<'de> de::Visitor<'de> for Visitor {
            type Value = Rows;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("an array of frame records")
            }
            fn visit_seq<A: de::SeqAccess<'de>>(self, mut seq: A) -> Result<Rows, A::Error> {
                let mut rows = Rows::new().map_err(de::Error::custom)?;
                while let Some(row) = seq.next_element()? {
                    rows.push(rows.count, &row, &[])
                        .map_err(de::Error::custom)?;
                }
                Ok(rows)
            }
        }
        deserializer.deserialize_seq(Visitor)
    }
}
