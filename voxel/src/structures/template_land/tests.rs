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
        assert_eq!(apply(style, "minecraft:torch", Torch, 0), Air);
        assert_eq!(
            apply(style, "minecraft:wall_torch[facing=east]", Torch, 0),
            Air
        );
        assert_eq!(apply(style, "minecraft:candle", Torch, 0), Torch);
        assert_eq!(
            apply(style, "minecraft:lantern", Torch, 0),
            if style == "snowy" { Air } else { Torch }
        );
    }
    assert_eq!(
        apply("plains", "minecraft:cobblestone", Cobblestone, 0),
        MossyCobblestone
    );
    assert_eq!(
        apply("plains", "minecraft:cobblestone", Cobblestone, 4),
        Cobweb
    );
    assert_eq!(
        apply("desert", "minecraft:cobblestone", Cobblestone, 4),
        Cobblestone
    );
}
