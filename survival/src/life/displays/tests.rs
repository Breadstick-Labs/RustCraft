use super::*;
use crate::{CraftGrid, progress::Mode, travel::Dimension};

const FLOOR: Cell = [0, 115, -2];
const SEAT: Cell = [0, 116, -2];
const SIDE: Cell = [0, 115, -1];

fn aim(dest: Cell) -> Aim {
    Aim {
        feet: [0.5, 115., 1.5],
        direction: [0., -0.2, -1.],
        slot: 0,
        hit: Some((FLOOR, dest)),
        can_place: true,
    }
}
fn scene() -> (World, Life, Explorer) {
    let mut w = World::new(27);
    w.set(0, 115, -2, Block::Stone);
    (w, Life::default(), Explorer::default())
}

const WALL_FRAME: Cell = [8, 116, 8];

fn wall_scene() -> (World, Life, Explorer, Player) {
    let mut w = World::with_generator(27, rustcraft_voxel::Generator::End);
    w.set(8, 116, 7, Block::Stone);
    w.set(8, 114, 9, Block::Stone);
    w.set(8, 114, 11, Block::Stone);
    let player = Player::from_pose([8.5, 115., 11.5], 0., 0., 0);
    (w, Life::default(), Explorer::default(), player)
}

fn wall_aim(w: &mut World, player: &Player) -> Aim {
    let ray = player.target(w).unwrap();
    let hit = (ray.cell.to_array(), ray.previous.to_array());
    assert_eq!(hit, ([8, 116, 7], WALL_FRAME));
    Aim {
        feet: player.feet,
        direction: player.forward().to_array(),
        hit: Some(hit),
        slot: player.slot,
        can_place: true,
    }
}

fn press_wall(w: &mut World, life: &mut Life, a: &mut Explorer, player: &Player, cmd: Command) {
    let aim = wall_aim(w, player);
    life.act_from(w, a, aim, false, Some(cmd), Some(player));
}

#[test]
fn holding_attack_after_popping_an_item_leaves_the_frame_and_backing_intact() {
    for (mode, frame) in [(Mode::Creative, 838), (Mode::Survival, 839)] {
        let (mut w, mut life, mut a, p) = wall_scene();
        a.mode = mode;
        for id in [frame, 264] {
            a.pack.items.belt[0] = Some(Stack::one(id));
            press_wall(&mut w, &mut life, &mut a, &p, Command::Use);
        }
        assert_eq!(
            life.furnishings.frames[&WALL_FRAME].item,
            Some(Stack::one(264))
        );
        a.pack.items.belt[0] = Some(Stack::one(278));
        let aim = wall_aim(&mut w, &p);
        life.act_from(&mut w, &mut a, aim, true, Some(Command::Attack), Some(&p));
        assert_eq!(life.furnishings.frames[&WALL_FRAME].item, None);
        for _ in 0..15 {
            life.act_from(&mut w, &mut a, aim, true, None, Some(&p));
            assert_eq!(a.mining_cell(), None);
        }
        assert_eq!(w.get(8, 116, 7), Block::Stone);
        assert!(life.furnishings.frames.contains_key(&WALL_FRAME));
        press_wall(&mut w, &mut life, &mut a, &p, Command::Attack);
        assert!(!life.furnishings.frames.contains_key(&WALL_FRAME));
        assert_eq!(w.get(8, 116, 7), Block::Stone);
        life.act_from(&mut w, &mut a, aim, true, None, Some(&p));
        assert!(w.get(8, 116, 7) == Block::Air || a.mining_cell() == Some([8, 116, 7]));
    }
}

#[test]
fn a_nearer_stand_receives_use_attack_and_pick_before_a_wall_frame() {
    let (mut w, mut life, mut a, p) = wall_scene();
    a.pack.items.belt[0] = Some(Stack::one(838));
    press_wall(&mut w, &mut life, &mut a, &p, Command::Use);
    let kind = Creature::ArmorStand;
    life.entity([8.5, 115., 9.5], Body::Creature(kind), kind.max_hp());
    let id = life.entities[0].id;
    let helmet = Stack::one(310);
    a.pack.items.belt[0] = Some(helmet);
    press_wall(&mut w, &mut life, &mut a, &p, Command::Use);
    assert_eq!(a.pack.items.belt[0], None);
    assert_eq!(life.displays[&id].stacks().next(), Some(helmet));
    assert_eq!(life.furnishings.frames[&WALL_FRAME].item, None);
    press_wall(&mut w, &mut life, &mut a, &p, Command::Attack);
    assert_eq!(life.tap_age(id), Some(0));
    a.mode = Mode::Creative;
    press_wall(&mut w, &mut life, &mut a, &p, Command::PickBlock);
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(816)));
    // An actor behind the wall must not hide the frame.
    life.entities[0].at[2] = 6.5;
    press_wall(&mut w, &mut life, &mut a, &p, Command::PickBlock);
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(838)));
}

#[test]
fn a_nearer_chest_cart_blocks_frame_placement_and_rotation() {
    use rustcraft_voxel::vehicles::VehicleKind;
    for mounted in [false, true] {
        let (mut w, mut life, mut a, p) = wall_scene();
        a.pack.items.belt[0] = Some(Stack::one(839));
        if mounted {
            press_wall(&mut w, &mut life, &mut a, &p, Command::Use);
            a.pack.items.belt[0] = Some(Stack::one(264));
            press_wall(&mut w, &mut life, &mut a, &p, Command::Use);
        }
        w.set(8, 115, 9, Block::Stone);
        w.set(8, 116, 9, Block::Rail);
        let id = life
            .fleet
            .launch(&mut w, VehicleKind::ChestCart, [8, 116, 9], [0., 0., -1.])
            .unwrap();
        press_wall(&mut w, &mut life, &mut a, &p, Command::Use);
        assert_eq!(a.station, Station::ChestCart(id));
        if mounted {
            assert_eq!(life.furnishings.frames[&WALL_FRAME].rotation, 0);
        } else {
            assert!(!life.furnishings.frames.contains_key(&WALL_FRAME));
            assert_eq!(a.pack.items.belt[0], Some(Stack::one(839)));
        }
    }
}

#[test]
fn three_matching_wool_slabs_make_one_seat_in_each_color() {
    for color in 0..16 {
        let mut grid = CraftGrid::default();
        grid.slots[3..6].fill(Stack::checked(147, color, 1));
        let seat = Stack::one(800 + color as u16);
        assert_eq!(grid.result(true), Some(seat));
        assert_eq!(grid.result(false), None);
        grid.slots[3] = Stack::checked(147, (color + 1) % 16, 1);
        assert_eq!(grid.result(true), None);
        let mut dye = CraftGrid::default();
        dye.slots[0] = Some(seat);
        let next = ((color + 1) % 16) as u8;
        dye.slots[1] = Stack::dye(15 - next);
        assert_eq!(dye.result(false), Some(Stack::one(800 + u16::from(next))));
        assert_eq!(seat.stack_limit(), Some(16));
    }
}

#[test]
fn a_seat_has_one_rider_and_drops_once_after_losing_the_floor() {
    let (mut w, mut l, mut first) = scene();
    let mut second = Explorer {
        owner: 4,
        ..Default::default()
    };
    let seat = Stack::one(811);
    first.pack.items.belt[0] = Some(seat);
    let sit = |l: &mut Life, w: &mut World, a: &mut Explorer| {
        l.act(w, a, aim(SEAT), false, Some(Command::Use))
    };
    l.act(&mut w, &mut first, aim(SIDE), false, Some(Command::Use));
    assert_eq!(first.pack.items.belt[0], Some(seat));
    sit(&mut l, &mut w, &mut first);
    assert_eq!(first.pack.items.belt[0], None);
    assert_eq!(at(&mut w, SEAT), Block::Air);
    assert_eq!(
        sit(&mut l, &mut w, &mut first).teleport,
        Some([0.5, 116.1875, -1.5])
    );
    assert_eq!(first.mount, Some(Ride::Cushion(SEAT)));
    let seated = |a: &Explorer| a.interaction.gesture(0).with_mount(a.mount).sitting;
    assert!(seated(&first));
    assert!(!seated(&second));
    let mut p = Player::new(27);
    p.feet = [0.5, 116.1875, -1.5];
    let view = first.aiming_player(&p);
    assert!((view.eye().y - p.feet[1] - Cushion::EYE_HEIGHT).abs() < 0.0001);
    assert_eq!(p.feet[1], 116.1875);
    sit(&mut l, &mut w, &mut second);
    assert_eq!(second.mount, None);
    let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    assert_eq!(
        l.act(&mut w, &mut first, aim(SEAT), false, None).teleport,
        Some([0.5, 116.1875, -1.5])
    );
    l.act(
        &mut w,
        &mut first,
        aim(SEAT),
        false,
        Some(Command::Dismount),
    );
    assert!(first.mount.is_none());
    assert!(!seated(&first));
    assert_eq!(first.aiming_player(&p).eye(), p.eye());
    sit(&mut l, &mut w, &mut second);
    assert_eq!(second.mount, Some(Ride::Cushion(SEAT)));
    w.set(0, 115, -2, Block::Air);
    l.check_displays(&mut w, &[aim(SEAT).feet; 2]);
    l.validate_ride(&mut second);
    assert!(second.mount.is_none());
    assert!(l.furnishings.cushions.is_empty());
    assert_eq!(l.entities.len(), 1);
    assert!(matches!(l.entities[0].body, Body::Drop(s) if s==seat));
}

#[test]
fn taming_a_first_pet_while_seated_keeps_the_seat_until_dismount() {
    let (mut w, mut l, mut a) = scene();
    assert_eq!(a.owner, 0);
    a.pack.items.belt[0] = Some(Stack::one(811));
    l.act(&mut w, &mut a, aim(SEAT), false, Some(Command::Use));
    let feet = l
        .act(&mut w, &mut a, aim(SEAT), false, Some(Command::Use))
        .teleport
        .unwrap();
    w.set(0, 115, -4, Block::Stone);
    l.spawn_creature([0.5, 116., -3.5], Creature::Wolf);
    let wolf = l.entities[0].id;
    while !crate::environment::mix(l.time ^ wolf).is_multiple_of(3) {
        l.time += 1;
    }
    a.pack.items.belt[0] = Some(Stack::one(352));
    let offer = Aim {
        feet,
        hit: None,
        direction: [0., -0.5, -0.8660254],
        ..aim(SEAT)
    };
    let out = l.act(&mut w, &mut a, offer, false, Some(Command::Use));
    assert_ne!(a.owner, 0);
    assert_eq!(l.environment.owner[&wolf], a.owner);
    assert_eq!(out.teleport, Some(feet));
    assert_eq!(a.mount, Some(Ride::Cushion(SEAT)));
    let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    l.act(&mut w, &mut a, offer, false, Some(Command::Dismount));
    assert_eq!(a.mount, None);
    let mut guest = Explorer {
        owner: 5,
        ..Default::default()
    };
    l.act(&mut w, &mut guest, aim(SEAT), false, Some(Command::Use));
    assert_eq!(guest.mount, Some(Ride::Cushion(SEAT)));
}

#[test]
fn lower_slabs_support_a_seat_and_a_post_does_not() {
    let (mut w, mut l, mut a) = scene();
    a.pack.items.belt[0] = Some(Stack::one(800));
    w.set(0, 115, -2, Block::Fence);
    l.act(&mut w, &mut a, aim(SEAT), false, Some(Command::Use));
    assert!(l.furnishings.cushions.is_empty());
    w.set(0, 115, -2, Block::from_item(147, 0).unwrap());
    l.act(&mut w, &mut a, aim(SEAT), false, Some(Command::Use));
    assert_eq!(l.furnishings.cushions[&SEAT].height, 8);
    l.act(&mut w, &mut a, aim(SEAT), false, Some(Command::Attack));
    assert!(l.furnishings.cushions.is_empty());
}

#[test]
fn all_faces_accept_one_display_with_rotation_and_separate_item_recovery() {
    for id in [838, 839] {
        for normal in [
            [0, 0, 1],
            [0, 0, -1],
            [1, 0, 0],
            [-1, 0, 0],
            [0, 1, 0],
            [0, -1, 0],
        ] {
            let (mut w, mut l, mut a) = scene();
            let p = std::array::from_fn(|i| FLOOR[i] + normal[i]);
            let press = |l: &mut Life, w: &mut World, a: &mut Explorer, cmd| {
                l.act(w, a, aim(p), false, Some(cmd));
            };
            a.pack.items.belt[0] = Some(Stack::one(id));
            press(&mut l, &mut w, &mut a, Command::Use);
            assert!(a.pack.items.belt[0].is_none());
            let f = l.furnishings.frames[&p];
            assert_eq!(f.glow, id == 839);
            assert_eq!(f.normal.map(i32::from), normal);
            assert_eq!(f.signal(), 0);
            a.pack.items.belt[0] = Stack::checked(264, 0, 2);
            press(&mut l, &mut w, &mut a, Command::Use);
            for turn in 0..=8 {
                let f = l.furnishings.frames[&p];
                assert_eq!(f.signal(), turn % 8 + 1);
                assert_eq!(f.item, Some(Stack::one(264)));
                assert_eq!(a.pack.items.belt[0], Some(Stack::one(264)));
                press(&mut l, &mut w, &mut a, Command::Use);
            }
            press(&mut l, &mut w, &mut a, Command::Attack);
            assert_eq!(l.furnishings.frames[&p].signal(), 0);
            press(&mut l, &mut w, &mut a, Command::Attack);
            assert!(!l.furnishings.frames.contains_key(&p));
            assert_eq!(l.entities.len(), 2);
            assert!(matches!(l.entities[0].body,Body::Drop(s) if s.id==264));
            assert!(matches!(l.entities[1].body,Body::Drop(s) if s.id==id));
        }
    }
}

#[test]
fn framed_private_contents_change_custody_and_cannot_be_copied() {
    let (mut w, mut l, mut a) = scene();
    a.pack.items.belt[0] = Some(Stack::one(838));
    let press = |l: &mut Life, w: &mut World, a: &mut Explorer, cmd| {
        l.act(w, a, aim(SIDE), false, Some(cmd));
    };
    press(&mut l, &mut w, &mut a, Command::Use);
    a.pack.items.belt[0] = Some(Stack::one(780));
    a.pack.cursor = Some(Stack::one(264));
    a.station = Station::Pack;
    press(&mut l, &mut w, &mut a, Command::Click(Slot::Belt(0), false));
    press(&mut l, &mut w, &mut a, Command::Close);
    let full = a.pack.items.belt[0].unwrap();
    assert!(full.has_payload());
    a.mode = Mode::Creative;
    press(&mut l, &mut w, &mut a, Command::Use);
    assert_eq!(l.furnishings.frames[&SIDE].item, None);
    a.mode = Mode::Survival;
    press(&mut l, &mut w, &mut a, Command::Use);
    assert_eq!(l.furnishings.frames[&SIDE].item, Some(full));
    let mut scene = l.furnishings.view(aim(SIDE).feet);
    assert!(scene.valid_display_view());
    assert_eq!(scene.frames[&SIDE].item, Some(Stack::one(780)));
    scene.frames.get_mut(&SIDE).unwrap().item = Some(full);
    assert!(!scene.valid_display_view());
    assert!(l.furnishings.valid_decorations());
    assert_eq!(a.pack.items.belt[0], None);
    let valid = |l: &Life, a: &Explorer| {
        Life::check_custody([(Dimension::Overworld, l)].into_iter(), [a].into_iter()).is_ok()
    };
    assert!(valid(&l, &a));
    a.mode = Mode::Creative;
    press(&mut l, &mut w, &mut a, Command::PickBlock);
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(838)));
    let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    w.set(0, 115, -2, Block::Air);
    l.check_displays(&mut w, &[aim(SIDE).feet; 2]);
    assert!(valid(&l, &a));
    assert_eq!(l.physical_stacks().filter(|s| *s == full).count(), 1);
    assert_eq!(l.entities.len(), 2);
}

#[test]
fn comparator_only_reads_the_frame_behind_its_support() {
    let mut w = World::new(77);
    let mut l = Life::default();
    let gauge = [16, 115, 1];
    let display = [14, 115, 1];
    w.set(16, 114, 1, Block::Stone);
    w.set(15, 115, 1, Block::Stone);
    l.change(&mut w, gauge, Block::Comparator);
    l.machines.edit(&mut w, gauge, [1., 0., 0.], [0, -1, 0]);
    let frame = ItemFrame {
        glow: false,
        normal: [-1, 0, 0],
        rotation: 4,
        item: Some(Stack::one(264)),
    };
    for (normal, expected) in [([1, 0, 0], 0), ([-1, 0, 0], 5), ([0, 0, 1], 0)] {
        l.furnishings
            .frames
            .insert(display, ItemFrame { normal, ..frame });
        for _ in 0..5 {
            l.time += 1;
            l.step_machines(&mut w, &[]);
        }
        assert_eq!(l.machines.signal(gauge), expected);
    }
}

#[test]
fn a_frame_can_be_placed_and_filled_from_the_offhand_without_using_its_support() {
    let (mut w, mut l, mut a) = scene();
    a.gear.offhand = Some(Stack::one(839));
    l.act(&mut w, &mut a, aim(SIDE), false, Some(Command::Use));
    assert!(a.gear.offhand.is_none());
    assert!(l.furnishings.frames[&SIDE].glow);
    a.gear.offhand = Stack::checked(264, 0, 2);
    l.act(&mut w, &mut a, aim(SIDE), false, Some(Command::Use));
    assert_eq!(a.gear.offhand, Some(Stack::one(264)));
    assert!(a.pack.items.belt[0].is_none());
    assert_eq!(l.furnishings.frames[&SIDE].item, Some(Stack::one(264)));
    assert_eq!(l.furnishings.frames[&SIDE].rotation, 0);
    l.act(&mut w, &mut a, aim(SIDE), false, Some(Command::Use));
    assert_eq!(l.furnishings.frames[&SIDE].rotation, 1);
    assert_eq!(a.gear.offhand, Some(Stack::one(264)));
    assert_eq!(at(&mut w, FLOOR), Block::Stone);
    assert_eq!(a.station, Station::Closed);
}
