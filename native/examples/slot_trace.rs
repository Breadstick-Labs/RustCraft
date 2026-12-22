//! Exercise both owner paths without a window. The browser test loads a
//! wasm-bindgen build of this example and compares it to native stdout.
use rustcraft_net::{Edit, Input, Simulation, SlotState};
use rustcraft_survival::{
    life::{Command, Life},
    progress::Mode,
};
use rustcraft_voxel::{ChunkPos, Generator, World};
use serde_json::json;
use std::collections::BTreeMap;

#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
pub fn trace() -> String {
    let id = [9; 32];
    let mut rows = Vec::new();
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
        for step in 0..40 {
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
            for _ in 0..if step == 2 { 2 } else { 1 } {
                host.input(&id, input).unwrap();
                driver.submit(input).unwrap();
                input = Input::default();
            }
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
                    .map(|a| json!([a.sequence, a.command, a.changed, a.dimension]))
                    .collect::<Vec<_>>()
            };
            assert_eq!(events(&local), events(&remote));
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
                local.tick,
                slot.life.time,
                slot.player.feet,
                slot.player.slot,
                slot.explorer.pack.items.belt,
                events(&local),
                frame.patches
            ]));
        }
    }
    serde_json::to_string(&rows).unwrap()
}

fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    println!("{}", trace());
}
