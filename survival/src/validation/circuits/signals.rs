use super::*;
use crate::{
    Stack,
    life::{Body, Creature, Life},
};

#[test]
fn pressure_plates_distinguish_living_feet_from_loose_objects() {
    let mut w = World::new(44);
    for plate in [Block::StonePlate, Block::WoodPlate, Block::DetectorRail] {
        for (name, body) in [
            ("player", None),
            ("sheep", Some(Body::Creature(Creature::Sheep))),
            ("calf", Some(Body::Young(Creature::Cow))),
            ("pickup", Some(Body::Drop(Stack::one(4)))),
            (
                "egg",
                Some(Body::Thrown {
                    velocity: [0.; 3],
                    item: 344,
                }),
            ),
        ] {
            let p = [15, 116, 0];
            let feet = [15.5, 116., 0.5];
            let mut life = Life::default();
            life.rules.spawn_monsters = false;
            life.rules.spawn_animals = false;
            w.set(15, 115, 0, Block::Stone);
            place(&mut w, &mut life.machines, p, plate, EAST);
            if let Some(b) = body {
                life.entity(feet, b, 10);
                life.tick(&mut w, &[[17.5, 116., 0.5]]);
            } else {
                life.tick(&mut w, &[feet]);
            }
            let active = life.machines.signal(p) > 0;
            let living = matches!(name, "player" | "sheep" | "calf");
            assert_eq!(
                active,
                plate == Block::WoodPlate || (plate == Block::StonePlate && living),
                "{plate:?}/{name}"
            );
            record(
                "contact",
                format!("{plate:?}/{name}"),
                json!({"material":plate.launch_id(),"active":active}),
            );
        }
    }
}

#[test]
fn repeater_settings_retime_short_inputs_and_ignore_the_sides() {
    let mut w = World::new(55);
    let p = [15, 116, 15];
    for d in [EAST, [-1, 0, 0], [0, 0, 1], [0, 0, -1]] {
        let back = [15 - d[0], 116, 15 - d[2]];
        let front = [15 + d[0], 116, 15 + d[2]];
        let side = [15 + d[2], 116, 15 + d[0]];
        for setting in 0..4 {
            let delay = 2 * (setting + 1);
            let mut m = Machines::default();
            place(&mut w, &mut m, p, Block::Repeater, d);
            place(&mut w, &mut m, front, Block::Tideglass, d);
            for lever in [side, back] {
                place(&mut w, &mut m, lever, Block::Lever, d);
                assert!(m.interact(&mut w, lever, 0));
            }
            for _ in 0..setting {
                assert!(m.interact(&mut w, p, 0));
            }
            let mut ticks = Vec::new();
            for t in 0..=delay * 2 + 1 {
                if t == 1 {
                    assert!(m.interact(&mut w, back, 1));
                }
                m.tick(&mut w, t);
                if t == 1 || t == delay {
                    resume(&mut m);
                }
                assert_eq!(m.signal(side), 15);
                let expected = if (delay..delay * 2).contains(&t) {
                    15
                } else {
                    0
                };
                assert_eq!(
                    read(&mut w, front).emission(),
                    expected,
                    "{d:?} delay {delay} tick {t}"
                );
                if m.signal(p) > 0 {
                    ticks.push(t);
                }
            }
            assert_eq!(ticks, (delay..2 * delay).collect::<Vec<_>>());
            record(
                "repeater",
                format!("{d:?}/{}", setting + 1),
                json!({"material":93,"delay_ticks":ticks[0],"pulse_ticks":ticks.len()}),
            );
        }
    }
}

#[test]
fn a_gauge_reads_each_wire_strength_and_traction_expires_after_eight_links() {
    let mut w = World::new(42);
    for material in [Block::RedstoneWire, Block::PoweredRail] {
        let mut m = Machines::default();
        let at = |i| [-18 + i, 116, 0];
        for i in 1..=17 {
            place(&mut w, &mut m, at(i), material, EAST);
            if material == Block::RedstoneWire {
                place(&mut w, &mut m, [-18 + i, 116, 1], Block::Tideglass, EAST);
            }
        }
        place(&mut w, &mut m, at(0), Block::Lever, EAST);
        let mut levels = vec![];
        for tick in 0..=1 {
            assert!(m.interact(&mut w, at(0), tick));
            m.tick(&mut w, tick);
            for i in 1..=17 {
                let level = if tick == 1 || (material == Block::PoweredRail && i > 9) {
                    0
                } else {
                    16u8.saturating_sub(i as u8)
                };
                assert_eq!(m.signal(at(i)), level, "{material:?} cell {i} tick {tick}");
                if material == Block::RedstoneWire {
                    assert_eq!(w.get(-18 + i, 116, 1).emission(), level);
                }
                if tick == 0 {
                    levels.push(m.signal(at(i)));
                }
            }
            resume(&mut m);
        }
        record(
            "line",
            format!("{material:?}"),
            json!({"material":material.launch_id(),"levels":levels}),
        );
    }
}

#[test]
fn removing_an_attached_switch_releases_its_load_through_an_opaque_support() {
    let mut w = World::new(42);
    for (support, conducts) in [
        (Block::Stone, true),
        (Block::Planks, true),
        (Block::Glass, false),
        (Block::Slab, false),
        (Block::Leaves, false),
        (Block::Fence, false),
        (Block::Air, false),
    ] {
        let mut m = Machines::default();
        // Keep the switch level with the piston to exclude quasi-power.
        let lever = [14, 116, 0];
        let p = [16, 116, 0];
        let head = [17, 116, 0];
        place(&mut w, &mut m, [15, 116, 0], support, EAST);
        place(&mut w, &mut m, p, Block::Piston, EAST);
        w.set(14, 116, 0, Block::Lever);
        m.edit(&mut w, lever, [0., 0., 1.], EAST);
        m.tick(&mut w, 0);
        assert!(m.interact(&mut w, lever, 1));
        m.tick(&mut w, 1);
        assert_eq!(
            read(&mut w, head) == Block::PistonHead,
            conducts,
            "{support:?} active"
        );
        place(&mut w, &mut m, lever, Block::Air, EAST);
        m.tick(&mut w, 2);
        assert_eq!(read(&mut w, head), Block::Air, "{support:?} removed");
        record(
            "support",
            format!("{support:?}"),
            json!({"material":support.launch_id(),"conducts":conducts}),
        );
    }
}
