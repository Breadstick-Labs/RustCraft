//! A natural kit gives each occupied slot one independent roll on a
//! credited death. A zombie villager owns real stacks instead and returns
//! them through recovery, never through its projected appearance.
use super::*;

pub(in crate::life) fn drops(draw: u64, looting: u8) -> bool {
    draw % 1000 < 85 + u64::from(looting.min(3)) * 10
}

pub(in crate::life) fn worn(mut item: Stack, draw: u64) -> Stack {
    if let Some(points) = item.durability() {
        // Roll the upper bound before rolling the remaining uses. A zero
        // roll still gets one final use, the lowest legal inventory wear.
        let total = u64::from(points.total);
        let limit = mix(draw ^ 0x64a3) % total.saturating_sub(3).max(1);
        let remaining = (mix(draw ^ 0x145b) % (1 + limit)).max(1);
        item.set_damage((total - remaining) as u16);
    }
    item
}

#[test]
fn worn_drops_keep_boot_and_rod_enchantments_inside_the_old_wear_field() {
    use crate::enchant::{Enchantments, FROST_WALKER, LURE, SOUL_SPEED};
    for (id, ranks) in [
        (313, &[(SOUL_SPEED, 3), (FROST_WALKER, 2)][..]),
        (346, &[(LURE, 3)][..]),
    ] {
        let mut item = Stack::one(id);
        let mut spells = Enchantments::default();
        for &(rank, level) in ranks {
            spells.add(rank, level);
        }
        item.enchant(spells);
        assert!(item.valid());
        for draw in 0..32 {
            let mut drop = worn(item, draw);
            assert!(drop.valid());
            assert_eq!(drop.spells(), spells);
            drop.repair(u16::MAX);
            assert_eq!(drop, item);
        }
    }
}

pub(in crate::life) fn hand(e: &Entity) -> Option<u16> {
    use Weapon::*;
    Some(match e.weapon() {
        Bow => 261,
        Crossbow => 532,
        FishingRod => 346,
        Trident => 531,
        WoodenSpear => 533,
        StoneSpear => 534,
        CopperSpear => 535,
        IronSpear => 536,
        GoldenSpear => 537,
        DiamondSpear => 538,
        NetheriteSpear => 539,
        FungusRod => 707,
        IronSword => 267,
        IronShovel => 256,
        IronAxe => 258,
        GoldenAxe => 286,
        GoldenSword => 283,
        WoodenSword => 268,
        StoneSword => 272,
        DiamondSword => 276,
        _ => return None,
    })
}

pub(in crate::life) fn armor(material: ArmorMaterial, slot: usize) -> Option<u16> {
    let first = match material {
        ArmorMaterial::None => return None,
        ArmorMaterial::Copper => 725,
        ArmorMaterial::Leather => 298,
        ArmorMaterial::Chain => 302,
        ArmorMaterial::Iron => 306,
        ArmorMaterial::Diamond => 310,
        ArmorMaterial::Gold => 314,
        ArmorMaterial::Netherite => 668,
    };
    Some(first + slot as u16)
}

pub(super) fn equipped(e: &Entity, time: u64, looting: u8) -> [Option<(Point, Stack)>; 5] {
    if e.zombie_villager().is_some() {
        return [None; 5];
    }
    std::array::from_fn(|i| {
        let id = if i == 0 {
            // The sword still contributes experience, but never drops.
            if matches!(e.body, Body::Creature(Creature::Vex)) {
                return None;
            }
            hand(e)
        } else {
            armor(e.kit.armor(i - 1), i - 1)
        }?;
        let draw = mix(e.id.rotate_left(37) ^ time ^ ((i as u64) << 56));
        drops(draw, looting).then(|| (e.at, worn(Stack::one(id), draw)))
    })
}

#[test]
fn warped_fungus_rod_crafts_in_both_grids_and_repairs() {
    let rod = Stack::one(707);
    let fishing = Stack {
        meta: 63,
        ..Stack::one(346)
    };
    let warped = Stack {
        meta: 1,
        ..Stack::one(158)
    };
    for (i, j, table) in [(0, 4, false), (1, 3, false), (4, 8, true), (5, 7, true)] {
        let mut grid = crate::CraftGrid::default();
        grid.slots[i] = Some(fishing);
        grid.slots[j] = Some(warped);
        assert_eq!(grid.result(table), Some(rod));
        grid.slots[j] = Some(Stack::one(158));
        assert_eq!(grid.result(table), None);
        grid.slots[i] = Some(Stack::one(346));
        grid.slots[j] = Some(Stack::one(585));
        assert_eq!(grid.result(table), Some(Stack::one(643)));
        for k in [i, j] {
            grid.slots[k] = Some(Stack { meta: 99, ..rod });
        }
        assert_eq!(grid.result(table), Some(Stack { meta: 93, ..rod }));
    }
    assert_eq!(rod.durability().unwrap().total, 100);
    assert!(Stack { meta: 99, ..rod }.valid());
    assert!(!Stack { meta: 100, ..rod }.valid());
}

#[test]
fn warped_fungus_rod_uses_the_existing_kit_slot_and_drop_rule() {
    assert_eq!(
        u32::from(MobKit::default().with_weapon(Weapon::FishingRod)),
        23
    );
    let kit = MobKit::default().with_weapon(Weapon::FungusRod);
    assert_eq!(u32::from(kit), 24);
    for body in [
        Body::Creature(Creature::Pigman),
        Body::Young(Creature::Pigman),
    ] {
        let mut life = Life::default();
        life.entity([0.; 3], body, 20);
        let e = &mut life.entities[0];
        assert_eq!(hand(e), Some(283));
        e.kit = kit;
        let mut seen = false;
        for time in 0..128 {
            let drop = equipped(e, time, 0)[0];
            assert_eq!(drop.is_some(), drops(mix(e.id.rotate_left(37) ^ time), 0));
            if let Some((_, rod)) = drop {
                assert_eq!(rod.id, 707);
                assert!(rod.meta > 0 && rod.valid());
                seen = true;
            }
        }
        assert!(seen);
    }
}

#[test]
fn piglin_credited_equipment_matches_each_worn_slot_and_never_arms_babies() {
    let at = [2.5, 112., 2.5];
    let mut l = Life::default();
    l.spawn_creature(at, Creature::Piglin);
    let mut e = l.entities[0].clone();
    for (weapon, hand) in [
        (Weapon::Bare, 0),
        (Weapon::Crossbow, 532),
        (Weapon::GoldenSword, 283),
        (Weapon::GoldenSpear, 537),
    ] {
        let mut ids = [hand, 0, 0, 0, 0];
        e.kit = MobKit::default().with_weapon(weapon);
        e.body = if hand == 0 {
            Body::Young(Creature::Piglin)
        } else {
            for slot in 0..4 {
                e.kit = e.kit.with_armor(slot, ArmorMaterial::Gold);
                ids[1 + slot] = 314 + slot as u16;
            }
            Body::Creature(Creature::Piglin)
        };
        let mut counts = [0; 5];
        let mut masks = [false; 32];
        for time in 0..10000 {
            let mut mask = 0;
            for (i, drop) in equipped(&e, time, 0).into_iter().enumerate() {
                if let Some((pos, stack)) = drop {
                    assert_eq!(pos, at);
                    assert_eq!(stack.id, ids[i]);
                    assert_eq!(stack.count, 1);
                    assert!(stack.meta > 0);
                    counts[i] += 1;
                    mask |= 1 << i;
                }
            }
            masks[mask] = true;
        }
        if hand == 0 {
            assert_eq!(counts, [0; 5]);
        } else {
            assert!(counts.iter().all(|n| (720..980).contains(n)), "{counts:?}");
            for i in 0..5 {
                assert!(masks[1 << i]);
                assert!(masks[(1 << i) | (1 << ((i + 1) % 5))]);
            }
        }
    }
}

#[cfg(test)]
mod plates;
