use super::*;
use rustcraft_voxel::{player::Player, vehicles::VehicleKind};

const RAIL: Cell = [8, 116, 8];
const BACK: Cell = [8, 116, 7];

fn setup(kind: VehicleKind, background: Block) -> (World, Life, u64, Player) {
    let mut w = World::with_generator(11, Generator::End);
    let mut l = Life::default();
    w.set(8, 114, 11, Block::Stone);
    w.set(8, 115, 8, Block::Stone);
    w.set(8, 116, 8, Block::Rail);
    w.set(8, 115, 7, Block::Stone);
    w.set(8, 116, 7, background);
    let id = l.fleet.launch(&mut w, kind, RAIL, [0., 0., -1.]).unwrap();
    let mut p = Player::new(11);
    p.feet = [8.5, 115., 11.5];
    p.yaw = 0.;
    p.pitch = 0.;
    (w, l, id, p)
}

fn press(
    w: &mut World,
    l: &mut Life,
    a: &mut Explorer,
    p: &Player,
    cmd: Command,
    cell: Option<Cell>,
) -> Outcome {
    let hit = a
        .aiming_player(p)
        .target(w)
        .map(|hit| (hit.cell.to_array(), hit.previous.to_array()));
    assert_eq!(hit.map(|h| h.0), cell);
    let aim = Aim {
        feet: p.feet,
        direction: p.forward().to_array(),
        hit,
        slot: p.slot,
        can_place: true,
    };
    l.act_from(w, a, aim, false, Some(cmd), Some(p))
}

fn spills(l: &Life, cell: Cell) -> Vec<(Cell, u16, u64, u8)> {
    let mut copy = reload(l);
    copy.machines.reconcile_storage(cell, Block::Air);
    copy.machines.take_spills()
}

#[test]
fn chest_cart_receives_the_press_in_front_of_a_device() {
    for mode in [Mode::Survival, Mode::Creative] {
        for device in [
            Block::Dispenser,
            Block::Jukebox,
            Block::Chest,
            Block::EnchantingTable,
            Block::Furnace,
            Block::CraftingTable,
        ] {
            let (mut w, mut l, id, mut p) = setup(VehicleKind::ChestCart, device);
            p.sneaking = mode == Mode::Creative;
            let mut a = Explorer {
                owner: 1,
                mode,
                ..Default::default()
            };
            a.pack.items.belt[0] = Some(Stack {
                count: 2,
                ..Stack::one(264)
            });
            for cmd in [Command::Use, Command::RepeatUse] {
                press(&mut w, &mut l, &mut a, &p, cmd, Some(BACK));
            }
            assert_eq!(l.open_chest(&a), Some(OpenChest::Vehicle(id)));
            let hand = a.pack.items.belt[0].unwrap().count;
            assert_eq!(hand, 2);
            assert_eq!(l.viewer_storage(&a), Some(vec![None; 27]));
            press(
                &mut w,
                &mut l,
                &mut a,
                &p,
                Command::MoveStack(Slot::Belt(0), Slot::Chest(26)),
                Some(BACK),
            );
            assert_eq!(a.pack.items.belt[0], None);
            let mut b = Explorer {
                owner: 2,
                ..Default::default()
            };
            l = reload(&l);
            press(&mut w, &mut l, &mut b, &p, Command::Use, Some(BACK));
            assert_eq!(b.pack.items.belt[0], None);
            l.time += 10;
            assert_eq!(l.open_chest(&b), Some(OpenChest::Vehicle(id)));
            let cargo = l.viewer_storage(&b).unwrap()[26].map(|s| (s.id, s.meta, s.count));
            assert_eq!(cargo, Some((264, 0, 2)));
            assert_eq!(l.viewer_storage(&b), l.viewer_storage(&a));
            press(
                &mut w,
                &mut l,
                &mut b,
                &p,
                Command::MoveStack(Slot::Chest(26), Slot::Belt(0)),
                Some(BACK),
            );
            assert_eq!(
                b.pack.items.belt[0],
                Some(Stack {
                    count: 2,
                    ..Stack::one(264)
                })
            );
            assert_eq!(l.viewer_storage(&a), Some(vec![None; 27]));
            l.close(&mut b, p.feet);
            assert_eq!(l.open_chest(&b), None);
            assert_eq!(l.fleet.unload(id), None);
            let background = spills(&l, BACK);
            assert!(background.is_empty());
            record(
                "cart_focus",
                format!("{mode:?}/{}", device.launch_id()),
                json!({"hand":hand,"stored":cargo,"receiver":b.pack.items.belt[0],"spills":background}),
            );
        }
    }
}

fn check_ink_deposit(mode: Mode) {
    for (meta, accepted) in [(0, true), (1, false)] {
        let (mut w, mut l, id, p) = setup(VehicleKind::ChestCart, Block::CraftingTable);
        let mut a = Explorer {
            owner: 1,
            mode,
            ..Default::default()
        };
        let held = Stack {
            meta,
            ..Stack::one(601)
        };
        a.pack.items.belt[0] = Some(held);
        press(&mut w, &mut l, &mut a, &p, Command::Use, Some(BACK));
        assert_eq!(a.station, Station::ChestCart(id));
        assert_eq!(a.pack.items.belt[0], Some(held));
        press(
            &mut w,
            &mut l,
            &mut a,
            &p,
            Command::QuickMove(Slot::Belt(0)),
            Some(BACK),
        );
        assert_eq!(a.pack.items.belt[0], (!accepted).then_some(held));
        let mut restored = reload(&l);
        assert_eq!(restored.fleet.unload(id), accepted.then_some((601, 0, 1)));
        assert_eq!(restored.fleet.unload(id), None);
    }
}

#[test]
fn survival_cart_refuses_invalid_ink_without_opening_the_table() {
    check_ink_deposit(Mode::Survival);
}

#[test]
fn creative_cart_refuses_invalid_ink_without_opening_the_table() {
    check_ink_deposit(Mode::Creative);
}

#[test]
fn a_malformed_hand_cannot_board_or_activate_the_block_behind_a_cart() {
    for mode in [Mode::Survival, Mode::Creative] {
        let (mut w, mut life, _, player) = setup(VehicleKind::Cart, Block::CraftingTable);
        let mut actor = Explorer {
            owner: 9,
            mode,
            ..Default::default()
        };
        let bad = Stack {
            meta: 16,
            ..Stack::one(35)
        };
        actor.pack.items.belt[0] = Some(bad);
        for cmd in [Command::Use, Command::RepeatUse] {
            press(&mut w, &mut life, &mut actor, &player, cmd, Some(BACK));
            assert!(actor.mount.is_none() && actor.placing.is_none());
            assert_eq!(actor.station, Station::Closed);
            assert_eq!(actor.pack.items.belt[0], Some(bad));
        }
    }
}

#[test]
fn invalid_top_stack_stays_in_the_cart_and_blocks_the_table_behind_it() {
    let (mut w, mut l, id, p) = setup(VehicleKind::ChestCart, Block::CraftingTable);
    let mut a = Explorer::default();
    assert!(l.fleet.store(id, 264, 0, 64));
    // The fleet stores raw identities. A barrel with metadata is invalid.
    assert!(l.fleet.store(id, 4250, 1, 64));
    press(&mut w, &mut l, &mut a, &p, Command::Use, Some(BACK));
    assert_eq!(a.station, Station::Closed);
    assert_eq!(l.open_chest(&a), None);
    assert_eq!(a.pack.items, crate::Inventory::default());
    assert_eq!(l.fleet.unload(id), Some((4250, 1, 1)));
    assert_eq!(l.fleet.unload(id), Some((264, 0, 1)));
}

#[test]
fn foreground_blocks_and_five_unit_reach_still_limit_the_ray() {
    let (mut w, mut l, id, mut p) = setup(VehicleKind::ChestCart, Block::Air);
    let mut a = Explorer::default();
    a.pack.items.belt[0] = Some(Stack {
        count: 3,
        ..Stack::one(264)
    });
    w.set(8, 116, 10, Block::Stone);
    press(&mut w, &mut l, &mut a, &p, Command::Use, Some([8, 116, 10]));
    assert_eq!(l.fleet.unload(id), None);
    assert_eq!(a.pack.items.belt[0].unwrap().count, 3);
    w.set(8, 116, 10, Block::Dispenser);
    press(&mut w, &mut l, &mut a, &p, Command::Use, Some([8, 116, 10]));
    assert_eq!(spills(&l, [8, 116, 10]), vec![([8, 116, 10], 264, 0, 1)]);
    assert_eq!(l.fleet.unload(id), None);
    w.set(8, 116, 10, Block::Air);
    for (z, expected) in [(14.0, None), (13.99, Some(OpenChest::Vehicle(id)))] {
        p.feet[2] = z;
        press(&mut w, &mut l, &mut a, &p, Command::Use, None);
        assert_eq!(l.open_chest(&a), expected);
    }
    assert_eq!(a.pack.items.belt[0].unwrap().count, 2);
}

#[test]
fn a_full_cart_never_redirects_the_second_players_deposit() {
    for mode in [Mode::Survival, Mode::Creative] {
        let (mut w, mut l, id, p) = setup(VehicleKind::ChestCart, Block::Dispenser);
        for _ in 0..26 {
            assert!(l.fleet.store(id, 257, 0, 1));
        }
        for (owner, item) in [(1, 264), (2, 334)] {
            let mut a = Explorer {
                owner,
                mode,
                ..Default::default()
            };
            a.pack.items.belt[0] = Some(Stack::one(item));
            press(&mut w, &mut l, &mut a, &p, Command::Use, Some(BACK));
            press(
                &mut w,
                &mut l,
                &mut a,
                &p,
                Command::QuickMove(Slot::Belt(0)),
                Some(BACK),
            );
            assert_eq!(
                a.pack.items.belt[0],
                (owner == 2).then_some(Stack::one(item))
            );
            l = reload(&l);
        }
        assert_eq!(l.fleet.unload(id), Some((264, 0, 1)));
        assert_eq!(l.fleet.unload(id), Some((257, 0, 1)));
        assert!(spills(&l, BACK).is_empty());
    }
}

#[test]
fn board_then_use_a_device_and_dismount_without_losing_the_cargo() {
    let (mut w, mut l, _, p) = setup(VehicleKind::Cart, Block::Dispenser);
    let mut a = Explorer {
        owner: 1,
        ..Default::default()
    };
    let mut b = Explorer {
        owner: 2,
        ..Default::default()
    };
    w.set(9, 115, 8, Block::Stone);
    let mut rider = p;
    a.pack.items.belt[0] = Some(Stack::one(264));
    let board = press(&mut w, &mut l, &mut a, &p, Command::Use, Some(BACK));
    rider.relocate(board.teleport.unwrap());
    let at = l.fleet.views().next().unwrap().at;
    assert_eq!(rider.feet, [at[0], at[1] + 0.45, at[2]]);
    assert!((a.aiming_player(&rider).eye().y - at[1] - 1.285).abs() < 0.0001);
    b.pack.items.belt[0] = Some(Stack::one(264));
    press(&mut w, &mut l, &mut b, &p, Command::Use, Some(BACK));
    assert_eq!(b.pack.items.belt[0], Some(Stack::one(264)));
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(264)));
    assert!(a.mount.is_some());
    assert!(b.mount.is_none());
    assert!(spills(&l, BACK).is_empty());

    rider.pitch = -0.8;
    let ticket = a.craft_ticket().unwrap();
    for cmd in [
        Command::Use,
        Command::RepeatUse,
        Command::Inventory,
        Command::Close,
    ] {
        let out = press(&mut w, &mut l, &mut a, &rider, cmd, Some(BACK));
        assert_eq!(out.teleport, Some(rider.feet));
        assert_eq!(a.craft_ticket(), Some(ticket));
        assert_eq!(a.pack.items.belt[0], None);
        assert_eq!(spills(&l, BACK), vec![(BACK, 264, 0, 1)]);
    }
    let out = press(
        &mut w,
        &mut l,
        &mut a,
        &rider,
        Command::Dismount,
        Some(BACK),
    );
    assert_eq!(out.teleport, Some([9.5, 116., 8.5]));
    assert!(a.mount.is_none());
    press(&mut w, &mut l, &mut b, &p, Command::Use, Some(BACK));
    assert!(b.mount.is_some());
    assert_eq!(spills(&l, BACK), vec![(BACK, 264, 0, 1)]);
}

#[test]
fn looking_down_cannot_break_the_seat_or_exit_into_a_drop() {
    let (mut w, mut l, id, mut p) = setup(VehicleKind::Cart, Block::Air);
    let mut a = Explorer::default();
    w.set(8, 115, 7, Block::Air);
    let board = press(&mut w, &mut l, &mut a, &p, Command::Use, None);
    p.relocate(board.teleport.unwrap());
    let ticket = a.craft_ticket().unwrap();
    p.pitch = -1.5;
    let eye = a.aiming_player(&p).eye().to_array();
    let direction = p.forward().to_array();
    assert_eq!(l.fleet.target(eye, direction, 5.).unwrap().id, id);
    for cmd in [Command::Attack, Command::Use, Command::Dismount] {
        let out = press(&mut w, &mut l, &mut a, &p, cmd, Some(RAIL));
        assert_eq!(out.teleport, Some(p.feet));
        assert_eq!(a.craft_ticket(), Some(ticket));
        assert_eq!(l.fleet.rider_kind(ticket), Some(VehicleKind::Cart));
    }
    w.set(9, 115, 8, Block::Stone);
    let out = press(&mut w, &mut l, &mut a, &p, Command::Dismount, Some(RAIL));
    assert_eq!(out.teleport, Some([9.5, 116., 8.5]));
    assert!(a.mount.is_none());
}

#[test]
fn a_furnace_cart_rejects_nonfuel_without_loading_the_block_beyond_it() {
    let (mut w, mut l, _, p) = setup(VehicleKind::FurnaceCart, Block::Dispenser);
    let mut a = Explorer::default();
    for item in [264, 4096, 263] {
        a.pack.items.belt[0] = Some(Stack::one(item));
        press(&mut w, &mut l, &mut a, &p, Command::Use, Some(BACK));
        assert_eq!(
            a.pack.items.belt[0],
            (item != 263).then_some(Stack::one(item))
        );
        assert!(spills(&l, BACK).is_empty());
    }
}

#[test]
fn opening_a_cart_neither_deposits_nor_consumes_food() {
    let front = [8, 116, 10];
    for item in [366, 335, 373, 295, 361, 362, 296, 124] {
        for direct in [false, true] {
            if direct && !matches!(item, 366 | 335 | 373) {
                continue;
            }
            for foreground in [false, true] {
                let (mut w, mut l, id, p) = setup(VehicleKind::ChestCart, Block::Air);
                if foreground {
                    w.set(front[0], front[1], front[2], Block::Dispenser);
                }
                let cell = foreground.then_some(front);
                let mut a = Explorer::default();
                a.vitals.food = 0;
                a.vitals.saturation = 0.;
                a.pack.items.belt[0] = Some(Stack::one(item));
                // A cart can intercept the press even with no selected block.
                assert_eq!(l.feeding_target(&mut w, &p, cell, item), None);
                let target = crate::placement::target(&mut w, &p, a.pack.items.belt[0]);
                assert_eq!(target.map(|t| t.hit.0), cell);
                let action = if direct { Command::Eat } else { Command::Use };
                press(&mut w, &mut l, &mut a, &p, action, cell);
                for tick in 1..=32 {
                    l.time += 1;
                    let aim = Aim {
                        feet: p.feet,
                        direction: p.forward().to_array(),
                        slot: 0,
                        hit: target.map(|t| t.hit),
                        can_place: true,
                    };
                    l.act_from(
                        &mut w,
                        &mut a,
                        aim,
                        false,
                        (tick == 32).then_some(Command::EndMeal),
                        Some(&p),
                    );
                }
                let mut saved = reload(&l);
                let held = a.pack.items.belt[0];
                let cart = saved.fleet.unload(id);
                assert!(saved.fleet.unload(id).is_none());
                let dispenser = spills(&saved, front);
                let uses = a.journal.used.get(&item).copied().unwrap_or_default();
                assert_eq!(cart, None);
                if !direct && foreground {
                    assert_eq!(dispenser, [(front, item, 0, 1)]);
                } else {
                    assert!(dispenser.is_empty());
                }
                let container = match (direct, item) {
                    (false, _) if !foreground => Some(Stack::one(item)),
                    (true, 335) => Some(Stack::one(325)),
                    (true, 373) => Some(Stack::one(374)),
                    _ => None,
                };
                assert_eq!(held, container);
                assert_eq!(a.vitals.food, if direct && item == 366 { 6 } else { 0 });
                assert_eq!(uses, if direct { 1 } else { 0 });
                let action = if direct { "direct" } else { "use" };
                let receiver = if foreground { "device" } else { "cart" };
                record(
                    "cart_meal",
                    format!("{receiver}/{action}/{item}"),
                    json!({"cart":cart,"dispenser":dispenser,"held":held,"food":a.vitals.food,"uses":uses}),
                );
            }
        }
    }
}

#[test]
fn rowing_blocks_use_only_for_the_active_driver() {
    let mut w = World::with_generator(61, Generator::End);
    for x in -2..=2 {
        for z in -2..=2 {
            w.set(x, 115, z, Block::Water);
        }
    }
    let mut l = Life::default();
    let id = l
        .fleet
        .launch(&mut w, VehicleKind::Boat, [0, 115, 0], [0., 0., -1.])
        .unwrap();
    let mut p = Player::new(61);
    p.yaw = 0.;
    p.pitch = 0.;
    let mut board = |owner| {
        let (ticket, feet) = l.fleet.board_boat(&mut w, id, 0).unwrap();
        let mut a = Explorer {
            owner,
            mount: Some(Ride::Craft(ticket)),
            ..Default::default()
        };
        a.pack.items.belt[0] = Some(Stack::one(332));
        let mut passenger = p;
        passenger.relocate(feet);
        (a, passenger)
    };
    let (mut a, front) = board(1);
    let (mut b, rear) = board(2);
    l.control_carts(&mut a, &front, [0., 1.]);
    l.control_carts(&mut b, &rear, [0., -1.]);
    l.time = 1;
    l.fleet
        .tick(&mut w, &mut l.machines, &[front.feet, rear.feet], l.time);
    let z = l.fleet.views().next().unwrap().at[2];
    assert!(z < 0.5);
    let hull = l.fleet.views().next().unwrap();
    let view = l
        .view_candidates(front.feet)
        .find(|e| matches!(e.body, Body::Vehicle(..)))
        .unwrap();
    assert!(view.rowing_at(hull.seat(0).unwrap()));
    assert!(!view.rowing_at(hull.seat(1).unwrap()));
    let seat = press(&mut w, &mut l, &mut a, &front, Command::Use, None)
        .teleport
        .unwrap();
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(332)));
    press(&mut w, &mut l, &mut b, &rear, Command::Use, None);
    assert_eq!(b.pack.items.belt[0], None);
    p.relocate(seat);
    l.control_carts(&mut a, &p, [0.; 2]);
    l.time += 1;
    l.fleet
        .tick(&mut w, &mut l.machines, &[p.feet, rear.feet], l.time);
    assert!(l.fleet.views().next().unwrap().at[2] < z);
    press(&mut w, &mut l, &mut a, &p, Command::Use, None);
    assert_eq!(a.pack.items.belt[0], None);
    assert!(a.mount.is_some() && b.mount.is_some());
}

#[test]
fn first_paddle_drops_a_draw_and_a_guard_but_the_rear_can_still_fire() {
    for item in [261, 700] {
        for (rear, axes) in [
            (false, [0., 1.]),
            (false, [1., 0.]),
            (false, [0.; 2]),
            (true, [0., 1.]),
        ] {
            let mut w = World::with_generator(61, Generator::End);
            for x in -2..=2 {
                for z in -2..=2 {
                    w.set(x, 115, z, Block::Water);
                }
            }
            let mut l = Life::default();
            let id = l
                .fleet
                .launch(&mut w, VehicleKind::Boat, [0, 115, 0], [0., 0., -1.])
                .unwrap();
            let mut p = Player::new(61);
            p.yaw = 0.;
            p.pitch = 0.;
            let (driver, pos) = l.fleet.board_boat(&mut w, id, 0).unwrap();
            let (ticket, feet) = if rear {
                l.fleet.board_boat(&mut w, id, 0).unwrap()
            } else {
                (driver, pos)
            };
            p.relocate(feet);
            let mut a = Explorer {
                owner: 1,
                mount: Some(Ride::Craft(ticket)),
                ..Default::default()
            };
            a.pack.items.belt[0] = Some(Stack::one(item));
            a.pack.items.belt[1] = Some(Stack::one(262));
            press(&mut w, &mut l, &mut a, &p, Command::Use, None);
            l.time += 21;
            l.tick_actor(&mut w, &mut a, feet, false);
            assert!(a.weapon_pose.is_some());
            if rear {
                l.fleet.control_boat(driver, axes, l.time);
            }
            l.control_carts(&mut a, &p, axes);
            let free = rear || axes == [0.; 2];
            assert_eq!(a.weapon_pose.is_some(), free);
            if item == 700 {
                assert_eq!(a.guard_hit(l.time, [0., 0., 1.], 2), free);
            }
            press(&mut w, &mut l, &mut a, &p, Command::ReleaseWeapon, None);
            let shot = item == 261 && free;
            assert_eq!(a.pack.items.belt[1].is_none(), shot);
            assert_eq!(l.entities.len(), usize::from(shot));
        }
    }
}

#[test]
fn a_second_vehicle_in_hand_does_not_claim_a_mounted_workstation_press() {
    let (mut w, mut l, _, mut p) = setup(VehicleKind::Cart, Block::CraftingTable);
    let mut a = Explorer::default();
    let board = press(&mut w, &mut l, &mut a, &p, Command::Use, Some(BACK));
    p.relocate(board.teleport.unwrap());
    p.pitch = -0.8;
    for held in [Some(Stack::one(328)), Some(Stack::one(333)), None] {
        a.pack.items.belt[0] = held;
        press(&mut w, &mut l, &mut a, &p, Command::Use, Some(BACK));
        assert_eq!(a.station, Station::Table(BACK));
        assert_eq!(a.pack.items.belt[0], held);
        assert_eq!(l.fleet.views().count(), 1);
        assert!(a.mount.is_some());
        press(&mut w, &mut l, &mut a, &p, Command::Close, Some(BACK));
    }
}

#[test]
fn rail_credit_needs_a_live_cart_and_one_kilometre_of_horizontal_displacement() {
    use crate::progress::Goal;
    let (mut world, mut life, id, player) = setup(VehicleKind::Cart, Block::CraftingTable);
    let mut actor = Explorer {
        rail_origin: Some([-2000., 10., 0.]),
        ..Default::default()
    };
    press(
        &mut world,
        &mut life,
        &mut actor,
        &player,
        Command::Use,
        Some(BACK),
    );
    let Some(Ride::Craft(ticket)) = actor.mount else {
        panic!("missing cart")
    };
    let seat = life.fleet.rider_position(ticket).unwrap();
    assert_eq!(actor.rail_origin, Some(seat));
    // The player position can be a frame behind the actual seat.
    life.record_progress(&mut actor, [1100., 10., 0.]);
    assert!(!actor.journal.has(Goal::Rail));
    actor.rail_origin = Some([seat[0] - 600., seat[1] - 50., seat[2] - 799.9]);
    life.record_progress(&mut actor, seat);
    assert!(!actor.journal.has(Goal::Rail));
    life.fleet.dismount(ticket);
    life.record_progress(&mut actor, [1100., 10., 0.]);
    assert!(!actor.journal.has(Goal::Rail));
    assert_eq!(actor.rail_origin, None);
    let next = life.fleet.board(id, life.time).unwrap();
    actor.mount = Some(Ride::Craft(next));
    actor.rail_origin = Some([seat[0] - 600., seat[1], seat[2] - 800.]);
    let mut actor: Explorer = serde_json::from_slice(&serde_json::to_vec(&actor).unwrap()).unwrap();
    life.record_progress(&mut actor, seat);
    assert!(actor.journal.has(Goal::Rail));
}

#[test]
fn restored_cart_uses_the_seat_beneath_a_tunnel_until_the_ticket_expires() {
    let (mut world, mut life, id, mut player) = setup(VehicleKind::Cart, Block::Air);
    let ticket = life.fleet.board(id, life.time).unwrap();
    let seat = life.fleet.rider_position(ticket).unwrap();
    let mut actor = Explorer {
        mount: Some(Ride::Craft(ticket)),
        ..Default::default()
    };
    world.set(8, 118, 8, Block::Stone);
    world.set(9, 115, 8, Block::Stone);
    assert!(life.recover_rider(&mut world, &mut player, &mut actor));
    assert_eq!(player.feet, seat);
    assert_eq!(actor.craft_ticket(), Some(ticket));
    assert!(!life.recover_rider(&mut world, &mut player, &mut actor));
    assert_eq!(player.feet, seat);
    life.fleet.dismount(ticket);
    assert!(life.recover_rider(&mut world, &mut player, &mut actor));
    assert!(actor.mount.is_none());
    assert_ne!(player.feet, seat);
    assert!(!life.recover_rider(&mut world, &mut player, &mut actor));
    assert_eq!(world.get(8, 118, 8), Block::Stone);
}

#[test]
fn opening_chest_minecart_preserves_the_hand_and_exposes_all_slots() {
    let (mut w, mut l, id, p) = setup(VehicleKind::ChestCart, Block::Dispenser);
    let mut a = Explorer::default();
    a.pack.items.belt[0] = Some(Stack::one(264));
    press(&mut w, &mut l, &mut a, &p, Command::Use, Some(BACK));
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(264)));
    assert_eq!(l.open_chest(&a), Some(OpenChest::Vehicle(id)));
    assert_eq!(l.viewer_storage(&a), Some(vec![None; 27]));
}

#[test]
fn legacy_chest_cart_stacks_keep_their_order_and_new_empty_slots_on_reload() {
    let (_, l, id, _) = setup(VehicleKind::ChestCart, Block::Air);
    let mut fleet = serde_json::to_value(&l.fleet).unwrap();
    fleet["crafts"][0]["cargo"] = json!([[264, 0, 12], [334, 0, 23]]);
    let mut restored: rustcraft_voxel::vehicles::Fleet =
        serde_json::from_value(fleet.clone()).unwrap();
    assert_eq!(
        &restored.vehicle_chest_slots(id).unwrap()[..3],
        &[(264, 0, 12), (334, 0, 23), (0, 0, 0)]
    );
    *restored.window_slot(id, 26).unwrap() = (4, 0, 64);
    *restored.window_slot(id, 0).unwrap() = (0, 0, 0);
    let mut restored: rustcraft_voxel::vehicles::Fleet =
        serde_json::from_slice(&serde_json::to_vec(&restored).unwrap()).unwrap();
    let slots = restored.vehicle_chest_slots(id).unwrap();
    assert_eq!(slots[0], (0, 0, 0));
    assert_eq!(slots[1], (334, 0, 23));
    assert_eq!(slots[26], (4, 0, 64));
    assert_eq!(
        restored.break_vehicle(id),
        vec![(334, 0, 23), (4, 0, 64), (342, 0, 1)]
    );
    fleet["crafts"][0]["cargo"] = json!(vec![(4, 0, 1); 28]);
    assert!(serde_json::from_value::<rustcraft_voxel::vehicles::Fleet>(fleet).is_err());
}

#[test]
fn tnt_cart_keeps_the_exact_fuse_without_a_rider_or_a_second_drop() {
    let (mut w, mut l, id, p) = setup(VehicleKind::TntCart, Block::CraftingTable);
    let mut a = Explorer::default();
    press(&mut w, &mut l, &mut a, &p, Command::Use, Some(BACK));
    assert_eq!(a.station, Station::Closed);
    assert!(a.mount.is_none());
    w.set(8, 116, 8, Block::activator(false, None, true, false));
    for t in 0..80 {
        assert!(l.fleet.tick_explosives(&w, &[p.feet], t).is_empty());
        let visible = l.visible(p.feet);
        let e = visible
            .iter()
            .find(|e| matches!(e.body, Body::Vehicle(VehicleKind::TntCart, _)))
            .unwrap();
        assert_ne!(e.ride().flashes(), 0);
        assert_eq!(e.ride().seats.count(), 0);
        if t == 37 {
            l = reload(&l);
            w.set(8, 116, 8, Block::Rail);
        }
    }
    l.time = 80;
    l.step_machines(&mut w, &[p.feet]);
    assert_eq!(l.blasts().len(), 1);
    assert!(l.fleet.break_vehicle(id).is_empty());
    assert!(
        l.entities
            .iter()
            .all(|e| !matches!(e.body, Body::Drop(Stack { id: 407, .. })))
    );
}

#[test]
fn cart_attacks_respect_durability_and_release_the_right_drops() {
    use crate::progress::Mode;
    for kind in [
        VehicleKind::Cart,
        VehicleKind::ChestCart,
        VehicleKind::HopperCart { enabled: true },
        VehicleKind::FurnaceCart,
        VehicleKind::TntCart,
    ] {
        for mode in [Mode::Survival, Mode::Creative] {
            let (mut w, mut life, id, p) = setup(kind, Block::CraftingTable);
            let mut actor = Explorer {
                mode,
                ..Default::default()
            };
            let mut wanted = vec![];
            if kind.has_storage() {
                assert!(life.fleet.store(id, 263, 0, 64));
                wanted.push(263);
            }
            if mode == Mode::Survival {
                for _ in 0..4 {
                    press(
                        &mut w,
                        &mut life,
                        &mut actor,
                        &p,
                        Command::Attack,
                        Some(BACK),
                    );
                    assert_eq!(life.fleet.views().count(), 1, "{kind:?}");
                }
                wanted.push(kind.item());
            }
            press(
                &mut w,
                &mut life,
                &mut actor,
                &p,
                Command::Attack,
                Some(BACK),
            );
            assert_eq!(life.fleet.views().count(), 0, "{kind:?} {mode:?}");
            let mut drops = life
                .entities
                .iter()
                .filter_map(|e| match e.body {
                    Body::Drop(s) => {
                        assert_eq!(s.count, 1);
                        Some(s.id)
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            drops.sort_unstable();
            assert_eq!(drops, wanted, "{kind:?} {mode:?}");
        }
    }
}

#[test]
fn one_cart_blast_breaks_nearby_freight_and_releases_its_contents_once() {
    let (mut w, mut life, cart, _) = setup(VehicleKind::ChestCart, Block::Air);
    assert!(life.fleet.store(cart, 263, 0, 64));
    w.set(9, 115, 8, Block::Stone);
    w.set(9, 116, 8, Block::Rail);
    let tnt = life
        .fleet
        .launch(&mut w, VehicleKind::TntCart, [9, 116, 8], [1., 0., 0.])
        .unwrap();
    let burst = life
        .fleet
        .ignite_cart(tnt, &w, life.time, Some(2.))
        .unwrap();
    let blast = life.machines.detonate_cart(&mut w, burst, life.time);
    life.apply_blast(&mut w, blast);
    assert_eq!(life.fleet.views().count(), 0);
    for id in [263, 342, 407] {
        let amount = life
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(s) if s.id == id => Some(u32::from(s.count)),
                _ => None,
            })
            .sum::<u32>();
        assert_eq!(amount, u32::from(id != 407), "{id}");
    }
}

fn boat_meal(rear: bool) -> (World, Life, Explorer, u64, Aim) {
    let mut w = World::with_generator(61, Generator::End);
    for x in -2..=2 {
        for z in -2..=2 {
            w.set(x, 115, z, Block::Water);
        }
    }
    let mut l = Life::default();
    let id = l
        .fleet
        .launch(&mut w, VehicleKind::Boat, [0, 115, 0], [0., 0., -1.])
        .unwrap();
    let (driver, pos) = l.fleet.board_boat(&mut w, id, 0).unwrap();
    let (ticket, feet) = if rear {
        l.fleet.board_boat(&mut w, id, 0).unwrap()
    } else {
        (driver, pos)
    };
    let a = Explorer {
        mount: Some(Ride::Craft(ticket)),
        ..Explorer::default()
    };
    (w, l, a, driver, Aim { feet, ..AIM })
}

#[test]
fn rowing_cannot_start_a_held_chorus_fruit_after_cooldown() {
    let (mut w, mut l, mut a, driver, aim) = boat_meal(false);
    a.pack.items.belt[0] = Some(Stack::one(650));
    assert!(a.fruit_cooldown.start());
    l.act(&mut w, &mut a, aim, false, Some(Command::Eat));
    assert!(a.holding_meal());
    assert!(!a.interaction.eating());
    for _ in 0..20 {
        l.fleet.control_boat(driver, [0., 1.], l.time);
        l.time += 1;
        a.fruit_cooldown.tick();
        l.act(&mut w, &mut a, aim, false, None);
    }
    assert!(a.fruit_cooldown.ready());
    assert!(!a.holding_meal());
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(650)));
}

#[test]
fn rowing_allows_the_current_bite_but_only_free_hands_start_the_next() {
    for (rear, axes) in [
        (false, [0., 1.]),
        (false, [1., 0.]),
        (false, [0.; 2]),
        (true, [0., 1.]),
    ] {
        let (mut w, mut l, mut a, driver, aim) = boat_meal(rear);
        a.pack.items.belt[0] = Some(Stack {
            count: 2,
            ..Stack::one(322)
        });
        l.act(&mut w, &mut a, aim, false, Some(Command::Eat));
        assert!(a.interaction.eating());
        // The actor was already using the apple before the first paddle.
        l.time = meal_ticks(322) - 1;
        l.fleet.control_boat(driver, axes, l.time);
        l.act(&mut w, &mut a, aim, false, None);
        assert!(a.interaction.eating());
        l.time += 1;
        l.fleet.control_boat(driver, axes, l.time);
        l.act(&mut w, &mut a, aim, false, None);
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(322)));
        assert_eq!(a.journal.used[&322], 1);
        let free = rear || axes == [0.; 2];
        assert_eq!(a.holding_meal(), free);
        l.time += meal_ticks(322);
        l.fleet.control_boat(driver, axes, l.time);
        l.act(&mut w, &mut a, aim, false, None);
        assert_eq!(a.pack.items.belt[0].is_none(), free);
        assert_eq!(a.journal.used[&322], if free { 2 } else { 1 });
    }
}

#[test]
fn cart_ejection_cannot_lose_a_meal_release() {
    let (mut w, mut l, id, _) = setup(VehicleKind::Cart, Block::Air);
    let ticket = l.fleet.board_cart(&mut w, id, 0).unwrap();
    let feet = l.fleet.rider_position(ticket).unwrap();
    let mut a = Explorer {
        mount: Some(Ride::Craft(ticket)),
        ..Explorer::default()
    };
    a.pack.items.belt[0] = Some(Stack::one(322));
    let aim = Aim { feet, ..AIM };
    l.act(&mut w, &mut a, aim, false, Some(Command::Eat));
    assert!(a.interaction.eating());
    l.time += meal_ticks(322) - 1;
    w.set(8, 116, 8, Block::ActiveActivatorRail);
    l.fleet.activators(&w, &[feet]);
    l.act(&mut w, &mut a, aim, false, Some(Command::EndMeal));
    assert!(a.mount.is_none());
    assert!(!a.holding_meal());
    l.time += 1;
    l.act(&mut w, &mut a, aim, false, None);
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(322)));
    assert_eq!(a.journal.used.get(&322), None);
}
