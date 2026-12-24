use super::*;
use crate::{Block::*, ChunkPos, World};

#[test]
fn one_open_side_between_a_floor_and_roof() {
    let seed = 3_905_553;
    let g = Generator::Watersheds;
    let source = [6, 7];
    let openings = Openings::default();
    let mut col = Column::empty_for(g);
    let outlet = |c: &Column, origin, kind| {
        Survey {
            g,
            seed,
            column: c,
            openings: &openings,
            origin,
        }
        .outlet(kind, source, 102)
    };
    let walls = [
        (6, 101, 7),
        (6, 103, 7),
        (5, 102, 7),
        (6, 102, 6),
        (6, 102, 8),
    ];
    let site = [-3942, -4055];
    for (x, y, z) in walls {
        col.set_signed(x, y, z, Stone);
    }
    assert_eq!(outlet(&col, site, Spring::Water).unwrap().mouth, [7, 7]);
    assert!(outlet(&col, [0, 0], Spring::Water).is_none());
    assert!(outlet(&col, site, Spring::Lava).is_some());
    assert!(outlet(&col, site, Spring::Melt).is_none());
    for (x, y, z) in walls.into_iter().chain([(6, 102, 7)]) {
        col.set_signed(x, y, z, Water);
        assert!(outlet(&col, site, Spring::Water).is_none());
        col.set_signed(x, y, z, Air);
        assert_eq!(
            outlet(&col, site, Spring::Water).is_some(),
            (x, y, z) == (6, 102, 7)
        );
        col.set_signed(x, y, z, Stone);
    }
    col.set_signed(7, 102, 7, Stone);
    assert!(outlet(&col, site, Spring::Lava).is_none());
    col.set_signed(7, 102, 7, Air);
    for (x, y, z) in walls.into_iter().chain([(6, 102, 7)]) {
        col.set_signed(x, y, z, PackedIce);
    }
    assert_eq!(watershed(seed, -3936, -4048).at(102), Habitat::SnowySlopes);
    assert!(outlet(&col, site, Spring::Water).is_some());
    assert!(outlet(&col, site, Spring::Melt).is_some());
    assert!(outlet(&col, site, Spring::Lava).is_none());
    assert!(outlet(&col, [-822, 475], Spring::Melt).is_none());
}

fn shaft(kind: Spring, y: i32, x: i64) -> Outlet {
    Outlet {
        kind,
        y,
        source: [x, 3],
        mouth: [4, 3],
        floor: -64,
        cooled: None,
    }
}

#[test]
fn a_lower_vent_capped_from_above_never_emits_a_detached_tail() {
    for (top, lower, fall, solid) in [
        (Spring::Water, Spring::Lava, FallingWater, Cobblestone),
        (Spring::Lava, Spring::Water, FlowingLava, Stone),
    ] {
        for order in [false, true] {
            let mut col = Column::empty_for(Generator::Watersheds);
            let mut streams = [shaft(top, 4, 3), shaft(lower, -2, 5)];
            if order {
                streams.reverse();
            }
            Outlet::pour(&mut streams, &mut col);
            for y in -1..4 {
                assert_eq!(col.get_signed(4, y, 3), fall);
            }
            assert_eq!(col.get_signed(4, -2, 3), solid);
            assert_eq!(col.get_signed(4, -3, 3), Air);
        }
    }
    for (top, pool, solid) in [
        (Spring::Water, Lava, Obsidian),
        (Spring::Lava, Water, Stone),
    ] {
        let mut col = Column::empty_for(Generator::Watersheds);
        col.set_signed(4, -1, 3, pool);
        col.set_signed(4, -2, 3, pool);
        Outlet::pour(&mut [shaft(top, 7, 3)], &mut col);
        assert_eq!(col.get_signed(4, -1, 3), solid);
        assert_eq!(col.get_signed(4, -2, 3), pool);
    }
}

#[test]
fn signed_waterfalls_replay_both_sides_and_keep_mined_cells() {
    for g in [Generator::Watersheds, Generator::WatershedsWilderness] {
        for (seed, x, mouth, z, y, floor) in [
            (64, -816, -817, 482, 45, 7),
            (3_905_553, -817, -816, 339, 34, 30),
        ] {
            let mut w = World::with_generator(seed, g);
            assert_eq!(w.get(x, y, z), Water);
            assert_eq!(w.get(mouth, y, z), FlowingWater);
            w.unload(ChunkPos::at(x, z));
            w.unload(ChunkPos::at(mouth, z));
            assert!(w.get(mouth, floor - 1, z).is_solid());
            for level in floor..y {
                assert_eq!(w.get(mouth, level, z), FallingWater);
            }
            assert_eq!(w.get(x, y, z), Water);
            w.set(x, y, z, Stone);
            w.set(mouth, floor, z, Air);
            let mut data = Vec::new();
            w.snapshot().write_to(&mut data).unwrap();
            let mut replay = World::from_bytes(&data).unwrap();
            assert_eq!(replay.get(mouth, floor, z), Air);
            assert_eq!(replay.get(x, y, z), Stone);
        }
    }
}

#[test]
fn hot_attempts_favor_the_base_while_water_spans_the_full_column() {
    let mut low = [0; 8];
    let mut water = [0; 257];
    let mut total = 0;
    for i in 0..100_000 {
        let draw = hash(64, 13, i, -73) >> 8;
        let h = Spring::Lava.height(draw);
        assert_eq!(h, Spring::Melt.height(draw));
        if h < -56 {
            low[(h + 64) as usize] += 1;
        }
        total += h;
        water[(Spring::Water.height(draw) + 64) as usize] += 1;
    }
    assert!(low.into_iter().all(|n| (1900..2600).contains(&n)));
    assert!((-1_400_000..-1_150_000).contains(&total));
    assert!(water.into_iter().all(|n| (270..520).contains(&n)));
}

#[test]
fn an_excavation_at_the_city_boundary_leaves_no_stranded_flow() {
    let mut natural = World::with_generator(3_905_553, Generator::WatershedsWilderness);
    assert_eq!(natural.get(3196, -15, 2757), Water);
    assert_eq!(natural.get(3195, -15, 2757), FlowingWater);
    let mut city = World::with_generator(3_905_553, Generator::Watersheds);
    assert_eq!(city.get(3195, -15, 2757), Air);
    assert_eq!(city.get(3196, -15, 2757), Air);
}

#[test]
fn parallel_falls_cool_at_the_first_shared_face() {
    for g in [Generator::Watersheds, Generator::WatershedsWilderness] {
        let mut w = World::with_generator((-5_980_818_903_672_030_633_i64) as u64, g);
        assert_eq!(w.get(-895, 16, 434), Lava);
        assert_eq!(w.get(-896, 11, 434), Water);
        assert_eq!(w.get(-896, 11, 433), FlowingWater);
        assert_eq!(w.get(-895, 12, 433), FlowingLava);
        assert_eq!(w.get(-895, 11, 433), Cobblestone);
        for y in -7..11 {
            assert_eq!(w.get(-896, y, 433), FallingWater);
            assert_ne!(w.get(-895, y, 433), FlowingLava);
        }
    }
}

#[test]
fn adjacent_sources_do_not_replace_each_others_bank() {
    for g in [Generator::Watersheds, Generator::WatershedsWilderness] {
        let mut w = World::with_generator((-2_830_835_560_183_094_113_i64) as u64, g);
        assert_eq!(w.get(-822, 45, 403), Lava);
        assert!(w.get(-821, 45, 403).is_solid());
        assert_eq!(w.get(-822, 45, 404), FlowingLava);
        assert_ne!(w.get(-821, 45, 404), FlowingLava);
    }
}
