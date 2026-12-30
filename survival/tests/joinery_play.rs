use rustcraft_survival::{
    Stack,
    life::{Aim, Body, Command, Explorer, Life},
    placement,
    progress::Mode,
};
use rustcraft_voxel::{
    Block,
    Block::*,
    World,
    machines::{Cell, Effect, Machines},
    player::Player,
    shape, wood,
};

fn held(id: u16, m: u8) -> Stack {
    Stack {
        id,
        meta: m.into(),
        count: 1,
    }
}
fn use_at(
    w: &mut World,
    l: &mut Life,
    a: &mut Explorer,
    hit: Cell,
    at: Cell,
    view: [f32; 3],
) -> Option<Cell> {
    l.act(
        w,
        a,
        Aim {
            slot: 0,
            feet: [15.5, 110., 2.5],
            direction: view,
            hit: Some((hit, at)),
            can_place: true,
        },
        false,
        Some(Command::Use),
    )
    .changed
}
fn get(w: &mut World, p: Cell) -> Block {
    w.get(p[0], p[1], p[2])
}
fn device(w: &mut World, m: &mut Machines, p: Cell, b: Block) {
    w.set(p[0], p[1], p[2], b);
    m.edit(w, p, [1., 0., 0.], [0, -1, 0]);
}
const FLOOR: Cell = [15, 109, 0];
const LOW: Cell = [15, 110, 0];
const TOP: Cell = [15, 111, 0];
const NORTH: [f32; 3] = [0., 0., -1.];

#[test]
fn hatches_keep_their_half_water_and_hinge_after_anchor_loss() {
    for s in wood::ALL
        .iter()
        .map(|k| held(96, k.meta))
        .chain((0..8).map(|m| held(229, m)))
    {
        for side in [
            [1, 0, 0],
            [-1, 0, 0],
            [0, 0, -1],
            [0, 0, 1],
            [0, 1, 0],
            [0, -1, 0],
        ] {
            let (mut w, mut l, mut a) = (World::new(49), Life::default(), Explorer::default());
            let p = std::array::from_fn(|i| LOW[i] + side[i]);
            w.set(p[0], p[1], p[2], Stone);
            w.set(15, 110, 0, Water);
            a.pack.items.belt[0] = Some(s);
            assert_eq!(use_at(&mut w, &mut l, &mut a, p, LOW, NORTH), Some(LOW));
            let b = get(&mut w, LOW);
            assert!(b.is_waterlogged());
            assert_eq!(b.support(), None);
            assert_eq!(b.is_upper_hatch(), side[1] > 0);
            assert_eq!(
                b.hatch_side(),
                Some(if side[1] == 0 { side } else { [0, 0, -1] })
            );
            assert_eq!(placement::pick(b), Some(s));
            let bounds = shape::at(b, [Air; 4], true).parts()[0];
            assert_eq!(
                (bounds.min[1], bounds.max[1]),
                if side[1] > 0 { (13, 16) } else { (0, 3) }
            );
            assert_eq!(b.downward_fluid().is_water(), side[1] > 0);
            l.change(&mut w, p, Air);
            l.tick(&mut w, &[[15.5, 110., 2.5]]);
            assert_eq!(get(&mut w, LOW), b);
            for opening in [true, false] {
                use_at(&mut w, &mut l, &mut a, LOW, TOP, NORTH);
                let changed = get(&mut w, LOW);
                assert_eq!(changed.is_open_trapdoor(), opening);
                assert_eq!(changed.hatch_side(), b.hatch_side());
                assert!(changed.is_waterlogged());
                assert_eq!(changed.is_upper_hatch(), b.is_upper_hatch());
                if opening {
                    let d = changed.hatch_side().unwrap();
                    assert!(!rustcraft_voxel::water::side_open(&mut w, LOW, d));
                    assert!(rustcraft_voxel::water::side_open(
                        &mut w,
                        LOW,
                        d.map(|n| -n)
                    ));
                    let edges = shape::at(changed, [Air; 4], true).parts()[0];
                    let axis = if d[0] == 0 { 2 } else { 0 };
                    assert_eq!(edges.min[axis], if d[axis] > 0 { 13 } else { 0 });
                    assert_eq!(edges.max[axis] - edges.min[axis], 3);
                }
            }
            assert_eq!(get(&mut w, LOW), b);
            assert!(
                !l.entities
                    .iter()
                    .any(|e| matches!(e.body,Body::Drop(stack) if stack.id==s.id))
            );
        }
    }
}

#[test]
fn actual_client_ray_selects_hatch_half_and_door_hinge() {
    for (id, offset, want) in [
        (96, 0.25, false),
        (96, 0.75, true),
        (324, 0.25, true),
        (324, 0.75, false),
        (330, 0.25, true),
        (330, 0.75, false),
        (228, 0.25, true),
        (228, 0.75, false),
        (229, 0.25, false),
        (229, 0.75, true),
    ] {
        let (mut w, mut l, mut a) = (World::new(65), Life::default(), Explorer::default());
        let mut player = Player::new(65);
        player.yaw = 0.;
        player.pitch = 0.;
        let x = if matches!(id, 324 | 330 | 228) {
            offset
        } else {
            0.5
        };
        let y = if matches!(id, 96 | 229) { offset } else { 0.25 };
        player.relocate([15. + x, 110. + y - 1.62, 2.5]);
        w.set(15, 109, 0, Stone);
        w.set(15, 110, -1, Stone);
        let s = held(
            id,
            match id {
                330 => 0,
                228 | 229 => 7,
                _ => 12,
            },
        );
        let target = placement::target(&mut w, &player, Some(s)).unwrap();
        assert_eq!(target.destination, LOW);
        let aim = Aim {
            hit: Some(target.hit),
            feet: player.feet,
            slot: 0,
            can_place: target.clear_of(&player),
            direction: NORTH,
        };
        a.pack.items.belt[0] = Some(s);
        assert_eq!(
            l.act_from(
                &mut w,
                &mut a,
                aim,
                false,
                Some(Command::Use),
                Some(&player)
            )
            .changed,
            Some(LOW)
        );
        let placed = get(&mut w, LOW);
        if matches!(id, 96 | 229) {
            assert_eq!(placed.is_upper_hatch(), want);
        } else {
            assert_eq!(placed.left_hinge(), want);
            assert_eq!(placed.fixture_side(), Some([0, 0, 1]));
            assert_eq!(placed.door_partner(LOW), Some((TOP, get(&mut w, TOP))));
        }
    }
}

#[test]
fn iron_doors_swing_on_the_selected_hinge_only_under_power() {
    let mut seen = std::collections::BTreeSet::new();
    for side in [[0, 0, -1], [1, 0, 0], [0, 0, 1], [-1, 0, 0]] {
        let original = IronDoor.facing(side.map(|v| v as f32));
        assert!(!original.left_hinge());
        let mut edges = Vec::new();
        for left in [false, true] {
            let (mut w, mut m) = (World::new(65), Machines::default());
            let switch = [16, 111, 0];
            let base = original.with_hinge(left);
            w.set(15, 109, 0, Stone);
            w.set(16, 110, 0, Stone);
            device(&mut w, &mut m, LOW, base);
            device(&mut w, &mut m, switch, Lever);
            assert!(!m.interact(&mut w, TOP, 0));
            assert_eq!(get(&mut w, LOW), base);
            for (time, open) in [(1, true), (2, false)] {
                assert!(m.interact(&mut w, switch, time));
                m.tick(&mut w, time);
                let low = get(&mut w, LOW);
                let top = get(&mut w, TOP);
                assert_eq!(low.door_partner(LOW), Some((TOP, top)));
                assert_eq!(top.door_partner(TOP), Some((LOW, low)));
                assert_eq!(low.mining_state(), base);
                for b in [low, top] {
                    assert!(seen.insert(b.state_id()));
                    assert_eq!(b.fixture_side(), Some(side));
                    assert_eq!(b.left_hinge(), left);
                    assert_eq!(b.is_open_door(), open);
                    assert_eq!(placement::pick(b), Some(held(330, 0)));
                    assert_eq!(b.with_hinge(!left).with_hinge(left), b);
                }
                if open {
                    edges.push(shape::at(low, [Air; 4], true).parts()[0].min);
                    let mut bytes = Vec::new();
                    w.snapshot().write_to(&mut bytes).unwrap();
                    w = World::from_bytes(&bytes).unwrap();
                    m = serde_json::from_slice(&serde_json::to_vec(&m).unwrap()).unwrap();
                    assert_eq!(get(&mut w, LOW), low);
                    assert_eq!(get(&mut w, TOP), top);
                }
            }
        }
        assert_ne!(edges[0], edges[1]);
    }
    assert_eq!(seen.len(), 32);
}

#[test]
fn doors_require_both_cells_and_a_floor_then_pick_and_break_either_half_once() {
    for s in wood::ALL
        .iter()
        .map(|k| held(324, k.meta))
        .chain((0..8).map(|m| held(228, m)))
    {
        for click in [TOP, LOW] {
            let (mut w, mut l, mut a) = (World::new(71), Life::default(), Explorer::default());

            a.pack.items.belt[0] = Some(s);
            w.set(15, 109, 0, OakSlab);
            assert_eq!(use_at(&mut w, &mut l, &mut a, FLOOR, LOW, NORTH), None);
            w.set(15, 109, 0, UpperOakSlab);
            w.set(15, 111, 0, Stone);
            assert_eq!(use_at(&mut w, &mut l, &mut a, FLOOR, LOW, NORTH), None);
            assert_eq!(a.pack.items.belt[0], Some(s));
            w.set(15, 110, 0, Water);
            w.set(15, 111, 0, Water);
            assert_eq!(use_at(&mut w, &mut l, &mut a, FLOOR, LOW, NORTH), Some(LOW));
            assert_eq!(a.pack.items.belt[0], None);
            let lower = get(&mut w, LOW);
            assert_eq!(lower.door_partner(LOW), Some((TOP, get(&mut w, TOP))));
            assert_eq!(placement::pick(get(&mut w, TOP)), Some(s));
            assert!(
                ![LOW, TOP]
                    .into_iter()
                    .any(|p| get(&mut w, p).water_material().is_water())
            );
            use_at(&mut w, &mut l, &mut a, click, [15, 110, 1], NORTH);
            assert!(get(&mut w, click).is_open_door());
            let aim = Aim {
                hit: Some((click, [15, 110, 1])),
                feet: [15.5, 110., 2.5],
                slot: 0,
                direction: NORTH,
                can_place: true,
            };
            for _ in 0..100 {
                l.act(&mut w, &mut a, aim, true, None);
                if get(&mut w, click) == Air {
                    break;
                }
            }
            assert_eq!(get(&mut w, LOW), Air);
            assert_eq!(get(&mut w, TOP), Air);
            assert_eq!(
                l.entities
                    .iter()
                    .filter(|e| matches!(e.body,Body::Drop(d) if d==s))
                    .count(),
                1
            );
        }
    }
}

#[test]
fn mixed_doors_pair_across_a_border_and_ignore_foreign_halves() {
    let (mut w, mut l, mut a) = (World::new(5), Life::default(), Explorer::default());
    for (x, m) in [(15, 1), (16, 12)] {
        w.set(x, 109, 0, Stone);
        a.pack.items.belt[0] = Some(held(324, m));
        let at = [x, 110, 0];
        assert_eq!(
            use_at(&mut w, &mut l, &mut a, [x, 109, 0], at, NORTH),
            Some(at)
        );
    }
    let one = get(&mut w, LOW);
    let two = w.get(16, 110, 0);
    assert_ne!(one.left_hinge(), two.left_hinge());
    let foreign = w.get(16, 111, 0);
    w.set(15, 111, 0, foreign);
    for p in [LOW, TOP] {
        use_at(&mut w, &mut l, &mut a, p, [15, 110, 1], NORTH);
        assert_eq!(get(&mut w, LOW), one);
        assert_eq!(get(&mut w, TOP), foreign);
    }
    a.mode = Mode::Creative;
    for p in [TOP, LOW] {
        let aim = Aim {
            hit: Some((p, [15, 110, 1])),
            feet: [15.5, 110., 2.5],
            slot: 0,
            direction: NORTH,
            can_place: true,
        };
        l.act(&mut w, &mut a, aim, true, None);
        assert_eq!(get(&mut w, TOP), foreign);
    }
    assert_eq!(get(&mut w, LOW), Air);
}

#[test]
fn a_gate_swings_away_from_either_visitor_and_keeps_direction_when_closed() {
    for k in wood::ALL {
        for axis in [0, 2] {
            let (mut w, mut m) = (World::new(2), Machines::default());
            let mut way = [0.; 3];
            way[axis] = 1.;
            let gate = Block::from_item(107, k.meta.into()).unwrap().facing(way);
            device(&mut w, &mut m, LOW, gate);
            for side in [1, -1] {
                let mut feet = LOW.map(|p| p as f32 + 0.5);
                feet[axis] += 2. * side as f32;
                for opening in [true, false] {
                    assert!(m.interact_from(&mut w, LOW, 1, Some(feet)));
                    let b = get(&mut w, LOW);
                    assert_eq!(b.is_open_gate(), opening);
                    assert_eq!(b.fixture_side().unwrap()[axis], -side);
                    assert_eq!(b.wood_kind(), Some(k));
                    let collision = shape::at(b, [Air; 4], true);
                    assert_eq!(collision.parts().is_empty(), opening);
                    if !opening {
                        assert_eq!(collision.parts()[0].max[1], 24);
                    }
                }
            }
        }
    }
}

#[test]
fn pistons_displace_both_door_halves_and_bamboo_without_sticky_pull() {
    for (block, y) in [
        (Bamboo, 110),
        (BambooShoot, 110),
        (WoodDoor, 110),
        (WoodDoor, 111),
        (Block::from_item(64, 12).unwrap().with_hinge(true), 111),
        (CopperDoor, 110),
        (WaxedOxidizedCopperDoor.with_hinge(false), 111),
    ] {
        let (mut w, mut m) = (World::new(44), Machines::default());
        device(&mut w, &mut m, LOW, block);
        device(&mut w, &mut m, [14, y, 0], StickyPiston);
        device(&mut w, &mut m, [13, y, 0], Lever);
        assert!(m.interact(&mut w, [13, y, 0], 0));
        m.tick(&mut w, 0);
        assert_eq!(w.get(15, y, 0), PistonHeadEast, "{block:?}");
        assert_eq!(m.take_effects().iter().filter(|e|matches!(e,Effect::PistonDisplaced{block:b,..} if b.launch_id()==block.launch_id())).count(),1);
        assert_eq!(w.get(15, 221 - y, 0), Air);
        device(&mut w, &mut m, [16, 110, 0], block);
        assert!(m.interact(&mut w, [13, y, 0], 1));
        m.tick(&mut w, 1);
        assert_eq!(w.get(15, y, 0), Air);
        assert_eq!(w.get(16, 110, 0), block);
    }
}

#[test]
fn devices_preserve_manual_override_and_emit_one_local_transition_on_signal_edges() {
    use rustcraft_voxel::machines::DeviceSound;
    for k in wood::ALL {
        for id in [64, 96, 107] {
            let (mut w, mut m) = (World::new(65), Machines::default());
            let switch = [16, if id == 64 { 111 } else { 110 }, 0];
            let base = Block::from_item(id, k.meta.into()).unwrap();
            device(&mut w, &mut m, LOW, base);
            device(&mut w, &mut m, switch, Lever);
            assert!(m.interact(&mut w, switch, 1));
            m.tick(&mut w, 1);
            let opened = get(&mut w, LOW);
            assert_ne!(opened, base, "{base:?}");
            let hits = |m: &Machines, t| {
                m.audible_devices(t, [30.5, 110.5, 0.5])
                    .filter(|e| e.at == LOW && e.tick == t)
                    .collect::<Vec<_>>()
            };
            let sound = hits(&m, 1);
            assert_eq!(sound.len(), 1);
            let e = sound[0];
            assert_eq!(e.radius(), 16.);
            assert_eq!(e.gain([32.5, 110.5, 0.5]), None);
            assert_eq!(
                e.sound,
                match (id, k.sound) {
                    (64, wood::Sound::Wood) => DeviceSound::WoodDoor(true),
                    (96, wood::Sound::Wood) => DeviceSound::Hatch(true),
                    (107, wood::Sound::Wood) => DeviceSound::Gate(true),
                    (64, sound) => DeviceSound::SpeciesDoor(sound, true),
                    (96, sound) => DeviceSound::SpeciesHatch(sound, true),
                    (_, sound) => DeviceSound::SpeciesGate(sound, true),
                }
            );
            let full = matches!(k.meta, 10 | 11) || id == 96 && matches!(k.meta, 7 | 12);
            assert_eq!(e.sound.volume(), if full { 1. } else { 0.9 });
            let raised = id == 107 && matches!(k.meta, 7 | 12);
            let (low, high) = if raised { (0.99, 1.1) } else { (0.9, 1.) };
            assert!((e.sound.pitch(0) - low).abs() < 0.00001);
            assert!((e.sound.pitch(u32::MAX) - high).abs() < 0.00001);
            assert!(m.interact(&mut w, if id == 64 { TOP } else { LOW }, 2));
            assert_eq!(hits(&m, 2).len(), 1);
            assert_eq!(get(&mut w, LOW), base);
            m = serde_json::from_str(&serde_json::to_string(&m).unwrap()).unwrap();
            m.tick(&mut w, 3);
            assert!(hits(&m, 3).is_empty());
            assert_eq!(get(&mut w, LOW), base);
            assert!(m.interact(&mut w, switch, 4));
            m.tick(&mut w, 4);
            assert!(hits(&m, 4).is_empty());
            assert!(m.interact(&mut w, switch, 5));
            m.tick(&mut w, 5);
            assert_eq!(hits(&m, 5).len(), 1);
            assert_eq!(get(&mut w, LOW), opened);
        }
    }
}
#[test]
fn fences_and_gates_refuse_to_grow_arms_through_an_occupant() {
    let mut w = World::new(3);
    let neighbor = [16, 110, 0];
    w.set(
        16,
        110,
        0,
        Block::from_item(85, 7).unwrap().with_waterlogged(true),
    );
    let mut l = Life::default();
    let mut a = Explorer::default();
    for id in [85, 107, 1] {
        let s = held(id, if id == 1 { 0 } else { 12 });
        a.pack.items.belt[0] = Some(s);
        let aim = Aim {
            slot: 0,
            feet: [16.05, 110., 0.5],
            direction: NORTH,
            hit: Some((neighbor, LOW)),
            can_place: true,
        };
        assert_eq!(
            l.act(&mut w, &mut a, aim, false, Some(Command::Use))
                .changed,
            None
        );
        assert_eq!(a.pack.items.belt[0], Some(s));
        assert_eq!(get(&mut w, LOW), Air);
    }
}

#[test]
fn bamboo_plant_dressing_and_stripping_charge_once_and_only_on_success() {
    let (mut w, mut life, mut actor) = (World::new(64), Life::default(), Explorer::default());
    let toward = [0., -0.5, -1.];
    w.set(15, 109, 0, Stone);
    for y in 110..=120 {
        w.set(15, y, 0, Air);
    }
    let cane = held(203, 0);
    actor.pack.items.belt[0] = Some(cane);
    assert_eq!(
        use_at(&mut w, &mut life, &mut actor, FLOOR, LOW, toward),
        None
    );
    assert_eq!(actor.pack.items.belt[0], Some(cane));
    w.set(15, 109, 0, Grass);
    assert_eq!(
        use_at(&mut w, &mut life, &mut actor, FLOOR, LOW, toward),
        Some(LOW)
    );
    assert_eq!(actor.pack.items.belt[0], None);
    assert_eq!(get(&mut w, LOW), BambooShoot);
    let meal = held(351, 15);
    actor.pack.items.belt[0] = Some(meal);
    w.set(15, 111, 0, Stone);
    assert_eq!(
        use_at(&mut w, &mut life, &mut actor, LOW, TOP, toward),
        None
    );
    assert_eq!(actor.pack.items.belt[0], Some(meal));
    w.set(15, 111, 0, Air);
    assert_eq!(
        use_at(&mut w, &mut life, &mut actor, LOW, TOP, toward),
        Some(LOW)
    );
    assert_eq!(actor.pack.items.belt[0], None);
    assert!(get(&mut w, LOW).stalk().is_some());
    assert!(get(&mut w, TOP).stalk().is_some());
    let mut data = serde_json::to_value(&life).unwrap();
    assert!(data.is_object());
    let mut life: Life = serde_json::from_value(data.take()).unwrap();
    for axis in 0..3 {
        let mut direction = [0; 3];
        direction[axis] = 1;
        let raw = BambooBlock.attached(direction).unwrap();
        let stripped = StrippedBambooBlock.attached(direction).unwrap();
        let p = [16, 110, 0];
        w.set(16, 110, 0, raw);
        actor.pack.items.belt[0] = Some(Stack::one(258));
        let next = [16, 111, 0];
        assert_eq!(
            use_at(&mut w, &mut life, &mut actor, p, next, toward),
            Some(p)
        );
        assert_eq!(get(&mut w, p), stripped);
        assert_eq!(stripped.timber_axis(), Some(axis));
        assert_eq!(actor.pack.items.belt[0].unwrap().damage(), 1);
        assert_eq!(use_at(&mut w, &mut life, &mut actor, p, next, toward), None);
        assert_eq!(actor.pack.items.belt[0].unwrap().damage(), 1);
    }
}

#[test]
fn six_ingots_make_three_iron_doors_and_each_placement_spends_one() {
    let mut grid = rustcraft_survival::CraftGrid::default();
    for i in [0, 1, 3, 4, 6, 7] {
        grid.slots[i] = Some(Stack::one(265));
    }
    assert_eq!(grid.result(false), None);
    let doors = grid.result(true).unwrap();
    assert_eq!(doors, Stack::checked(330, 0, 3).unwrap());
    assert_eq!(doors.stack_limit(), Some(64));
    assert!(Stack::checked(330, 0, 65).is_none());
    let mut life = Life::default();
    let mut w = World::new(65);
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = Some(doors);
    w.set(0, 115, -2, Stone);
    w.set(0, 116, -2, Air);
    w.set(0, 117, -2, Air);
    let aim = Aim {
        feet: [0.5, 116., 1.5],
        hit: Some(([0, 115, -2], [0, 116, -2])),
        direction: [0., -0.2, -1.],
        slot: 0,
        can_place: true,
    };
    life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
    assert_eq!(actor.pack.items.belt[0], Stack::checked(330, 0, 2));
    let lower = w.get(0, 116, -2);
    assert_eq!(
        lower.door_partner([0, 116, -2]),
        Some(([0, 117, -2], w.get(0, 117, -2)))
    );
}
