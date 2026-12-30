use super::*;
use rustcraft_voxel::vehicles::VehicleKind;

const BELOW: Cell = [0, 115, 0];
const NEAR: Cell = [0, 116, 1];

fn rig(stack: u16, block: Block) -> (World, Life, Explorer, Player) {
    let mut world = World::new(99);
    set(&mut world, BELOW, Block::Stone);
    set(&mut world, P, block);
    let mut actor = Explorer {
        mode: Mode::Creative,
        ..Default::default()
    };
    actor.pack.items.belt[0] = Some(Stack::one(stack));
    (world, Life::default(), actor, view(P))
}

fn aim(w: &mut World, player: &Player, id: u16) -> Aim {
    let target = placement::target(w, player, Some(Stack::one(id))).unwrap();
    assert_eq!(target.hit.0, P);
    Aim {
        feet: player.feet,
        direction: player.forward().to_array(),
        slot: 0,
        hit: Some(target.hit),
        can_place: true,
    }
}

#[test]
fn operator_tools_require_a_fresh_authenticated_grant() {
    let (mut w, mut l, mut a, p) = rig(837, Block::Stone);
    a.pack.items.belt[0] = None;
    for id in [836, 837] {
        assert!(Block::is_operator_item(id));
        assert!(!creative::search("").any(|(_, s, _)| s.id == id));
        let item = Stack::one(id);
        assert!(item.valid() && item.grantable() && placement::block(item).is_none());
        assert!(Stack::checked(id, 0, 2).is_none());
        assert!(Stack::checked(id, u64::MAX, 1).is_none());
        a.mode = Mode::Survival;
        let give = format!("/give @s {id}");
        assert!(l.owner_logic(&mut w, &mut a, &p, &give).is_err());
        a.mode = Mode::Creative;
        assert!(
            l.owner_logic(&mut w, &mut a, &p, &format!("{give}:1"))
                .is_err()
        );
        l.owner_logic(&mut w, &mut a, &p, &give).unwrap();
        assert!(a.pack.items.belt.contains(&Some(item)));
    }
}

#[test]
fn debug_stick_selects_once_per_press_edits_in_reverse_and_keeps_its_history() {
    let initial = Block::Trapdoor;
    let (mut w, mut l, mut a, mut p) = rig(837, initial);
    p.pitch = (-0.53_f32).atan2(2.);
    let target = aim(&mut w, &p, 837);
    let press = Some(Command::Attack);
    let use_item = Some(Command::Use);
    for (op, mode) in [(false, Mode::Creative), (true, Mode::Survival)] {
        a.mode = mode;
        if op {
            l.operator_action(&mut w, &mut a, target, false, use_item, &p);
        } else {
            l.act_from(&mut w, &mut a, target, false, use_item, Some(&p));
        }
        assert_eq!(at(&mut w, P), initial);
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(837)));
    }
    a.mode = Mode::Creative;
    l.operator_action(&mut w, &mut a, target, true, press, &p);
    assert_eq!(
        a.interaction.message(l.time),
        Some(Feedback::DebugStick(initial.state_id(), 0, false))
    );
    assert!(debug_notice(initial.state_id(), 0, false).contains("facing"));
    let first = a.pack.items.belt[0].unwrap();
    assert!(first.valid() && !first.grantable());
    l.operator_action(&mut w, &mut a, target, true, None, &p);
    assert_eq!(a.pack.items.belt[0], Some(first));
    l.operator_action(&mut w, &mut a, target, true, press, &p);
    let second = a.pack.items.belt[0].unwrap();
    assert_ne!(first, second);
    assert!(debug_notice(initial.state_id(), 1, false).contains("half"));
    assert_eq!(at(&mut w, P), initial);
    l.operator_action(&mut w, &mut a, target, false, None, &p);
    set(&mut w, P, Block::Log);
    l.operator_action(&mut w, &mut a, target, true, press, &p);
    let history = a.pack.items.belt[0].unwrap();
    assert_ne!(history, second);
    a = serde_json::from_str(&serde_json::to_string(&a).unwrap()).unwrap();
    assert!(!a.logic_access);
    assert_eq!(a.pack.items.belt[0], Some(history));
    set(&mut w, P, initial);
    let out = l.operator_action(&mut w, &mut a, target, false, use_item, &p);
    assert_eq!(out.changed, Some(P));
    let upper = at(&mut w, P);
    assert!(upper.is_upper_hatch());
    assert_eq!(a.pack.items.belt[0], Some(history));
    assert_eq!(
        a.interaction.message(l.time),
        Some(Feedback::DebugStick(upper.state_id(), 1, true))
    );
    p.sneaking = true;
    p.pitch = 0.2;
    let top = aim(&mut w, &p, 837);
    l.operator_action(&mut w, &mut a, top, true, press, &p);
    assert_eq!(
        a.interaction.message(l.time),
        Some(Feedback::DebugStick(upper.state_id(), 0, false))
    );
    let backwards = upper.property_edits(true)[0].next.unwrap();
    assert_eq!(
        l.operator_action(&mut w, &mut a, top, false, use_item, &p)
            .changed,
        Some(P)
    );
    assert_eq!(at(&mut w, P), backwards);
    assert_ne!(backwards, upper.property_edits(false)[0].next.unwrap());
}

#[test]
fn debug_stick_rechecks_reach_obstruction_support_and_occupancy() {
    let (mut w, mut l, mut a, mut p) = rig(837, Block::SnowLayer4);
    p.pitch = (-0.22_f32).atan2(2.);
    let target = aim(&mut w, &p, 837);
    let use_item = Some(Command::Use);
    set(&mut w, NEAR, Block::Stone);
    assert_eq!(
        l.operator_action(&mut w, &mut a, target, false, use_item, &p)
            .changed,
        None
    );
    set(&mut w, NEAR, Block::Air);
    let mut far = p;
    far.feet[2] += 12.;
    assert_eq!(
        l.operator_action(&mut w, &mut a, target, false, use_item, &far)
            .changed,
        None
    );
    set(&mut w, BELOW, Block::Air);
    assert_eq!(
        l.operator_action(&mut w, &mut a, target, false, use_item, &p)
            .changed,
        None
    );
    set(&mut w, BELOW, Block::Stone);
    l.growth_players.push([0.5, 116.375, 0.5]);
    assert_eq!(
        l.operator_action(&mut w, &mut a, target, false, use_item, &p)
            .changed,
        None
    );
    l.growth_players.clear();
    assert_eq!(at(&mut w, P), Block::SnowLayer4);
    assert_eq!(
        l.operator_action(&mut w, &mut a, target, false, use_item, &p)
            .changed,
        Some(P)
    );
    assert_eq!(at(&mut w, P), Block::SnowLayer5);
    set(&mut w, P, Block::Chest);
    assert_eq!(
        l.operator_action(&mut w, &mut a, target, false, use_item, &p)
            .changed,
        None
    );
    assert_eq!(at(&mut w, P), Block::Chest);
    assert_eq!(a.station, Station::Closed);
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(837)));
}

fn reload(w: &mut World, l: &mut Life, a: &mut Explorer) {
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    *w = World::from_bytes(&bytes).unwrap();
    *l = serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap();
    *a = serde_json::from_slice(&serde_json::to_vec(a).unwrap()).unwrap();
}

#[test]
fn debug_stick_rotation_moves_a_powered_lever_and_remembers_its_selection() {
    let (mut w, mut l, mut a, mut p) = rig(837, Block::LeverWallSouth);
    p.pitch = -0.05;
    let north = [0, 116, -1];
    let east = [1, 116, 0];
    set(&mut w, north, Block::Stone);
    set(&mut w, east, Block::Air);
    l.machines.edit(&mut w, P, [0., 0., -1.], [0, 0, -1]);
    assert!(l.machines.interact(&mut w, P, l.time));
    l.machines.tick(&mut w, l.time);
    assert_eq!(l.machines.adjacent(&mut w, [0, 116, -2]), 15);
    let target = aim(&mut w, &p, 837);
    for _ in 0..2 {
        l.operator_action(&mut w, &mut a, target, true, Some(Command::Attack), &p);
    }
    let apply = Some(Command::Use);
    assert_eq!(
        l.operator_action(&mut w, &mut a, target, false, apply, &p)
            .changed,
        None
    );
    assert_eq!(a.interaction.message(l.time), Some(Feedback::DebugBlocked));
    assert_eq!(at(&mut w, P), Block::OnLeverWallSouth);
    assert_eq!(l.machines.mounted_controls(&mut w, north), vec![P]);

    set(&mut w, east, Block::Stone);
    assert_eq!(
        l.operator_action(&mut w, &mut a, target, false, apply, &p)
            .changed,
        Some(P)
    );
    let rotated = Block::OnLeverWallWest;
    assert_eq!(
        a.interaction.message(l.time),
        Some(Feedback::DebugStick(rotated.state_id(), 1, true))
    );
    assert_eq!(
        debug_notice(rotated.state_id(), 1, true),
        "Set facing · west"
    );
    reload(&mut w, &mut l, &mut a);
    assert_eq!(at(&mut w, P), rotated);
    assert_eq!(
        a.pack.items.belt[0].unwrap().debug_selection(rotated),
        Some(1)
    );
    assert!(l.machines.mounted_controls(&mut w, north).is_empty());
    assert_eq!(l.machines.mounted_controls(&mut w, east), vec![P]);
    assert_eq!(l.machines.adjacent(&mut w, [0, 116, -2]), 0);
    assert_eq!(l.machines.adjacent(&mut w, [2, 116, 0]), 15);
}

#[test]
fn debug_stick_button_remount_preserves_the_original_release_after_reload() {
    for (item, delay) in [
        (Block::StoneButton, 20),
        (Block::PolishedBlackstoneButton, 20),
        (Block::OakButton, 30),
    ] {
        let wall = item.attached([0, 0, -1]).unwrap();
        let (mut w, mut l, mut a, mut p) = rig(837, wall);
        set(&mut w, [0, 116, -1], Block::Stone);
        set(&mut w, [0, 117, 0], Block::Stone);
        p.pitch = -0.05;
        let target = aim(&mut w, &p, 837);
        let apply = Some(Command::Use);
        a.pack.items.belt[0] = Stack::one(837).with_debug_selection(wall, 2);
        assert_eq!(
            l.operator_action(&mut w, &mut a, target, false, apply, &p)
                .changed,
            Some(P)
        );
        assert!(at(&mut w, P).control_powered());
        assert_eq!(l.machines.signal(P), 15);
        let deadline = l.time + delay;
        l.time += 7;
        a.pack.items.belt[0] = Stack::one(837).with_debug_selection(wall, 0);
        assert_eq!(
            l.operator_action(&mut w, &mut a, target, false, apply, &p)
                .changed,
            Some(P)
        );
        let ceiling = wall.attached([0, 1, 0]).unwrap();
        reload(&mut w, &mut l, &mut a);
        l.machines.tick(&mut w, deadline - 1);
        let pressed = at(&mut w, P);
        assert_eq!(pressed.mining_state(), ceiling);
        assert!(pressed.control_powered());
        assert_eq!(
            debug_notice(pressed.state_id(), 0, true),
            "Set face · ceiling"
        );
        l.machines.tick(&mut w, deadline);
        assert_eq!(at(&mut w, P), ceiling);
        assert_eq!(l.machines.signal(P), 0);
    }
}

#[test]
fn debug_stick_moss_needs_both_wall_cells_and_at_least_one_edge() {
    let north = Block::moss_fringe(4).unwrap();
    let (mut w, mut l, mut a, mut p) = rig(837, north);
    p.pitch = -0.05;
    set(&mut w, BELOW, Block::PaleMossCarpet);
    set(&mut w, [0, 114, 0], Block::Stone);
    set(&mut w, [0, 115, -1], Block::Stone);
    set(&mut w, [0, 116, -1], Block::Stone);
    let target = aim(&mut w, &p, 837);
    let apply = Some(Command::Use);
    for (lower, upper, valid) in [
        (false, true, false),
        (true, false, false),
        (true, true, true),
    ] {
        let wall = |present| if present { Block::Stone } else { Block::Air };
        set(&mut w, [1, 115, 0], wall(lower));
        set(&mut w, [1, 116, 0], wall(upper));
        assert_eq!(
            l.operator_action(&mut w, &mut a, target, false, apply, &p)
                .changed,
            valid.then_some(P)
        );
    }
    reload(&mut w, &mut l, &mut a);
    let fringe = at(&mut w, P);
    assert_eq!(fringe.moss_fringe_mask(), 6);
    assert_eq!(debug_notice(fringe.state_id(), 0, true), "Set east · low");
    assert_eq!(
        l.operator_action(&mut w, &mut a, target, false, apply, &p)
            .changed,
        Some(P)
    );
    a.pack.items.belt[0] = Stack::one(837).with_debug_selection(north, 1);
    assert_eq!(
        l.operator_action(&mut w, &mut a, target, false, apply, &p)
            .changed,
        None
    );
    assert_eq!(at(&mut w, P), north);
}

#[test]
fn debug_stick_replaces_exposed_cap_pores_with_skin() {
    for cap in [Block::BrownMushroomBlock, Block::RedMushroomBlock] {
        let (mut w, mut l, mut a, p) = rig(837, cap);
        let target = aim(&mut w, &p, 837);
        assert_eq!(
            debug_notice(cap.state_id(), 0, false),
            "Selected down · false"
        );
        let edited = l.operator_action(&mut w, &mut a, target, false, Some(Command::Use), &p);
        assert_eq!(edited.changed, Some(P));
        reload(&mut w, &mut l, &mut a);
        let fresh = at(&mut w, P);
        assert_eq!(fresh, cap.with_mushroom_pores(0));
        assert_eq!(debug_notice(fresh.state_id(), 0, true), "Set down · true");
    }
}

#[test]
fn command_cart_rechecks_placement_orders_and_loaded_power_every_four_ticks() {
    for bad in [
        "cart",
        "cart day now",
        "cart /give",
        "cart op",
        "cart day\ncart night",
        "cart night;",
    ] {
        assert!(Edit::parse(bad).is_none(), "{bad}");
    }
    let (mut w, mut l, mut a, mut p) = rig(836, Block::ActivatorRail);
    p.pitch = (-0.56_f32).atan2(2.);
    let target = aim(&mut w, &p, 836);
    let use_item = Some(Command::Use);
    let day = Edit::parse("cart day").unwrap();
    let idle = view(P);
    let players = [p.feet];
    l.act_from(&mut w, &mut a, target, false, use_item, Some(&p));
    assert_eq!(l.fleet.views().count(), 0);
    set(&mut w, NEAR, Block::Stone);
    l.operator_action(&mut w, &mut a, target, false, use_item, &p);
    assert_eq!(l.fleet.views().count(), 0);
    set(&mut w, NEAR, Block::Air);
    l.operator_action(&mut w, &mut a, target, false, use_item, &p);
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(836)));
    let cart = l.fleet.views().next().unwrap();
    assert_eq!(cart.kind, VehicleKind::CommandCart);
    assert_eq!(cart.kind.seat_count(), 0);
    assert_eq!(cart.kind.item(), 836);
    assert!(
        run(&mut l, &mut w, P, "cart inspect")
            .unwrap()
            .contains("Empty")
    );
    a.mode = Mode::Survival;
    assert!(l.edit_logic(&mut w, &a, &idle, &[], day).is_err());
    a.mode = Mode::Creative;
    set(&mut w, NEAR, Block::Stone);
    assert!(l.edit_logic(&mut w, &a, &idle, &[], day).is_err());
    set(&mut w, NEAR, Block::Air);
    l.edit_logic(&mut w, &a, &idle, &[], day).unwrap();
    l.set_world_time(6000);
    l.step_activators(&w, &players);
    assert_eq!(l.world_time(), 6000);
    set(&mut w, P, Block::ActiveActivatorRail);
    l.step_activators(&w, &[]);
    l.step_activators(&w, &[[0., 116., 256.]]);
    assert_eq!(l.world_time(), 6000);
    for _ in 0..2 {
        l.step_activators(&w, &players);
        assert_eq!(l.world_time(), 6000);
    }
    l.step_activators(&w, &players);
    assert_eq!(l.world_time(), 1000);
    assert_eq!(l.logic.cart_output(cart.id), 1);
    let inspect = Aim {
        feet: idle.feet,
        direction: idle.forward().to_array(),
        hit: None,
        ..target
    };
    l.operator_action(&mut w, &mut a, inspect, false, use_item, &idle);
    let Some(Feedback::CommandCart(status)) = a.interaction.message(l.time) else {
        panic!("missing controller receipt")
    };
    assert_eq!(
        status.to_string(),
        run(&mut l, &mut w, P, "cart inspect").unwrap()
    );
    assert!(
        run(&mut l, &mut w, P, "cart inspect")
            .unwrap()
            .contains("armed")
    );
    for _ in 0..3 {
        l.time += 1;
        l.step_activators(&w, &players);
    }
    assert_eq!(l.world_time(), 1003);
    l.time += 1;
    l.step_activators(&w, &players);
    assert_eq!(l.world_time(), 1000);
    set(&mut w, P, Block::DetectorRail);
    assert_eq!(l.fleet.detected_command(P, &w, &l.machines), Some(cart.id));
    set(&mut w, P, Block::ActiveActivatorRail);
    l = serde_json::from_str(&serde_json::to_string(&l).unwrap()).unwrap();
    assert!(
        run(&mut l, &mut w, P, "cart inspect")
            .unwrap()
            .contains("dormant")
    );
    l.set_world_time(6000);
    l.step_activators(&w, &players);
    assert_eq!(l.world_time(), 6000);
    run(&mut l, &mut w, P, "cart night").unwrap();
    for _ in 0..3 {
        l.step_activators(&w, &players);
    }
    assert_eq!(l.world_time(), 13000);
    run(&mut l, &mut w, P, "cart clear").unwrap();
    assert_eq!(l.logic.cart_output(cart.id), 0);
    for _ in 0..4 {
        l.time += 1;
        l.step_activators(&w, &players);
    }
    assert_eq!(l.world_time(), 13004);
    run(&mut l, &mut w, P, "cart day").unwrap();
    a.pack.items.belt[0] = None;
    let attack = Aim {
        feet: idle.feet,
        direction: idle.forward().to_array(),
        hit: None,
        ..target
    };
    l.operator_action(&mut w, &mut a, attack, false, Some(Command::Attack), &idle);
    assert_eq!(l.fleet.views().count(), 0);
    assert!(l.logic.carts.is_empty());
}

#[test]
fn main_stick_takes_back_the_light_ray_and_its_notice_after_an_offhand_use() {
    let (mut w, mut l, mut a, mut p) = rig(837, Block::Trapdoor);
    p.pitch = (-0.53_f32).atan2(2.);
    a.gear.offhand = Some(Stack::one(1));
    a.interaction.hand = crate::life::Hand::Off;
    let selected = a.targeting_stack(0);
    assert_eq!(selected, Some(Stack::one(837)));
    let target = aim(&mut w, &p, selected.unwrap().id);
    l.operator_action(&mut w, &mut a, target, true, Some(Command::Attack), &p);
    assert_eq!(a.interaction.hand, crate::life::Hand::Main);
    assert!(matches!(
        a.interaction.message(l.time),
        Some(Feedback::DebugStick(_, 0, false))
    ));
    let stick = a.pack.items.belt[0].unwrap();
    assert_ne!(stick.meta, 0);
    assert_eq!(stick.public_cargo(), Stack::one(837));
    assert_eq!(a.gear.offhand, Some(Stack::one(1)));
    let original = at(&mut w, P);
    l.operator_action(&mut w, &mut a, target, false, Some(Command::RepeatUse), &p);
    assert_eq!(at(&mut w, P), original);
}
