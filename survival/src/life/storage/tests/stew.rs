use super::*;
use crate::life::brush_loot;
use rustcraft_voxel::structures::{Kind, preview_at, sites_in};

#[test]
fn desert_wells_roll_all_six_stews_at_every_legal_duration() {
    use crate::alchemy::Effect::*;
    for n in 0..132 {
        for (ticket, (effect, ticks)) in [
            (NightVision, (7 + n % 4) * 20),
            (JumpBoost, (7 + n % 4) * 20),
            (Weakness, (6 + n % 3) * 20),
            (Blindness, (5 + n % 3) * 20),
            (Poison, (10 + n % 11) * 20),
            (Saturation, 7 + n % 4),
        ]
        .into_iter()
        .enumerate()
        {
            let dose = Stack::loot_stew(u64::from(n) * 6 + ticket as u64)
                .stew_effect()
                .unwrap();
            assert_eq!((dose.effect, dose.ticks), (effect, ticks));
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    let p = [12, 62, -30];
    for seed in 0..16_384 {
        let block = Block::DesertWellSand;
        let s = brush_loot(seed, p, block).unwrap();
        if s.id != 682 {
            continue;
        }
        let d = s.stew_effect().unwrap();
        assert_eq!(Stack::stew_with(d.effect, d.ticks), Some(s));
        seen.insert(s.meta);
        for step in 1..=3 {
            let exposed = block.with_dust(step, [0, 1, 0]).unwrap();
            assert_eq!(brush_loot(seed, p, exposed), Some(s));
        }
    }
    let expected = (1..=36)
        .filter(|meta| !matches!(meta, 5..=9 | 11 | 13))
        .collect();
    assert_eq!(seen, expected);
}

#[test]
fn shipwreck_stew_uses_only_the_supply_chest_and_never_refills() {
    let mut found = 0;
    for (generator, seed, x, z, supply) in [
        (Generator::Trials, 3905553, -456, 856, Some([-456, 60, 862])),
        (Generator::Watersheds, 3905553, -4568, -4456, None),
        (
            Generator::Watersheds,
            3905553,
            2728,
            -3960,
            Some([2734, 61, -3959]),
        ),
        (Generator::Watersheds, 64, -25192, -24680, None),
    ] {
        let site = sites_in(generator, seed, ChunkPos::at(x, z))
            .into_iter()
            .find(|s| s.kind == Kind::Shipwreck)
            .unwrap();
        assert_eq!(site.shipwreck_supply(), supply);
        let source = ChestSource::Landmark(Kind::Shipwreck);
        let mut life = Life::default();
        let mut w = World::with_generator(seed, generator);
        for (offset, block) in preview_at(seed, site).blocks {
            if !block.is_chest() {
                continue;
            }
            let p = std::array::from_fn(|i| site.origin[i] + offset[i]);
            assert_eq!(w.chest_source(p), Some(source));
            life.prepare_chest(seed, generator, p, Some(source));
            let mut original = *life.chest(p).unwrap();
            let mut meals = vec![];
            for slot in &mut original {
                if let Some(s) = *slot
                    && s.id == 682
                {
                    meals.push(s);
                    *slot = None;
                }
            }
            assert_eq!(original, initial_contents(seed, p, source));
            if !meals.is_empty() {
                assert_eq!(Some(p), supply);
                assert_eq!(p, [2734, 61, -3959]);
                assert_eq!(
                    meals,
                    [Stack::stew_with(crate::alchemy::Effect::JumpBoost, 140).unwrap()]
                );
                found += 1;
                life.environment.chests.insert(p, original);
                reload(&mut life, &mut w);
                life.prepare_chest(seed, generator, p, Some(source));
                assert_eq!(*life.chest(p).unwrap(), original);
            }
        }
    }
    assert_eq!(found, 1);
}
