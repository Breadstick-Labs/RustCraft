//! Fit a chamber to the natural voids before any landmark edits. The
//! attempt coordinate marks the cage, one block above the masonry floor.
use super::{Block, Brush, Generator, Kind, Site};
use crate::{climate::hash, launch_terrain::Caverns};
use std::cell::RefCell;

// Every originating column has an independent upper and lower stream.
// A failed draw consumes its slot. Reservation conflicts come afterwards.
fn chamber_draws(seed: u64, cx: i32, cz: i32) -> impl Iterator<Item = (i32, i32, i32, u64)> {
    (0..14).map(move |i| {
        let bits = hash(seed ^ 0x716f_6f6d, cx.into(), i, cz.into());
        let x = cx * 16 + (bits & 15) as i32;
        let z = cz * 16 + ((bits >> 4) & 15) as i32;
        let y = if i < 10 {
            ((bits >> 8) % 320) as i32
        } else {
            -58 + ((bits >> 8) % 58) as i32
        };
        let variant = hash(seed ^ 0x4c41_594f_5554, x.into(), y.into(), z.into());
        (x, y, z, variant)
    })
}

#[test]
fn upper_and_deep_room_attempts_stay_in_their_source_chunk() {
    for (cx, cz) in [(0, 0), (-17, 16), (i32::MAX / 16, i32::MIN / 16)] {
        let draws = chamber_draws(64, cx, cz).collect::<Vec<_>>();
        assert_eq!(draws.len(), 14);
        for (i, (x, y, z, _)) in draws.into_iter().enumerate() {
            assert_eq!((x.div_euclid(16), z.div_euclid(16)), (cx, cz));
            assert!(if i < 10 {
                (0..320).contains(&y)
            } else {
                (-58..0).contains(&y)
            });
        }
    }
}

// Seven slots on each wall plus the four corners. Store them in the high word of the
// variant. The plan is axis aligned (no brush rotation), leaving the
// two cage selector bits and both span draws independent of the doors.
#[derive(Clone, Copy)]
struct Room {
    rx: i32,
    rz: i32,
    doors: u32,
}
impl Room {
    fn new(bits: u64) -> Self {
        Self {
            rx: 3 + ((bits >> 4) & 1) as i32,
            rz: 3 + ((bits >> 5) & 1) as i32,
            doors: (bits >> 32) as u32,
        }
    }

    fn side(self, dx: i32, dz: i32) -> Option<(u32, i32, i32)> {
        if dx.abs() == self.rx && dz.abs() == self.rz {
            let n = 28 + i32::from(dx > 0) + 2 * i32::from(dz > 0);
            Some((1 << n, dx.signum(), dz.signum()))
        } else if dx.abs() == self.rx && dz.abs() < self.rz {
            let n = if dx < 0 { 0 } else { 7 };
            Some((1 << (n + dz + 3), dx.signum(), 0))
        } else if dz.abs() == self.rz && dx.abs() < self.rx {
            let n = if dz < 0 { 14 } else { 21 };
            Some((1 << (n + dx + 3), 0, dz.signum()))
        } else {
            None
        }
    }

    // Check the perimeter first. Most attempts miss a gallery entirely,
    // so only promising shells pay for the interior support samples.
    fn fit(self, seed: u64, [x, y, z]: [i32; 3]) -> Option<u32> {
        let ray = |dx: i32, dz: i32| {
            let (wx, wz) = (i64::from(x + dx), i64::from(z + dz));
            Caverns::chamber(seed, wx, y, wz)
        };
        let supported =
            |dx, dz| ray(dx, dz).filter(|c| c.fill(y - 1).is_none() && c.fill(y + 4).is_none());
        let open = |c: &Caverns| (y..=y + 1).all(|h| c.fill(h) == Some(Block::Air));
        let mut doors = 0u32;
        let mut openings = 0;
        let mut accessible = false;
        let mut turn = None;
        for dx in -self.rx..=self.rx {
            for dz in -self.rz..=self.rz {
                if dx.abs() != self.rx && dz.abs() != self.rz {
                    continue;
                }
                let c = supported(dx, dz)?;
                if !open(&c) {
                    continue;
                }
                openings += 1;
                if openings > 5 {
                    return None;
                }
                let (bit, sx, sz) = self.side(dx, dz)?;
                if sx == 0 || sz == 0 {
                    doors |= bit;
                    accessible = accessible || ray(dx + sx, dz + sz).as_ref().is_some_and(open);
                } else if !accessible && turn.is_none() {
                    // Where a cave just clips a corner, bevel one jamb
                    // to let a player turn into the room. A pocket with
                    // no two-high continuation doesn't count as access.
                    for (u, v) in [(sx, 0), (0, sz)] {
                        if !ray(dx + u, dz + v).as_ref().is_some_and(open) {
                            continue;
                        }
                        let (jamb, a, b) = self.side(dx - u, dz - v)?;
                        if ray(dx - u + a, dz - v + b).is_some_and(|c| {
                            (y..=y + 1)
                                .all(|h| !matches!(c.fill(h), Some(Block::Lava | Block::Water)))
                        }) {
                            turn = Some(bit | jamb);
                            break;
                        }
                    }
                }
            }
        }
        if !accessible {
            doors |= turn?;
            if doors.count_ones() > 5 {
                return None;
            }
        }
        for dx in 1 - self.rx..self.rx {
            for dz in 1 - self.rz..self.rz {
                supported(dx, dz)?;
            }
        }
        Some(doors)
    }

    fn treasures(self, variant: u64) -> impl Iterator<Item = (i32, i32)> {
        let mut previous = None;
        (0..2).filter_map(move |i| {
            let p = (0..3).find_map(|j| {
                let bits = hash(variant, i, 0, j);
                let x = 1 - self.rx + ((bits as u32) % (2 * self.rx - 1) as u32) as i32;
                let z = 1 - self.rz + (((bits >> 32) as u32) % (2 * self.rz - 1) as u32) as i32;
                // Exactly one wall must back the chest. A corner next
                // to a doorway would plug it even with one solid wall.
                let back = match (x.abs() + 1 == self.rx, z.abs() + 1 == self.rz) {
                    (true, false) => self.side(x + x.signum(), z),
                    (false, true) => self.side(x, z + z.signum()),
                    _ => None,
                }?;
                // Two diagonally touching chests can also fence off
                // the free square just inside a beveled corner.
                let clear = previous.is_none_or(|(u, v)| {
                    let (dx, dz) = (x.abs_diff(u), z.abs_diff(v));
                    dx != dz || dx > 1
                });
                (self.doors & back.0 == 0 && clear).then_some((x, z))
            });
            previous = p;
            p
        })
    }
}

pub(super) fn paint(b: &mut Brush<'_>, variant: u64) {
    use Block::*;
    let room = Room::new(variant);
    let Room { rx, rz, .. } = room;
    // The solid layer surveyed above the chamber stays in place.
    b.fill([-rx, 1, -rz], [rx, 4, rz], Cobblestone);
    b.fill([1 - rx, 1, 1 - rz], [rx - 1, 4, rz - 1], Air);
    for x in -rx..=rx {
        for z in -rz..=rz {
            let block = if hash(variant, x.into(), 0, z.into()) & 3 == 0 {
                Cobblestone
            } else {
                MossyCobblestone
            };
            b.set(x, 0, z, block);
            if let Some((bit, ..)) = room.side(x, z)
                && room.doors & bit != 0
            {
                b.fill([x, 1, z], [x, 2, z], Air);
            }
        }
    }
    for (x, z) in room.treasures(variant) {
        b.chest(x, 1, z);
    }
    b.set(0, 1, 0, super::room_cage(b.variant()));
}

type Key = (Generator, u64, i32, i32);
// A room survey is expensive compared with drawing its center. Only fit
// candidates within reach, keeping the other slots available when a
// different neighbor asks about this source. A collision only evicts the
// memoized fits. Emit successful rooms in draw order, never request order.
struct Survey {
    key: Key,
    seen: u16,
    fits: [Option<Site>; 14],
}

thread_local! {
    static PLANS: RefCell<Vec<Option<Survey>>> =
        RefCell::new(std::iter::repeat_with(|| None).take(64).collect());
}

fn plans(key: Key, [x, z]: [i32; 2], reach: u32) -> Vec<Site> {
    PLANS.with_borrow_mut(|cache| {
        let (g, seed, cx, cz) = key;
        let slot = &mut cache[((cx & 7) + 8 * (cz & 7)) as usize];
        if slot.as_ref().is_none_or(|s| s.key != key) {
            *slot = Some(Survey {
                key,
                seen: 0,
                fits: [None; 14],
            });
        }
        let survey = slot.as_mut().unwrap();
        chamber_draws(seed, cx, cz)
            .enumerate()
            .filter_map(|(i, (a, y, b, bits))| {
                if x.abs_diff(a).max(z.abs_diff(b)) > reach {
                    return None;
                }
                if survey.seen & (1 << i) == 0 {
                    survey.seen |= 1 << i;
                    let doors = Room::new(bits).fit(seed, [a, y, b])?;
                    let variant = bits & 0xffff_fffc | (u64::from(doors) << 32);
                    survey.fits[i] = Some(Site::new(g, Kind::MonsterRoom, [a, y - 1, b], variant));
                }
                survey.fits[i]
            })
            .collect()
    })
}

pub(super) fn visit(
    g: Generator,
    seed: u64,
    [x, z]: [i32; 2],
    reach: i32,
    visit: &mut impl FnMut(Site),
) {
    for j in (z - reach).div_euclid(16)..=(z + reach).div_euclid(16) {
        for i in (x - reach).div_euclid(16)..=(x + reach).div_euclid(16) {
            for s in plans((g, seed, i, j), [x, z], reach as u32) {
                visit(s);
            }
        }
    }
}

#[test]
fn clipped_queries_keep_other_draws_and_survive_collision() {
    let key = (Generator::Watersheds, 3905553, -3, 2);
    let query = |at, reach| plans(key, at, reach);
    assert!(query([-33, 47], 0).is_empty());
    let selected = query([-42, 39], 0);
    assert_eq!(selected.len(), 1);
    assert_eq!(selected[0].origin, [-42, -40, 39]);
    let full = query([-41, 39], 8);
    assert!(full.contains(&selected[0]));
    plans((Generator::Watersheds, 64, 5, -6), [87, -89], 8);
    assert_eq!(query([-41, 39], 8), full);
    assert_eq!(query([-42, 39], 0), selected);
}
