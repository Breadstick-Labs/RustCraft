use super::*;
use crate::{CraftGrid, Inventory, progress::Mode};
use Creature::Wolf;

const HOME: Point = [5.5, 111., 5.5];
const LOOK: Aim = Aim {
    feet: [5.5, 111., 7.5],
    direction: [0., -0.5, -0.8660254],
    slot: 0,
    hit: None,
    can_place: false,
};
fn pen() -> (Life, World, Explorer, u64) {
    let mut l = Life::default();
    let mut w = World::new(64);
    for x in 1..10 {
        for z in 1..10 {
            w.set(x, 110, z, Block::Stone);
            for y in 111..116 {
                w.set(x, y, z, Block::Air);
            }
        }
    }
    l.rules.spawn_animals = false;
    l.rules.spawn_monsters = false;
    l.entity(HOME, Body::Creature(Wolf), 40);
    let id = l.entities[0].id;
    let a = Explorer {
        owner: 7,
        ..Explorer::default()
    };
    l.environment.owner.insert(id, a.owner);
    (l, w, a, id)
}
fn load(l: &Life) -> Life {
    serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap()
}
fn use_item(l: &mut Life, w: &mut World, a: &mut Explorer, item: Stack) -> Option<Stack> {
    a.pack.items.belt[0] = Some(item);
    l.act(w, a, LOOK, false, Some(Command::Use));
    a.pack.items.belt[0]
}
fn plate(wear: u16) -> Stack {
    Stack {
        meta: (0x12_3457 << 13) | u64::from(wear),
        ..Stack::one(703)
    }
}
fn dropped(l: &Life) -> Vec<Stack> {
    l.entities
        .iter()
        .filter_map(|e| {
            if let Body::Drop(s) = e.body
                && s.id == 703
            {
                Some(s)
            } else {
                None
            }
        })
        .collect()
}

#[test]
fn only_the_live_owner_can_clothe_a_grown_wolf_and_collect_the_same_piece() {
    let (mut l, mut w, mut a, id) = pen();
    let mut guest = Explorer {
        owner: 9,
        ..Explorer::default()
    };
    let armor = plate(20);
    assert_eq!(use_item(&mut l, &mut w, &mut guest, armor), Some(armor));
    l.environment.owner.remove(&id);
    assert_eq!(use_item(&mut l, &mut w, &mut a, armor), Some(armor));
    l.environment.owner.insert(id, a.owner);
    l.entities[0].body = Body::Young(Wolf);
    assert_eq!(use_item(&mut l, &mut w, &mut a, armor), Some(armor));
    assert!(l.alchemy.wolf_armor.is_empty());
    l.entities[0].body = Body::Creature(Wolf);
    l.environment.sitting.clear();
    assert_eq!(use_item(&mut l, &mut w, &mut a, armor), None);
    let mut l = load(&l);
    for item in [359, 702, 703].map(Stack::one) {
        assert_eq!(use_item(&mut l, &mut w, &mut guest, item), Some(item));
        assert_eq!(l.alchemy.wolf_armor[&id], armor);
    }
    // First scute while standing is an ordinary sit order.
    let scute = Stack::one(702);
    assert_eq!(use_item(&mut l, &mut w, &mut a, scute), Some(scute));
    assert!(l.environment.sitting.contains(&id));
    for wear in [12, 4, 0] {
        assert_eq!(use_item(&mut l, &mut w, &mut a, scute), None);
        assert_eq!(l.alchemy.wolf_armor[&id], plate(wear));
        assert_eq!(a.journal.has(crate::progress::Goal::RepairWolf), wear == 0);
        assert!(!a.journal.has(crate::progress::Goal::ShearWolf));
    }
    assert_eq!(use_item(&mut l, &mut w, &mut a, scute), Some(scute));
    assert_eq!(use_item(&mut l, &mut w, &mut a, armor), Some(armor));
    a.pack.items.bag.fill(Some(Stack::one(359)));
    a.pack.items.belt.fill(Some(Stack::one(359)));
    let shears = Stack::one(359);
    assert_eq!(
        use_item(&mut l, &mut w, &mut a, shears).unwrap().damage(),
        1
    );
    assert!(l.alchemy.wolf_armor.is_empty());
    let mut l = load(&l);
    assert_eq!(use_item(&mut l, &mut w, &mut a, shears), Some(shears));
    assert_eq!(dropped(&l), vec![plate(0)]);
    assert!(a.journal.has(crate::progress::Goal::ShearWolf));
    assert!(!guest.journal.has(crate::progress::Goal::ShearWolf));
    assert!(!guest.journal.has(crate::progress::Goal::RepairWolf));
}

#[test]
fn stack_uses_wear_and_dye_but_never_decodes_as_spells_or_player_armor() {
    for mut s in [
        Stack::one(703),
        plate(63),
        Stack {
            meta: (0x100_0000u64 << 13) | (63 << 38) | 1,
            ..Stack::one(703)
        },
    ] {
        assert!(s.valid());
        assert_eq!(s.spells().0, 0);
        assert_eq!(s.armor_slot(), None);
        let original = s;
        s.enchant(Default::default());
        assert_eq!(s, original);
        let decoded: Stack = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert_eq!(s, decoded);
    }
    assert_eq!(plate(13).wolf_tint(), Some([0x12, 0x34, 0x56]));
    for meta in [64, 0x100_0001u64 << 13, 7 << 38, 1 << 44, u64::MAX] {
        let s = Stack {
            meta,
            ..Stack::one(703)
        };
        assert!(!s.valid());
        assert_eq!(s.wolf_tint(), None);
    }
    assert!(
        !Stack {
            count: 2,
            ..Stack::one(703)
        }
        .valid()
    );
}

#[test]
fn armor_uses_six_scutes_and_the_personal_grid_can_dye_but_not_shape_it() {
    let mut grid = CraftGrid::default();
    let mut inv = Inventory::default();
    for n in [0, 3, 4, 5, 6] {
        grid.slots[n] = Some(Stack::one(702));
    }
    assert_eq!(grid.result(true), None);
    grid.slots[8] = Some(Stack::one(702));
    assert_eq!(grid.result(false), None);
    assert_eq!(grid.collect(true, &mut inv), Some(Stack::one(703)));
    assert!(grid.slots.iter().all(Option::is_none));
    let work = 15 << 38;
    grid.slots[0] = Some(Stack {
        meta: work | 13,
        ..Stack::one(703)
    });
    grid.slots[1] = Some(Stack {
        meta: 1,
        ..Stack::one(351)
    });
    let s = grid.collect(false, &mut inv).unwrap();
    assert_eq!(s.id, 703);
    assert_eq!(s.wolf_tint(), Some([0xb0, 0x2e, 0x26]));
    assert_eq!((s.work_tag(), s.damage()), (work, 13));
    let (mut l, mut w, mut a, _) = pen();
    let pot = [5, 112, 6];
    w.set(5, 112, 6, Block::CauldronFull);
    a.pack.items.belt[0] = Some(s);
    l.act(
        &mut w,
        &mut a,
        Aim {
            hit: Some((pot, [5, 112, 7])),
            can_place: true,
            ..LOOK
        },
        false,
        Some(Command::Use),
    );
    assert_eq!(a.pack.items.belt[0].unwrap().meta, work | 13);
    assert_eq!(w.get(5, 112, 6), Block::cauldron(2));
}

#[test]
fn anvil_adds_sixteen_per_scute_and_grindstone_combine_preserves_tint() {
    use crate::workshop::Kind;
    let mut a = Explorer {
        mode: Mode::Creative,
        station: Station::Workshop([0; 3], Kind::Anvil),
        ..Explorer::default()
    };
    a.pack.grid.slots[0] = Some(plate(50));
    a.pack.grid.slots[1] = Some(Stack {
        count: 2,
        ..Stack::one(702)
    });
    let o = a.workshop().unwrap();
    assert_eq!(o.used, [1, 2, 0]);
    assert_eq!(o.levels, 2);
    assert_eq!(o.result.damage(), 18);
    assert_eq!(o.result.wolf_tint(), plate(50).wolf_tint());
    assert_eq!(o.result.work_tag(), 15 << 38);
    a.pack.grid.slots[1] = Some(plate(60));
    assert_eq!(a.workshop().unwrap().result.damage(), 39);
    a.station = Station::Workshop([0; 3], Kind::Grindstone);
    let result = a.workshop().unwrap().result;
    assert_eq!(result, plate(43));
}

#[test]
fn creative_clothing_copies_the_piece_but_still_spends_repair_scutes() {
    let (mut l, mut w, mut a, id) = pen();
    a.mode = Mode::Creative;
    let piece = plate(20);
    assert_eq!(use_item(&mut l, &mut w, &mut a, piece), Some(piece));
    l.environment.sitting.insert(id);
    assert_eq!(use_item(&mut l, &mut w, &mut a, Stack::one(702)), None);
    let shears = Stack::one(359);
    assert_eq!(use_item(&mut l, &mut w, &mut a, shears), Some(shears));
    assert_eq!(dropped(&l), vec![plate(12)]);
}

#[test]
fn the_breaking_blow_is_absorbed_once_while_magic_bypasses_armor() {
    let (mut l, _, _, id) = pen();
    l.alchemy.wolf_armor.insert(id, plate(0));
    for amount in [0, 1, 4, 10, 11, 30] {
        assert_eq!(l.alchemy.damage(&l.entities[0], amount), 0);
        assert_eq!(
            l.alchemy.unarmored_damage(&l.entities[0], amount),
            u16::from(amount)
        );
        l = load(&l);
    }
    assert_eq!(l.alchemy.wolf_armor[&id], plate(56));
    assert_eq!(l.alchemy.damage(&l.entities[0], 80), 0);
    assert!(!l.alchemy.wolf_armor.contains_key(&id));
    assert_eq!(l.alchemy.damage(&l.entities[0], 1), 1);
    assert!(dropped(&l).is_empty());
}

#[test]
fn arrows_wear_armor_only_for_direct_damage_and_harming_adds_the_excess() {
    use crate::alchemy::{Delivery, Formula, Grade, Kind};
    let mut wear = None;
    for tipped in [false, true] {
        let (mut l, mut w, _, id) = pen();
        l.environment.sitting.insert(id);
        l.alchemy.wolf_armor.insert(id, plate(4));
        let shot = l.launch_projectile([5.5, 111.5, 7.5], [0., 0., -2.5], 262, Some(33));
        if tipped {
            l.alchemy.payloads.insert(
                shot,
                Formula::find(Kind::Harming, Grade::Strong)
                    .unwrap()
                    .stack(Delivery::Tipped),
            );
        }
        l = load(&l);
        for _ in 0..3 {
            l.tick(&mut w, &[LOOK.feet]);
        }
        let direct = l.alchemy.wolf_armor[&id].damage() - 4;
        assert!(direct > 0 && direct < 12, "{direct}");
        assert_eq!(direct, *wear.get_or_insert(direct));
        let expected = if tipped { 40 - (12 - direct) } else { 40 };
        assert_eq!(l.entities[0].health, expected);
        assert!(!l.alchemy.payloads.contains_key(&shot));
        l = load(&l);
        l.tick(&mut w, &[LOOK.feet]);
        assert_eq!(l.alchemy.wolf_armor[&id], plate(4 + direct));
        assert_eq!(l.entities[0].health, expected);
    }
}

#[test]
fn a_spectral_arrow_counts_through_armor_or_spare_hearts_but_not_during_recovery() {
    use crate::{
        alchemy::{Effect, SPECTRAL},
        progress::Goal,
    };
    use rustcraft_voxel::player::Player;

    for wear in [Some(4), Some(63), None] {
        for recovering in [false, true] {
            let (mut l, mut w, mut owner, id) = pen();
            l.environment.sitting.insert(id);
            l.recent_hits.credit(id, l.time, owner.owner, true, false);
            if let Some(wear) = wear {
                l.alchemy.wolf_armor.insert(id, plate(wear));
            } else {
                l.alchemy.revive(&l.entities[0]);
            }
            if recovering {
                l.creature_recovery.insert(id, (l.time, 10));
            }
            let mut archer = Explorer {
                owner: 33,
                ..Explorer::default()
            };
            let mut avatar = Player::new(1);
            avatar.feet = LOOK.feet;
            let mut witness = Player::new(2);
            witness.feet = [2.5, 111., 5.5];
            let shot =
                l.launch_projectile([5.5, 111.5, 7.5], [0., 0., -2.5], 262, Some(archer.owner));
            l.alchemy.payloads.insert(shot, Stack::one(SPECTRAL));
            let mut l = load(&l);
            l.tick_players(&mut w, [(&owner, &witness), (&archer, &avatar)]);
            let mut l = load(&l);
            assert_eq!(l.entities.iter().find(|e| e.id == id).unwrap().health, 40);
            assert_eq!(l.alchemy.active(id, Effect::Glowing).is_some(), !recovering);
            assert_eq!(
                l.recent_hits.credited_player(id, l.time),
                Some(if recovering {
                    owner.owner
                } else {
                    archer.owner
                })
            );
            if let Some(wear) = wear {
                let after = wear + if recovering { 0 } else { 5 };
                assert_eq!(
                    l.alchemy.wolf_armor.get(&id).copied(),
                    (after < 64).then(|| plate(after))
                );
            }
            l.deliver_progress(&mut owner);
            l.deliver_progress(&mut archer);
            assert!(!owner.journal.has(Goal::ShootArrow));
            assert_eq!(archer.journal.has(Goal::ShootArrow), !recovering);
            assert!(!archer.journal.has(Goal::ThrowTrident));
            assert!(!archer.journal.has(Goal::Enemy));
        }
    }
}

#[test]
fn loss_retires_the_exact_piece_even_after_a_checkpoint() {
    for void in [false, true] {
        let (mut l, mut w, _, id) = pen();
        l.alchemy.wolf_armor.insert(id, plate(29));
        l.entities[0].health = 0;
        if void {
            l.entities[0].at[1] = -299.;
        }
        for _ in 0..2 {
            l = load(&l);
            l.tick(&mut w, &[LOOK.feet]);
            assert!(l.alchemy.wolf_armor.is_empty());
            let expected = if void { vec![] } else { vec![plate(29)] };
            assert_eq!(dropped(&l), expected);
        }
    }
}

#[test]
fn only_a_consistent_live_snapshot_exposes_visible_pairs() {
    let (mut l, _, a, id) = pen();
    let raw = serde_json::to_string(&l).unwrap();
    assert!(!raw.contains("wolf_armor"));
    l = serde_json::from_str(&raw).unwrap();
    l.alchemy.wolf_armor.insert(id, plate(63));
    assert!(load(&l).valid_wolf_armor());
    let mut view = l.village_view(HOME, a.owner, &l.resident_views());
    assert_eq!(view, l.village_view(HOME, 42, &l.resident_views()));
    assert!(view.valid());
    assert_eq!(view.wolf_armor(id), Some(plate(63)));
    assert!(l.village_view(HOME, 42, &[]).wolf_armor.is_empty());
    view.wolf_armor.push((id, plate(0)));
    assert!(!view.valid());
    for item in [Stack::one(702), plate(64)] {
        view.wolf_armor = vec![(id, item)];
        assert!(!view.valid());
        let mut corrupt = l.clone();
        corrupt.alchemy.wolf_armor.insert(id, item);
        assert!(!corrupt.valid_wolf_armor());
    }
    let mut copy = l.clone();
    copy.environment.owner.clear();
    assert!(!copy.valid_wolf_armor());
    let mut copy = l.clone();
    copy.entities.push(copy.entities[0].clone());
    assert!(!copy.valid_wolf_armor());
    let mut copy = l.clone();
    copy.entities.clear();
    assert!(!copy.valid_wolf_armor());
    l.entities[0].body = Body::Young(Wolf);
    assert!(!l.valid_wolf_armor());
    assert!(
        l.village_view(HOME, 42, &l.resident_views())
            .wolf_armor
            .is_empty()
    );
}

#[test]
fn dispensers_neither_clothe_nor_shear_an_owned_wolf() {
    for armor in [false, true] {
        let (mut l, mut w, _, id) = pen();
        l.environment.sitting.insert(id);
        let item = if armor {
            l.alchemy.wolf_armor.insert(id, plate(13));
            Stack::one(359)
        } else {
            plate(11)
        };
        let outlet = [5, 111, 6];
        let lever = [5, 112, 6];
        for (p, block) in [(outlet, Block::Dispenser), (lever, Block::Lever)] {
            w.set(p[0], p[1], p[2], block);
            l.machines.edit(&mut w, p, [0., 0., -1.], [0, -1, 0]);
        }
        assert!(
            l.machines
                .load_dispenser(&mut w, outlet, item.id, item.meta, 1)
        );
        l.machines.interact(&mut w, lever, 0);
        for _ in 0..8 {
            l.tick(&mut w, &[LOOK.feet]);
        }
        assert_eq!(l.alchemy.wolf_armor.get(&id), armor.then_some(&plate(13)));
        assert_eq!(
            l.machines.take_dispenser_if(outlet, |_, _| true),
            armor.then_some((359, 0))
        );
        assert_eq!(dropped(&l), if armor { vec![] } else { vec![item] });
    }
}
#[test]
fn a_crowded_snapshot_caps_armor_in_visibility_order_then_indexes_by_id() {
    let (mut l, _, _, first) = pen();
    for _ in 0..Life::VIEW_LIMIT {
        l.entity(HOME, Body::Creature(Wolf), 40);
    }
    for e in &l.entities {
        l.environment.owner.insert(e.id, 7);
        l.alchemy.wolf_armor.insert(e.id, plate(1));
    }
    l.entities.reverse();
    let mut view = l.village_view(HOME, 7, &l.resident_views());
    assert!(view.valid());
    assert_eq!(view.wolf_armor.len(), Life::VIEW_LIMIT);
    assert_eq!(view.wolf_armor(first), None);
    assert_eq!(view.wolf_armor(l.next_id), Some(plate(1)));
    view.wolf_armor.insert(0, (first, plate(1)));
    assert!(!view.valid());
}

#[test]
fn a_worn_wolf_plate_insulates_without_taking_frost_wear() {
    let (mut l, mut w, mut a, id) = pen();
    l.environment.sitting.insert(id);
    assert_eq!(use_item(&mut l, &mut w, &mut a, plate(11)), None);
    w.set(5, 111, 5, Block::PowderSnow);
    for t in 0..160 {
        if t == 140 {
            l = load(&l);
        }
        l.tick(&mut w, &[LOOK.feet]);
    }
    assert_eq!(l.entities[0].health, 40);
    assert_eq!(l.alchemy.wolf_armor[&id], plate(11));
}
