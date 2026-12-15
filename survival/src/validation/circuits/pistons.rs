use super::*;

#[test]
fn all_states_survive_a_sticky_stroke_or_are_explicitly_displaced() {
    use Block::*;
    let mut w = World::new(12);
    for &b in Block::ALL {
        let mut m = Machines::default();
        let switch = [14, 116, 0];
        let head = [16, 116, 0];
        let end = [17, 116, 0];
        place(&mut w, &mut m, [15, 116, 0], StickyPiston, EAST);
        place(&mut w, &mut m, switch, Lever, EAST);
        // Test the material independently of any active circuit at that cell.
        w.set(16, 116, 0, b);
        w.set(17, 116, 0, Air);
        assert!(m.interact(&mut w, switch, 0));
        m.tick(&mut w, 0);
        let (response, front, far, restored) = match b.launch_id() {
            0 => ("empty", PistonHead, Air, Air),
            6 | 8..=11 | 18 | 31 | 32 | 37..=40 | 59 | 81 | 83 | 104..=106 | 111 | 115 | 124 => {
                ("displace", PistonHead, Air, Air)
            }
            7
            | 23
            | 25
            | 26
            | 34
            | 36
            | 49
            | 52
            | 54
            | 61..=64
            | 68
            | 71
            | 84
            | 90
            | 116
            | 117
            | 119
            | 120 => ("stop", b, Air, b),
            _ if matches!(b, HallCoffer | TideSeal | SunSeal) => ("stop", b, Air, b),
            _ => ("move", PistonHead, b, b),
        };
        assert_eq!(
            (read(&mut w, head), read(&mut w, end)),
            (front, far),
            "{b:?} push"
        );
        let effects = m.take_effects();
        if response == "displace" {
            assert_eq!(
                effects,
                [Effect::PistonDisplaced {
                    at: head,
                    block: b,
                    direction: EAST
                }],
                "{b:?}"
            );
        } else {
            assert!(effects.is_empty(), "{b:?}");
        }
        resume(&mut m);
        assert!(m.interact(&mut w, switch, 1));
        m.tick(&mut w, 1);
        assert_eq!(
            (read(&mut w, head), read(&mut w, end)),
            (restored, Air),
            "{b:?} pull"
        );
        assert!(m.take_effects().is_empty(), "{b:?} duplicate harvest");
        record(
            "piston",
            b.state_id(),
            json!({"name":format!("{b:?}"),"material":b.launch_id(),"response":response}),
        );
    }
}

#[test]
fn a_sticky_retraction_leaves_an_extended_crossing_piston_intact() {
    let mut w = World::new(12);
    let mut m = Machines::default();
    let sticky = [15, 116, 0];
    let first = [14, 116, 0];
    let second = [17, 116, -1];
    place(&mut w, &mut m, sticky, Block::StickyPiston, EAST);
    place(&mut w, &mut m, first, Block::Lever, EAST);
    place(&mut w, &mut m, [17, 116, 0], Block::Piston, [0, 0, 1]);
    place(&mut w, &mut m, second, Block::Lever, EAST);
    for (t, switch) in [first, second, first, second].into_iter().enumerate() {
        assert!(m.interact(&mut w, switch, t as u64));
        m.tick(&mut w, t as u64);
        assert_eq!(read(&mut w, [17, 116, 0]), Block::PistonSouth);
        assert_eq!(
            read(&mut w, [17, 116, 1]) == Block::PistonHead,
            (1..=2).contains(&t)
        );
        assert_eq!(
            read(&mut w, [16, 116, 0]),
            if t < 2 { Block::PistonHead } else { Block::Air }
        );
        resume(&mut m);
    }
    record(
        "control",
        "crossed",
        json!({"material":29,"pull_extended":false}),
    );
}

#[test]
fn push_limit_is_atomic_in_six_directions() {
    let mut w = World::new(37);
    for d in [EAST, [-1, 0, 0], DOWN, [0, 1, 0], [0, 0, 1], [0, 0, -1]] {
        let at = |i| [15 + d[0] * i, 110 + d[1] * i, 15 + d[2] * i];
        for count in [1, 12, 13] {
            let mut m = Machines::default();
            for i in 1..=14 {
                let [x, y, z] = at(i);
                w.set(x, y, z, if i <= count { Block::Stone } else { Block::Air });
            }
            place(&mut w, &mut m, at(0), Block::Piston, d);
            place(&mut w, &mut m, at(-1), Block::Lever, d);
            assert!(m.interact(&mut w, at(-1), 0));
            m.tick(&mut w, 0);
            assert_eq!(read(&mut w, at(0)).device_front(), Some(d));
            for i in 1..=14 {
                let expected = if count <= 12 && i == 1 {
                    Block::PistonHead
                } else if i <= count + i32::from(count <= 12) {
                    Block::Stone
                } else {
                    Block::Air
                };
                assert_eq!(
                    read(&mut w, at(i)),
                    expected,
                    "{d:?} length {count} index {i}"
                );
            }
            record(
                "stroke",
                format!("{d:?}/{count}"),
                json!({"material":33,"blocks":count,"extended":m.signal(at(0))>0}),
            );
        }
    }
}
