use super::*;

const HOME: Point = [0.5, 30., 0.5];

fn chamber(seed: u64, x: i32, z: i32) -> World {
    let mut w = World::new(seed);
    // Isolate a single layer of water directly under a solid roof. The
    // species does not need another water cell above or below its feet.
    for i in x - 5..=x + 5 {
        for j in z - 5..=z + 5 {
            w.set(i, 29, j, Block::Stone);
            w.set(i, 30, j, Block::Water);
            w.set(i, 31, j, Block::Stone);
        }
    }
    let p = ChunkPos::at(x, z);
    for dx in -2..=2 {
        for dz in -2..=2 {
            w.column(ChunkPos {
                x: p.x + dx,
                z: p.z + dz,
            });
        }
    }
    w
}

#[test]
fn dark_water_only_and_cold_queries_never_generate_neighboring_terrain() {
    let p = [-30, 30, 0];
    let mut w = World::new(11);
    w.set(-30, 30, 0, Block::Water);
    assert_eq!(w.loaded_count(), 1);
    assert!(!habitat(&mut w, p));
    let mut l = Life::default();
    l.underground_school(&mut w, &[HOME], HOME, mix(11));
    assert_eq!(w.loaded_count(), 1);
    assert!(l.entities.is_empty());
    let mut w = chamber(11, -30, 0);
    let loaded = w.loaded_count();
    for b in [Block::Water, Block::FlowingWater, Block::FallingWater] {
        w.set(-30, 30, 0, b);
        assert!(habitat(&mut w, p));
    }
    w.set(-31, 30, 0, Block::Glowstone);
    assert!(!habitat(&mut w, p));
    w.set(-31, 30, 0, Block::Stone);
    for (y, eligible) in [(29, true), (30, true), (31, false)] {
        w.set(-30, y, 0, Block::Water);
        assert_eq!(habitat(&mut w, [-30, y, 0]), eligible);
    }
    for b in [Block::Air, Block::Stone, Block::Lava] {
        w.set(-30, 30, 0, b);
        assert!(!habitat(&mut w, p));
    }
    w.set(-30, 30, 0, Block::Water);
    for y in 31..HEIGHT as i32 {
        w.set(-30, y, 0, Block::Air);
    }
    assert!(!habitat(&mut w, p));
    assert_eq!(w.loaded_count(), loaded);
    for generator in [Generator::Nether, Generator::End] {
        let mut w = World::with_generator(11, generator);
        w.set(-30, 30, 0, Block::Water);
        l.underground_school(&mut w, &[HOME], HOME, mix(11));
        assert_eq!(w.loaded_count(), 1);
        assert!(l.entities.is_empty());
    }
}

#[test]
fn independent_underground_groups_include_children_and_can_finish_past_the_quota() {
    for (seed, x, z, count, babies) in
        [(11, -30, 0, 4, 0), (129, -27, -7, 5, 0), (47, 19, 21, 6, 2)]
    {
        let mut w = chamber(seed, x, z);
        let mut l = Life::default();
        l.rules.spawn_monsters = false;
        l.rules.spawn_animals = false;
        l.spawn_near(&mut w, &[HOME]);
        assert!(l.glow_squids.is_empty());
        l.rules.spawn_animals = true;
        l.spawn_near(&mut w, &[HOME]);
        assert!(l.valid_fish());
        assert_eq!(l.glow_squids.len(), count, "seed {seed}");
        assert!(l.glow_squids.values().all(|v| v.wild));
        // For the first two seeds only the leader draws a juvenile roll.
        assert!(matches!(
            l.entities.iter().find(|e| e.glow_squid()).unwrap().body,
            Body::Creature(GlowSquid)
        ));
        assert_eq!(
            l.entities
                .iter()
                .filter(|e| matches!(e.body, Body::Young(GlowSquid)))
                .count(),
            babies
        );
        assert!(l.entities.iter().filter(|e| e.glow_squid()).all(|e| {
            e.health == 10 && !in_radius(e.at, HOME, 24.) && habitat(&mut w, cell(e.at))
        }));
        let here = [x, 30, z];
        let can_start =
            |p: &[Point], cell| Area::new(&w, p).room(&l, &w, cell, Category::Underground);
        let cap = |p: &[Point]| Area::new(&w, p).limit(Category::Underground);
        assert_eq!(can_start(&[HOME], here), count < 5);
        let far = [1000., 30., 1000.];
        // A distant active player can admit a group despite a crowded
        // first player. A second local player cannot double the quota.
        assert_eq!(can_start(&[HOME, far], here), count < 5);
        assert!(can_start(&[HOME, far], [1000, 30, 1000]));
        assert_eq!(cap(&[HOME, HOME]), 5);
        assert_eq!(cap(&[HOME, far]), 10);
        l.spawn_creature(HOME, GlowSquid);
        l.retire_glow_squids(&[Observer::at(far)]);
        assert!(l.valid_fish());
        assert_eq!(l.glow_squids.len(), 1);
        assert!(!l.glow_squids.values().next().unwrap().wild);
        assert!(!l.entities.iter().any(|e| matches!(e.body, Body::Drop(_))));
    }
}

#[test]
fn a_nearby_player_excludes_an_entire_seeded_group() {
    let mut w = chamber(11, -30, 0);
    let players = [HOME, [-29.5, 30., 0.5]];
    // Compare the same pack in the same chamber. Once blocked, the
    // population turn may still find open water in a different cave.
    let site = [-30, 30, 0];
    let first = mix(mix(11) ^ 0x676c_6f77_7365_6101);
    let draw = mix(first.wrapping_add(1));
    // Force this column's first eligible water to be the chamber.
    // A natural aquifer farther below can also host an independent pack.
    for y in 0..30 {
        w.set(-30, y, 0, Block::Stone);
    }
    let mut whole_turn = Life::default();
    whole_turn.underground_school(&mut w, &[HOME], HOME, mix(11));
    assert!(
        whole_turn
            .entities
            .iter()
            .any(|e| e.glow_squid() && cell(e.at) == site)
    );
    let mut control = Life::default();
    assert!(control.gather_school(&mut w, &[HOME], site, draw));
    assert!(!control.glow_squids.is_empty());
    let mut l = Life::default();
    assert!(!l.gather_school(&mut w, &players, site, draw));
    assert!(l.glow_squids.is_empty());
    l.underground_school(&mut w, &players, HOME, mix(11));
    for e in l.entities.iter().filter(|e| e.glow_squid()) {
        assert!(players.iter().all(|&p| !in_radius(e.at, p, 24.)));
        assert!(habitat(&mut w, cell(e.at)));
    }
}

#[test]
fn dark_water_outside_the_underground_population_table_is_cage_only() {
    use rustcraft_voxel::climate::Habitat::{DripstoneCaves, SulfurCaves};

    for (seed, x, z, key) in [(129, -27, -7, DripstoneCaves), (38, 19, 21, SulfurCaves)] {
        let mut w = chamber(seed, x, z);
        let site = [x, 30, z];
        let first = mix(mix(seed) ^ 0x676c_6f77_7365_6101);
        assert_eq!(((first >> 16) % 73) as i32 - 36, x);
        assert_eq!(((first >> 24) % 73) as i32 - 36, z);
        assert_eq!(w.habitat(x, 30, z), key);
        assert!(dark_water(&mut w, site));
        let natural = key == DripstoneCaves;
        assert_eq!(habitat(&mut w, site), natural);
        let mut l = Life::default();
        assert_eq!(
            l.gather_school(&mut w, &[HOME], site, mix(first.wrapping_add(1))),
            natural
        );
        assert_eq!(!l.glow_squids.is_empty(), natural);
        w.set(x + 1, 30, z, Block::Glowstone);
        assert!(!dark_water(&mut w, site));
        assert!(!habitat(&mut w, site));
    }
}

#[test]
fn the_first_accepted_glow_squid_is_an_adult_even_on_a_juvenile_draw() {
    let mut w = chamber(11, -30, 0);
    let site = [-30, 30, 0];
    let mut l = Life::default();
    let roll = (0u64..512)
        .find(|n| mix(mix(n + 1) ^ 0xa9ed_6a11).is_multiple_of(20))
        .unwrap();
    assert!(l.gather_school(&mut w, &[HOME], site, roll));
    assert!(matches!(l.entities[0].body, Body::Creature(GlowSquid)));
    let loaded = w.loaded_count();
    assert_eq!(w.light_at(site, 15), 0);
    // Fourteen one-level steps, including the occupied water cell.
    for x in -29..=-17 {
        w.set(x, 30, 0, Block::Air);
    }
    w.set(-16, 30, 0, Block::Glowstone);
    assert_eq!(w.light_at(site, 15), 1);
    assert!(!dark_water(&mut w, site));
    w.set(-16, 30, 0, Block::Stone);
    assert!(dark_water(&mut w, site));
    for block in [
        Block::from_item(44, 0).unwrap().with_waterlogged(true),
        Block::BubbleColumn,
    ] {
        w.set(-30, 30, 0, block);
        assert!(!dark_water(&mut w, site));
    }
    assert_eq!(w.loaded_count(), loaded);
}
