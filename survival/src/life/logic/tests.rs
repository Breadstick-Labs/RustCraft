use super::*;
use crate::{ItemSet, creative, harvest, placement, progress::Mode};
const P: Cell = [0, 116, 0];
const EAST: Cell = [1, 0, 0];

fn view([x, y, z]: Cell) -> Player {
    let mut player = Player::new(99);
    player.relocate([x as f32 + 0.5, y as f32 - 1., z as f32 + 2.5]);
    player.yaw = 0.;
    player
}

fn run(life: &mut Life, w: &mut World, p: Cell, text: &str) -> Result<String, &'static str> {
    let actor = Explorer {
        mode: Mode::Creative,
        ..Explorer::default()
    };
    life.edit_logic(w, &actor, &view(p), &[], Edit::parse(text).unwrap())
}

fn set(w: &mut World, [x, y, z]: Cell, b: Block) {
    w.set(x, y, z, b);
}

#[test]
fn all_poses_are_distinct_nonportable_and_indestructible() {
    let mut states = BTreeSet::new();
    let mut world = World::new(99);
    let mut machines = rustcraft_voxel::machines::Machines::default();
    for id in 4394..=4398 {
        let item = Stack::one(id);
        assert!(item.valid());
        assert!(!ItemSet::Chest.allows(item));
        assert!(!creative::search("").any(|(_, s, _)| s.id == id));
        assert!(harvest(id, 278, false, true).is_none());
        for meta in [1, 2, 15, u64::MAX] {
            let tagged = Stack { meta, ..item };
            assert!(!tagged.valid() && placement::block(tagged).is_none());
        }
        for count in [0, 65, 255] {
            assert!(!Stack { count, ..item }.valid());
        }
        assert!(
            Spread::CREATIVE_FILL
                .placement(Slot::Belt(2), item, None)
                .is_none()
        );
        let base = placement::block(item).unwrap();
        let mut n = 0;
        for &b in Block::ALL.iter().filter(|b| b.launch_id() == id) {
            let restored = if let Some((front, conditional)) = b.command() {
                base.command_pose(front, conditional)
            } else if let Some((front, top)) = b.jigsaw() {
                assert!(front != top && front != top.map(|v| -v));
                Block::jigsaw_pose(front, top)
            } else {
                Block::structure(b.structure_mode().unwrap())
            };
            assert_eq!(b, restored);
            assert!(states.insert(b.state_id()));
            assert!(placement::pick(b).is_none());
            assert_eq!(b.variant(), 0);
            set(&mut world, P, b);
            machines.detonate(&mut world, [1, 116, 0], 4, 1);
            assert_eq!(at(&mut world, P), b);
            n += 1;
        }
        assert_eq!(n, if id == 4398 { 4 } else { 12 });
    }
    assert_eq!(states.len(), 52);
}

#[test]
fn use_place_and_break_require_current_creative_operator() {
    for id in 4394..=4398 {
        let mut life = Life::default();
        let mut w = World::new(99);
        let mut actor = Explorer::default();
        let player = view(P);
        let behind = [0, 116, -1];
        set(&mut w, behind, Block::Stone);
        let mut aim = Aim {
            feet: player.feet,
            direction: [0., 0., -1.],
            slot: 0,
            hit: Some((behind, P)),
            can_place: true,
        };
        actor.pack.items.belt[0] = Some(Stack::one(id));
        life.operator_action(&mut w, &mut actor, aim, false, Some(Command::Use), &player);
        assert_eq!(at(&mut w, P), Block::Air);
        actor.mode = Mode::Creative;
        life.act_from(
            &mut w,
            &mut actor,
            aim,
            false,
            Some(Command::Use),
            Some(&player),
        );
        assert_eq!(at(&mut w, P), Block::Air);
        aim.can_place = false;
        life.operator_action(&mut w, &mut actor, aim, false, Some(Command::Use), &player);
        assert_eq!(at(&mut w, P), Block::Air);
        aim.can_place = true;
        life.operator_action(&mut w, &mut actor, aim, false, Some(Command::Use), &player);
        let before = at(&mut w, P);
        assert_eq!(before.launch_id(), id);
        actor.pack.items.belt[0] = None;
        aim.hit = Some((P, [0, 116, 1]));
        life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
        life.act(&mut w, &mut actor, aim, true, None);
        assert_eq!(at(&mut w, P), before);
        actor.item_set = ItemSet::Chest;
        life.operator_action(&mut w, &mut actor, aim, true, None, &player);
        assert_eq!(at(&mut w, P), before);
        actor.item_set = ItemSet::Current;
        life.operator_action(&mut w, &mut actor, aim, false, Some(Command::Use), &player);
        assert_ne!(at(&mut w, P), before);
        life.operator_action(&mut w, &mut actor, aim, true, None, &player);
        assert_eq!(at(&mut w, P), Block::Air);
        assert!(life.entities.is_empty());
    }
}

#[test]
fn edge_trigger_delayed_chain_loop_and_comparator() {
    let mut w = World::new(99);
    let mut life = Life::default();
    let a = [1, 116, 0];
    let b = [2, 116, 0];
    for (p, dir) in [(P, EAST), (a, EAST), (b, [-1, 0, 0])] {
        set(&mut w, p, Block::CommandBlock.command_pose(dir, false));
    }
    run(
        &mut life,
        &mut w,
        P,
        "command impulse unconditional power night",
    )
    .unwrap();
    run(&mut life, &mut w, a, "command chain conditional always day").unwrap();
    run(
        &mut life,
        &mut w,
        b,
        "command chain conditional always night",
    )
    .unwrap();
    life.step_logic(&mut w);
    assert_eq!(life.world_time(), 0);
    set(&mut w, [-1, 116, 0], Block::RedstoneBlock);
    life.step_logic(&mut w);
    assert_eq!(life.world_time(), 0);
    life.step_logic(&mut w);
    assert_eq!(life.world_time(), 1000);
    assert_eq!(life.logic.output(P, at(&mut w, P)), 1);
    assert_eq!(life.logic.output(a, at(&mut w, a)), 1);
    // The second chain points west, so it tests its east neighbor, not A.
    assert_eq!(life.logic.output(b, at(&mut w, b)), 0);
    life.set_world_time(5000);
    life.step_logic(&mut w);
    assert_eq!(life.world_time(), 5000);
    let sensor = [0, 116, -1];
    set(&mut w, [0, 115, -1], Block::Stone);
    set(&mut w, sensor, Block::comparator([0, 0, -1], false, false));
    life.machines
        .edit(&mut w, sensor, [0., 0., -1.], [0, -1, 0]);
    for t in 1..=8 {
        life.refresh_sensors(&mut w);
        life.machines.tick(&mut w, t);
    }
    assert_eq!(life.machines.signal(sensor), 1);
    set(&mut w, [-1, 116, 0], Block::Air);
    life.step_logic(&mut w);
    set(&mut w, [-1, 116, 0], Block::RedstoneBlock);
    life.step_logic(&mut w);
    life.step_logic(&mut w);
    assert_eq!(life.world_time(), 1000);
}

#[test]
fn repeats_stop_on_clear_or_replacement_and_saves_never_arm_programs() {
    let mut w = World::new(99);
    let mut life = Life::default();
    set(&mut w, P, Block::RepeatingCommandBlock);
    let repeat = "command repeat unconditional always night";
    run(&mut life, &mut w, P, repeat).unwrap();
    for time in 1..=4 {
        life.tick(&mut w, &[]);
        if time > 1 {
            assert_eq!(life.world_time(), 13000);
        }
    }
    let json = serde_json::to_string(&life).unwrap();
    let mut restored = serde_json::from_str::<Life>(&json).unwrap();
    restored.set_world_time(0);
    restored.step_logic(&mut w);
    restored.step_logic(&mut w);
    assert_eq!(restored.world_time(), 0);
    assert!(
        run(&mut restored, &mut w, P, "inspect")
            .unwrap()
            .contains("inactive")
    );
    run(&mut restored, &mut w, P, repeat).unwrap();
    restored.step_logic(&mut w);
    run(
        &mut restored,
        &mut w,
        P,
        "command repeat unconditional always clear",
    )
    .unwrap();
    restored.step_logic(&mut w);
    assert_eq!(restored.world_time(), 0);
    life.change(&mut w, P, Block::Air);
    life.change(&mut w, P, Block::RepeatingCommandBlock);
    assert!(life.logic.empty());
    let mut data = serde_json::to_value(&restored).unwrap();
    assert!(data.get("logic").is_none());
    data["logic"] = serde_json::json!({"programs":[],"piece":[[[0,0,0],Block::Chest.state_id()]]});
    assert!(serde_json::from_value::<Life>(data).is_err());
    assert!(serde_json::from_str::<Life>(&json.replace("\"Night\"", "\"anything\"")).is_err());
}

#[test]
fn saved_piece_preserves_pose_and_rejects_obstructed_or_misaligned_joins_atomically() {
    let mut w = World::new(99);
    let mut life = Life::default();
    set(&mut w, P, Block::StructureSave);
    let connector = Block::jigsaw_pose([-1, 0, 0], [0, 1, 0]);
    set(&mut w, [0, 117, 0], connector);
    set(&mut w, [1, 117, 0], Block::PurpleWool);
    run(&mut life, &mut w, P, "save 2 1 1").unwrap();
    set(&mut w, [1, 117, 0], Block::Chest);
    assert!(run(&mut life, &mut w, P, "save 2 1 1").is_err());
    let mut life = serde_json::from_slice::<Life>(&serde_json::to_vec(&life).unwrap()).unwrap();
    let dst = [4, 116, 0];
    set(&mut w, dst, Block::Jigsaw);
    assert!(run(&mut life, &mut w, dst, "connect").is_err());
    set(&mut w, dst, Block::jigsaw_pose(EAST, [0, 1, 0]));
    set(&mut w, [6, 116, 0], Block::Bedrock);
    assert!(run(&mut life, &mut w, dst, "connect").is_err());
    assert_eq!(at(&mut w, [5, 116, 0]), Block::Air);
    set(&mut w, [6, 116, 0], Block::Air);
    run(&mut life, &mut w, dst, "connect").unwrap();
    assert_eq!(at(&mut w, [5, 116, 0]), connector);
    assert_eq!(at(&mut w, [6, 116, 0]), Block::PurpleWool);
    set(&mut w, dst, Block::StructureSave);
    run(&mut life, &mut w, dst, "mode load").unwrap();
    run(&mut life, &mut w, dst, "load").unwrap();
    assert_eq!(at(&mut w, [4, 117, 0]), connector);
    assert_eq!(at(&mut w, [5, 117, 0]), Block::PurpleWool);
    set(&mut w, [2, 118, 2], Block::StructureCorner);
    set(&mut w, [1, 117, 1], Block::Glass);
    run(&mut life, &mut w, P, "detect").unwrap();
    assert_eq!(life.logic.piece, vec![([0; 3], Block::Glass.state_id())]);
    let actor = Explorer {
        mode: Mode::Creative,
        ..Explorer::default()
    };
    let editor = view([8, 116, 0]);
    set(&mut w, [8, 116, 0], Block::StructureLoad);
    assert!(
        life.edit_logic(
            &mut w,
            &actor,
            &editor,
            &[[8.5, 117., 0.5]],
            Edit::parse("load").unwrap()
        )
        .is_err()
    );
    assert_eq!(at(&mut w, [8, 117, 0]), Block::Air);
}

#[test]
fn private_creative_owner_uses_a_live_target_from_grant_to_execution() {
    let mut life = Life::default();
    let mut w = World::new(99);
    let mut actor = Explorer::default();
    let player = view(P);
    let grant = "/give @s 4394";
    assert!(
        life.owner_logic(&mut w, &mut actor, &player, grant)
            .is_err()
    );
    actor.mode = Mode::Creative;
    for bad in [
        "/give Other 4394",
        "/give @s 4394:1",
        "/give @s 4394 65",
        "/give @s 4394\n/logic inspect",
        "/logic command impulse unconditional always op",
    ] {
        assert!(life.owner_logic(&mut w, &mut actor, &player, bad).is_err());
    }
    assert!(
        life.owner_logic(&mut w, &mut actor, &player, "/logic help items")
            .unwrap()
            .contains("No pick")
    );
    life.owner_logic(&mut w, &mut actor, &player, grant)
        .unwrap();
    set(&mut w, [0, 116, -1], Block::Stone);
    let slot = actor
        .pack
        .items
        .belt
        .iter()
        .position(|s| *s == Some(Stack::one(4394)))
        .unwrap();
    let target = placement::target(&mut w, &player, actor.pack.items.belt[slot]).unwrap();
    let aim = Aim {
        feet: player.feet,
        direction: player.forward().to_array(),
        slot,
        hit: Some(target.hit),
        can_place: target.clear_of(&player),
    };
    life.operator_action(&mut w, &mut actor, aim, false, Some(Command::Use), &player);
    assert_eq!(at(&mut w, P), Block::CommandBlock);
    life.owner_logic(
        &mut w,
        &mut actor,
        &player,
        "/logic command repeat unconditional power night",
    )
    .unwrap();
    set(&mut w, [-1, 116, 0], Block::RedstoneBlock);
    life.tick(&mut w, &[]);
    life.tick(&mut w, &[]);
    assert_eq!(life.world_time(), 13000);
    set(&mut w, [-1, 116, 0], Block::Air);
    life.tick(&mut w, &[]);
    assert_eq!(life.world_time(), 13001);
    assert!(!actor.logic_access);
}

#[test]
fn program_limit_survives_reload_and_maps_cannot_grant_authority() {
    let mut life = Life::default();
    let mut w = World::new(99);
    let install = "command impulse unconditional always day";
    for i in 0..=MAX_COMMANDS {
        let pos = [i as i32, 116, 0];
        set(&mut w, pos, Block::CommandBlock);
        assert_eq!(
            run(&mut life, &mut w, pos, install).is_ok(),
            i < MAX_COMMANDS
        );
    }
    let value = serde_json::to_value(&life).unwrap();
    let mut tampered = value.clone();
    tampered["logic"]["programs"][0][1]["armed"] = serde_json::json!(true);
    assert!(serde_json::from_value::<Life>(tampered).is_err());
    let mut restored = serde_json::from_value::<Life>(value).unwrap();
    assert_eq!(restored.logic.programs.len(), MAX_COMMANDS);
    assert!(restored.logic.programs.values().all(|c| !c.armed));
    run(
        &mut restored,
        &mut w,
        P,
        "command impulse unconditional always clear",
    )
    .unwrap();
    run(&mut restored, &mut w, [64, 116, 0], install).unwrap();
}

#[test]
fn placement_uses_all_six_command_faces_and_all_twelve_connector_frames() {
    let mut poses = BTreeSet::new();
    let mut w = World::new(99);
    let mut place = |b: Block, look: [f32; 3]| {
        placement::prepare(
            &mut w,
            b,
            ([0, 115, 0], P),
            placement::placement_direction(b, look),
            [0.5; 3],
        )
        .unwrap()
        .0
    };
    for side in [EAST, [-1, 0, 0], [0, 0, 1], [0, 0, -1]] {
        let [x, _, z] = side.map(|v| v as f32);
        for y in [-1, 0, 1] {
            let horizontal = if y == 0 { 1. } else { 0.1 };
            let look = [horizontal * x, y as f32, horizontal * z];
            let expected = if y == 0 { side } else { [0, y, 0] };
            for b in [
                Block::CommandBlock,
                Block::ChainCommandBlock,
                Block::RepeatingCommandBlock,
            ] {
                assert_eq!(place(b, look).command(), Some((expected, false)));
            }
            let connector = place(Block::Jigsaw, look);
            let (front, top) = connector.jigsaw().unwrap();
            assert_eq!(front, expected.map(|v| -v));
            assert_eq!(
                top,
                match y {
                    -1 => side,
                    0 => [0, 1, 0],
                    _ => side.map(|v| -v),
                }
            );
            assert!(poses.insert(connector.state_id()));
        }
    }
    assert_eq!(poses.len(), 12);
}
