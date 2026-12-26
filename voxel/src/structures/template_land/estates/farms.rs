use super::*;
use crate::{
    Block, Generator, World,
    structures::{plan, view},
};

// Wheat, carrots, potatoes, beetroot, melon stems and pumpkin stems.
fn slot(crop: Block) -> usize {
    match crop {
        b if b.wheat_age().is_some() => 0,
        Carrots => 1,
        Potatoes => 2,
        Beetroots => 3,
        MelonStem0 => 4,
        PumpkinStem0 => 5,
        _ => panic!("unexpected crop or age {crop:?}"),
    }
}

#[test]
fn farm_crop_rates_account_for_previous_rules() {
    for (style, expected) in [
        ("plains", [504, 300, 140, 56, 0, 0]),
        ("desert", [720, 0, 0, 200, 80, 0]),
        ("snowy", [180, 100, 720, 0, 0, 0]),
        ("taiga", [560, 0, 140, 0, 0, 300]),
        ("savanna", [900, 0, 0, 0, 100, 0]),
    ] {
        let mut counts = [0; 6];
        for roll in 0..1000 {
            let output = farm_crop(style, roll, Wheat4);
            if output.wheat_age().is_some() {
                assert_eq!(output, Wheat4);
            }
            counts[slot(output)] += 1;
        }
        assert_eq!(counts, expected, "{style}");
    }
}

#[test]
fn village_farms_match_reversed_world_loads_and_only_replace_wheat() {
    for (kind, expected) in [
        (Village, [20, 22, 8, 4, 0, 0]),
        (DesertVillage, [33, 0, 0, 5, 2, 0]),
        (SnowyVillage, [4, 0, 14, 0, 0, 0]),
        (TaigaVillage, [14, 0, 7, 0, 0, 10]),
        (SavannaVillage, [30, 0, 0, 0, 2, 0]),
        (AbandonedVillage, [19, 0, 2, 0, 0, 10]),
    ] {
        let site = plan::example(kind);
        let old = view::isolated(Site {
            generator: Generator::Watersheds,
            ..site
        });
        let new = view::isolated(site);
        let [x, y, z] = site.origin;
        let mut world = World::with_generator(new.seed, site.generator);
        assert_eq!(old.blocks.len(), new.blocks.len());
        let mut counts = [0; 6];
        for ((p, before), (q, after)) in old.blocks.into_iter().zip(new.blocks).rev() {
            assert_eq!(p, q);
            if before.wheat_age().is_none() {
                assert_eq!(before, after);
                if before != Beetroots {
                    continue;
                }
            }
            if after.wheat_age().is_some() {
                assert_eq!(before, after);
            }
            let [a, b, c] = [x + p[0], y + p[1], z + p[2]];
            assert_eq!(world.get(a, b, c), after);
            assert_eq!(world.get(a, b - 1, c), Farmland);
            counts[slot(after)] += 1;
        }
        assert_eq!(counts, expected, "{kind:?}");
    }
}

#[test]
fn harvested_farms_reload_with_their_saved_generator() {
    let site = plan::example(Village);
    let [x, y, z] = site.origin;
    let roots: Vec<_> = view::isolated(site)
        .blocks
        .into_iter()
        .filter(|(_, b)| matches!(b, Carrots | Potatoes))
        .map(|([a, b, c], root)| ([x + a, y + b, z + c], root))
        .collect();
    for generator in [Generator::Watersheds, Generator::Fields] {
        let mut world = World::with_generator(view::SEED, generator);
        let ([a, b, c], _) = roots[0];
        assert!(world.set(a, b, c, Air));
        let mut data = Vec::new();
        world.snapshot().write_to(&mut data).unwrap();
        let mut resumed = World::from_bytes(&data).unwrap();
        assert_eq!(resumed.generator(), generator);
        assert_eq!(resumed.get(a, b, c), Air);
        for &([a, b, c], root) in &roots[1..] {
            let crop = resumed.get(a, b, c);
            if generator == Generator::Fields {
                assert_eq!(crop, root);
            } else {
                assert!(crop.wheat_age().is_some());
            }
        }
    }
}
