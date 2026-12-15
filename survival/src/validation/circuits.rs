use super::record;
use rustcraft_voxel::{
    Block, World,
    machines::{Cell, Effect, Machines},
};
use serde_json::json;

const EAST: Cell = [1, 0, 0];
const DOWN: Cell = [0, -1, 0];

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

// A short workshop is rebuilt for each pair. The power path crosses a chunk
// boundary in both directions so a sorted queue cannot hide ordering bugs.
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
            for sign in [-1, 1] {
                let mut m = Machines::default();
                let d = [sign, 0, 0];
                let cell = |i| [if sign > 0 { 15 + i } else { -16 - i }, 116, 0];
                for i in -1..=3 {
                    for y in 116..=117 {
                        world.set(cell(i)[0], y, 0, Air);
                    }
                }
                let source = cell(0);
                let load = cell(1);
                let switch = if matches!(input, RedstoneWire | Repeater) {
                    place(&mut world, &mut m, cell(-1), Lever, d);
                    cell(-1)
                } else {
                    source
                };
                place(&mut world, &mut m, source, input, d);
                place(&mut world, &mut m, load, output, d);
                if output == Dispenser {
                    for _ in 0..2 {
                        assert!(m.load_dispenser(&mut world, load, 4, 0, 64));
                    }
                }
                match input {
                    StonePlate | WoodPlate | DetectorRail => m.contact(
                        &mut world,
                        source,
                        input == DetectorRail,
                        input == WoodPlate,
                        0,
                    ),
                    RedstoneTorch => (),
                    _ => assert!(m.interact(&mut world, switch, 0)),
                }
                let case = format!("{input:?}/{output:?}/{sign}");
                let mut pulses = Vec::new();
                let mut high = None;
                let mut low = None;
                let strength = if input == RedstoneWire && output == RedstoneWire {
                    14
                } else {
                    15
                };
                for t in 0..=24 {
                    if t == 12 {
                        match input {
                            Lever | RedstoneWire | Repeater => {
                                assert!(m.interact(&mut world, switch, t))
                            }
                            RedstoneTorch => place(&mut world, &mut m, source, Air, d),
                            _ => (),
                        }
                    }
                    m.tick(&mut world, t);
                    for effect in m.take_effects() {
                        match effect {
                            Effect::Note { at, pitch: 0 } if output == NoteBlock => {
                                assert_eq!(at, load)
                            }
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
                        pulses.push(t);
                    }
                    if t == 1 || t == 13 {
                        resume(&mut m);
                    }
                    if output == Tnt {
                        continue;
                    }
                    let signal = m.signal(load);
                    if signal > 0 {
                        assert_eq!(signal, strength, "{case} tick {t}");
                        assert!(low.is_none(), "{case} repeated at {t}");
                        high.get_or_insert(t);
                    } else if high.is_some() {
                        low.get_or_insert(t);
                    }
                    if t == 8 || t == 24 {
                        let on = t == 8;
                        let b = read(&mut world, load);
                        match output {
                            WoodDoor | IronDoor => {
                                let upper = read(&mut world, [load[0], 117, 0]);
                                assert!(upper.is_upper_door(), "{case}");
                                assert_eq!(upper.is_open_door(), on, "{case}");
                                assert_eq!(b.is_open_door(), on, "{case}");
                            }
                            Trapdoor => assert_eq!(b.is_open_trapdoor(), on, "{case}"),
                            FenceGate => assert_eq!(b.is_open_gate(), on, "{case}"),
                            Piston | StickyPiston => {
                                assert_eq!(read(&mut world, cell(2)) == PistonHead, on, "{case}")
                            }
                            Tideglass => {
                                assert_eq!(b.emission(), if on { 15 } else { 0 }, "{case}")
                            }
                            PoweredRail => assert_eq!(b == ActiveRail, on, "{case}"),
                            RedstoneWire => assert_eq!(b == LitWire, on, "{case}"),
                            Repeater => assert_eq!(b == PoweredRepeater, on, "{case}"),
                            _ => (),
                        }
                    }
                }
                let start = if matches!(input, RedstoneTorch | Repeater) {
                    2
                } else {
                    0
                };
                let stop = match input {
                    StonePlate | WoodPlate | DetectorRail => 10,
                    StoneButton => 20,
                    Repeater => 14,
                    _ => 12,
                };
                let delay = if output == Repeater { 2 } else { 0 };
                if output == Tnt {
                    assert_eq!(read(&mut world, load), Air, "{case}");
                    assert_eq!(
                        m.primed(24).collect::<Vec<_>>(),
                        vec![(load, (56 + start) as u8)],
                        "{case}"
                    );
                } else {
                    assert_eq!(
                        (high, low),
                        (Some(start + delay), Some(stop + delay)),
                        "{case}"
                    );
                }
                let expected = match output {
                    NoteBlock => vec![start],
                    Dispenser => vec![start + 4],
                    _ => vec![],
                };
                assert_eq!(pulses, expected, "{case}");
                record(
                    "circuit",
                    case,
                    json!({"source": input.launch_id(), "receiver":output.launch_id(),
                    "on":high,"off":low,"events":pulses,"fuses":m.primed(24).count()}),
                );
            }
        }
    }
}

#[test]
fn a_pressed_button_cannot_be_retriggered_until_release() {
    let mut w = World::new(64);
    let mut m = Machines::default();
    let p = [0, 116, 0];
    place(&mut w, &mut m, p, Block::StoneButton, EAST);
    for t in 0..=42 {
        if [0, 1, 19, 21].contains(&t) {
            assert!(m.interact(&mut w, p, t));
        }
        m.tick(&mut w, t);
        if t == 19 {
            resume(&mut m);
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
    record("timing", "button", json!({"material":77,"pulse_ticks":20}));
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
            assert_eq!(
                block.is_open_door() || block.is_open_trapdoor() || block.is_open_gate(),
                open,
                "{b:?}, tick {t}"
            );
            resume(&mut m);
        }
        record(
            "control",
            format!("{b:?}"),
            json!({"material":b.launch_id(),"edges":4}),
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
        assert_eq!(read(&mut w, head), Block::PistonHead, "{b:?}");
        assert!(m.interact(&mut w, lever, 2));
        m.tick(&mut w, 2);
        assert_eq!(read(&mut w, head), Block::Air);
        record(
            "control",
            format!("{b:?}"),
            json!({"material":b.launch_id(),"unblocked":true}),
        );
    }
}

mod pistons;
mod signals;
