use super::*;
use crate::{
    ChunkPos, Generator,
    structures::{Kind::Geode, Site, plan, preview, view},
};
use std::collections::BTreeMap;

#[test]
fn studio_shows_all_four_stages_in_the_natural_column() {
    let v = preview(Geode);
    assert_eq!(v.origin, [-120, 26, 184]);
    assert_eq!(v.interior, [0; 3]);
    let [a, b, c] = v.origin;
    let col = Generator::Trials.column(v.seed, ChunkPos::at(a, c));
    let blocks: BTreeMap<_, _> = v.blocks.into_iter().collect();
    let mut stages = [0; 4];
    let mut budding = 0;
    for x in -6..=6 {
        for y in -6..=6 {
            for z in -6..=6 {
                let d = x * x + y * y + z * z;
                if d > 40 {
                    continue;
                }
                let actual = col.get_signed((8 + x) as usize, b + y, (8 + z) as usize);
                assert_eq!(actual, *blocks.get(&[x, y, z]).unwrap_or(&Air));
                // The natural start has a half turn.
                if (0..=1).contains(&x) && (-1..=0).contains(&y) && (3..=6).contains(&z) {
                    assert_eq!(actual, Air);
                    continue;
                }
                match d {
                    0..=18 if actual != Air => {
                        let [dx, dy, dz] = actual.amethyst_facing().unwrap();
                        assert!(!actual.is_waterlogged());
                        assert_eq!(blocks[&[x - dx, y - dy, z - dz]], BuddingAmethyst);
                        let stage = [
                            SmallAmethystBud,
                            MediumAmethystBud,
                            LargeAmethystBud,
                            AmethystCluster,
                        ]
                        .iter()
                        .position(|b| b.launch_id() == actual.launch_id())
                        .unwrap();
                        stages[stage] += 1;
                    }
                    0..=18 => {}
                    19..=24 if actual == BuddingAmethyst => budding += 1,
                    19..=24 => assert_eq!(actual, AmethystBlock),
                    25..=32 => assert_eq!(actual, Calcite),
                    _ => assert_eq!(actual, SmoothBasalt),
                }
            }
        }
    }
    assert_eq!(budding, 20);
    assert_eq!(stages, [1, 1, 2, 1]);
    assert_eq!(blocks[&v.focus].launch_id(), AmethystCluster.launch_id());
}

#[test]
fn crystal_supports_rotate_across_clipped_columns() {
    // Normal starts are centered in a column. Slide this start to cut
    // through the cluster mount at a seam in each orientation.
    let site = plan::example(Geode);
    for (turn, focus) in [[-3, -2, -2], [2, -2, -3], [3, -2, 2], [-2, -2, 3]]
        .into_iter()
        .enumerate()
    {
        let edge = |v| if v < 0 { 3 } else { 12 };
        let a = edge(focus[0]);
        let c = edge(focus[2]);
        let v = view::isolated(Site {
            origin: [a, 26, c],
            variant: (site.variant & !3) | turn as u64,
            ..site
        });
        assert_eq!(v.focus, focus);
        let blocks: BTreeMap<_, _> = v.blocks.into_iter().collect();
        assert_eq!(blocks[&focus].launch_id(), AmethystCluster.launch_id());
        let mut tips = 0;
        for (&[x, y, z], block) in &blocks {
            let Some([dx, dy, dz]) = block.amethyst_facing() else {
                continue;
            };
            assert_eq!(blocks[&[x - dx, y - dy, z - dz]], BuddingAmethyst);
            if [x, y, z] == focus {
                assert_ne!(
                    ChunkPos::at(a + x, c + z),
                    ChunkPos::at(a + x - dx, c + z - dz)
                );
            }
            tips += 1;
        }
        assert_eq!(tips, 5);
    }
}

#[test]
fn an_empty_crystal_draw_keeps_a_harvestable_focus() {
    let v = view::isolated(Site {
        variant: 60 << 2,
        ..plan::example(Geode)
    });
    assert_eq!(v.focus, [-3, 2, -2]);
    assert!(v.blocks.contains(&(v.focus, AmethystClusterDown)));
    assert!(v.blocks.contains(&([-3, 3, -2], BuddingAmethyst)));
}

#[test]
fn historical_geodes_keep_the_glass_heart_and_old_shell() {
    for generator in [
        Generator::Landmarks,
        Generator::Natural,
        Generator::Cages,
        Generator::Tall,
        Generator::CopperVeins,
    ] {
        let v = view::isolated(Site {
            generator,
            ..plan::example(Geode)
        });
        assert_eq!(v.focus, [0, -3, 0]);
        assert!(v.blocks.contains(&(v.focus, PurpleStainedGlass)));
        let count = |block| v.blocks.iter().filter(|(_, b)| *b == block).count();
        assert_eq!(count(PurpleStainedGlass), 36);
        assert_eq!(count(PurpleTerracotta), 144);
        assert_eq!(count(Calcite), 262);
        assert_eq!(count(Deepslate), 290);
    }
}
