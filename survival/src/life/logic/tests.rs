use super::*;
mod operator_tools;
use crate::{creative, harvest, placement, progress::Mode};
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

mod game_test {
    use super::*;
    const START: Cell = [1, 116, 0];
    const ACCEPT: Cell = [3, 116, 0];
    const LOG: Cell = [1, 117, 0];
    const FAIL: Cell = [1, 115, 0];

    fn rig() -> (World, Life, Explorer) {
        let mut w = World::new(99);
        let actor = Explorer {
            mode: Mode::Creative,
            ..Default::default()
        };
        set(&mut w, P, Block::TestInstanceBlock);
        set(&mut w, START, Block::TestBlock);
        set(&mut w, ACCEPT, Block::TestAccept);
        (w, Life::default(), actor)
    }

    fn tick(l: &mut Life, w: &mut World) {
        l.time += 1;
        l.step_machines(w, &[]);
    }

    #[test]
    fn registry_owner_grants_and_survival_exclusion() {
        let (mut w, mut l, mut a) = rig();
        for id in [4399, 4400] {
            let item = Stack::one(id);
            assert!(item.valid());
            assert!(!creative::search("").any(|(_, s, _)| s.id == id));
            assert!(harvest(id, 278, false, true).is_none());
            for meta in [1, 4, u64::MAX] {
                let tagged = Stack { meta, ..item };
                assert!(!tagged.valid() && placement::block(tagged).is_none());
            }
            let give = format!("/give @s {id}");
            a.mode = Mode::Survival;
            assert!(l.owner_logic(&mut w, &mut a, &view(P), &give).is_err());
            assert!(
                l.owner_logic(&mut w, &mut a, &view(P), "/test run")
                    .is_err()
            );
            a.mode = Mode::Creative;
            l.owner_logic(&mut w, &mut a, &view(P), &give).unwrap();
            assert!(a.pack.items.belt.contains(&Some(item)));
            let states: Vec<_> = Block::ALL
                .iter()
                .copied()
                .filter(|b| b.launch_id() == id)
                .collect();
            assert_eq!(states.len(), if id == 4399 { 4 } else { 5 });
            assert_eq!(placement::block(item), Some(states[0]));
            for (i, b) in states.into_iter().enumerate() {
                assert_eq!(b.test_mode().or_else(|| b.test_status()), Some(i as u8));
                assert_eq!(b.variant(), 0);
                assert!(placement::pick(b).is_none());
                set(&mut w, P, b);
                l.machines.detonate(&mut w, START, 4, 1);
                assert_eq!(at(&mut w, P), b);
            }
        }
    }

    #[test]
    fn only_operator_can_place_cycle_run_and_remove() {
        for id in [4399, 4400] {
            let (mut w, mut l, mut a) = rig();
            let player = view(P);
            let rear = [0, 116, -1];
            set(&mut w, P, Block::Air);
            set(&mut w, rear, Block::Stone);
            let mut aim = Aim {
                feet: player.feet,
                direction: [0., 0., -1.],
                slot: 0,
                hit: Some((rear, P)),
                can_place: true,
            };
            a.pack.items.belt[0] = Some(Stack::one(id));
            l.act_from(
                &mut w,
                &mut a,
                aim,
                false,
                Some(Command::Use),
                Some(&player),
            );
            assert_eq!(at(&mut w, P), Block::Air);
            a.mode = Mode::Survival;
            l.operator_action(&mut w, &mut a, aim, false, Some(Command::Use), &player);
            assert_eq!(at(&mut w, P), Block::Air);
            a.mode = Mode::Creative;
            l.operator_action(&mut w, &mut a, aim, false, Some(Command::Use), &player);
            let before = at(&mut w, P);
            assert_eq!(before.launch_id(), id);
            aim.hit = Some((P, [0, 116, 1]));
            a.pack.items.belt[0] = None;
            l.act(&mut w, &mut a, aim, false, Some(Command::Use));
            l.act(&mut w, &mut a, aim, true, None);
            assert_eq!(at(&mut w, P), before);
            let expected: &[_] = if id == 4399 {
                &[
                    Block::TestLog,
                    Block::TestFail,
                    Block::TestAccept,
                    Block::TestBlock,
                    Block::TestLog,
                ]
            } else {
                &[Block::TestRunning]
            };
            for &b in expected {
                l.operator_action(&mut w, &mut a, aim, false, Some(Command::Use), &player);
                assert_eq!(at(&mut w, P), b);
            }
            l.operator_action(&mut w, &mut a, aim, true, None, &player);
            assert_eq!(at(&mut w, P), Block::Air);
            assert!(l.logic.empty());
            assert_eq!(l.machines.signal(START), 0);
            assert!(l.entities.is_empty());
        }
    }

    #[test]
    fn start_powers_wire_accept_and_log_survives_reload_without_duplicate_edges() {
        let (mut w, mut l, mut a) = rig();
        set(&mut w, LOG, Block::TestBlock);
        l.owner_logic(&mut w, &mut a, &view(LOG), "/test log Gate open!")
            .unwrap();
        l.owner_logic(&mut w, &mut a, &view(P), "/test run")
            .unwrap();
        for _ in 0..4 {
            tick(&mut l, &mut w);
        }
        assert_eq!(l.machines.signal(START), 15);
        assert_eq!(at(&mut w, P), Block::TestRunning);
        let mut bytes = Vec::new();
        w.snapshot().write_to(&mut bytes).unwrap();
        let mut w = World::from_bytes(&bytes).unwrap();
        let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        tick(&mut l, &mut w);
        assert_eq!(l.machines.adjacent(&mut w, LOG), 15);
        let inspect = |l: &mut Life, w: &mut World, a: &mut Explorer| {
            l.owner_logic(w, a, &view(LOG), "/test inspect").unwrap()
        };
        assert_eq!(
            inspect(&mut l, &mut w, &mut a),
            "Log “Gate open!” · pulses 1"
        );
        let wire = [2, 116, 0];
        set(&mut w, [2, 115, 0], Block::Stone);
        set(&mut w, wire, Block::RedstoneWire);
        l.machines.edit(&mut w, wire, [0., 0., 1.], [0, -1, 0]);
        tick(&mut l, &mut w);
        assert_eq!(l.machines.signal(wire), 15);
        assert_eq!(at(&mut w, P), Block::TestPassed);
        assert_eq!(l.machines.signal(START), 0);
        tick(&mut l, &mut w);
        assert_eq!(l.machines.signal(wire), 0);
        l.owner_logic(&mut w, &mut a, &view(P), "/test run")
            .unwrap();
        tick(&mut l, &mut w);
        assert_eq!(
            inspect(&mut l, &mut w, &mut a),
            "Log “Gate open!” · pulses 2"
        );
        l.change(&mut w, LOG, Block::Air);
        assert!(l.logic.empty());
    }

    #[test]
    fn failure_precedes_success_optional_timeout_and_removed_start_cancels() {
        let (mut w, mut l, mut a) = rig();
        set(&mut w, FAIL, Block::TestFail);
        set(&mut w, [2, 116, 0], Block::TestAccept);
        l.owner_logic(&mut w, &mut a, &view(P), "/test run")
            .unwrap();
        tick(&mut l, &mut w);
        assert_eq!(at(&mut w, P), Block::TestFailed);
        l.change(&mut w, FAIL, Block::Air);
        l.change(&mut w, [2, 116, 0], Block::Air);
        l.owner_logic(&mut w, &mut a, &view(P), "/test run optional")
            .unwrap();
        for _ in 1..200 {
            tick(&mut l, &mut w);
        }
        assert_eq!(at(&mut w, P), Block::TestRunning);
        tick(&mut l, &mut w);
        assert_eq!(at(&mut w, P), Block::TestOptionalFailed);
        l.owner_logic(&mut w, &mut a, &view(P), "/test reset")
            .unwrap();
        assert_eq!(at(&mut w, P), Block::TestInstanceBlock);
        l.owner_logic(&mut w, &mut a, &view(P), "/test run")
            .unwrap();
        l.change(&mut w, START, Block::Air);
        assert_eq!(at(&mut w, P), Block::TestFailed);
        assert_eq!(l.machines.signal(START), 0);
    }

    #[test]
    fn bad_targets_duplicate_start_and_forged_records_fail_atomically() {
        let (mut w, mut l, mut a) = rig();
        for bad in [
            "run optional 2",
            "run /give",
            "run required",
            "mode passed",
            "log /op me",
            "log a\nb",
            "log ",
            "mode start extra",
            "reset 0 116 0",
            &format!("log {}", "x".repeat(49)),
        ] {
            assert!(Edit::parse_test(bad).is_none());
        }
        set(&mut w, [2, 116, 0], Block::TestBlock);
        assert!(
            l.owner_logic(&mut w, &mut a, &view(P), "/test run")
                .is_err()
        );
        assert!(
            l.owner_logic(&mut w, &mut a, &view(P), "/test mode log")
                .is_err()
        );
        assert!(
            l.owner_logic(&mut w, &mut a, &view(START), "/test reset")
                .is_err()
        );
        set(&mut w, [2, 116, 0], Block::Air);
        set(&mut w, ACCEPT, Block::Air);
        set(&mut w, [4, 116, 0], Block::TestAccept);
        assert!(
            l.owner_logic(&mut w, &mut a, &view(P), "/test run")
                .is_err()
        );
        assert_eq!(at(&mut w, P), Block::TestInstanceBlock);
        assert_eq!(l.machines.signal(START), 0);
        assert!(l.logic.empty());
        set(&mut w, ACCEPT, Block::TestAccept);
        l.owner_logic(&mut w, &mut a, &view(P), "/test run")
            .unwrap();
        let saved = serde_json::to_value(&l).unwrap();
        assert!(
            l.owner_logic(&mut w, &mut a, &view(P), "/test run optional")
                .is_err()
        );
        assert_eq!(serde_json::to_value(&l).unwrap(), saved);
        for (key, bad) in [
            ("remaining", serde_json::json!(0)),
            ("accept", serde_json::json!([START])),
            ("start", serde_json::json!([4, 116, 0])),
            ("instance", serde_json::json!([i32::MAX, 116, 0])),
        ] {
            let mut forged = saved.clone();
            forged["logic"]["tests"]["run"][key] = bad;
            assert!(serde_json::from_value::<Life>(forged).is_err());
        }
    }

    #[test]
    fn log_limit_and_save_validation_do_not_erase_existing_markers() {
        let (mut w, mut l, mut a) = rig();
        for x in 5..37 {
            let cell = [x, 116, 0];
            set(&mut w, cell, Block::TestBlock);
            l.owner_logic(&mut w, &mut a, &view(cell), "/test mode log")
                .unwrap();
        }
        let saved = serde_json::to_value(&l).unwrap();
        assert!(
            l.owner_logic(&mut w, &mut a, &view(START), "/test log one more")
                .is_err()
        );
        assert_eq!(at(&mut w, START), Block::TestBlock);
        assert_eq!(serde_json::to_value(&l).unwrap(), saved);
        let mut invalid = saved.clone();
        invalid["logic"]["tests"]["logs"][0][1]["message"] = serde_json::json!("message\nspoof");
        assert!(serde_json::from_value::<Life>(invalid).is_err());
        let mut l: Life = serde_json::from_value(saved).unwrap();
        l.owner_logic(&mut w, &mut a, &view([5, 116, 0]), "/test mode start")
            .unwrap();
        l.owner_logic(&mut w, &mut a, &view(START), "/test log room")
            .unwrap();
        assert_eq!(at(&mut w, START), Block::TestLog);
    }
}

#[test]
fn all_poses_are_distinct_nonportable_and_indestructible() {
    let mut states = BTreeSet::new();
    let mut world = World::new(99);
    let mut machines = rustcraft_voxel::machines::Machines::default();
    for id in 4394..=4398 {
        let item = Stack::one(id);
        assert!(item.valid());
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
fn use_place_and_break_require_creative_operator() {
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
        life.operator_action(&mut w, &mut actor, aim, false, Some(Command::Use), &player);
        assert_ne!(at(&mut w, P), before);
        life.operator_action(&mut w, &mut actor, aim, true, None, &player);
        assert_eq!(at(&mut w, P), Block::Air);
        assert!(life.entities.is_empty());
    }
}

#[test]
fn unmet_origin_conditions_do_not_trigger_chains_but_skipped_links_pass_them_on() {
    for kind in ["impulse", "repeat"] {
        let mut w = World::new(99);
        let mut life = Life::default();
        let link = [1, 116, 0];
        let end = [1, 117, 0];
        for (p, dir) in [(P, EAST), (link, [0, 1, 0]), (end, EAST)] {
            set(&mut w, p, Block::CommandBlock.command_pose(dir, false));
        }
        let command = |condition: &str| format!("command {kind} {condition} always day");
        run(&mut life, &mut w, P, &command("conditional")).unwrap();
        // The upward chain checks below itself, away from its trigger.
        run(
            &mut life,
            &mut w,
            link,
            "command chain conditional always day",
        )
        .unwrap();
        run(
            &mut life,
            &mut w,
            end,
            "command chain unconditional always night",
        )
        .unwrap();
        life.step_logic(&mut w);
        life.step_logic(&mut w);
        assert_eq!(life.world_time(), 0, "{kind}");
        assert_eq!(life.logic.output(end, at(&mut w, end)), 0);
        run(&mut life, &mut w, P, &command("unconditional")).unwrap();
        life.step_logic(&mut w);
        life.step_logic(&mut w);
        assert_eq!(life.logic.output(P, at(&mut w, P)), 1);
        assert_eq!(life.logic.output(link, at(&mut w, link)), 0);
        assert_eq!(life.logic.output(end, at(&mut w, end)), 1);
        assert_eq!(life.world_time(), 13000);
    }
}

#[test]
fn powered_dust_must_point_at_the_command_block() {
    let mut w = World::new(99);
    let mut life = Life::default();
    set(&mut w, P, Block::CommandBlock);
    run(
        &mut life,
        &mut w,
        P,
        "command repeat unconditional power night",
    )
    .unwrap();
    let wire = [1, 116, 0];
    let branch = [1, 116, 1];
    let log = [1, 116, -1];
    let side = [0, 116, 1];
    set(&mut w, log, Block::TestBlock);
    set(&mut w, side, Block::TestBlock);
    let actor = Explorer {
        mode: Mode::Creative,
        ..Default::default()
    };
    let read_log = |life: &mut Life, w: &mut World, log, action| {
        life.edit_logic(
            w,
            &actor,
            &view(log),
            &[],
            Edit::parse_test(action).unwrap(),
        )
        .unwrap()
    };
    read_log(&mut life, &mut w, log, "log Signal");
    read_log(&mut life, &mut w, side, "log Parallel");
    // Feed from above so changing the horizontal connections keeps the same level.
    set(&mut w, [1, 117, 0], Block::RedstoneBlock);
    let east = [2, 116, 0];
    set(&mut w, east, Block::RedstoneBlock);
    for p in [wire, branch] {
        set(&mut w, shift(p, [0, 1, 0], -1), Block::Stone);
        set(&mut w, p, Block::RedstoneWire);
        life.machines.edit(&mut w, p, [0., 0., 1.], [0, -1, 0]);
    }
    for _ in 0..3 {
        life.tick(&mut w, &[]);
    }
    assert_eq!(life.machines.signal(wire), 15);
    assert_eq!(life.machines.signal(branch), 14);
    assert_eq!(life.logic.output(P, at(&mut w, P)), 0);
    assert_eq!(
        read_log(&mut life, &mut w, side, "inspect"),
        "Log “Parallel” · pulses 0"
    );
    // The east block and south branch form a corner facing neither passive load.
    assert_eq!(
        read_log(&mut life, &mut w, log, "inspect"),
        "Log “Signal” · pulses 0"
    );
    assert!(life.change(&mut w, east, Block::Air));
    life.machines.edit(&mut w, east, [0., 0., 1.], [0, -1, 0]);
    for _ in 0..3 {
        life.tick(&mut w, &[]);
    }
    assert_eq!(life.machines.signal(wire), 15);
    assert_eq!(life.machines.signal(branch), 14);
    assert_eq!(life.logic.output(P, at(&mut w, P)), 0);
    assert_eq!(
        read_log(&mut life, &mut w, log, "inspect"),
        "Log “Signal” · pulses 1"
    );
    life.change(&mut w, branch, Block::Air);
    life.machines.edit(&mut w, branch, [0., 0., 1.], [0, -1, 0]);
    for _ in 0..3 {
        life.tick(&mut w, &[]);
    }
    assert_eq!(life.machines.signal(wire), 15);
    assert_eq!(life.logic.output(P, at(&mut w, P)), 1);
    assert_eq!(life.world_time(), 13000);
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
fn saved_air_clears_stone_but_structure_void_and_historical_holes_preserve_it() {
    let mut w = World::new(99);
    let mut life = Life::default();
    let dst = [8, 116, 0];
    let lower = [8, 117, 0];
    let upper = [8, 118, 0];
    let marker = [8, 119, 0];
    set(&mut w, P, Block::StructureSave);
    set(&mut w, [0, 117, 0], Block::StructureVoid);
    set(&mut w, [0, 119, 0], Block::Glass);
    set(&mut w, dst, Block::StructureLoad);
    for air in [Block::Air, Block::CaveAir, Block::VoidAir] {
        set(&mut w, [0, 118, 0], air);
        assert!(
            run(&mut life, &mut w, P, "save 1 3 1")
                .unwrap()
                .contains("Air clears")
        );
        assert!(run(&mut life, &mut w, P, "save 1 2 1").is_err());
        assert_eq!(w.block_state([0, 118, 0]), air);
        life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        assert_eq!(
            life.logic.piece,
            vec![
                ([0, 1, 0], Block::Air.state_id()),
                ([0, 2, 0], Block::Glass.state_id()),
            ]
        );
        set(&mut w, lower, Block::Stone);
        set(&mut w, upper, Block::Stone);
        set(&mut w, marker, Block::Air);
        run(&mut life, &mut w, dst, "load").unwrap();
        assert_eq!(w.block_state(lower), Block::Stone);
        assert_eq!(w.block_state(upper), Block::Air);
        assert_eq!(w.block_state(marker), Block::Glass);
        assert_eq!(life.take_changes(), vec![upper, marker]);
        // An existing explicit air variant must not acquire another edit.
        set(&mut w, upper, air);
        set(&mut w, marker, Block::Air);
        run(&mut life, &mut w, dst, "load").unwrap();
        assert_eq!(w.block_state(upper), air);
        assert_eq!(life.take_changes(), vec![marker]);
    }

    let mut data = serde_json::to_value(&life).unwrap();
    let glass = Block::Glass.state_id();
    let air = Block::Air.state_id();
    data["logic"]["piece"] = serde_json::json!([[[0, 2, 0], glass]]);
    let mut old: Life = serde_json::from_value(data.clone()).unwrap();
    set(&mut w, upper, Block::Stone);
    set(&mut w, marker, Block::Air);
    run(&mut old, &mut w, dst, "load").unwrap();
    assert_eq!(w.block_state(upper), Block::Stone);
    assert_eq!(w.block_state(marker), Block::Glass);
    for malformed in [
        serde_json::json!([[[0, 0, 0], air]]),
        serde_json::json!([[[0, 0, 0], glass], [[0, 0, 0], air]]),
        serde_json::json!([[[0, 0, 0], glass], [[4, 0, 0], air]]),
        serde_json::json!([
            [[0, 0, 0], glass],
            [[0, 1, 0], Block::StructureVoid.state_id()]
        ]),
    ] {
        data["logic"]["piece"] = malformed;
        assert!(serde_json::from_value::<Life>(data.clone()).is_err());
    }
}

#[test]
fn saved_air_checks_storage_supports_and_occupants_before_any_edit() {
    let mut w = World::new(99);
    let mut life = Life::default();
    let dst = [14, 116, 0];
    let marker = [14, 117, 0];
    let floor = [15, 117, 0];
    let edge = [16, 117, 0];
    set(&mut w, P, Block::StructureSave);
    set(&mut w, [0, 117, 0], Block::Glass);
    set(&mut w, dst, Block::StructureLoad);
    run(&mut life, &mut w, P, "save 2 1 1").unwrap();
    let reject = |life: &mut Life, w: &mut World| {
        let old = w.block_state(floor);
        assert!(run(life, w, dst, "load").is_err(), "{old:?}");
        assert_eq!(w.block_state(marker), Block::Air);
        assert_eq!(w.block_state(floor), old);
        assert!(life.take_changes().is_empty());
    };
    for protected in [
        Block::Bedrock,
        Block::Barrier,
        Block::StructureVoid,
        Block::Jigsaw,
        Block::CommandBlock,
        Block::Obsidian,
        Block::Chest,
        Block::Furnace,
        Block::Water,
        Block::Dispenser,
    ] {
        set(&mut w, floor, protected);
        reject(&mut life, &mut w);
    }
    set(&mut w, floor, Block::Stone);
    let mut chest = [None; 27];
    chest[0] = Some(Stack::one(264));
    life.environment.chests.insert(floor, chest);
    reject(&mut life, &mut w);
    assert_eq!(life.environment.chests.remove(&floor), Some(chest));
    life.environment.detached.push((floor, Stack::one(50)));
    reject(&mut life, &mut w);
    assert_eq!(
        life.environment.detached.pop(),
        Some((floor, Stack::one(50)))
    );
    assert!(life.entities.is_empty());

    set(&mut w, edge, Block::WallSign);
    w.unload(rustcraft_voxel::ChunkPos::at(16, 0));
    assert_eq!(w.loaded_cell(edge), None);
    reject(&mut life, &mut w);
    assert_eq!(w.block_state(edge), Block::WallSign);
    set(&mut w, edge, Block::Air);
    assert!(life.furnishings.picture(edge, [1, 0], 99));
    reject(&mut life, &mut w);
    assert!(life.furnishings.paintings.remove(&edge).is_some());

    let actor = Explorer {
        mode: Mode::Creative,
        ..Explorer::default()
    };
    for feet in [[15.5, 117., 0.5], [15.5, 118., 0.5]] {
        assert!(
            life.edit_logic(
                &mut w,
                &actor,
                &view(dst),
                &[feet],
                Edit::parse("load").unwrap()
            )
            .is_err()
        );
        assert_eq!(w.block_state(marker), Block::Air);
        assert_eq!(w.block_state(floor), Block::Stone);
    }
    run(&mut life, &mut w, dst, "load").unwrap();
    assert_eq!(w.block_state(marker), Block::Glass);
    assert_eq!(w.block_state(floor), Block::Air);
}

#[test]
fn saved_air_from_detect_respects_jigsaw_alignment_and_height_limits() {
    let mut w = World::new(99);
    let mut life = Life::default();
    let dst = [8, 116, 0];
    let join = [9, 116, 0];
    let floor = [10, 116, 0];
    let connector = Block::jigsaw_pose([-1, 0, 0], [0, 1, 0]);
    set(&mut w, P, Block::StructureSave);
    set(&mut w, [1, 117, 1], connector);
    set(&mut w, [3, 118, 2], Block::StructureCorner);
    run(&mut life, &mut w, P, "detect").unwrap();
    set(&mut w, dst, connector);
    set(&mut w, floor, Block::Cobblestone);
    assert!(run(&mut life, &mut w, dst, "connect").is_err());
    assert_eq!(w.block_state(floor), Block::Cobblestone);
    set(&mut w, dst, Block::jigsaw_pose(EAST, [0, 1, 0]));
    run(&mut life, &mut w, dst, "connect").unwrap();
    assert_eq!(w.block_state(join), connector);
    assert_eq!(w.block_state(floor), Block::Air);
    let top = [8, w.max_y() - 1, 0];
    life.capture(&mut w, [1, 117, 1], [1, 2, 1]).unwrap();
    assert!(life.capture(&mut w, top, [1, 2, 1]).is_err());
    assert!(life.stamp(&mut w, top, &[], view(P).feet).is_err());
    assert_eq!(w.block_state(top), Block::Air);
}

#[test]
fn boss_egg_grants_are_canonical_and_never_creative_templates() {
    let mut life = Life::default();
    let mut w = World::new(99);
    let player = view(P);
    let mut actor = Explorer::default();
    let mut grant = |actor: &mut Explorer, token: &str| {
        life.owner_logic(&mut w, actor, &player, &format!("/give @s {token}"))
    };
    assert!(grant(&mut actor, "383:190").is_err());
    actor.mode = Mode::Creative;
    for token in [
        "383:90",
        "383:+190",
        "383:0190",
        "383:190:1",
        "383:190 2",
        "383:0",
        "383:65536",
    ] {
        assert!(grant(&mut actor, token).is_err());
    }
    grant(&mut actor, "383:190").unwrap();
    let stack = actor.pack.items.belt[0].unwrap();
    assert_eq!((stack.id, stack.meta, stack.count), (383, 190, 1));
    assert!(!stack.creative_copyable());
    assert_eq!(crate::labels::name(Some(stack)), "Wither Spawn Egg");
    life.summon_wither([0.5, 116., 0.5]);
    assert!(life.pick_egg(0).is_none());
    assert!(life.entities[0].charging());
}

#[test]
fn private_creative_owner_grants_building_tools_and_exact_light_levels() {
    let mut life = Life::default();
    let mut w = World::new(99);
    let player = view(P);
    let mut actor = Explorer::default();
    let mut grant = |actor: &mut Explorer, token: &str| {
        life.owner_logic(&mut w, actor, &player, &format!("/give @s {token}"))
    };
    for token in ["4389", "4390", "4390:0", "4391"] {
        assert!(grant(&mut actor, token).is_err());
    }
    actor.mode = Mode::Creative;
    assert!(
        grant(&mut actor, "4390:16")
            .unwrap_err()
            .contains("0 to 15")
    );
    assert!(grant(&mut actor, "4392").unwrap_err().contains("4389–4391"));
    for token in [
        "4389:0", "4390:", "4390:-1", "4390:+1", "4390:0:1", "4390:2 2", "4391:1", "4393",
    ] {
        assert!(grant(&mut actor, token).is_err(), "{token}");
    }
    for id in 4389..=4391 {
        grant(&mut actor, &id.to_string()).unwrap();
        assert!(actor.pack.items.belt.contains(&Some(Stack::one(id))));
    }
    for level in 0..=15 {
        let token = format!("4390:{level}");
        let reply = grant(&mut actor, &token).unwrap();
        assert!(reply.contains(&token));
        let expected = Stack {
            meta: level + 1,
            ..Stack::one(4390)
        };
        assert!(actor.pack.items.belt.contains(&Some(expected)), "{level}");
        actor.pack.items = Default::default();
    }
    let help = life
        .owner_logic(&mut w, &mut actor, &player, "/logic help")
        .unwrap();
    assert!(help.contains("Empty-hand Use") && help.len() <= 256);
    for (topic, examples) in [
        (
            "/logic help summon",
            ["giant", "illusioner", "spawner_minecart"],
        ),
        ("/logic help command", ["cart", "always", "inspect"]),
    ] {
        let reply = life
            .owner_logic(&mut w, &mut actor, &player, topic)
            .unwrap();
        assert!(reply.len() <= 256);
        for example in examples {
            assert!(reply.contains(example), "{reply}");
        }
    }
    for command in ["/help", "/logic help items"] {
        let reply = life
            .owner_logic(&mut w, &mut actor, &player, command)
            .unwrap();
        assert!(reply.contains("4389") && reply.contains("4390") && reply.contains("4391"));
        assert!(reply.len() <= 256);
    }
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
