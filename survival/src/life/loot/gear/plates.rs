use super::*;

#[test]
fn copper_plate_occupies_four_independent_equipment_slots() {
    let mut life = Life::default();
    life.entity([0.; 3], Body::Creature(Creature::Skeleton), 20);
    let e = &mut life.entities[0];
    for slot in 0..4 {
        e.kit = e.kit.with_armor(slot, ArmorMaterial::Copper);
    }
    assert_eq!(e.physical_damage(10), 8);
    let mut solo = [false; 4];
    let mut multiple = false;
    for time in 0..2048 {
        let roll = equipped(e, time, 0);
        let boosted = equipped(e, time, 3);
        let pieces = roll[1..].iter().flatten().count();
        multiple |= pieces > 1;
        for (slot, seen) in solo.iter_mut().enumerate() {
            let i = slot + 1;
            let draw = mix(e.id.rotate_left(37) ^ time ^ ((i as u64) << 56));
            assert_eq!(roll[i].is_some(), draw % 1000 < 85);
            assert_eq!(boosted[i].is_some(), draw % 1000 < 115);
            if let Some((_, piece)) = roll[i] {
                assert_eq!(roll[i], boosted[i]);
                assert_eq!(piece.id, 725 + slot as u16);
                assert!(piece.meta > 0 && piece.valid());
                *seen |= pieces == 1;
            }
        }
    }
    assert!(multiple && solo.into_iter().all(|v| v));
    for slot in 0..4 {
        e.kit = e.kit.with_armor(slot, ArmorMaterial::Chain);
    }
    assert_eq!(e.physical_damage(10), 7);
}

#[test]
fn copper_plate_recipes_require_the_table_and_recycle_once() {
    for (id, uses, shape) in [
        (725, 121, "XXXX-X"),
        (726, 176, "X-XXXXXXX"),
        (727, 165, "XXXX-XX-X"),
        (728, 143, "X-XX-X"),
    ] {
        let mut grid = crate::CraftGrid::default();
        for (slot, glyph) in shape.bytes().enumerate() {
            grid.slots[slot] = (glyph == b'X').then_some(Stack::one(605));
        }
        let piece = Stack::one(id);
        assert_eq!(grid.result(true), Some(piece));
        assert_eq!(grid.result(false), None);
        grid.slots[0] = Some(Stack::one(606));
        assert_eq!(grid.result(true), None);
        assert_eq!(u64::from(piece.durability().unwrap().total), uses);
        let worn = Stack {
            meta: uses - 1,
            ..piece
        };
        assert!(worn.valid());
        assert_eq!(crate::Furnace::result_for(worn), Some(Stack::one(606)));
        let broken = Stack {
            meta: uses,
            ..piece
        };
        assert!(!broken.valid());
        assert!(crate::Furnace::result_for(broken).is_none());
    }
}

#[test]
fn copper_plate_boot_books_and_work_history_survive_wear_and_reload() {
    use crate::enchant::{Enchantments, FROST_WALKER, SOUL_SPEED};
    let mut ranks = Enchantments::default();
    for (id, rank) in [(0, 3), (2, 4), (34, 2), (FROST_WALKER, 2), (SOUL_SPEED, 3)] {
        ranks.add(id, rank);
    }
    let mut boots = Stack {
        meta: (15 << 34) | 142,
        ..Stack::one(728)
    };
    boots.enchant(ranks);
    assert!(boots.valid());
    assert_eq!(boots.spells(), ranks);
    assert_eq!(boots.work_tag(), 15 << 34);
    assert_eq!(boots.damage(), 142);
    let encoded = serde_json::to_vec(&boots).unwrap();
    assert_eq!(serde_json::from_slice::<Stack>(&encoded).unwrap(), boots);
    assert_eq!(crate::Furnace::result_for(boots), Some(Stack::one(606)));
    assert!(!Stack { id: 727, ..boots }.valid());
    for (id, rank) in [(0, 5), (1, 2), (5, 1), (16, 2)] {
        let mut invalid = ranks;
        invalid.add(id, rank);
        let mut bad = Stack::one(728);
        bad.enchant(invalid);
        assert!(!bad.valid(), "{id}");
    }
}
