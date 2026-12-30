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

pub(super) fn visible(map: &Storage, feet: Point) -> Storage {
    if map.len() <= NEARBY_LIMIT {
        return nearby(map, feet, None);
    }
    let center = feet.map(|v| v.floor() as i32);
    let mut entries = Vec::new();
    // In a dense room we can stop if the inner sphere alone fills the
    // snapshot. Nothing outside its enclosing cube can displace those slots.
    for radius in [5, 32] {
        entries.clear();
        let mut inside = 0;
        let lo = center.map(|n| n.saturating_sub(radius));
        let hi = center.map(|n| n.saturating_add(radius));
        let mut iter = map.range(lo..);
        let mut skip_until = lo;
        while let Some((p @ &[x, y, z], shelf)) = iter.next() {
            if *p > hi {
                break;
            }
            // Cells sort by X, Y, Z. Seek past entire out-of-range rows
            // instead of walking every distant shelf with a similar X.
            let next = if y < lo[1] {
                [x, lo[1], lo[2]]
            } else if y > hi[1] || (y == hi[1] && z > hi[2]) {
                [x + 1, lo[1], lo[2]]
            } else if z < lo[2] {
                [x, y, lo[2]]
            } else if z > hi[2] {
                [x, y + 1, lo[2]]
            } else {
                if radius == 5
                    && (x - center[0]).pow(2) + (y - center[1]).pow(2) + (z - center[2]).pow(2)
                        <= radius * radius
                {
                    inside += 1;
                }
                entries.push((p, shelf));
                continue;
            };
            // Seeking is dearer than advancing one cell in a sparse row.
            // Only jump when two consecutive cells are in the same gap.
            if *p < skip_until {
                iter = map.range(next..);
            }
            skip_until = next;
        }
        if inside >= NEARBY_LIMIT {
            break;
        }
    }
    closest(entries, feet, None)
}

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
        if values.len() > NEARBY_LIMIT
            || values
                .iter()
                .flat_map(|(_, s)| s.slots.iter().flatten())
                .any(|&s| s.public_cargo() != s)
        {
            return None;
        }
        self.shelves = checked(values)?;
        Some(())
    }
}

#[test]
fn wood_shelf_view_seeks_over_distant_rows_and_keeps_nearest_stacks() {
    let mut map = Storage::new();
    let shelf = Shelf {
        id: 4354,
        slots: [Some(Stack::one(264)), None, None],
    };
    let feet = [-0.1, 90.2, -15.9];
    for x in -35..=33 {
        for y in [0, 58, 90, 122, 260] {
            for z in [-9002, -9001, -9000, 9000, 9001, 9002] {
                map.insert([x, y, z], shelf);
            }
        }
    }
    for x in [-34, -33, -1, 31, 32] {
        for y in [57, 58, 90, 122, 123] {
            for z in [-49, -48, -16, 16, 17] {
                map.insert([x, y, z], shelf);
            }
        }
    }
    assert_eq!(visible(&map, feet), nearby(&map, feet, None));
    assert_eq!(visible(&map, feet).len(), 27);

    // Even a nearly full inner cube must not hide a closer shelf just
    // outside it when most of those inside are in the corners.
    for x in -5..=5 {
        for y in -5..=5 {
            for z in [-5, -4, 4, 5] {
                map.insert([x - 1, y + 90, z - 16], shelf);
            }
        }
    }
    map.insert([5, 90, -16], shelf);
    assert!(visible(&map, feet).contains_key(&[5, 90, -16]));
    assert_eq!(visible(&map, feet), nearby(&map, feet, None));

    for x in -6..=6 {
        for y in -6..=6 {
            for z in -6..=6 {
                map.insert([x - 1, y + 90, z - 16], shelf);
            }
        }
    }
    let view = visible(&map, feet);
    assert_eq!(view.len(), NEARBY_LIMIT);
    // The lattice ball of radius 4 has 257 points, including ties.
    assert!(
        view.keys()
            .all(|[x, y, z]| (x + 1).pow(2) + (y - 90).pow(2) + (z + 16).pow(2) <= 16)
    );
}

#[test]
fn a_shelf_saves_the_real_stack_but_shows_only_the_public_one() {
    let mut host = Furnishings::default();
    let p = [5, 75, 11];
    let item = Stack::checked(4337, 4, 1).unwrap();
    let shelf = Shelf {
        id: 4354,
        slots: [None, Some(item), None],
    };
    host.shelves.insert(p, shelf);
    let mut guest = Furnishings::default();
    assert!(guest.receive_shelves(vec![(p, shelf)]).is_none());
    let view = host.view([5.5, 75., 11.5]);
    guest
        .receive_shelves(view.shelves.into_iter().collect())
        .unwrap();
    assert_eq!(guest.shelves[&p].slots[1], Some(Stack::one(4337)));
    let restored: Furnishings =
        serde_json::from_slice(&serde_json::to_vec(&host).unwrap()).unwrap();
    assert_eq!(restored.shelves[&p].slots[1], Some(item));
}
