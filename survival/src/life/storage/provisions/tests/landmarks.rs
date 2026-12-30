use super::*;
use crate::alchemy::{Delivery, Formula, Grade, Kind as Potion};

fn stack(id: u16, count: u8) -> Option<Stack> {
    Some(Stack {
        count,
        ..Stack::one(id)
    })
}

fn fresh(seed: u64, kind: Kind) -> Chest {
    let mut life = Life::default();
    let p = [1, 2, 3];
    life.prepare_chest(
        seed,
        Generator::Fields,
        p,
        Some(ChestSource::Landmark(kind)),
    );
    let chest = *life.chest(p).unwrap();
    assert!(chest.iter().flatten().all(|s| s.valid()));
    chest
}

#[test]
fn pyramid_apple_and_spider_eyes_share_four_draws_before_the_common_pool() {
    // Tickets 81, 109, 230, 76. The enchanted apple keeps first choice.
    // The four independent common draws are 23, 0, 28 and 32.
    let mut expected = [None; 27];
    for (i, id, count) in [
        (0, 701, 1),
        (1, 375, 3),
        (2, 367, 6),
        (3, 375, 1),
        (4, 367, 1),
        (5, 352, 6),
        (6, 367, 6),
        (7, 287, 5),
        (11, 266, 3),
        (12, 329, 1),
        (13, 331, 1),
    ] {
        expected[i] = stack(id, count);
    }
    assert_eq!(fresh(6347, Kind::DesertPyramid), expected);
}

#[test]
fn jungle_temple_pays_bones_and_flesh_without_generic_string() {
    let slots = fresh(36, Kind::JunglePyramid);
    assert_eq!(
        &slots[..6],
        &[
            stack(367, 7),
            stack(367, 5),
            stack(329, 1),
            stack(367, 7),
            stack(352, 6),
            stack(266, 3),
        ]
    );
    assert_eq!(slots[6], stack(760, 2));
    assert!(slots[7..].iter().all(Option::is_none));
}

#[test]
fn outpost_materials_use_a_separate_roll_and_preserve_the_horn_and_produce() {
    let p = [1, 2, 3];
    let source = Some(ChestSource::Landmark(Kind::PillagerOutpost));
    let mut life = Life::default();
    life.prepare_chest(41, Generator::Watersheds, p, source);
    let old = *life.chest(p).unwrap();
    assert_eq!(old[0].unwrap().id, 704);
    assert_eq!(old[4], stack(297, 3));
    assert_eq!(old[11], stack(287, 3));
    assert_eq!(old[12], stack(260, 1));
    let mut expected = [None; 27];
    expected[0] = old[0];
    expected[1] = stack(296, 3);
    expected[2] = stack(POTATO, 5);
    expected[3] = stack(POTATO, 5);
    expected[4] = stack(287, 6);
    expected[6] = stack(263, 3);
    assert_eq!(fresh(41, Kind::PillagerOutpost), expected);
    for saved in [old, expected, [None; 27]] {
        life.environment.chests.insert(p, saved);
        life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        life.prepare_chest(41, Generator::Fields, p, source);
        assert_eq!(life.chest(p), Some(&saved));
    }
}

#[test]
fn trial_supply_drops_generic_string_without_moving_milk() {
    let seed = seed_from_text("-7407465778742464271");
    let mut world = World::with_generator(seed, Generator::Fields);
    let p @ [x, y, z] = [204, -18, 274];
    assert_eq!(
        world.chest_source(p),
        Some(ChestSource::Landmark(Kind::TrialChambers))
    );
    let mut life = Life::default();
    assert!(life.open_storage(&mut world, p));
    let slots = life.chest(p).unwrap();
    assert_eq!(slots[1], stack(BAKED_POTATO, 3));
    assert_eq!(slots[2], stack(BAKED_POTATO, 4));
    assert_eq!(slots[3], stack(335, 1));
    assert!(!slots.iter().flatten().any(|s| s.id == 287));
    world.set(x, y, z, Block::Air);
    world.set(x, y, z, Block::Chest);
    assert_eq!(world.chest_source(p), None);
    let mut replacement = Life::default();
    replacement.prepare_storage(&mut world, p);
    assert_eq!(replacement.chest(p), Some(&[None; 27]));
}

#[test]
fn city_side_chambers_split_strong_potions_and_keep_the_center_fixed() {
    let bottle = Formula::find(Potion::Regeneration, Grade::Strong)
        .unwrap()
        .stack(Delivery::Drink);
    assert!(bottle.valid());
    let seed = seed_from_text("-6418105097132774676");
    let mut world = World::with_generator(seed, Generator::Fields);
    let mut life = Life::default();
    let side = [-316, -25, 131];
    let center = [-328, -19, 120];
    for p in [side, center] {
        assert_eq!(
            world.chest_source(p),
            Some(ChestSource::Landmark(Kind::AncientCity))
        );
        assert!(life.open_storage(&mut world, p));
    }
    assert_eq!(life.chest(side).unwrap()[1], Some(bottle));
    let fixed = life.chest(center).unwrap();
    assert_eq!(fixed[13], stack(322, 1));
    // A side-room roll at this position would also give three bottles.
    assert!(
        !fixed
            .iter()
            .flatten()
            .any(|s| matches!(s.id, 287 | 352 | 373 | 701))
    );

    // Two bottles precede the berry ticket, another follows the bone.
    let mut slots = [None; 27];
    city(&mut slots, mix(site_seed(80, [1, 2, 3]) ^ 0x73_6375_6c6b));
    assert_eq!(
        &slots[..5],
        &[
            stack(199, 6),
            Some(bottle),
            Some(bottle),
            stack(352, 15),
            Some(bottle)
        ]
    );
    // Ticket 53 contributes one fragment after the original food.
    assert_eq!(slots[5], stack(817, 1));
    assert!(slots[6..].iter().all(Option::is_none));
}

#[test]
fn city_bones_can_use_a_retired_string_slot_without_moving_berries() {
    let seed = seed_from_text("-9219852540383293424");
    let mut world = World::with_generator(seed, Generator::Fields);
    let mut life = Life::default();
    let p = [76, -25, -3];
    assert!(life.open_storage(&mut world, p));
    let slots = life.chest(p).unwrap();
    assert_eq!(slots[3], stack(199, 13));
    assert_eq!(slots[4], stack(352, 9));
    assert_eq!(slots[5], stack(199, 8));
    assert!(!slots.iter().flatten().any(|s| s.id == 287));
}

#[test]
fn retiring_the_last_supply_stack_keeps_one_actual_draw_once() {
    let seed = seed_from_text("-7612922651005202511");
    let mut world = World::with_generator(seed, Generator::Fields);
    let p = [-292, -34, -286];
    let source = Some(ChestSource::Landmark(Kind::TrialChambers));
    assert_eq!(world.chest_source(p), source);
    let mut life = Life::default();
    assert!(life.open_storage(&mut world, p));
    // Only generic string preceded tickets 3, 11 and 0.
    let mut arrows = Formula::find(Potion::Slowness, Grade::Base)
        .unwrap()
        .stack(Delivery::Tipped);
    arrows.count = 8;
    assert!(arrows.valid());
    let mut expected = [None; 27];
    expected[0] = Some(arrows);
    assert_eq!(life.chest(p), Some(&expected));
    life.environment.chests.insert(p, [None; 27]);
    life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    life.prepare_chest(seed, Generator::Fields, p, source);
    assert_eq!(life.chest(p), Some(&[None; 27]));
}

#[test]
fn otherwise_empty_landmarks_only_use_the_first_supported_ticket() {
    for (kind, seed, item) in [
        // Gold (25), iron (11).
        (Kind::JunglePyramid, 7558437533817509673, stack(266, 6)),
        // Sand, gunpowder, sand, sand from the common pool.
        (Kind::DesertPyramid, 16972007400237708874, stack(12, 6)),
    ] {
        let mut expected = [None; 27];
        expected[0] = item;
        if kind == Kind::DesertPyramid {
            // Rare ticket 207 pays Aqua Affinity after the ordinary sand.
            expected[1] = Stack::checked(403, 1073, 1);
            assert_eq!(expected[1].unwrap().spells().level(6), 1);
        }
        assert_eq!(fresh(seed, kind), expected);
    }
    // City tickets 78, 46, 35, 86, 64. Ticket 35 keeps its quantity
    // and makes the former last-resort sculk replacement unnecessary.
    let seed = 72160933328545581;
    let p = [1, 2, 3];
    for preserved in [None, stack(266, 2)] {
        let mut slots = [None; 27];
        slots[5] = stack(287, 3);
        slots[6] = preserved;
        city(&mut slots, mix(site_seed(seed, p) ^ 0x73_6375_6c6b));
        add(
            seed,
            p,
            ChestSource::Landmark(Kind::AncientCity),
            &mut slots,
        );
        let mut expected = [None; 27];
        expected[6] = preserved;
        expected[0] = stack(841, 2);
        assert_eq!(slots, expected);
    }
}
