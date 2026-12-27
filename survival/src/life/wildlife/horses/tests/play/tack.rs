use super::*;
fn open(l: &mut Life, w: &mut World, a: &mut Explorer, id: u64) {
    let mut player = Player::new(1);
    player.relocate(FEET);
    player.sneaking = true;
    l.act_from(
        w,
        a,
        aim(FEET, PLACE),
        false,
        Some(Command::Use),
        Some(&player),
    );
    assert_eq!(a.station, Station::Horse(id));
}

#[test]
fn two_visitors_cannot_duplicate_tack_or_reach_through_stone() {
    let (mut l, mut w, mut a) = yard();
    let id = add(&mut l, PLACE, false);
    *l.horses.get_mut(&id).unwrap() = tame();
    let mut b = Explorer {
        owner: 2,
        ..Default::default()
    };
    for guest in [&mut a, &mut b] {
        open(&mut l, &mut w, guest, id);
    }
    let plate = Armor::dye(Stack::one(512), &[[0x34, 0x20, 0x7f]]).unwrap();
    let swap = |l: &mut Life, w: &mut World, a: &mut Explorer, expected| {
        l.act(
            w,
            a,
            aim(FEET, PLACE),
            false,
            Some(Command::HorseSlot {
                id,
                slot: TackSlot::Armor,
                expected,
            }),
        );
    };
    a.pack.cursor = Some(plate);
    swap(&mut l, &mut w, &mut a, None);
    assert!(a.pack.cursor.is_none());
    assert_eq!(l.horse_tack(id).unwrap().armor, Some(plate));
    b.pack.cursor = Some(Stack::one(419));
    swap(&mut l, &mut w, &mut b, None);
    assert_eq!(b.pack.cursor, Some(Stack::one(419)));
    assert_eq!(l.horse_tack(id).unwrap().armor, Some(plate));
    swap(&mut l, &mut w, &mut b, Some(plate));
    assert_eq!(b.pack.cursor, Some(plate));
    swap(&mut l, &mut w, &mut a, Some(plate));
    assert!(a.pack.cursor.is_none());
    assert_eq!(l.horse_tack(id).unwrap().armor, Some(Stack::one(419)));
    w.set(0, 110, 1, Block::Stone);
    swap(&mut l, &mut w, &mut b, Some(Stack::one(419)));
    assert_eq!(b.station, Station::Closed);
    assert!(b.pack.cursor.is_none());
    assert_eq!(b.pack.items.belt[0], Some(plate));
    assert_eq!(l.horse_tack(id).unwrap().armor, Some(Stack::one(419)));
    w.set(0, 110, 1, Block::Air);
    b.pack.cursor = Some(Stack::one(417));
    swap(&mut l, &mut w, &mut b, Some(Stack::one(419)));
    assert_eq!(b.pack.cursor, Some(Stack::one(417)));
    assert_eq!(l.horse_tack(id).unwrap().armor, Some(Stack::one(419)));
}

#[test]
fn guests_see_the_same_equipment_and_death_returns_each_piece_once() {
    use Creature::{Donkey, Mule, SkeletonHorse, ZombieHorse};

    let saddle = Stack::one(329);
    let plate = Armor::dye(Stack::one(512), &[[0x34, 0x20, 0x7f]]).unwrap();
    for kind in [Creature::Horse, Donkey, Mule, SkeletonHorse, ZombieHorse] {
        let (mut l, mut w, mut owner) = yard();
        let mut guest = Explorer {
            owner: 2,
            ..Default::default()
        };
        l.entity(PLACE, Body::Creature(kind), kind.max_hp());
        let id = l.next_id;
        l.horses
            .entry(id)
            .or_insert_with(|| Horse::stock(kind, id))
            .tamer = Some(owner.owner);
        owner.pack.items.belt[0] = Some(saddle);
        l.act(
            &mut w,
            &mut owner,
            aim(FEET, PLACE),
            false,
            Some(Command::Use),
        );
        assert_eq!(owner.pack.items.belt[0], None);

        open(&mut l, &mut w, &mut guest, id);
        let armor = matches!(kind, Creature::Horse | ZombieHorse).then_some(plate);
        guest.pack.cursor = Some(plate);
        let equip = Command::HorseSlot {
            id,
            slot: TackSlot::Armor,
            expected: None,
        };
        w.set(0, 110, 1, Block::Stone);
        l.act(&mut w, &mut guest, aim(FEET, PLACE), false, Some(equip));
        assert_eq!(guest.station, Station::Closed);
        assert_eq!(guest.pack.items.belt[0], Some(plate));
        assert_eq!(l.horse_tack(id).unwrap().armor, None);
        w.set(0, 110, 1, Block::Air);
        open(&mut l, &mut w, &mut guest, id);
        guest.pack.cursor = guest.pack.items.belt[0].take();
        l.act(&mut w, &mut guest, aim(FEET, PLACE), false, Some(equip));
        assert_eq!(guest.pack.cursor, armor.is_none().then_some(plate));

        (l, guest) = checkpoint(&l, &guest);
        assert!(l.valid_horses());
        let visible = l.visible(FEET);
        for (viewer, peer) in [(&owner, &guest), (&guest, &owner)] {
            let view = l.horse_view(FEET, &visible, viewer, [peer]);
            assert!(view.valid(&visible, viewer, 1));
            let tack = view.animal(id).unwrap().tack;
            assert_eq!((tack.saddle, tack.armor), (Some(saddle), armor));
        }
        l.entities.iter_mut().find(|e| e.id == id).unwrap().health = 0;
        l.tick(&mut w, &[FEET]);
        (l, guest) = checkpoint(&l, &guest);
        l.tick(&mut w, &[FEET]);
        assert!(!l.horses.contains_key(&id));
        assert_eq!(drops(&l, saddle), 1);
        assert_eq!(
            drops(&l, plate) + usize::from(guest.pack.cursor == Some(plate)),
            1
        );
    }
}

#[test]
fn shearing_keeps_the_tint_and_uses_one_point_per_return_in_finite_play() {
    for mode in [Mode::Survival, Mode::Hardcore, Mode::Creative] {
        let (mut l, mut w, mut a) = yard();
        a.mode = mode;
        let id = add(&mut l, PLACE, false);
        *l.horses.get_mut(&id).unwrap() = tame();
        let plate = Armor::dye(Stack::one(512), &[[0, 0, 0]]).unwrap();
        let saddle = Stack::one(329);
        let use_hand = |l: &mut Life, w: &mut World, a: &mut Explorer| {
            l.act(w, a, aim(FEET, PLACE), false, Some(Command::Use));
        };
        for piece in [saddle, plate] {
            a.pack.items.belt[0] = Some(piece);
            use_hand(&mut l, &mut w, &mut a);
            assert_eq!(
                a.pack.items.belt[0],
                (mode == Mode::Creative).then_some(piece)
            );
        }
        (l, a) = checkpoint(&l, &a);
        a.pack.items.belt[0] = Some(Stack::one(359));
        for step in 1..=3 {
            use_hand(&mut l, &mut w, &mut a);
            assert_eq!(drops(&l, plate), 1);
            assert_eq!(drops(&l, saddle), usize::from(step > 1));
            assert_eq!(
                a.pack.items.belt[0].unwrap().damage(),
                if mode == Mode::Creative {
                    0
                } else {
                    step.min(2)
                }
            );
        }
        assert_eq!(l.horse_tack(id), Some(Tack::default()));
    }
}

#[test]
fn a_powered_dispenser_equips_a_free_slot_and_ejects_rejected_gear_once() {
    let (mut l, mut w, _) = yard();
    let device = [-1, 109, -1];
    let button = [-2, 109, -1];
    let id = add(&mut l, [0.75, 109., -0.5], false);
    *l.horses.get_mut(&id).unwrap() = tame();
    for (p, block) in [(device, Block::Dispenser), (button, Block::StoneButton)] {
        l.change(&mut w, p, block);
        l.machines.edit(&mut w, p, [1., 0., 0.], [0, -1, 0]);
    }
    let plate = Armor::dye(Stack::one(512), &[[25, 65, 255]]).unwrap();
    for s in [plate, Stack::one(329), Stack::one(419)] {
        assert!(l.machines.load_dispenser(&mut w, device, s.id, s.meta, 1));
        assert!(l.machines.interact(&mut w, button, l.time));
        for _ in 0..50 {
            l.time += 1;
            l.step_machines(&mut w, &[FEET]);
        }
    }
    assert_eq!(
        l.horse_tack(id),
        Some(Tack {
            saddle: Some(Stack::one(329)),
            armor: Some(plate)
        })
    );
    assert_eq!(drops(&l, plate) + drops(&l, Stack::one(329)), 0);
    assert_eq!(drops(&l, Stack::one(419)), 1);
}

#[test]
fn opening_tack_while_mounted_halts_motion_and_interrupts_a_charged_jump() {
    let (mut l, mut w, mut a) = yard();
    let id = add(&mut l, PLACE, false);
    let h = l.horses.get_mut(&id).unwrap();
    *h = tame();
    h.equip(Stack::one(329), false);
    let mut player = Player::new(25);
    player.relocate(
        l.act(&mut w, &mut a, aim(FEET, PLACE), false, Some(Command::Use))
            .teleport
            .unwrap(),
    );
    let face = aim(player.feet, [0.5, 109., -3.5]);
    l.control_horse(&a, &player, Some(([0.; 2], true)));
    l.tick_players(&mut w, [(&a, &player)]);
    assert_eq!(l.horses[&id].charged(), 1);
    l.act(&mut w, &mut a, face, false, Some(Command::Inventory));
    assert_eq!(a.station, Station::Horse(id));
    for _ in 0..20 {
        l.control_horse(&a, &player, Some(([0., 1.], true)));
        l.tick_players(&mut w, [(&a, &player)]);
        assert_eq!(l.horses[&id].charged(), 0);
        assert_eq!(entity(&l, id).at, PLACE);
        assert_eq!(l.horses[&id].rider(), Some(a.owner));
    }
    l.act(&mut w, &mut a, face, false, Some(Command::Close));
    l.control_horse(&a, &player, Some(([0.; 2], false)));
    l.tick_players(&mut w, [(&a, &player)]);
    assert_eq!(entity(&l, id).at, PLACE);
    let out = l.act(&mut w, &mut a, face, false, Some(Command::Dismount));
    assert!(a.mount.is_none());
    assert!(l.horses[&id].rider().is_none());
    assert_eq!(out.teleport.unwrap()[1], 109.);
}

#[test]
fn an_arrow_from_the_saddle_clears_the_mount_but_a_shot_across_the_withers_lands() {
    let (mut l, mut w, mut a) = yard();
    let id = add(&mut l, PLACE, false);
    a.owner = 42;
    let h = l.horses.get_mut(&id).unwrap();
    *h = tame();
    assert!(h.board(Creature::Horse, 42, 0, false, 1));
    l.throw_item([0.5, 110.55, -0.5], [0., -1., 0.], 262, Some(42));
    for _ in 0..3 {
        l.time += 1;
        l.step_machines(&mut w, &[FEET]);
    }
    assert_eq!(entity(&l, id).health, 25);
    l.throw_item([0.5, 110.55, 1.5], [0., 0., -1.], 262, Some(41));
    for _ in 0..4 {
        l.time += 1;
        l.step_machines(&mut w, &[FEET]);
    }
    assert!(entity(&l, id).health < 25);
}

#[test]
fn stale_or_malformed_horse_data_cannot_silently_create_gear() {
    let (mut l, _, a) = yard();
    let id = add(&mut l, PLACE, false);
    *l.horses.get_mut(&id).unwrap() = tame();
    let old = serde_json::to_value(Life::default()).unwrap();
    assert!(old.get("horses").is_none());
    assert!(serde_json::from_value::<Life>(old).is_ok());
    let mut encoded = serde_json::to_value(&l).unwrap();
    encoded["horses"][id.to_string()]["tack"]["armor"] =
        serde_json::json!({"id":512,"count":1,"meta":16777217});
    assert!(serde_json::from_value::<Life>(encoded).is_err());
    let entities = l.visible(FEET);
    let view = l.horse_view(FEET, &entities, &a, []);
    assert!(view.valid(&entities, &a, 0));
    for case in 0..7 {
        let mut bad = view.clone();
        match case {
            0 => bad.animals[0].max_health = 14,
            1 => bad.animals[0].charge = 11,
            2 => bad.animals[0].rider = Some(1),
            3 => bad.animals[0].id += 1,
            4 => bad.animals.push(bad.animals[0]),
            5 => bad.animals[0].rider = Some(0),
            _ => bad.animals[0].tack.armor = Some(Stack::one(329)),
        }
        assert!(!bad.valid(&entities, &a, 0));
    }
}

#[test]
fn saved_traits_require_one_matching_live_or_pending_body() {
    let (mut l, _, a) = yard();
    let id = add(&mut l, PLACE, false);
    *l.horses.get_mut(&id).unwrap() = tame();
    assert!(checkpoint(&l, &a).0.valid_horses());
    for case in 0..9 {
        let mut stale = l.clone();
        match case {
            0 => stale.entities.clear(),
            1 => stale.horses.clear(),
            2 => stale.entities[0].form = crate::life::Form::Hanging,
            3 => stale.entities[0].health = 31,
            4 => stale.entities[0].body = Body::Young(Creature::Horse),
            5 => stale.entities[0].body = Body::Creature(Creature::Pig),
            6 => stale.entities.push(stale.entities[0].clone()),
            7 => stale.next_id = 0,
            _ => stale.entities[0].at[2] = f32::NAN,
        }
        assert!(!stale.valid_horses());
    }
    l.entities[0].health = 0;
    assert!(l.valid_horses());
}

#[test]
fn a_creative_rider_stays_seated_on_rapid_jumps_and_airborne_tack_clicks() {
    let (mut life, mut w, mut a) = yard();
    let id = add(&mut life, PLACE, false);
    *life.horses.get_mut(&id).unwrap() = tame();
    a.mode = Mode::Creative;
    a.flying = true;
    let mut feet = life
        .act(&mut w, &mut a, aim(FEET, PLACE), false, Some(Command::Use))
        .teleport
        .unwrap();
    assert!(!a.flying);
    for cmd in [
        Command::ToggleFlight,
        Command::Inventory,
        Command::HorseSlot {
            id,
            slot: TackSlot::Armor,
            expected: None,
        },
        Command::Close,
    ] {
        let body = life.entities.iter_mut().find(|e| e.id == id).unwrap();
        body.at[1] += 0.2;
        let at = body.at;
        let out = life.act(&mut w, &mut a, aim(feet, PLACE), false, Some(cmd));
        assert_eq!(out.teleport, Some([at[0], at[1] + SEAT, at[2]]));
        assert!(!a.flying);
        feet = out.teleport.unwrap();
    }
}
