//! Exercise both owner paths without a window. The browser test loads a
//! wasm-bindgen build of this example and compares it to native stdout.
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
    }
    serde_json::to_string(&rows).unwrap()
}

fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    println!("{}", trace());
}
