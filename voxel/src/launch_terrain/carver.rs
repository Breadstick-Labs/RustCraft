//! Long, curved fissures cut through the local density field. Trace each
//! course in fixed point relative to the receiving window. Nothing here
//! reads neighboring chunks or depends on the order in which they load.
use crate::climate::hash;
use std::cell::RefCell;

type Ray = [u128; 2];
// One trace covers a chunk and the neighbors sampled for decoration
// and room support. Align the window so that spawn is at its center.
const SIDE: i64 = 48;
const PAGES: usize = 4;

struct Page {
    width: i32,
    rays: Box<[Ray]>,
}

impl Page {
    fn new(width: i32) -> Self {
        Self {
            width,
            rays: vec![[0; 2]; (width * width) as usize].into_boxed_slice(),
        }
    }
}

struct Cuts {
    key: (u64, i64, i64),
    page: Page,
}

// Rooms, springs and wall decoration ask for individual rays on both
// sides of a chunk boundary. Share their immutable masks, never edits.
thread_local! {
    static RECENT: RefCell<Vec<Cuts>> = const { RefCell::new(Vec::new()) };
}

pub(super) fn at(seed: u64, x: i64, z: i64) -> Ray {
    let (x, z) = (x + 16, z + 16);
    let key = (
        seed,
        x.div_euclid(SIDE) * (SIDE / 16) - 1,
        z.div_euclid(SIDE) * (SIDE / 16) - 1,
    );
    let index = (SIDE * z.rem_euclid(SIDE) + x.rem_euclid(SIDE)) as usize;
    RECENT.with_borrow_mut(|pages| {
        if let Some(i) = pages.iter().position(|c| c.key == key) {
            pages[..=i].rotate_right(1);
        } else {
            if pages.len() == PAGES {
                pages.pop();
            }
            pages.insert(
                0,
                Cuts {
                    key,
                    page: trace(key, SIDE as i32),
                },
            );
        }
        pages[0].page.rays[index]
    })
}

/// Avoid rooting trees over an opening, including marginal wet soil.
pub(super) fn reaches(seed: u64, x: i64, z: i64, roof: i32) -> bool {
    if !(-64..192).contains(&roof) || x.abs().max(z.abs()) <= 16 {
        return false;
    }
    let i = (roof + 64) as usize;
    at(seed, x, z)[i / 128] & (1_u128 << (i % 128)) != 0
}

fn trace((seed, x, z): (u64, i64, i64), width: i32) -> Page {
    let mut page = Page::new(width);
    let last = i64::from(width / 16 - 1);
    for j in -8..=last + 8 {
        for i in -8..=last + 8 {
            let (dx, dz) = (i - i.clamp(0, last), j - j.clamp(0, last));
            if dx * dx + dz * dz > 81 {
                continue;
            }
            let h = hash(seed ^ 0x3a90, x + i, 0, z + j);
            for (kind, (chance, bottom, range)) in [(15, -56, 237), (7, -56, 104), (1, 10, 58)]
                .into_iter()
                .enumerate()
            {
                if (h >> (kind * 20)) % 100 >= chance {
                    continue;
                }
                let canyon = kind == 2;
                let mut random = Stream(hash(h, 0, kind as i64, 0));
                let count = if canyon {
                    1
                } else {
                    let hi = random.below(15) + 1;
                    let mid = random.below(hi) + 1;
                    random.below(mid)
                };
                for _ in 0..count {
                    let start = Cross {
                        x: i as i32 * 256 + random.below(256),
                        z: j as i32 * 256 + random.below(256),
                        y: 16 * (bottom + random.below(range)),
                        bearing: random.below(16),
                    };
                    let length = if canyon {
                        42 + random.below(13)
                    } else {
                        26 + random.below(29)
                    };
                    if !canyon && random.below(4) == 0 {
                        let radius = 52 + random.below(70);
                        start.cut(&mut page, radius, radius / 2, 13);
                        let extra = 1 + random.below(3);
                        for _ in 0..extra {
                            let bearing = random.below(16);
                            Cross { bearing, ..start }.extend(
                                &mut page,
                                &mut random,
                                length,
                                false,
                                false,
                            );
                        }
                    }
                    start.extend(&mut page, &mut random, length, canyon, true);
                }
            }
        }
    }
    page
}

struct Stream(u64);
impl Stream {
    fn below(&mut self, n: i32) -> i32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (((self.0 >> 32) * n as u64) >> 32) as i32
    }
}

// Sixteenths of a block. The longest course reaches 110 blocks,
// including any fork. A radius under ten leaves the ninth ring clear.
#[derive(Clone, Copy)]
struct Cross {
    x: i32,
    y: i32,
    z: i32,
    bearing: i32,
}

impl Cross {
    fn extend(
        mut self,
        page: &mut Page,
        random: &mut Stream,
        length: i32,
        canyon: bool,
        fork: bool,
    ) {
        const WAVE: [i32; 16] = [
            0, 12, 23, 30, 32, 30, 23, 12, 0, -12, -23, -30, -32, -30, -23, -12,
        ];
        let floor = 7 + random.below(10);
        let mut drift = 0;
        let mut pitch = random.below(7) - 3;
        let wide = random.below(33) + random.below(17);
        let breadth = if canyon || random.below(8) == 0 {
            wide * 2
        } else {
            wide
        };
        let vertical = if canyon { 56 } else { 13 + random.below(9) };
        let horizontal = 12 + random.below(10);
        for step in 0..length {
            if step % 4 == 0 {
                drift = (drift + random.below(3) - 1).clamp(-2, 2);
                pitch = (pitch * 3 / 4 + random.below(9) - 4).clamp(-12, 12);
                self.bearing += drift.signum();
            }
            self.x += WAVE[(self.bearing & 15) as usize];
            self.z += WAVE[((self.bearing + 4) & 15) as usize];
            self.y += if canyon { pitch / 2 } else { pitch };
            let radius = 22 + breadth * step * (length - step) * 4 / (length * length);
            let rx = radius * horizontal / 16;
            let ry = radius * vertical / 16;
            self.cut(page, rx, ry, floor);
            if fork && !canyon && step == length / 2 && wide > 19 && random.below(4) != 0 {
                let mut branch = self;
                branch.bearing += if random.below(2) == 0 { 4 } else { -4 };
                branch.extend(page, random, length - step - 1, false, false);
            }
        }
    }

    fn cut(self, page: &mut Page, rx: i32, ry: i32, floor: i32) {
        let edge = page.width * 16 - 8;
        if self.x + rx < 8 || self.z + rx < 8 || self.x - rx > edge || self.z - rx > edge {
            return;
        }
        for z in ((self.z - rx + 7) >> 4).max(0)..=((self.z + rx - 8) >> 4).min(page.width - 1) {
            let dz = z * 16 + 8 - self.z;
            for x in ((self.x - rx + 7) >> 4).max(0)..=((self.x + rx - 8) >> 4).min(page.width - 1)
            {
                let dx = x * 16 + 8 - self.x;
                let inside = rx * rx - dx * dx - dz * dz;
                if inside <= 0 {
                    continue;
                }
                let rise = inside.isqrt() * ry / rx;
                let low = ((self.y - rise.min(floor * ry / 16) + 7) >> 4).max(-58);
                let high = ((self.y + rise - 8) >> 4).min(191);
                let ray = &mut page.rays[(page.width * z + x) as usize];
                if low <= high && low < 64 {
                    ray[0] |= (u128::MAX << (low + 64)) & (u128::MAX >> (63 - high.min(63)));
                }
                if low <= high && high >= 64 {
                    ray[1] |= (u128::MAX << (low.max(64) - 64)) & (u128::MAX >> (191 - high));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipping_replays_curves_and_forks_on_both_axes() {
        // Shift the clipping window by half a chunk and compare its
        // overlap with the original. Include the mask split at Y=64.
        for canyon in [false, true] {
            let mut common = [0, 0];
            for seed in 0..128 {
                let course = Cross {
                    x: 196,
                    y: 64 * 16,
                    z: 196,
                    bearing: seed as i32 & 15,
                };
                let draw = |start: Cross| {
                    let mut page = Page::new(16);
                    start.extend(&mut page, &mut Stream(seed), 53, canyon, true);
                    page.rays
                };
                let first = draw(course);
                let shifted = draw(Cross {
                    x: 68,
                    z: 68,
                    ..course
                });
                for x in 0..8 {
                    for z in 0..8 {
                        let expected = first[(z + 8) * 16 + x + 8];
                        assert_eq!(shifted[z * 16 + x], expected);
                        for j in 0..2 {
                            common[j] += expected[j].count_ones();
                        }
                    }
                }
            }
            assert!(common.iter().all(|&n| n > 1000), "{common:?}");
        }
    }

    #[test]
    fn changing_seeds_and_evicting_pages_preserves_all_signed_rays() {
        for (x, z) in [
            (-17, 1),
            (0, -1),
            (i64::from(i32::MAX), i64::from(i32::MIN)),
        ] {
            let mut cells = 0;
            let mut occupied = 0;
            for seed in 0..64 {
                let direct = trace((seed, x, z), 16).rays;
                for i in (0..256).rev() {
                    let cut = at(seed, x * 16 + (i % 16) as i64, z * 16 + (i / 16) as i64);
                    assert_eq!(cut, direct[i]);
                    assert_eq!(cut[0] & 63, 0);
                    occupied += u32::from(cut != [0, 0]);
                    cells += cut[0].count_ones() + cut[1].count_ones();
                }
            }
            // Leave variation in each survey, including untouched rays.
            assert!((3000..15000).contains(&occupied));
            assert!((24000..180000).contains(&cells));
        }
        RECENT.with_borrow(|pages| assert_eq!(pages.len(), PAGES));
    }
}
