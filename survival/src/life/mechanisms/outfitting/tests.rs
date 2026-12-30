use super::*;

const NOZZLE: Cell = [3, 116, 4];
const SWITCH: Cell = [3, 117, 4];
const FRONT: Cell = [4, 116, 4];
const EAST: Cell = [1, 0, 0];

fn rig(piece: Stack) -> (Life, World, Explorer, Player) {
    let mut life = Life::default();
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    let mut w = World::with_generator(7, rustcraft_voxel::Generator::End);
    w.set(4, 114, 4, Block::Stone);
    for (at, block) in [(NOZZLE, Block::Dispenser), (SWITCH, Block::Lever)] {
        assert!(life.change(&mut w, at, block));
        life.machines.edit(&mut w, at, [1., 0., 0.], [0, -1, 0]);
    }
    assert!(
        life.machines
            .load_dispenser(&mut w, NOZZLE, piece.id, piece.meta, 1)
    );
    assert!(life.machines.interact(&mut w, SWITCH, life.time));
    let a = Explorer {
        owner: 44,
        ..Explorer::default()
    };
    (life, w, a, Player::from_pose([4.5, 115., 4.5], 0., 0., 0))
}

fn pulse(life: &mut Life, w: &mut World, a: &Explorer, p: &Player) {
    for _ in 0..8 {
        life.tick_players(w, [(a, p)]);
        if life.machines.dispenser_stacks(NOZZLE).next().is_none() {
            return;
        }
    }
    panic!("the magazine was not fired");
}

fn open_chest(life: &mut Life, w: &mut World, a: &mut Explorer, p: &Player) {
    // Opening checks the belt and bag before the dispenser fires. Assigning
    // the station directly would fold that check into the next equipment hit.
    w.set(4, 116, 2, Block::Chest);
    let aim = Aim {
        feet: p.feet,
        direction: [0., 0., -1.],
        slot: 8,
        hit: Some(([4, 116, 2], [4, 116, 3])),
        can_place: false,
    };
    life.act(w, a, aim, false, Some(Command::Use));
    assert!(matches!(a.station, Station::Chest([4, 116, 2])));
}

fn drops(life: &Life) -> Vec<Stack> {
    life.entities
        .iter()
        .filter_map(|e| {
            if let Body::Drop(s) = e.body {
                Some(s)
            } else {
                None
            }
        })
        .collect()
}

#[test]
fn posture_skips_an_overhead_nozzle_but_accepts_a_low_one() {
    let piece = Stack::one(298);
    let (mut life, mut w, a, mut p) = rig(piece);
    let feet = p.feet;
    p.feet[1] += 3.;
    assert!(p.glide_step(&mut w, true, false, false).unwrap().airborne);
    p.feet = feet;
    p.fold_wings();
    let players = [wildlife::Observer::new(&a, &p)];
    let mut fittings = Vec::new();
    assert!(!life.dispense_equipment(&mut fittings, &players, &mut w, FRONT, EAST, piece));
    assert!(life.dispense_equipment(&mut fittings, &players, &mut w, [4, 115, 4], EAST, piece));
}

#[test]
fn a_dispenser_equips_its_player_once_without_an_inventory_stop() {
    let mut helmet = Stack::one(298).with_armor_tint([27, 91, 33]).unwrap();
    helmet.set_damage(11);
    let trimmed = Stack::one(311)
        .with_trim(crate::trim::TEMPLATES[2], Stack::one(265))
        .unwrap();
    for piece in [
        helmet,
        trimmed,
        Stack::one(312),
        Stack::one(313),
        Stack::one(4321),
        Stack::one(4256),
        Stack::one(842),
    ] {
        let (mut life, mut w, mut a, mut p) = rig(piece);
        pulse(&mut life, &mut w, &a, &p);
        let before: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        assert_eq!(drops(&before), [piece]);
        assert!(before.dispensed_armor.is_empty());
        life.tick_avatar(&mut w, &mut a, &mut p, false);
        let slot = piece.armor_slot().unwrap() as usize;
        assert_eq!(a.gear.armor[slot], Some(piece));
        assert!(drops(&life).is_empty());
        a.gear.armor[slot] = None;
        life.equip_dispensed_armor(&mut a);
        assert_eq!(a.gear.armor[slot], None);
    }
}

#[test]
fn dispensed_armor_counts_on_equip_and_never_on_reservation() {
    use crate::progress::Goal;
    for (id, goal) in [
        (306, Goal::IronArmor),
        (313, Goal::DiamondArmor),
        (842, Goal::Elytra),
        (671, Goal::NetheriteArmor),
    ] {
        let (mut life, mut w, mut a, mut p) = rig(Stack::one(id));
        if goal == Goal::NetheriteArmor {
            for (slot, id) in a.pack.items.belt.iter_mut().zip(668..=670) {
                *slot = Some(Stack::one(id));
            }
        }
        // The initial inventory pass ran well before this dispenser fired.
        a.recover_inventory_progress();
        pulse(&mut life, &mut w, &a, &p);
        assert!(!a.journal.has(goal));
        life.tick_avatar(&mut w, &mut a, &mut p, false);
        assert!(a.journal.has(goal), "{goal:?}");
        let reward = (a.gear.levels, a.gear.progress);
        if goal == Goal::NetheriteArmor {
            assert_eq!(reward, (6, 7));
        }
        life.tick_avatar(&mut w, &mut a, &mut p, false);
        assert_eq!((a.gear.levels, a.gear.progress), reward);
    }
}

#[test]
fn a_chest_hides_dispensed_armor_until_the_player_inventory_returns() {
    use crate::progress::Goal;
    for keep in [true, false] {
        let piece = Stack::one(306);
        let (mut life, mut w, mut a, p) = rig(piece);
        a.recover_inventory_progress();
        open_chest(&mut life, &mut w, &mut a, &p);
        pulse(&mut life, &mut w, &a, &p);
        life.equip_dispensed_armor(&mut a);
        assert_eq!(a.gear.armor[0], Some(piece));
        assert!(!a.journal.has(Goal::IronArmor));
        if !keep {
            a.gear.armor[0] = None;
        }
        a.finish_inventory_changes();
        assert!(!a.journal.has(Goal::IronArmor));
        life.close(&mut a, p.feet);
        assert_eq!(a.journal.has(Goal::IronArmor), keep);
    }
}

#[test]
fn loading_an_open_chest_preserves_pending_equipment_and_its_reward() {
    use crate::{
        life::{AchievementEdit, AchievementSelection::Only, Station},
        progress::Goal,
    };
    for (item, goal) in [(306, Goal::IronArmor), (671, Goal::NetheriteArmor)] {
        for revoke in [false, true] {
            let piece = Stack::one(item);
            let (mut life, mut w, mut a, p) = rig(piece);
            if goal == Goal::NetheriteArmor {
                for (slot, id) in a.pack.items.belt.iter_mut().zip(668..=670) {
                    *slot = Some(Stack::one(id));
                }
            }
            a.recover_inventory_progress();
            if revoke {
                a.gear.armor[piece.armor_slot().unwrap() as usize] = Some(piece);
                a.received_item(piece);
                let edit = AchievementEdit {
                    grant: false,
                    selection: Only(goal, None),
                };
                assert_eq!(edit.apply(&mut a), Ok(1));
                a.gear.armor = [None; 4];
                a.finish_inventory_changes();
            }
            let mut expected = a.gear.clone();
            open_chest(&mut life, &mut w, &mut a, &p);
            assert!(!a.journal.has(goal));
            pulse(&mut life, &mut w, &a, &p);
            life.equip_dispensed_armor(&mut a);
            assert!(!a.journal.has(goal));
            for _ in 0..2 {
                a = serde_json::from_slice(&serde_json::to_vec(&a).unwrap()).unwrap();
                assert!(matches!(a.station, Station::Chest(_)));
                a.recover_inventory_progress();
                a.finish_inventory_changes();
                assert!(!a.journal.has(goal));
                assert_eq!(
                    (a.gear.levels, a.gear.progress),
                    (expected.levels, expected.progress)
                );
            }
            life.close(&mut a, p.feet);
            assert!(a.public_achievements().has(goal));
            expected.gain(goal.xp());
            a = serde_json::from_slice(&serde_json::to_vec(&a).unwrap()).unwrap();
            a.recover_inventory_progress();
            assert!(a.journal.has(goal));
            assert_eq!(
                (a.gear.levels, a.gear.progress),
                (expected.levels, expected.progress)
            );
        }
    }
}

#[test]
fn late_or_ineligible_players_leave_a_single_recoverable_stack() {
    let piece = Stack::one(306);
    for occupied in [false, true] {
        let (mut life, mut w, mut a, p) = rig(piece);
        if occupied {
            a.gear.armor[0] = Some(Stack::one(298));
        }
        pulse(&mut life, &mut w, &a, &p);
        assert_eq!(life.dispensed_armor.is_empty(), occupied);
        a.gear.armor[0] = Some(Stack::one(298));
        life.equip_dispensed_armor(&mut a);
        assert_eq!(a.gear.armor[0], Some(Stack::one(298)));
        assert!(!a.journal.has(crate::progress::Goal::IronArmor));
        assert_eq!(drops(&life), [piece]);
    }
    let (mut life, mut w, mut a, p) = rig(piece);
    pulse(&mut life, &mut w, &a, &p);
    life.tick_players(&mut w, [(&a, &p)]);
    life.equip_dispensed_armor(&mut a);
    assert!(a.gear.armor[0].is_none());
    assert!(!a.journal.has(crate::progress::Goal::IronArmor));
    assert_eq!(drops(&life), [piece]);
}

#[test]
fn simultaneous_nozzles_reserve_one_piece_per_person_and_slot() {
    let piece = Stack::one(306);
    let (mut life, mut w, a, p) = rig(piece);
    let b = Explorer {
        owner: 22,
        ..Explorer::default()
    };
    let mut fittings = Vec::new();
    let players = [
        wildlife::Observer::new(&a, &p),
        wildlife::Observer::new(&b, &p),
    ];
    assert!(!life.dispense_equipment(
        &mut fittings,
        &[wildlife::Observer::at(p.feet)],
        &mut w,
        FRONT,
        EAST,
        piece
    ));
    assert!(!life.dispense_equipment(&mut fittings, &players, &mut w, [5, 116, 4], EAST, piece));
    assert!(life.dispense_equipment(&mut fittings, &players, &mut w, FRONT, EAST, piece));
    assert!(life.dispense_equipment(&mut fittings, &players, &mut w, FRONT, EAST, piece));
    assert!(!life.dispense_equipment(&mut fittings, &players, &mut w, FRONT, EAST, piece));
    assert!(life.dispense_equipment(
        &mut fittings,
        &players,
        &mut w,
        FRONT,
        EAST,
        Stack::one(309)
    ));
    let shield = Stack::one(combat::SHIELD);
    let painted = shield.decorate_shield(Stack::ominous_banner()).unwrap();
    assert!(life.dispense_equipment(&mut fittings, &players, &mut w, FRONT, EAST, painted));
    assert!(life.dispense_equipment(&mut fittings, &players, &mut w, FRONT, EAST, shield));
    assert!(!life.dispense_equipment(&mut fittings, &players, &mut w, FRONT, EAST, shield));
    assert_eq!(
        fittings.iter().map(|f| f.owner).collect::<Vec<_>>(),
        [22, 44, 22, 22, 44]
    );
    life.stage_armor(fittings);
    let (mut a, mut b) = (a, b);
    life.equip_dispensed_armor(&mut a);
    assert_eq!(a.gear.armor, [Some(piece), None, None, None]);
    assert_eq!(a.gear.offhand, Some(shield));
    life.equip_dispensed_armor(&mut b);
    assert_eq!(b.gear.offhand, Some(painted));
    assert_eq!(
        b.gear.armor,
        [Some(piece), None, None, Some(Stack::one(309))]
    );
    assert!(drops(&life).is_empty());
}

#[test]
fn a_dispensed_shield_keeps_its_design_wear_and_work_in_the_offhand() {
    let banner = Stack::ominous_banner();
    let mut shield = Stack::one(combat::SHIELD);
    shield.set_damage(17);
    shield.record_work(2);
    let mut spells = shield.spells();
    spells.add(34, 3);
    shield.enchant(spells);
    let shield = shield.decorate_shield(banner).unwrap();
    let (mut life, mut w, mut a, mut p) = rig(shield);
    a.pack.items.belt[0] = Some(Stack::one(267));
    pulse(&mut life, &mut w, &a, &p);
    // A save before the owner's turn contains just the real pickup.
    let saved: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    assert_eq!(drops(&saved), [shield]);
    assert!(saved.dispensed_armor.is_empty());
    life.tick_avatar(&mut w, &mut a, &mut p, false);
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(267)));
    assert_eq!(a.gear.armor, [None; 4]);
    assert_eq!(a.gear.offhand, Some(shield));
    assert!(drops(&life).is_empty() && life.dispensed_armor.is_empty());
    let restored: Explorer = serde_json::from_slice(&serde_json::to_vec(&a).unwrap()).unwrap();
    assert_eq!(restored.gear.offhand, Some(shield));
    let visible = restored.offhand_view().unwrap();
    assert!(visible.valid());
    assert_eq!(visible.stack.shield_banner(), Some(banner));
    assert_eq!(visible.stack.damage(), 0);
}

#[test]
fn a_busy_offhand_leaves_one_shield_at_the_outlet() {
    let shield = Stack::one(combat::SHIELD);
    let occupied = Some(Stack::one(262));
    for already_held in [false, true] {
        let (mut life, mut w, mut a, mut p) = rig(shield);
        if already_held {
            a.gear.offhand = occupied;
        }
        pulse(&mut life, &mut w, &a, &p);
        assert_eq!(life.dispensed_armor.is_empty(), already_held);
        a.gear.offhand = occupied;
        life.tick_avatar(&mut w, &mut a, &mut p, false);
        assert_eq!(a.gear.offhand, occupied);
        a.gear.offhand = None;
        life.equip_dispensed_armor(&mut a);
        assert!(a.gear.offhand.is_none());
        assert_eq!(drops(&life), [shield]);
    }
}

#[test]
fn players_and_stands_share_section_and_id_order_and_skip_occupied_slots() {
    let at = [0, 116, 0];
    let piece = Stack::one(310);
    for (stand_x, player_x, owner, player_first) in [
        (-0.1, 0.5, 0, false),
        (0.5, -0.1, 44, true),
        (0.5, 0.5, 0, true),
        (0.5, 0.5, 44, false),
    ] {
        let mut life = Life::default();
        let mut w = World::new(7);
        let stand = Creature::ArmorStand;
        life.entity([stand_x, 116., 0.5], Body::Creature(stand), stand.max_hp());
        life.entities[0].form = Form::Display {
            pose: form::DisplayPose::Standing,
            yaw: 0,
        };
        let id = life.next_id;
        let mut a = Explorer {
            owner,
            ..Explorer::default()
        };
        let p = Player::from_pose([player_x, 116., 0.5], 0., 0., 0);
        let players = [wildlife::Observer::new(&a, &p)];
        let mut fittings = Vec::new();
        assert!(life.dispense_equipment(&mut fittings, &players, &mut w, at, EAST, piece));
        assert_eq!(!fittings.is_empty(), player_first);
        assert!(life.dispense_equipment(&mut fittings, &players, &mut w, at, EAST, piece));
        assert!(!life.dispense_equipment(&mut fittings, &players, &mut w, at, EAST, piece));
        assert_eq!(life.displays[&id].appearance().armor, [310, 0, 0, 0]);
        assert_eq!(fittings.len(), 1);
        life.stage_armor(fittings);
        life.equip_dispensed_armor(&mut a);
        assert_eq!(a.gear.armor[0], Some(piece));
        assert!(drops(&life).is_empty());
    }
}
