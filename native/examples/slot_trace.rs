//! Exercise both owner paths without a window. The browser test loads a
//! wasm-bindgen build of this example and compares it to native stdout.
#[path = "../tests/owner_motion.rs"]
mod owner_motion;

use rustcraft_net::{Edit, Input, Simulation, SlotState, frame_ticks};
use rustcraft_survival::{
    Slot, Stack,
    life::{Command, Life, Spread},
    progress::Mode,
};
use rustcraft_voxel::{ChunkPos, Generator, World};
use serde_json::json;
use std::collections::BTreeMap;

#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
pub fn trace() -> String {
    owner_motion::quick_turns_and_releases_never_rewrite_travel_already_shown().unwrap();
    let id = [9; 32];
    let mut rows = Vec::new();
    for fps in [30, 60, 144] {
        for mode in [Mode::Survival, Mode::Creative, Mode::Hardcore] {
            let mut host = Simulation::new(71, Generator::CURRENT, mode).unwrap();
            let (mut arrival, mut cursor) = host.join(id, "Owner".into(), 1).unwrap();
            let mut initial = host.frame(&id, &mut cursor).unwrap();
            let mut slot = SlotState {
                player: &mut arrival.player,
                explorer: &mut initial.explorer,
                life: &mut Life::default(),
                world: &mut World::with_generator(71, Generator::CURRENT),
                parked: &mut BTreeMap::new(),
                other_life: &mut BTreeMap::new(),
            };
            let mut driver = slot.open().unwrap();
            let mut elapsed = 0.;
            let mut step = 0;
            let mut fresh = true;
            while step < 40 {
                let dt = if step == 21 { 0.45 } else { 1. / fps as f32 };
                let batch = frame_ticks(&mut elapsed, dt);
                if step == 21 {
                    assert_eq!(batch, 2);
                }
                let mut input = Input {
                    movement: match step {
                        0..=4 => [0, 1],
                        5..=8 => [0, -1],
                        _ => [0, 0],
                    },
                    jump: step == 2,
                    command: match step {
                        11 => Some(Command::Inventory),
                        12 => Some(Command::CreativeAssign(0, 2)),
                        13 => Some(Command::Close),
                        14 => Some(Command::Inventory),
                        15 => Some(Command::CreativePick(0, false)),
                        16 => {
                            let mut targets = Spread::CREATIVE_ONE;
                            let held = slot.explorer.pack.cursor.unwrap_or(Stack::one(1));
                            for i in 3..6 {
                                assert!(targets.visit(Slot::Belt(i), held, None));
                            }
                            Some(Command::Spread(targets))
                        }
                        17 => Some(Command::Close),
                        27 => Some(Command::Toss),
                        _ => None,
                    },
                    slot: if step > 13 { 2 } else { 0 },
                    pitch: -1.4,
                    ..Default::default()
                };
                if step == 23 {
                    let [x, y, z] = slot.player.feet;
                    input.edit = Some(Edit::Mine([
                        x.floor() as i32,
                        y.floor() as i32 - 1,
                        z.floor() as i32,
                    ]));
                }
                if !fresh {
                    input.command = None;
                }
                if step == 2 {
                    if fresh {
                        host.input(&id, input).unwrap();
                        driver.submit(input).unwrap();
                    }
                    input = Input::default();
                }
                host.input(&id, input).unwrap();
                driver.submit(input).unwrap();
                if step == 23 && batch > 0 {
                    // Look away after the click. Both authorities must still
                    // apply the original edit exactly once.
                    let turn = Input {
                        edit: None,
                        pitch: 1.2,
                        ..input
                    };
                    host.input(&id, turn).unwrap();
                    driver.submit(turn).unwrap();
                }
                let feet = slot.player.feet;
                let _ = driver.preview_feet(slot.world, *slot.player, slot.explorer);
                assert_eq!(slot.player.feet, feet);
                fresh = batch != 0;
                for offset in 0..batch {
                    let remote = host.advance();
                    let local = slot.advance(&mut driver);
                    let frame = host.frame(&id, &mut cursor).unwrap();
                    assert_eq!(local.tick, frame.tick);
                    assert_eq!(slot.life.time, frame.simulation_clock);
                    assert_eq!(slot.player.feet, frame.player.feet);
                    assert_eq!(json!(slot.explorer.pack), json!(frame.explorer.pack));
                    let events = |tick: &rustcraft_net::Tick| {
                        tick.actions
                            .iter()
                            .map(|a| {
                                json!([
                                    a.sequence,
                                    format!("{:?}", a.command),
                                    a.changed,
                                    a.dimension
                                ])
                            })
                            .collect::<Vec<_>>()
                    };
                    assert_eq!(events(&local), events(&remote));
                    let expected = usize::from(offset == 0 && matches!(step, 11..=17 | 27));
                    assert_eq!(
                        local.actions.iter().filter(|a| a.command.is_some()).count(),
                        expected
                    );
                    if step == 16 {
                        let held = slot.explorer.pack.cursor;
                        assert_eq!(held.is_some(), mode == Mode::Creative);
                        assert_eq!(slot.explorer.pack.items.belt[3..6], [held; 3]);
                    }
                    if step == 23 && mode == Mode::Creative {
                        assert_eq!(slot.player.pitch, 1.2);
                        let cell = local.actions.iter().find_map(|a| a.changed).unwrap();
                        assert_eq!(
                            local
                                .effects
                                .changed_cells
                                .iter()
                                .filter(|&&c| c == cell)
                                .count(),
                            1
                        );
                        assert_eq!(local.effects.owner_hit.unwrap().0, cell);
                    }
                    for patch in &frame.patches {
                        let pos = ChunkPos {
                            x: patch.x,
                            z: patch.z,
                        };
                        let edits = slot
                            .world
                            .column_edits(pos)
                            .map(|(i, b)| (i, b.state_id()))
                            .collect::<BTreeMap<_, _>>();
                        for (i, state) in &patch.cells {
                            assert_eq!(edits.get(i), Some(state));
                        }
                    }
                    rows.push(json!([
                        fps,
                        mode,
                        local.tick,
                        slot.life.time,
                        slot.player.feet,
                        slot.player.slot,
                        slot.explorer.pack.items.belt,
                        events(&local),
                        frame.patches
                    ]));
                    step += 1;
                }
            }
        }
        for mode in [Mode::Survival, Mode::Hardcore] {
            death_trace(fps, mode, &mut rows);
        }
    }
    serde_json::to_string(&rows).unwrap()
}

// Start on the last tick of a lethal burn. A catch-up draw at the
// death screen must spend one respawn request and never replay the drop.
fn death_trace(fps: u32, mode: Mode, rows: &mut Vec<serde_json::Value>) {
    use rustcraft_net::{Cursor, LocalSession};
    use rustcraft_survival::life::{Body, Explorer};
    use rustcraft_voxel::player::Player;

    let mut world = World::with_generator(71, Generator::CURRENT);
    let mut actor = Explorer::default();
    actor.mode = mode;
    actor.owner = 71;
    actor.vitals.health = 1;
    actor.vitals.fire_ticks = 20;
    actor.pack.items.belt[0] = Some(Stack::one(264));
    let mut player = Player::at_spawn(&mut world);
    let simulation = Simulation::new(71, Generator::CURRENT, mode).unwrap();
    let mut reference = LocalSession::new(simulation, player, actor.clone()).unwrap();
    let mut cursor = Cursor::default();
    let mut slot = SlotState {
        player: &mut player,
        explorer: &mut actor,
        life: &mut Life::default(),
        world: &mut world,
        parked: &mut BTreeMap::new(),
        other_life: &mut BTreeMap::new(),
    };
    let mut driver = slot.open().unwrap();
    let mut elapsed = 0.;
    let mut step = 0;
    while step < 4 {
        let request = step == 2;
        let input = Input {
            command: request.then_some(Command::Respawn),
            ..Default::default()
        };
        driver.submit(input).unwrap();
        reference.submit(input).unwrap();
        let dt = if request { 0.4 } else { 1. / fps as f32 };
        for _ in 0..frame_ticks(&mut elapsed, dt) {
            let tick = slot.advance(&mut driver);
            let other = reference.advance();
            assert_eq!(tick.actions.len(), usize::from(step == 2));
            assert_eq!(tick.actions.len(), other.actions.len());
            assert_eq!(tick.tick, other.tick);
            let view = reference.read(&mut cursor);
            assert_eq!(slot.player.feet, view.player.feet);
            let alive = step >= 2 && mode == Mode::Survival;
            let drops = |life: &Life| {
                life.entities
                    .iter()
                    .filter_map(|e| match e.body {
                        Body::Drop(stack) => Some(stack),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            };
            let dropped = drops(slot.life);
            assert_eq!(dropped, [Stack::one(264)]);
            assert_eq!(drops(view.life), dropped);
            for explorer in [&*slot.explorer, view.explorer] {
                assert_eq!(explorer.vitals.health > 0, alive);
                assert_eq!(explorer.journal.deaths, 1);
                assert_eq!(explorer.pack.items.belt[0], None);
            }
            rows.push(json!([
                fps,
                mode,
                "death",
                tick.tick,
                slot.player.feet,
                slot.explorer.vitals.health,
                tick.actions.len(),
                dropped
            ]));
            step += 1;
        }
    }
}

fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    println!("{}", trace());
}
