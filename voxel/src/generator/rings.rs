//! Portal centers are shared by the map, eyes and chunk planner. Keep the
//! placement integer-only and independent of the order of column visits.
use crate::{
    Generator,
    climate::{Habitat, hash, watershed},
};

const RINGS: [i32; 8] = [3, 6, 10, 15, 21, 28, 36, 9];
const SHIFT: i32 = 112;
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

fn preferred(h: Habitat) -> bool {
    use Habitat::*;
    // Only Overworld habitats reach this search. Eligible cave regions at
    // the search depth count even if the overlying surface is ocean.
    !h.is_ocean()
        && !h.is_beach()
        && !h.is_river()
        && !matches!(
            h,
            StonyShore | Swamp | MangroveSwamp | DeepDark | DappledForest
        )
}

fn relocate(seed: u64, center: [i32; 2]) -> [i32; 2] {
    let [x, z] = center;
    let mut fallback = None;
    // Bounded search within seven chunks on each axis. A preference is not
    // a veto. Preserve the site even in an unbroken ocean or marsh.
    for attempt in 0..=8 {
        let bits = hash(seed ^ 0x4736, i64::from(x), attempt, i64::from(z));
        let offset = |v: u32| (v % 15) as i32 * 16 - SHIFT;
        let [a, b] = if attempt == 0 {
            center
        } else {
            [x + offset(bits as u32), z + offset((bits >> 32) as u32)]
        };
        let area = watershed(seed, a.into(), b.into());
        if area.surface.height >= 32 {
            if preferred(area.at(0)) {
                return [a, b];
            }
            fallback.get_or_insert([a, b]);
        }
    }
    fallback.unwrap_or(center)
}

type Window = Option<([i32; 2], i32)>;

fn portals(seed: u64, ring: i32, count: i32, area: Window) -> impl Iterator<Item = [i32; 2]> {
    let phase = hash(seed ^ 0x97df, i64::from(ring), 0, 0) as u16;
    // The final ring leaves one of its ten angular slots vacant.
    let slots = if count == 9 { 10 } else { count };
    (0..count).filter_map(move |i| {
        let bits = hash(seed ^ 0x95a6, i64::from(ring), 0, i64::from(i));
        let angle = i64::from(phase) + i64::from(i) * TURN / i64::from(slots);
        let radius = 2048 + ring * 3072 + (bits % 1281) as i32 - 640;
        let center = |a| project(a, radius).div_euclid(16) * 16 + 8;
        let start = [center(angle + TURN / 4), center(angle)];
        if let Some(([x, z], margin)) = area
            && x.abs_diff(start[0]).max(z.abs_diff(start[1])) > (margin + SHIFT) as u32
        {
            return None;
        }
        Some(relocate(seed, start))
    })
}

impl Generator {
    /// Version-aware portal centers. Historical worlds retain the three
    /// original bearings. Fresh worlds use all eight concentric rings.
    pub fn strongholds(self, seed: u64) -> impl Iterator<Item = [i32; 2]> {
        self.nearby_strongholds(seed, None)
    }

    pub(crate) fn nearby_strongholds(
        self,
        seed: u64,
        area: Window,
    ) -> impl Iterator<Item = [i32; 2]> {
        let legacy = self.structures() && !self.has_watersheds();
        let old = crate::strongholds(seed)
            .into_iter()
            .take(if legacy { 3 } else { 0 });
        let rings = RINGS.into_iter().enumerate().filter(move |&(j, _)| {
            self.has_watershed_structures()
                && area.is_none_or(|([x, z], margin)| {
                    // Do not sample the climate for every portal while
                    // generating a single chunk. Include the radial jitter,
                    // both displacement axes, rounding and caller's margin.
                    let dist2 =
                        u64::from(x.unsigned_abs()).pow(2) + u64::from(z.unsigned_abs()).pow(2);
                    let r = 2048 + 3072 * j as u64;
                    let d = 1024 + 2 * margin as u64;
                    (r.saturating_sub(d).pow(2)..=(r + d).pow(2)).contains(&dist2)
                })
        });
        old.chain(rings.flat_map(move |(j, n)| portals(seed, j as i32, n, area)))
    }
}
