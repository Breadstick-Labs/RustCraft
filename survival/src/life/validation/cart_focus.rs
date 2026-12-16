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
    let hit = p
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
            let mut copy = reload(&l);
            let cargo = copy.fleet.unload(id);
            let hand = a.pack.items.belt[0].unwrap().count;
            let background = spills(&l, BACK);
            assert_eq!(cargo, Some((264, 0, 1)));
            assert_eq!(copy.fleet.unload(id), None);
            assert!(background.is_empty());
            assert!(matches!(a.station, Station::Closed));
            assert_eq!(hand, if mode == Mode::Creative { 2 } else { 1 });
            let mut b = Explorer {
                owner: 2,
                ..Default::default()
            };
            l = reload(&l);
            press(&mut w, &mut l, &mut b, &p, Command::Use, Some(BACK));
            assert_eq!(b.pack.items.belt[0], Some(Stack::one(264)));
            assert_eq!(l.fleet.unload(id), None);
            assert!(matches!(b.station, Station::Closed));
            record(
                "cart_focus",
                format!("{mode:?}/{}", device.launch_id()),
                json!({"hand":hand,"stored":cargo,"receiver":b.pack.items.belt[0],"spills":background}),
            );
        }
    }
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
    for (z, expected) in [(13.51, None), (13.5, Some((264, 0, 1)))] {
        p.feet[2] = z;
        press(&mut w, &mut l, &mut a, &p, Command::Use, None);
        assert_eq!(l.fleet.unload(id), expected);
    }
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(264)));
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
            assert_eq!(
                a.pack.items.belt[0],
                (owner == 2 || mode == Mode::Creative).then_some(Stack::one(item))
            );
            l = reload(&l);
        }
        assert_eq!(l.fleet.unload(id), Some((264, 0, 1)));
        assert_eq!(l.fleet.unload(id), Some((257, 0, 1)));
        assert!(spills(&l, BACK).is_empty());
    }
}

#[test]
fn boarding_and_dismount_have_priority_over_the_background() {
    let (mut w, mut l, _, p) = setup(VehicleKind::Cart, Block::Dispenser);
    let mut a = Explorer {
        owner: 1,
        ..Default::default()
    };
    let mut b = Explorer {
        owner: 2,
        ..Default::default()
    };
    for player in [&mut a, &mut b] {
        player.pack.items.belt[0] = Some(Stack::one(264));
        press(&mut w, &mut l, player, &p, Command::Use, Some(BACK));
        assert_eq!(player.pack.items.belt[0], Some(Stack::one(264)));
    }
    assert!(a.mount.is_some());
    assert!(b.mount.is_none());
    w.set(8, 116, 7, Block::Jukebox);
    let out = press(&mut w, &mut l, &mut a, &p, Command::Use, Some(BACK));
    assert_eq!(out.teleport, Some([8.5, 115.7, 11.5]));
    assert!(a.mount.is_none());
    press(&mut w, &mut l, &mut b, &p, Command::Use, Some(BACK));
    assert!(b.mount.is_some());
    assert!(spills(&l, BACK).is_empty());
}

#[test]
fn a_furnace_cart_rejects_nonfuel_without_loading_the_block_beyond_it() {
    let (mut w, mut l, _, p) = setup(VehicleKind::FurnaceCart, Block::Dispenser);
    let mut a = Explorer::default();
    for item in [264, 263] {
        a.pack.items.belt[0] = Some(Stack::one(item));
        press(&mut w, &mut l, &mut a, &p, Command::Use, Some(BACK));
        assert_eq!(
            a.pack.items.belt[0],
            (item == 264).then_some(Stack::one(item))
        );
        assert!(spills(&l, BACK).is_empty());
    }
}
