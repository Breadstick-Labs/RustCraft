use super::*;
use crate::{Furnace, alchemy, creative, labels};
use std::collections::BTreeSet;

fn round_trip(fish: Fish, health: u8) -> Stack {
    let bucket = fish.bucket(health).unwrap();
    assert!(bucket.valid());
    assert_eq!(bucket.spells().0, 0);
    assert_eq!(bucket.damage(), 0);
    let json = serde_json::to_string(&bucket).unwrap();
    assert!(json.contains("aquatic_item"));
    assert_eq!(serde_json::from_str::<Stack>(&json).unwrap(), bucket);
    let expected = match fish {
        Fish::Pufferfish(_) => Fish::Pufferfish(Puff::Calm),
        f => f,
    };
    assert_eq!(Fish::release(bucket, u64::MAX), Some((expected, health)));
    bucket
}

#[test]
fn every_pattern_color_pair_and_health_keeps_a_distinct_identity() {
    let mut keys = BTreeSet::new();
    for (i, pattern) in Pattern::ALL.into_iter().enumerate() {
        for base in 0..16 {
            for accent in 0..16 {
                let variant = Tropical::new(pattern, base, accent).unwrap();
                let fish = Fish::Tropical(variant);
                assert_eq!((variant.base(), variant.detail()), (base, accent));
                assert_eq!(
                    Fish::from_parts(fish.kind(), fish.appearance(), pattern),
                    Some(fish)
                );
                assert_eq!(
                    variant.code() as usize,
                    i * 256 + base as usize + 16 * accent as usize + 1
                );
                for hp in 1..=3 {
                    let bucket = round_trip(fish, hp);
                    assert!(keys.insert(bucket.meta));
                    assert!(labels::variant_name(bucket).contains(&variant.label()));
                }
            }
        }
        assert!(Tropical::new(pattern, 16, 0).is_none());
        assert!(Tropical::new(pattern, 0, 16).is_none());
    }
    assert_eq!(keys.len(), 9216);
}

#[test]
fn named_schools_sizes_and_all_catalog_variants_are_selectable() {
    let expected = [
        ("Clownfish", 2),
        ("Triggerfish", 264),
        ("Tomato Clownfish", 15),
        ("Red Snapper", 2319),
        ("Red Cichlid", 2575),
        ("Ornate Butterflyfish", 2833),
        ("Queen Angelfish", 1078),
        ("Cotton Candy Betta", 1335),
        ("Threadfin", 1601),
        ("Goatfish", 1345),
        ("Yellow Tang", 1605),
        ("Yellowtail Parrotfish", 842),
        ("Dottyback", 2379),
        ("Parrotfish", 874),
        ("Moorish Idol", 2161),
        ("Butterflyfish", 2929),
        ("Anemone", 1906),
        ("Black Tang", 1656),
        ("Cichlid", 380),
        ("Blue Tang", 1720),
        ("Emperor Red Snapper", 3041),
        ("Red Lipped Blenny", 744),
    ];
    assert_eq!(PRESETS.map(|(name, fish)| (name, fish.code())), expected);
    for (name, t) in PRESETS {
        let bucket = Fish::Tropical(t).bucket(3).unwrap();
        assert_eq!(t.name(), Some(name));
        assert!(
            creative::search(name).any(|(_, s, _)| s == bucket),
            "{name}"
        );
    }
    let mut sizes = [0u8; 3];
    for n in 0..19 {
        let size = Size::draw(n);
        sizes[size as usize] += 1;
        let bucket = round_trip(Fish::Salmon(size), 2);
        assert!(
            creative::search("Salmon")
                .any(|(_, s, _)| s.meta == bucket.meta & 4095 && s.id == SALMON_BUCKET)
        );
    }
    assert_eq!(sizes, [10, 6, 3]);
    for puff in Puff::ALL {
        round_trip(Fish::Pufferfish(puff), 1);
    }
    round_trip(Fish::Cod, 3);
    for id in REEF..=PUFFER_BUCKET {
        assert!(creative::search("").any(|(_, s, _)| s.id == id && s.valid()));
    }
    for meta in 121..=124 {
        assert!(creative::search("").any(|(_, s, _)| s.id == 383 && s.meta == meta && s.valid()));
    }
}

#[test]
fn forged_buckets_and_mislabeled_items_cannot_be_used() {
    for (id, meta) in [
        (REEF_BUCKET, 3073),
        (REEF_BUCKET, 4096),
        (COD_BUCKET, 2),
        (SALMON_BUCKET, 4),
        (PUFFER_BUCKET, 2),
        (PUFFER_BUCKET, 1 << 63),
        (COD_BUCKET, 3 << 12 | 1),
        (SALMON_BUCKET, u64::MAX),
    ] {
        let s = Stack { id, meta, count: 1 };
        assert!(!s.valid());
        assert!(Fish::release(s, 0).is_none());
        assert!(serde_json::from_str::<Stack>(&serde_json::to_string(&s).unwrap()).is_err());
    }
    for id in REEF_BUCKET..=PUFFER_BUCKET {
        let s = Stack {
            count: 2,
            ..Stack::one(id)
        };
        assert!(!s.valid());
        assert!(Fish::release(s, 0).is_none());
    }
    assert!(Fish::Cod.bucket(0).is_none());
    assert!(Fish::Cod.bucket(4).is_none());
    for bad in [
        r#"{"id":349,"meta":{"aquatic_item":0},"count":1}"#,
        r#"{"id":519,"meta":{"horse_item":1},"count":1}"#,
        r#"{"id":383,"meta":{"aquatic_item":125},"count":1}"#,
        r#"{"id":518,"meta":1,"count":1}"#,
    ] {
        assert!(serde_json::from_str::<Stack>(bad).is_err(), "{bad}");
    }
}

#[test]
fn named_buckets_require_a_canonical_remembered_form_and_ticket() {
    let plain = Fish::Salmon(Size::Large).bucket(2).unwrap();
    let named = plain.with_pond_ticket(4);
    assert!(named.valid() && named.valid_for_transfer());
    assert_eq!(named.pond_display(), plain);
    assert_eq!(
        serde_json::from_str::<Stack>(&serde_json::to_string(&named).unwrap()).unwrap(),
        named
    );

    for malformed in [
        Stack::one(SALMON_BUCKET).with_pond_ticket(4),
        plain.with_pond_ticket(3),
        plain.with_pond_ticket(7),
        plain.with_pond_ticket(crate::inventory::POND_TICKET_LIMIT),
        Stack {
            meta: named.meta | (1 << 14),
            ..named
        },
        Stack { count: 2, ..named },
    ] {
        assert!(!malformed.valid() && !malformed.valid_for_transfer());
        assert!(
            serde_json::from_str::<Stack>(&serde_json::to_string(&malformed).unwrap()).is_err()
        );
    }
    // Old untyped inventory buckets use the release seed as before.
    assert_eq!(
        Fish::release(Stack::one(SALMON_BUCKET), 16),
        Some((Fish::Salmon(Size::Large), 3))
    );
}

#[test]
fn fishing_table_and_furnace_cover_only_the_edible_catch() {
    let catch = (0..100).map(catch).collect::<Vec<_>>();
    for (id, n, product) in [
        (349, 60, Some(350)),
        (516, 25, Some(517)),
        (518, 13, None),
        (515, 2, None),
    ] {
        assert_eq!(catch.iter().filter(|s| s.id == id).count(), n);
        assert_eq!(Furnace::result_for(Stack::one(id)), product.map(Stack::one));
    }
}

#[test]
fn pufferfish_brewing_has_four_forms_and_the_same_duration_in_both_orders() {
    let mut seen = BTreeSet::new();
    for (reagents, ticks, splash) in [
        (vec![], 3600, false),
        (vec![331], 9600, false),
        (vec![289], 3600, true),
        (vec![289, 331], 9600, true),
        (vec![331, 289], 9600, true),
    ] {
        let mut meta = alchemy::mix(16, PUFFER).unwrap();
        for ingredient in reagents {
            meta = alchemy::mix(meta, ingredient).unwrap();
        }
        seen.insert(meta);
        let dose = alchemy::dose(meta).unwrap();
        assert_eq!(dose.effect, alchemy::Effect::WaterBreathing);
        assert_eq!(
            (dose.ticks, dose.splash, dose.amplifier),
            (ticks, splash, 0)
        );
        let potion = Stack {
            meta: meta.into(),
            ..Stack::one(373)
        };
        assert!(potion.valid());
        assert!(labels::name(Some(potion)).contains("Water Breathing"));
    }
    assert_eq!(seen, BTreeSet::from([8205, 8269, 16397, 16461]));
    assert_eq!(alchemy::mix(0, PUFFER), None);
}

#[test]
fn a_crafted_rod_lands_a_meal_on_ocean_river_and_inland_banks() {
    use crate::{
        CraftGrid,
        life::{Aim, Command, Explorer, Life},
    };
    use rustcraft_voxel::{Block, Generator, World, climate::Biome};

    // Use the same controlled bank and cast at three known climate samples.
    // The inland pond has just one layer of water. It still permits fish.
    for (biome, x, z) in [
        (Biome::Ocean, -16, 0),
        (Biome::River, 40, 32),
        (Biome::Plains, 0, 0),
    ] {
        let mut w = World::with_generator(79, Generator::Woodlands);
        assert_eq!(w.surface(x, z).biome, biome);
        for i in x - 3..=x + 2 {
            for k in z - 2..=z + 2 {
                for y in 113..=120 {
                    let block = match y {
                        116.. => Block::Air,
                        115 if i > x - 3 => Block::Water,
                        114 if i > x - 3 && biome != Biome::Plains => Block::Water,
                        _ => Block::Stone,
                    };
                    w.set(i, y, k, block);
                }
            }
        }
        let mut life = Life::default();
        life.rules.spawn_monsters = false;
        life.rules.spawn_animals = false;
        let mut a = Explorer::default();
        a.vitals.food = 12;
        a.vitals.saturation = 0.;
        let mut grid = CraftGrid::default();
        for i in [2, 4, 6] {
            grid.slots[i] = Some(Stack::one(280));
        }
        for i in [5, 8] {
            grid.slots[i] = Some(Stack::one(287));
        }
        assert!(grid.result(false).is_none());
        assert_eq!(grid.collect(true, &mut a.pack.items), Some(Stack::one(346)));
        assert!(grid.slots.iter().all(Option::is_none));

        let aim = Aim {
            feet: [x as f32 - 2.5, 116., z as f32 + 0.5],
            // Aim into the sampled biome at the waterline.
            direction: [15. / 17., -8. / 17., 0.],
            slot: 0,
            hit: None,
            can_place: false,
        };
        life.act(&mut w, &mut a, aim, false, Some(Command::Use));
        let line = life.furnishings.lines[&a.owner];
        assert_eq!(line.float.map(|v| v.floor() as i32), [x, 115, z]);
        while life.time < line.nibble {
            life.tick(&mut w, &[]);
            life.tick_actor(&mut w, &mut a, aim.feet, false);
        }
        life.act(&mut w, &mut a, aim, false, Some(Command::Use));
        assert_eq!(a.pack.items.belt[0].unwrap().damage(), 1);
        assert!(life.furnishings.lines.is_empty());
        for _ in 0..10 {
            life.tick(&mut w, &[]);
            life.tick_actor(&mut w, &mut a, aim.feet, false);
        }
        assert_eq!(a.pack.items.belt[1], Some(Stack::one(349)));
        let hand = Aim { slot: 1, ..aim };
        life.act(&mut w, &mut a, hand, false, Some(Command::Use));
        for _ in 0..32 {
            life.tick(&mut w, &[]);
            life.tick_actor(&mut w, &mut a, aim.feet, false);
            life.act(&mut w, &mut a, hand, false, None);
        }
        assert!(a.pack.items.belt[1].is_none());
        assert_eq!((a.vitals.food, a.vitals.saturation), (14, 0.4));
        crate::validation::record(
            "fishing_meal",
            format!("{biome:?}"),
            serde_json::json!({"wait": line.nibble-line.cast, "ticks": life.time, "food":a.vitals.food, "saturation":a.vitals.saturation}),
        );
    }
}

fn fishing_bank() -> (
    rustcraft_voxel::World,
    crate::life::Life,
    crate::life::Explorer,
    crate::life::Aim,
) {
    use crate::life::{Aim, Explorer, Life};
    use rustcraft_voxel::{Block, World};
    let mut w = World::new(17);
    for x in 0..=12 {
        for z in -1..=1 {
            w.set(x, 115, z, Block::Water);
            for y in 116..=120 {
                w.set(x, y, z, Block::Air);
            }
        }
    }
    let mut a = Explorer::default();
    a.pack.items.belt[0] = Some(Stack::one(346));
    let aim = Aim {
        feet: [0.95, 116., 0.5],
        direction: [1., 0., 0.],
        slot: 0,
        hit: None,
        can_place: false,
    };
    (w, Life::default(), a, aim)
}

#[test]
fn fishing_cast_uses_the_players_crouching_eye() {
    use rustcraft_voxel::player::Player;
    let (mut w, mut life, mut a, aim) = fishing_bank();
    let mut player = Player::new(17);
    player.feet = aim.feet;
    for (sneak, x) in [(false, 8), (true, 7)] {
        player.sneaking = sneak;
        life.act_from(
            &mut w,
            &mut a,
            aim,
            false,
            Some(crate::life::Command::Use),
            Some(&player),
        );
        let line = life.furnishings.lines.remove(&a.owner).unwrap();
        assert_eq!(line.hand, player.eye().to_array());
        assert_eq!(line.float[0].floor() as i32, x);
    }
}

#[test]
fn fishing_distance_uses_the_same_origin_for_waiting_and_reeling() {
    use crate::life::Command;
    for (offset, keep) in [(31.98, true), (32., true), (32.01, false)] {
        let (mut w, mut life, mut a, mut aim) = fishing_bank();
        life.act(&mut w, &mut a, aim, false, Some(Command::Use));
        let line = life.furnishings.lines[&a.owner];
        life.time = line.nibble;
        aim.feet = line.float;
        aim.feet[0] -= offset;
        if offset < 32. {
            aim.feet[1] = 116.;
        }
        life.tick_actor(&mut w, &mut a, aim.feet, false);
        assert_eq!(
            life.furnishings.lines.contains_key(&a.owner),
            keep,
            "{offset}"
        );
        if keep {
            life.act(&mut w, &mut a, aim, false, Some(Command::Use));
            assert_eq!(a.pack.items.belt[0].unwrap().damage(), 1);
        }
    }
}

#[test]
fn fishing_cast_cannot_start_beyond_the_lines_reach() {
    use crate::life::Command;
    use rustcraft_voxel::Block;
    let (mut w, mut life, mut a, mut aim) = fishing_bank();
    aim.feet = [0.5, 116., 0.5];
    aim.direction = [0., -1., 0.];
    for y in 83..=115 {
        w.set(0, y, 0, Block::Air);
    }
    w.set(0, 82, 0, Block::Water);
    life.act(&mut w, &mut a, aim, false, Some(Command::Use));
    assert!(!life.furnishings.lines.contains_key(&a.owner));
    w.set(0, 84, 0, Block::Water);
    life.act(&mut w, &mut a, aim, false, Some(Command::Use));
    assert!(life.furnishings.lines.contains_key(&a.owner));
}
