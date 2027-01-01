use super::record;
use rustcraft_voxel::{
    Block, World,
    machines::{Cell, Effect, Machines},
};
use serde_json::json;

const EAST: Cell = [1, 0, 0];
const DOWN: Cell = [0, -1, 0];

const SIDES: [(&str, Cell); 4] = [
    ("east", EAST),
    ("west", [-1, 0, 0]),
    ("north", [0, 0, -1]),
    ("south", [0, 0, 1]),
];

fn seam(d: Cell, i: i32) -> Cell {
    let axis = |sign| match sign {
        1 => 15 + i,
        -1 => -16 - i,
        _ => 0,
    };
    [axis(d[0]), 116, axis(d[2])]
}

fn place(world: &mut World, circuits: &mut Machines, p: Cell, block: Block, facing: Cell) {
    world.set(p[0], p[1], p[2], block);
    circuits.edit(world, p, facing.map(|n| n as f32), DOWN);
}

fn resume(circuits: &mut Machines) {
    *circuits = serde_json::from_slice(&serde_json::to_vec(circuits).unwrap()).unwrap();
}

fn read(world: &mut World, [x, y, z]: Cell) -> Block {
    world.get(x, y, z)
}

// Both the piston and relay fixtures put the lever two cells from the sensor.
fn sensor_two_blocks_away(block: Block) -> Option<(Block, u8)> {
    use Block::*;
    let (active, strength) = match block.with_waterlogged(false) {
        SculkSensor => (SculkSensorActive, 12),
        CalibratedSculkSensor => (CalibratedSculkSensorActive, 14),
        CalibratedSculkSensorEast => (CalibratedSculkSensorEastActive, 14),
        CalibratedSculkSensorSouth => (CalibratedSculkSensorSouthActive, 14),
        CalibratedSculkSensorWest => (CalibratedSculkSensorWestActive, 14),
        _ => return None,
    };
    Some((active.with_waterlogged(block.is_waterlogged()), strength))
}

#[test]
fn saves_and_orphaned_inventories_keep_coordinate_order() {
    let mut cells = Vec::new();
    for x in [-17, -16, 15, 16] {
        for y in [102, 107] {
            for z in [-17, 16] {
                cells.push([x, y, z]);
            }
        }
    }
    let mut world = World::new(666);
    let mut devices = Machines::default();
    let mut expected = Vec::new();
    for (i, &p) in cells.iter().enumerate().rev() {
        place(&mut world, &mut devices, p, Block::Dispenser, EAST);
        assert!(devices.load_dispenser(&mut world, p, 35, i as u64, 64));
        world.set(p[0], p[1], p[2], Block::Bedrock);
        expected.push((p, 35, i as u64, 1));
    }
    expected.reverse();

    let saved = serde_json::to_vec(&devices).unwrap();
    let table = serde_json::to_value(&devices).unwrap();
    let positions: Vec<_> = table["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| &row[0])
        .collect();
    assert_eq!(json!(positions), json!(cells));
    resume(&mut devices);
    assert_eq!(serde_json::to_vec(&devices).unwrap(), saved);
    devices.check_storage(&world);
    assert_eq!(devices.take_spills(), expected);
    devices.check_storage(&world);
    assert!(devices.is_empty() && devices.take_spills().is_empty());
}

// Each switch and receiver straddles a chunk boundary. Exercise both
// ordering directions on each axis so sorted work queues cannot mask a bug.
#[test]
fn every_source_operates_each_receiver_once_and_releases() {
    use Block::*;
    let mut world = World::new(647);
    for input in [
        Lever,
        StoneButton,
        StonePlate,
        WoodPlate,
        DetectorRail,
        RedstoneTorch,
        RedstoneWire,
        Repeater,
    ] {
        for output in [
            RedstoneWire,
            Repeater,
            Tideglass,
            PoweredRail,
            WoodDoor,
            IronDoor,
            Trapdoor,
            FenceGate,
            Piston,
            StickyPiston,
            Dispenser,
            NoteBlock,
            Tnt,
        ] {
            for (name, direction) in SIDES {
                exercise_pair(&mut world, input, output, name, direction);
            }
        }
    }
}

#[derive(Default)]
struct Trace {
    on: Option<u64>,
    off: Option<u64>,
    events: Vec<u64>,
    active: Vec<bool>,
    peak: u8,
}

impl Trace {
    fn observe(&mut self, tick: u64, power: u8, case: &str) {
        if power > 0 {
            assert!(self.off.is_none(), "{case} repeated at {tick}");
            self.on.get_or_insert(tick);
            self.peak = self.peak.max(power);
        } else if self.on.is_some() {
            self.off.get_or_insert(tick);
        }
    }

    fn verify(&self, input: Block, output: Block, case: &str) {
        use Block::*;
        let start = if matches!(input, RedstoneTorch | Repeater) {
            2
        } else {
            0
        };
        let stop = match input {
            StonePlate | WoodPlate | DetectorRail | StoneButton => 20,
            Repeater => 14,
            _ => 12,
        };
        let delay = if output == Repeater { 2 } else { 0 };
        if output != Tnt {
            assert_eq!(
                (self.on, self.off),
                (Some(start + delay), Some(stop + delay)),
                "{case}"
            );
        }
        let expected = match output {
            NoteBlock => vec![start],
            Dispenser => vec![start + 4],
            _ => vec![],
        };
        assert_eq!(self.events, expected, "{case}");
    }
}

// The signal alone does not prove the actual block changed.
fn receiver_active(
    world: &mut World,
    output: Block,
    load: Cell,
    front: Cell,
    case: &str,
) -> Option<bool> {
    use Block::*;
    let b = read(world, load);
    if output == Repeater {
        let facing = std::array::from_fn(|i| front[i] - load[i]);
        assert_eq!(b.repeater_output_face(), Some(facing), "{case}");
    } else {
        assert_eq!(b.launch_id(), output.launch_id(), "{case}");
    }
    Some(match output {
        WoodDoor | IronDoor => {
            let upper = read(world, [load[0], load[1] + 1, load[2]]);
            assert!(upper.is_upper_door() && !b.is_upper_door(), "{case}");
            assert_eq!(upper.launch_id(), b.launch_id(), "{case}");
            assert_eq!(upper.is_open_door(), b.is_open_door(), "{case}");
            b.is_open_door()
        }
        Trapdoor => b.is_open_trapdoor(),
        FenceGate => b.is_open_gate(),
        Piston | StickyPiston => {
            let head = read(world, front);
            assert!(
                head == Air
                    || head.head_direction() == Some(std::array::from_fn(|i| front[i] - load[i])),
                "{case}"
            );
            head.is_piston_head()
        }
        Tideglass => {
            assert!(matches!(b.emission(), 0 | 15), "{case}");
            b.emission() == 15
        }
        PoweredRail => b == ActiveRail,
        RedstoneWire => b == LitWire,
        Repeater => b.launch_id() == 94,
        NoteBlock | Dispenser => return None, // One-shot effects are recorded separately.
        _ => panic!("unexpected receiver {case}"),
    })
}

fn exercise_pair(world: &mut World, input: Block, output: Block, name: &str, d: Cell) {
    use Block::*;
    let case = format!("{input:?}/{output:?}/{name}");
    let mut m = Machines::default();
    let cell = |i| seam(d, i);
    for i in -1..=3 {
        let [x, y, z] = cell(i);
        world.set(x, y, z, Air);
        world.set(x, y + 1, z, Air);
    }
    let source = cell(0);
    let load = cell(1);
    let switch = if matches!(input, RedstoneWire | Repeater) {
        place(world, &mut m, cell(-1), Lever, d);
        cell(-1)
    } else {
        source
    };
    place(world, &mut m, source, input, d);
    place(world, &mut m, load, output, d);
    if output == Dispenser {
        for _ in 0..2 {
            assert!(m.load_dispenser(world, load, 4, 0, 64));
        }
    }
    match input {
        StonePlate | WoodPlate | DetectorRail => {
            m.contact(world, source, input == DetectorRail, input == WoodPlate, 0)
        }
        RedstoneTorch => (),
        _ => assert!(m.interact(world, switch, 0)),
    }
    let mut trace = Trace::default();
    let strength = if input == RedstoneWire && output == RedstoneWire {
        14
    } else {
        15
    };
    for t in 0..=24 {
        if t == 12 {
            match input {
                Lever | RedstoneWire | Repeater => assert!(m.interact(world, switch, t)),
                RedstoneTorch => place(world, &mut m, source, Air, d),
                _ => (),
            }
        }
        m.tick(world, t);
        for effect in m.take_effects() {
            match effect {
                Effect::Note { at, pitch: 0 } if output == NoteBlock => assert_eq!(at, load),
                Effect::Dispense {
                    at,
                    item: 4,
                    meta: 0,
                    direction,
                } if output == Dispenser => {
                    assert_eq!(at, cell(2));
                    assert_eq!(direction, d);
                }
                e => panic!("{case} tick {t}: {e:?}"),
            }
            trace.events.push(t);
        }
        if t == 1 || t == 13 {
            resume(&mut m);
        }
        if output != Tnt {
            let power = m.signal(load);
            assert!(
                power == 0 || power == strength,
                "{case} tick {t}, power {power}"
            );
            trace.observe(t, power, &case);
            if (t == 8 || t == 24)
                && let Some(active) = receiver_active(world, output, load, cell(2), &case)
            {
                assert_eq!(active, t == 8, "{case} tick {t}");
                trace.active.push(active);
            }
        }
    }
    trace.verify(input, output, &case);
    if output == Tnt {
        let start = if matches!(input, RedstoneTorch | Repeater) {
            2
        } else {
            0
        };
        assert_eq!(read(world, load), Air, "{case}");
        assert_eq!(
            m.primed(24).collect::<Vec<_>>(),
            vec![(load, 56 + start)],
            "{case}"
        );
    }
    record(
        "circuit",
        case,
        json!({
            "source":input.launch_id(), "receiver":output.launch_id(), "direction":name,
            "on":trace.on,"off":trace.off,"peak":trace.peak,
            "active":trace.active, "events":trace.events,"fuses":m.primed(24).count()
        }),
    );
}

#[test]
fn a_pressed_button_cannot_be_retriggered_until_release() {
    let mut w = World::new(64);
    let mut m = Machines::default();
    let p = [0, 116, 0];
    place(&mut w, &mut m, p, Block::StoneButton, EAST);
    let mut pulse = 0;
    for t in 0..=42 {
        if [0, 1, 19, 21].contains(&t) {
            assert!(m.interact(&mut w, p, t));
        }
        m.tick(&mut w, t);
        if t == 19 {
            resume(&mut m);
        }
        if t < 21 && m.signal(p) > 0 {
            pulse += 1;
        }
        assert_eq!(
            m.signal(p),
            if t < 20 || (21..41).contains(&t) {
                15
            } else {
                0
            },
            "tick {t}"
        );
    }
    record(
        "timing",
        "button",
        json!({"material":77,"pulse_ticks":pulse}),
    );
}

#[test]
fn a_power_edge_overrides_the_previous_hand_setting() {
    let mut w = World::new(64);
    for b in [Block::WoodDoor, Block::Trapdoor, Block::FenceGate] {
        let mut m = Machines::default();
        let p = [15, 116, 1];
        let lever = [16, 116, 1];
        place(&mut w, &mut m, p, b, EAST);
        place(&mut w, &mut m, lever, Block::Lever, EAST);
        let mut positions = Vec::new();
        for (t, (pressed, open)) in [
            (p, true),
            (lever, true),
            (lever, false),
            (lever, true),
            (p, false),
            (lever, false),
        ]
        .into_iter()
        .enumerate()
        {
            assert!(m.interact(&mut w, pressed, t as u64));
            m.tick(&mut w, t as u64);
            let block = read(&mut w, p);
            let actual = block.is_open_door() || block.is_open_trapdoor() || block.is_open_gate();
            assert_eq!(actual, open, "{b:?}, tick {t}");
            positions.push(actual);
            resume(&mut m);
        }
        record(
            "control",
            format!("{b:?}"),
            json!({"material":b.launch_id(),"open":positions}),
        );
    }
}

#[test]
fn clearing_the_head_space_retries_a_jammed_powered_piston() {
    let mut w = World::new(64);
    for b in [Block::Piston, Block::StickyPiston] {
        let mut m = Machines::default();
        let p = [15, 116, 1];
        let lever = [14, 116, 1];
        let head = [16, 116, 1];
        place(&mut w, &mut m, p, b, EAST);
        place(&mut w, &mut m, lever, Block::Lever, EAST);
        place(&mut w, &mut m, head, Block::Obsidian, EAST);
        assert!(m.interact(&mut w, lever, 0));
        m.tick(&mut w, 0);
        assert_eq!(read(&mut w, head), Block::Obsidian);
        resume(&mut m);
        place(&mut w, &mut m, head, Block::Air, EAST);
        m.tick(&mut w, 1);
        let extended = read(&mut w, head) == Block::PistonHeadEast;
        assert!(extended, "{b:?}");
        assert!(m.interact(&mut w, lever, 2));
        m.tick(&mut w, 2);
        assert_eq!(read(&mut w, head), Block::Air);
        record(
            "control",
            format!("{b:?}"),
            json!({"material":b.launch_id(),"unblocked":extended}),
        );
    }
}

mod above;
mod conduction;
mod device_sounds;
mod heads;
mod mounts;
mod pistons;
mod settling;
mod signals;
mod switches;
