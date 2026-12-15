use super::*;

#[test]
fn head_surfaces_survive_a_reload_and_a_legacy_head_updates_in_place() {
    use rustcraft_voxel::{player::surface_distance, shape};
    let directions = [
        ("east", EAST, Block::PistonHeadEast),
        ("west", [-1, 0, 0], Block::PistonHeadWest),
        ("up", [0, 1, 0], Block::PistonHeadUp),
        ("down", DOWN, Block::PistonHeadDown),
        ("south", [0, 0, 1], Block::PistonHeadSouth),
        ("north", [0, 0, -1], Block::PistonHeadNorth),
    ];
    assert_eq!(Block::PistonHead.state_id(), 34);
    assert_eq!(Block::PistonHead.head_direction(), None);
    for (i, (name, d, expected)) in directions.into_iter().enumerate() {
        assert_eq!(expected.state_id(), 306 + i as u16);
        for piston in [Block::Piston, Block::StickyPiston] {
            let key = format!("{piston:?}/{name}");
            let mut w = World::new(85);
            let mut m = Machines::default();
            let at = |i| [15 + i * d[0], 114 + i * d[1], 15 + i * d[2]];
            let base = at(0);
            let head = at(1);
            let far = at(2);
            place(&mut w, &mut m, base, piston, d);
            place(&mut w, &mut m, at(-1), Block::Lever, d);
            place(&mut w, &mut m, head, Block::Stone, d);
            assert!(m.interact(&mut w, at(-1), 0));
            m.tick(&mut w, 0);
            assert_eq!(read(&mut w, head), expected, "{key}");
            assert_eq!(read(&mut w, far), Block::Stone);
            let mut bytes = Vec::new();
            w.snapshot().write_to(&mut bytes).unwrap();
            w = World::from_bytes(&bytes).unwrap();
            resume(&mut m);
            assert_eq!(read(&mut w, head), expected);
            assert_eq!(expected.head_direction(), Some(d));
            assert_eq!(expected.device_front(), None);
            assert_eq!(m.piston_owner(&mut w, head), Some(base));

            let parts = shape::at(expected, [Block::Air; 4], true);
            assert_eq!(
                parts.parts(),
                shape::at(expected, [Block::Air; 4], false).parts()
            );
            assert_eq!(parts.parts().len(), 2);
            // Cast from the base toward each of two positions on its face.
            // The central ray meets the rod immediately. The side ray
            // travels another three quarters of a block to the plate.
            for (lateral, depth) in [(0.5, 0.5), (0.125, 1.25)] {
                let origin =
                    std::array::from_fn(|k| base[k] as f32 + if d[k] == 0 { lateral } else { 0.5 });
                assert_eq!(
                    surface_distance(&mut w, head, origin, d.map(|n| n as f32)),
                    Some(depth),
                    "{key} at {lateral}"
                );
            }
            // This is how a 1.4 save represents the same extended piston.
            w.set(head[0], head[1], head[2], Block::PistonHead);
            resume(&mut m);
            let _ = m.take_changes().count();
            m.check_storage(&w);
            m.tick(&mut w, 1);
            assert_eq!(read(&mut w, head), expected, "{key} legacy");
            assert_eq!(read(&mut w, far), Block::Stone);
            assert_eq!(read(&mut w, at(3)), Block::Air);
            assert!(m.take_changes().any(|cell| cell == head));
            assert!(m.take_effects().is_empty());
            assert!(m.interact(&mut w, at(-1), 2));
            m.tick(&mut w, 2);
            let sticky = piston == Block::StickyPiston;
            assert_eq!(
                read(&mut w, head),
                if sticky { Block::Stone } else { Block::Air }
            );
            assert_eq!(
                read(&mut w, far),
                if sticky { Block::Air } else { Block::Stone }
            );
            record(
                "piston_head",
                key,
                json!({"material":34, "base":piston.launch_id(),
                "state":expected.state_id(),"direction":d,"plate_depth":0.75,
                "upgraded":true,"pulled":sticky}),
            );
        }
    }
}

#[test]
fn a_stale_base_does_not_retract_or_claim_another_pistons_head() {
    let base = [15, 116, 0];
    let head = [16, 116, 0];
    let switch = [14, 116, 0];
    for erase in [true, false] {
        let mut w = World::new(12);
        let mut m = Machines::default();
        place(&mut w, &mut m, base, Block::StickyPiston, EAST);
        place(&mut w, &mut m, switch, Block::Lever, EAST);
        assert!(m.interact(&mut w, switch, 0));
        m.tick(&mut w, 0);
        assert_eq!(m.piston_owner(&mut w, head), Some(base));
        // The checkpoint contains a stale extended node. The new plate,
        // facing across the row, clearly belongs to a different stroke.
        w.set(16, 116, 0, Block::PistonHeadNorth);
        w.set(17, 116, 0, Block::Stone);
        resume(&mut m);
        assert_eq!(m.piston_owner(&mut w, head), None);
        if erase {
            place(&mut w, &mut m, base, Block::Air, EAST);
        } else {
            m.check_storage(&w);
            assert!(m.interact(&mut w, switch, 1));
        }
        m.tick(&mut w, 1);
        assert_eq!(m.signal(base), 0);
        assert_eq!(read(&mut w, head), Block::PistonHeadNorth);
        assert_eq!(w.get(17, 116, 0), Block::Stone);
    }
}
