//! Expand the existing three bearings into concentric search regions.
//! Never depend on platform trigonometry or the order of column visits.
use crate::{Generator, climate::hash};

const OUTER: [i32; 7] = [6, 10, 15, 21, 28, 36, 9];
const TURN: i64 = 65_536;

// Integer rational sine approximation on each half turn. At landmark
// distances its angular error is smaller than our placement jitter.
fn project(angle: i64, r: i32) -> i32 {
    let t = angle.rem_euclid(TURN / 2);
    let product = t * (TURN / 2 - t);
    let m = 16 * product * i64::from(r) / (5 * (TURN / 2).pow(2) - 4 * product);
    if angle.rem_euclid(TURN) < TURN / 2 {
        m as i32
    } else {
        -(m as i32)
    }
}

fn outer(seed: u64, ring: i32, i: i32, n: i32) -> [i32; 2] {
    let phase = hash(seed ^ 0x97df, i64::from(ring), 0, 0) as u16;
    let bits = hash(seed ^ 0x95a6, i64::from(ring), 0, i64::from(i));
    let angle = i64::from(phase) + i64::from(i) * TURN / i64::from(n);
    let radius = 2048 + ring * 3072 + (bits % 1537) as i32 - 768;
    let mut start = [0; 2];
    // Prefer land with enough cover for the chamber. Only radial offsets
    // are tried, keeping each start within its own angular sector.
    for shift in [0, 96, -96, 192, -192] {
        let x = project(angle + TURN / 4, radius + shift);
        let z = project(angle, radius + shift);
        let at = Generator::Watersheds.base_surface(seed, x.into(), z.into());
        start = [x, z];
        if at.height > 62 {
            break;
        }
    }
    start
}

impl Generator {
    /// Generation and location queries share the same portal centers.
    pub fn strongholds(self, seed: u64) -> impl Iterator<Item = [i32; 2]> {
        self.nearby_strongholds(seed, None)
    }

    pub(crate) fn nearby_strongholds(
        self,
        seed: u64,
        area: Option<([i32; 2], i32)>,
    ) -> impl Iterator<Item = [i32; 2]> {
        let old = crate::strongholds(seed)
            .into_iter()
            .take(if self.structures() { 3 } else { 0 });
        let rings = OUTER.into_iter().enumerate().filter(move |&(j, _)| {
            self == Self::Watersheds
                && area.is_none_or(|([x, z], margin)| {
                    let dist2 = i64::from(x).pow(2) + i64::from(z).pow(2);
                    let r = 2048 + 3072 * (j as i64 + 1);
                    let d = 1088 + 2 * i64::from(margin);
                    ((r - d).max(0).pow(2)..=(r + d).pow(2)).contains(&dist2)
                })
        });
        old.chain(
            rings.flat_map(move |(j, n)| (0..n).map(move |i| outer(seed, j as i32 + 1, i, n))),
        )
    }
}
