use super::*;

fn supplies(slots: &Chest) -> Vec<(u16, u8)> {
    slots
        .iter()
        .flatten()
        .filter(|s| {
            matches!(
                s.id,
                287 | 296 | 297 | 322 | 325 | 352 | 361 | 362 | 367 | BEETROOT_SEEDS | 701
            )
        })
        .map(|s| {
            assert!(s.valid() && s.meta == 0);
            (s.id, s.count)
        })
        .collect()
}

#[test]
fn dungeon_bread_wheat_buckets_and_seeds_share_one_budget() {
    let source = Some(ChestSource::Dungeon);
    for (seed, p) in [
        ("-5116826571055953761", [-61, -17, 403]),
        ("-7407465778742464271", [-100, -1, 260]),
    ] {
        let seed = seed_from_text(seed);
        let mut w = World::with_generator(seed, Generator::Fields);
        assert_eq!(w.chest_source(p), source);
        let mut life = Life::default();
        assert!(life.open_storage(&mut w, p));
        let slots = life.chest(p).unwrap();
        // Five supply stacks used to be possible, even before common drops.
        let budget = slots
            .iter()
            .flatten()
            .filter(|s| matches!(s.id, 296 | 297 | 325 | 361 | 362 | BEETROOT_SEEDS))
            .count();
        assert!(budget <= 4, "{p:?} {slots:?}");
    }
}

#[test]
fn dungeon_common_drops_use_three_tickets_and_preserve_the_other_prizes() {
    let seed = seed_from_text("-7407465778742464271");
    let p = [-100, -1, 260];
    let source = Some(ChestSource::Dungeon);
    let mut life = Life::default();
    life.prepare_chest(seed, Generator::Fields, p, source);
    let slots = life.chest(p).unwrap();
    // Seed and apple slots precede the newly supported supply entries.
    // Common tickets pay bone, string and an unrelated miss here.
    assert_eq!(
        supplies(slots),
        [
            (BEETROOT_SEEDS, 4),
            (362, 4),
            (322, 1),
            (297, 1),
            (352, 5),
            (287, 8)
        ]
    );
    assert_eq!(slots[0], Some(Stack::one(418)));
    assert_eq!(slots[3], Some(Stack::one(322)));
    assert_eq!(slots[7], Some(Stack::one(2256)));
    // A different chest has one each of string, flesh and bone.
    let p = [-207, -14, -439];
    life.prepare_chest(seed, Generator::Fields, p, source);
    assert_eq!(
        supplies(life.chest(p).unwrap()),
        [(362, 2), (296, 2), (297, 1), (287, 2), (367, 2), (352, 3)]
    );
}

#[test]
fn mansion_chest_markers_in_rotated_rooms_exclude_the_three_fixed_pieces() {
    let seed = 3905553;
    let mut w = World::with_generator(seed, Generator::Fields);
    let mansion = Some(ChestSource::Landmark(Kind::WoodlandMansion));
    let mut life = Life::default();
    for p in [
        [-27511, 68, -22656], // empty
        [-27505, 68, -22641], // axe
        [-27486, 68, -22637], // saplings
    ] {
        assert_eq!(w.chest_source(p), mansion);
        let mut old = Life::default();
        old.prepare_chest(seed, Generator::Watersheds, p, mansion);
        assert!(life.open_storage(&mut w, p));
        assert_eq!(life.chest(p), old.chest(p), "{p:?}");
    }
    // Both ground-floor and upstairs markers, including the two possible
    // galleries and both ends of the secret room.
    for (p, expected) in [
        ([-6208, 75, 6759], &[(322, 1), (352, 5)][..]),
        (
            [-27585, 76, 27262],
            &[(322, 1), (296, 3), (367, 4), (367, 5)],
        ),
        (
            [-27499, 82, -22659],
            &[(297, 1), (296, 4), (297, 1), (367, 2), (287, 6), (287, 4)],
        ),
        ([-27483, 82, -22659], &[(287, 8), (287, 5)]),
        (
            [-27568, 90, 27258],
            &[(361, 3), (701, 1), (367, 3), (287, 4), (352, 3)],
        ),
        (
            [-27568, 90, 27270],
            &[
                (BEETROOT_SEEDS, 3),
                (322, 1),
                (296, 1),
                (367, 1),
                (287, 2),
                (287, 3),
            ],
        ),
    ] {
        assert_eq!(w.chest_source(p), mansion);
        assert!(life.open_storage(&mut w, p));
        let slots = life.chest(p).unwrap();
        assert_eq!(supplies(slots), expected, "{p:?}");
        let mut old = Life::default();
        old.prepare_chest(seed, Generator::Watersheds, p, mansion);
        for (a, b) in old.chest(p).unwrap().iter().zip(slots) {
            if a.is_some_and(|s| s.id != 287) {
                assert_eq!(a, b, "{p:?}");
            }
        }
    }
}

#[test]
fn room_stores_do_not_restock_after_load_or_change_in_legacy_generators() {
    for (seed, p, source, generic) in [
        (
            seed_from_text("-7407465778742464271"),
            [-100, -1, 260],
            ChestSource::Dungeon,
            &[(296, 3), (325, 1), (325, 1)][..],
        ),
        (
            3905553,
            [-6208, 75, 6759],
            ChestSource::Landmark(Kind::WoodlandMansion),
            &[(287, 2)],
        ),
    ] {
        for generator in [
            Generator::Trials,
            Generator::Watersheds,
            Generator::FieldsWilderness,
        ] {
            let mut life = Life::default();
            life.prepare_chest(seed, generator, p, Some(source));
            let old = *life.chest(p).unwrap();
            assert_eq!(supplies(&old), generic);
            life.prepare_chest(seed, Generator::Fields, p, Some(source));
            assert_eq!(life.chest(p), Some(&old));
        }
        let mut life = Life::default();
        life.prepare_chest(seed, Generator::Fields, p, Some(source));
        let stock = *life.chest(p).unwrap();
        for saved in [stock, [None; 27]] {
            life.environment.chests.insert(p, saved);
            let mut restored: Life =
                serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
            restored.prepare_chest(seed, Generator::Fields, p, Some(source));
            assert_eq!(restored.chest(p), Some(&saved));
        }
        let mut placed = Life::default();
        placed.prepare_chest(seed, Generator::Fields, p, None);
        assert_eq!(placed.chest(p), Some(&[None; 27]));
    }
}

#[test]
fn retiring_the_last_generic_stack_keeps_one_rolled_material() {
    use ChestSource::{Dungeon, Mine};
    // Synthetic source keys. The first supply ticket in each mine selected
    // a material. The dungeon selected gunpowder on all three common draws.
    for (source, seed, p, id, count, meta) in [
        (Mine, 744, [131, -14, 46], 263, 5, 0),
        (Mine, 1128, [1, 2, 3], 331, 6, 0),
        (Mine, 5341, [1, 2, 3], 266, 3, 0),
        (Mine, 9565, [1, 2, 3], 265, 5, 0),
        (Mine, 10818, [1, 2, 3], 775, 8, 0),
        (Mine, 34780, [1, 2, 3], 264, 2, 0),
        (Dungeon, 52482, [1, 2, 3], 289, 1, 0),
    ] {
        let expected = Stack { id, count, meta };
        assert!(expected.valid());
        let mut life = Life::default();
        life.prepare_chest(seed, Generator::Fields, p, Some(source));
        let mut slots = [None; 27];
        slots[0] = Some(expected);
        // Keep the fallback material first. A record roll and the rare
        // enchanted book draw can both pay into later slots.
        let record = matches!(seed, 9565 | 10818 | 34780);
        if record {
            slots[1] = Some(Stack::one(2271));
        }
        let book = match seed {
            1128 => Some(1165),  // Smite V
            5341 => Some(1049),  // Blast Protection I
            10818 => Some(1051), // Blast Protection III
            34780 => Some(1052), // Blast Protection IV
            52482 => Some(1195), // Looting III
            _ => None,
        };
        if let Some(data) = book {
            slots[1 + usize::from(record)] = Some(Stack::checked(403, data, 1).unwrap());
        }
        assert_eq!(life.chest(p), Some(&slots), "{source:?} {seed}");
        life.environment.chests.insert(p, [None; 27]);
        life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        life.prepare_chest(seed, Generator::Fields, p, Some(source));
        assert_eq!(life.chest(p), Some(&[None; 27]));
    }
}

#[test]
fn an_apple_or_a_surviving_prize_prevents_extra_materials() {
    let mut life = Life::default();
    let p = [1, 2, 3];
    // Both former seed slots retire, but a rare draw pays an apple.
    life.prepare_chest(3211, Generator::Fields, p, Some(ChestSource::Mine));
    let mut slots = [None; 27];
    slots[0] = Some(Stack::one(322));
    slots[1] = Some(Stack::one(2271));
    assert_eq!(life.chest(p), Some(&slots));
    for (source, seed) in [(ChestSource::Mine, 1128), (ChestSource::Dungeon, 52482)] {
        let mut empty = [None; 27];
        add(seed, p, source, &mut empty);
        assert_eq!(empty, [None; 27]);
        let mut slots = [None; 27];
        slots[17] = Some(Stack::one(331));
        slots[0] = Some(Stack::one(297));
        add(seed, p, source, &mut slots);
        let mut expected = [None; 27];
        expected[17] = Some(Stack::one(331));
        assert_eq!(slots, expected);
    }
}
