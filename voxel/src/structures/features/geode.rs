//! The Trials geode keeps the landmark's footprint and entrance. Select
//! growths in site space so even a clipped-away support can carry a bud.
use super::{Block::*, Brush};
use crate::climate::hash;

const STAGES: [crate::Block; 4] = [
    SmallAmethystBud,
    MediumAmethystBud,
    LargeAmethystBud,
    AmethystCluster,
];

fn entrance([x, y, z]: [i32; 3]) -> bool {
    (-1..=0).contains(&x) && (-1..=0).contains(&y) && (-6..=-3).contains(&z)
}

pub(super) fn build(b: &mut Brush) {
    // Brush::variant rotates the two turn bits into the high end.
    let seed = b.variant() & (u64::MAX >> 2);
    let mut crystals = Vec::new();
    let mut best = (u64::MAX, [0; 3]);
    for x in -6..=6 {
        for y in -6..=6 {
            for z in -6..=6 {
                let p = [x, y, z];
                let block = match x * x + y * y + z * z {
                    0..=18 => Air,
                    _ if entrance(p) => Air,
                    19..=24 => {
                        let [u, v, w] = p.map(|n| i64::from(n + 6));
                        let roll = hash(seed, u, v, w);
                        let alternate = roll % 1000;
                        best = best.min((alternate, p));
                        if alternate < 83 {
                            if roll / 1000 % 100 < 35 {
                                crystals.push((p, STAGES[(roll >> 62) as usize]));
                            }
                            BuddingAmethyst
                        } else {
                            AmethystBlock
                        }
                    }
                    25..=32 => Calcite,
                    33..=40 => SmoothBasalt,
                    _ => continue,
                };
                b.set(x, y, z, block);
            }
        }
    }

    // Keep one harvestable focus even on a sparse draw. Stamp it last so
    // two neighboring supports pointing at the same cell cannot hide it.
    if crystals.is_empty() {
        let (_, [x, y, z]) = best;
        b.set(x, y, z, BuddingAmethyst);
        crystals.push((best.1, AmethystCluster));
    }
    let focus = crystals
        .iter()
        .position(|&(_, stage)| stage == AmethystCluster)
        .unwrap_or(0);
    let last = crystals.len() - 1;
    crystals.swap(focus, last);
    crystals[last].1 = AmethystCluster;
    for (p, stage) in crystals {
        // On this shell the largest component always steps into the hollow.
        let axis = (0..3).max_by_key(|&i| p[i].abs()).unwrap();
        let mut support = [0; 3];
        support[axis] = p[axis].signum();
        let [x, y, z] = std::array::from_fn(|i| p[i] - support[i]);
        debug_assert!(x * x + y * y + z * z <= 18 && !entrance([x, y, z]));
        let crystal = stage.attached(b.rotate(support)).unwrap();
        b.set(x, y, z, crystal);
        if stage == AmethystCluster {
            b.focus(x, y, z);
        }
    }
    b.interior(0, 0, 0);
}

#[cfg(test)]
mod tests;
