//! A shelf has one physical inventory in the host's furnishings. Its
//! nearby projection travels only on the matching block palette.
use super::*;
use crate::Stack;
use serde::{Deserializer, Serializer, de::Error};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shelf {
    pub id: u16,
    pub slots: [Option<Stack>; 3],
}

pub type ShelfView = Vec<(Cell, Shelf)>;
type Storage = BTreeMap<Cell, Shelf>;

pub(super) fn serialize<S: Serializer>(value: &Storage, s: S) -> Result<S::Ok, S::Error> {
    if s.is_human_readable() {
        s.collect_seq(value.iter())
    } else {
        s.serialize_unit()
    }
}

pub(super) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Storage, D::Error> {
    if !d.is_human_readable() {
        return <()>::deserialize(d).map(|_| Storage::new());
    }
    checked(ShelfView::deserialize(d)?).ok_or_else(|| D::Error::custom("invalid shelf inventory"))
}

fn checked(values: ShelfView) -> Option<Storage> {
    let mut entries = Storage::new();
    for (p, shelf) in values {
        if !rustcraft_voxel::Generator::Tall.contains_y(p[1])
            || !matches!(shelf.id, 4354..=4366)
            || shelf.slots.iter().all(Option::is_none)
            || shelf.slots.iter().flatten().any(|s| !s.valid())
            || entries.insert(p, shelf).is_some()
        {
            return None;
        }
    }
    Some(entries)
}

impl Furnishings {
    pub fn receive_shelves(&mut self, values: ShelfView) -> Option<()> {
        if values.len() > NEARBY_LIMIT {
            return None;
        }
        self.shelves = checked(values)?;
        Some(())
    }
}
