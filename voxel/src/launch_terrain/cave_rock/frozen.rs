//! Ice caves have a banded interior even where mining reveals a new face.
//! Ores, other deposits and the original water table interrupt the bands.
use super::{Block, Block::*, Column, cave_patch, octave, pillars};

fn band(n: f64) -> Option<Block> {
    let [a, b, c, d, e, f] = [-0.6_f32, -0.5, 0.2, 0.3, 0.5, 0.7].map(f64::from);
    if (a..=b).contains(&n) || c < n && n <= d || e < n && n <= f {
        Some(Calcite)
    } else if (b..=e).contains(&n) {
        Some(PackedIce)
    } else {
        None
    }
}

pub(super) fn place(
    seed: u64,
    col: &mut Column,
    [x, z]: [usize; 2],
    [wx, wz]: [i64; 2],
    span: std::ops::Range<i32>,
    reserve: i64,
) {
    for y in span.clone() {
        if !matches!(col.get_signed(x, y, z), Stone | Deepslate) {
            continue;
        }
        let large = octave(seed ^ 0xd136_58ad, wx, y.into(), wz, 16);
        let fine = octave(seed ^ 0x290b_751f, wx, y.into(), wz, 4);
        if let Some(ice) = band(1.181_750_783_395_565_4 * (large + 0.25 * fine)) {
            col.set_signed(x, y, z, ice);
        }
    }
    if wx.abs().max(wz.abs()) > reserve {
        let patch = cave_patch(seed, wx, wz) + 280;
        if patch >= pillars::EDGE {
            pillars::place(seed ^ 0x7b5c, col, [x, z], [wx, wz], span, patch, PackedIce);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Generator;

    #[test]
    fn calcite_bands_share_ordered_thresholds_with_packed_ice() {
        for (n, expected, following) in [
            (-0.6_f32, Some(Calcite), Some(Calcite)),
            (-0.5, Some(Calcite), Some(PackedIce)),
            (0.2, Some(PackedIce), Some(Calcite)),
            (0.3, Some(Calcite), Some(PackedIce)),
            (0.5, Some(PackedIce), Some(Calcite)),
            (0.7, Some(Calcite), None),
        ] {
            assert_eq!(band(n.into()), expected);
            assert_eq!(band(f64::from(n.next_up())), following);
        }
        assert_eq!(band(-0.61), None);
    }

    #[test]
    fn a_buried_band_leaves_ores_fluids_and_unrelated_layers_alone() {
        let mut col = Column::empty_for(Generator::Watersheds);
        for y in -60..=60 {
            col.set_signed(0, y, 0, if y < 0 { Deepslate } else { Stone });
        }
        let keep = [
            CopperOre,
            DeepslateIronOre,
            Calcite,
            Tuff,
            Water,
            Lava,
            Bedrock,
            Air,
        ];
        for (i, block) in keep.into_iter().enumerate() {
            col.set_signed(0, i as i32 - 4, 0, block);
        }
        place(64, &mut col, [0, 0], [8072, -8021], -36..44, 0);
        for (i, block) in keep.into_iter().enumerate() {
            assert_eq!(col.get_signed(0, i as i32 - 4, 0), block);
        }
        for b in [Calcite, PackedIce] {
            assert!((-36..-4).chain(4..44).any(|y| col.get_signed(0, y, 0) == b));
        }
        assert_eq!(col.get_signed(0, -37, 0), Deepslate);
        assert_eq!(col.get_signed(0, 44, 0), Stone);
    }
}
