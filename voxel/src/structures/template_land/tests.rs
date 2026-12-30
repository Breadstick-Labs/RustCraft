use super::*;
use crate::{
    ChestSource, ChunkPos, Column, Generator, World,
    structures::{brush, preview},
};

#[test]
fn igloo_has_a_continuous_shaft_and_preserves_loot_on_the_correct_floor() {
    let p = preview(Igloo);
    let [x, y, z] = p.origin;
    let mut world = World::new(p.seed);
    let mut shaft = Vec::new();
    let mut chests = 0;
    for ([dx, dy, dz], block) in p.blocks {
        if block.launch_id() == Ladder.launch_id() {
            shaft.push([dx, dy, dz]);
        } else if block.is_chest() {
            let cell = [x + dx, y + dy, z + dz];
            assert!(dy < -12);
            assert_eq!(world.get(x + dx, y + dy + 1, z + dz), Air);
            assert_eq!(world.chest_source(cell), Some(ChestSource::Landmark(Igloo)));
            chests += 1;
        }
    }
    assert_eq!(chests, 1);
    shaft.sort_unstable();
    let &[dx, dy, dz] = shaft.last().unwrap();
    assert_eq!(dy, -1);
    assert_eq!(
        world.get(x + dx, y, z + dz).launch_id(),
        Trapdoor.launch_id()
    );
    assert!(shaft.len() >= 16);
    for pair in shaft.windows(2) {
        let [a, b, c] = pair[0];
        assert_eq!(pair[1], [a, b + 1, c]);
    }
}

#[test]
fn intact_masts_cross_chunk_edges_without_losing_palette_or_chest_ownership() {
    // Every turn cuts this full-length hull and the chest deck across four
    // columns. Reconstruct coordinates independently from the source piece.
    let source = templates::get("shipwreck/with_mast").unwrap();
    assert_eq!(source.size(), [9, 21, 28]);
    for turn in 0..4u64 {
        let choice = turn.rotate_right(2);
        let variant = choice + (29 - choice % 20) % 20;
        let site = Site {
            generator: Generator::Natural,
            kind: Shipwreck,
            origin: [0, SEA_LEVEL, 0],
            variant: variant.rotate_left(2),
        };
        let mut chests = 0;
        for x in [-1, 0] {
            for z in [-1, 0] {
                let pos = ChunkPos { x, z };
                let mut col = Column::empty();
                brush::draw(0, site, pos, &mut col);
                source.visit(variant, turn, |[x, y, z], block| {
                    let (mut x, mut z) = (x - 4, z - 14);
                    for _ in 0..turn {
                        (x, z) = (-z, x);
                    }
                    if ChunkPos::at(x, z) != pos {
                        return;
                    }
                    let (x, y, z) = (
                        x.rem_euclid(16) as usize,
                        (y + SEA_LEVEL - 4) as usize,
                        z.rem_euclid(16) as usize,
                    );
                    assert_eq!(col.get(x, y, z), block);
                    if block.is_chest() {
                        assert_eq!(
                            col.chest_source(x, y as i32, z),
                            Some(ChestSource::Landmark(Shipwreck))
                        );
                        col.set(x, y, z, Air);
                        assert_eq!(col.chest_source(x, y as i32, z), None);
                        chests += 1;
                    }
                });
            }
        }
        assert_eq!(chests, 3);
    }
}

#[test]
fn legacy_templates_keep_their_original_reservations() {
    for (kind, old, new) in [
        (Shipwreck, 11, 14),
        (RuinedPortal, 6, 11),
        (AbandonedCamp, 10, 15),
    ] {
        assert_eq!(kind.profile_for(Generator::Landmarks).radius, old);
        assert_eq!(kind.profile_for(Generator::Natural).radius, new);
    }
}

#[test]
fn selected_pieces_fit_their_site_before_chunk_clipping() {
    // An outside column still resolves every selected piece and checks both
    // rotated corners in Brush::local. Sweep low selectors exhaustively, then
    // vary the higher bits used for house lots, side rooms and tent styles.
    let mut col = Column::empty();
    let outside = ChunkPos { x: -500, z: -500 };
    for kind in [
        Village,
        DesertVillage,
        SavannaVillage,
        TaigaVillage,
        SnowyVillage,
        AbandonedVillage,
        WoodlandMansion,
        PillagerOutpost,
        AbandonedCamp,
        AncientCity,
        TrialChambers,
        TrailRuins,
        Igloo,
        Shipwreck,
        RuinedPortal,
        WarmOceanRuins,
        ColdOceanRuins,
        DesertWell,
        Fossil,
        BastionRemnant,
        NetherFossil,
        NetherRuinedPortal,
        EndCity,
    ] {
        let mut site = crate::structures::plan::example(kind);
        for i in 0..64u64 {
            for variant in [i, i.wrapping_mul(0x9e3779b97f4a7c15)] {
                site.variant = variant.rotate_left(2);
                brush::draw(crate::structures::view::SEED, site, outside, &mut col);
            }
        }
    }
}

#[test]
fn warm_ruin_sand_is_limited_to_the_source_piece_across_seams() {
    use crate::structures::view::isolated;
    use std::collections::BTreeSet;

    // Center the four large pieces and the eight small pairs on a four-column
    // seam. Rotate the placement separately from the size and style selection.
    let mut columns = BTreeSet::new();
    for style in 0..12 {
        let large = style < 4;
        for turn in 0..4_u64 {
            let v = turn.rotate_right(2) | if large { style } else { style - 4 };
            let target = if large { 0 } else { 5 };
            let v = v + (((10 + target - (v >> 10) % 10) % 10) << 10);
            let site = Site {
                generator: Generator::Trials,
                kind: WarmOceanRuins,
                origin: [0, SEA_LEVEL - 14, 0],
                variant: v.rotate_left(2),
            };
            let previous = isolated(Site {
                generator: Generator::CopperVeins,
                ..site
            });
            let current = isolated(site);
            assert_eq!(previous.blocks.len(), current.blocks.len());
            let mut picks = [0; 2];
            for ((p, before), (q, after)) in previous.blocks.into_iter().zip(current.blocks) {
                assert_eq!(p, q);
                assert!(!before.is_warm_ruin_sand());
                if after == WarmRuinSand {
                    let [x, _, z] = p;
                    assert_eq!(before, Sand);
                    columns.insert((x.div_euclid(16), z.div_euclid(16)));
                    let side = [x, z, -x, -z][turn as usize];
                    picks[usize::from(!large && side > 0)] += 1;
                } else {
                    assert_eq!(before, after);
                }
            }
            assert_eq!(
                picks,
                if large { [5, 0] } else { [5, 5] },
                "style {style} turn {turn}"
            );
        }
    }
    assert_eq!(columns.len(), 4);
}

#[test]
fn cold_ruin_gravel_uses_the_whole_source_piece_across_seams() {
    use crate::structures::view::isolated;
    use std::collections::BTreeSet;

    let mut levels = [0; 5];
    let mut selected = [0; 5];
    let mut columns = BTreeSet::new();
    for (material, name) in ["brick", "mossy", "cracked"].into_iter().enumerate() {
        for style in 0..12u64 {
            let large = style < 4;
            let index = if large { style } else { style - 4 };
            for turn in 0..4u64 {
                let v = turn.rotate_right(2) | index;
                let target = if large { 0 } else { 5 };
                let v = v + (((10 + target - (v >> 10) % 10) % 10) << 10);
                let v = v + (((3 + material as u64 - (v >> 4) % 3) % 3) << 4);
                let site = Site {
                    generator: Generator::Trials,
                    kind: ColdOceanRuins,
                    origin: [0, SEA_LEVEL - 14, 0],
                    variant: v.rotate_left(2),
                };

                // Independently project the source gravel onto the four-column
                // seam. The second small stamp faces back toward the first.
                let mut source = BTreeSet::new();
                for j in 0..if large { 1 } else { 2 } {
                    let piece = if large {
                        format!("big_{name}_{}", [1, 2, 3, 8][index as usize])
                    } else {
                        format!("{name}_{}", 1 + (index + 3 * j) % 8)
                    };
                    let piece = templates::get(&format!("underwater_ruin/{piece}")).unwrap();
                    let [w, _, d] = piece.size();
                    piece.source(v, |[x, y, z], state, _| {
                        assert!(!state.starts_with("rustcraft:suspicious_"));
                        if state != "rustcraft:gravel" {
                            return;
                        }
                        // Count each of the 36 source templates once.
                        if turn == 0 && j == 0 {
                            levels[y as usize] += 1;
                        }
                        let (mut x, mut z) = (x - w / 2, z - d / 2);
                        if !large {
                            (x, z) = if j == 0 { (x - 5, z) } else { (5 - x, -z) };
                        }
                        for _ in 0..turn {
                            (x, z) = (-z, x);
                        }
                        source.insert([x, y, z]);
                    });
                }

                let mut picks = [0; 2];
                for (p @ [x, y, z], block) in isolated(site).blocks {
                    assert!(!block.is_warm_ruin_sand());
                    if block == ColdRuinGravel {
                        assert!(source.remove(&p), "{name} {style} {turn} {p:?}");
                        selected[y as usize] += 1;
                        columns.insert(ChunkPos::at(x, z));
                        let side = [x, z, -x, -z][turn as usize];
                        picks[usize::from(!large && side > 0)] += 1;
                    }
                }
                assert_eq!(picks, if large { [5, 0] } else { [5, 5] });
            }
        }
    }
    assert_eq!(levels, [2963, 359, 65, 2, 1]);
    assert_eq!(selected, [1068, 116, 14, 2, 0]);
    assert_eq!(columns.len(), 4);
}

#[test]
fn ruin_brushables_match_studio_and_leave_the_prepared_seabed_alone() {
    for (kind, host, replacement) in [
        (WarmOceanRuins, Sand, WarmRuinSand),
        (ColdOceanRuins, Gravel, ColdRuinGravel),
    ] {
        let p = crate::structures::view::isolated(crate::structures::plan::legacy_example(kind));
        let [a, b, c] = p.origin;
        let mut world = World::with_generator(p.seed, Generator::Trials);
        let mut previous = World::with_generator(p.seed, Generator::CopperVeins);
        let mut count = 0;
        for x in a - p.radius..=a + p.radius {
            for z in (c - p.radius..=c + p.radius).rev() {
                for y in b - 3..=b + 15 {
                    let old = previous.get(x, y, z);
                    let block = world.get(x, y, z);
                    if block == replacement {
                        assert_eq!(old, host);
                        assert!(p.blocks.contains(&([x - a, y - b, z - c], block)));
                        count += 1;
                    } else {
                        assert_eq!(old, block);
                    }
                }
            }
        }
        assert_eq!(
            count,
            p.blocks
                .iter()
                .filter(|(_, block)| *block == replacement)
                .count()
        );
        assert!(matches!(count, 5 | 10));
    }
}

#[test]
fn cold_ruin_gravel_keeps_progress_and_respects_player_replacement_on_reload() {
    let mut world = World::with_generator(3_905_553, Generator::Trials);
    assert_eq!(world.get(-902, 52, 1372), ColdRuinGravel);
    assert_eq!(world.get(-905, 52, 1365), ColdRuinGravel);
    let partial = ColdRuinGravel.with_dust(2, [1, 0, 0]).unwrap();
    assert!(world.set(-902, 52, 1372, partial));
    assert!(world.set(-905, 52, 1365, SuspiciousGravel));
    let mut bytes = Vec::new();
    world.snapshot().write_to(&mut bytes).unwrap();
    let mut restored = World::from_bytes(&bytes).unwrap();
    assert_eq!(restored.get(-902, 52, 1372), ColdRuinGravel2East);
    assert_eq!(restored.get(-905, 52, 1365), SuspiciousGravel);
}

#[test]
fn abandonment_checks_source_states_before_material_substitution() {
    let apply = |style: &str, source, block, roll| {
        abandoned(
            &format!("village/{style}/zombie/houses/test"),
            source,
            block,
            roll,
        )
    };
    for style in ["plains", "snowy", "taiga", "savanna", "desert"] {
        assert_eq!(apply(style, "rustcraft:torch", Torch, 0), Air);
        assert_eq!(
            apply(style, "rustcraft:wall_torch[facing=east]", Torch, 0),
            Air
        );
        assert_eq!(apply(style, "rustcraft:candle", Torch, 0), Torch);
        assert_eq!(
            apply(style, "rustcraft:lantern", Torch, 0),
            if style == "snowy" { Air } else { Torch }
        );
    }
    assert_eq!(
        apply("plains", "rustcraft:cobblestone", Cobblestone, 0),
        MossyCobblestone
    );
    assert_eq!(
        apply("plains", "rustcraft:cobblestone", Cobblestone, 4),
        Cobweb
    );
    assert_eq!(
        apply("desert", "rustcraft:cobblestone", Cobblestone, 4),
        Cobblestone
    );
}

#[test]
fn trail_archaeology_draws_only_from_source_gravel_before_chunk_clipping() {
    use crate::structures::view::isolated;
    for design in 0..5 {
        for turn in 0..4 {
            let site = Site {
                generator: Generator::Fields,
                kind: TrailRuins,
                origin: [0, 78, 0],
                variant: (design * 9281) << 2 | turn,
            };
            let older = isolated(Site {
                generator: Generator::Watersheds,
                ..site
            });
            let now = isolated(site);
            assert_eq!(older.blocks.len(), now.blocks.len());
            let mut common = 0;
            let mut rare = 0;
            for ((p, b), (q, after)) in older.blocks.into_iter().zip(now.blocks) {
                assert_eq!(p, q);
                match after {
                    TrailGravel => {
                        assert_eq!(b, Gravel);
                        common += 1;
                    }
                    RareTrailGravel => {
                        assert_eq!(b, Gravel);
                        rare += 1;
                    }
                    _ => assert_eq!(after, b),
                }
            }
            // Overlapping pieces may cover a previous selection.
            assert!((1..=26).contains(&common));
            assert!((1..=9).contains(&rare));
        }
    }
}
