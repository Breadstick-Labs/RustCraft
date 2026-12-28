use super::*;
use crate::{
    Stack,
    life::{Aim, Command, Explorer},
};
use Block::*;

const PART: Cell = [15, 116, 0];
const FLOOR: Cell = [15, 115, 0];
const SWITCH: Cell = [14, 116, 0];
const EAST: [f32; 3] = [1., 0., 0.];

fn device(life: &mut Life, w: &mut World, p: Cell, b: Block) {
    put(w, p, b);
    life.machines.edit(w, p, EAST, [0, -1, 0]);
}

fn use_at(life: &mut Life, w: &mut World, a: &mut Explorer, slot: usize, target: Cell) {
    let aim = Aim {
        feet: [15.5, 116., 3.5],
        direction: EAST,
        hit: Some((target, if target == PART { [15, 116, 1] } else { PART })),
        can_place: true,
        slot,
    };
    life.act(w, a, aim, false, Some(Command::Use));
}

fn pickups(life: &Life) -> Vec<Stack> {
    life.entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(stack) => Some(stack),
            _ => None,
        })
        .collect()
}

#[test]
fn a_pour_cannot_reset_the_next_owners_button_or_eject_their_cargo() {
    for (old, item) in [
        (RedstoneWire, 331),
        (Repeater, 356),
        (RedstoneTorch, 76),
        (Lever, 69),
        (StoneButton, 77),
        (Torch, 50),
    ] {
        for (new, id) in [(StoneButton, 77), (Dispenser, 23)] {
            let (mut w, mut life) = fresh(Generator::CURRENT);
            put(&mut w, FLOOR, Stone);
            put(&mut w, [14, 115, 0], Stone);
            device(&mut life, &mut w, PART, old);
            device(&mut life, &mut w, SWITCH, Lever);
            let rear = matches!(old, RedstoneWire | Repeater);
            if rear || matches!(old, Lever | StoneButton) {
                assert!(
                    life.machines
                        .interact(&mut w, if rear { SWITCH } else { PART }, 0)
                );
            }
            // The old button has a deadline at 20. A repeater is waiting
            // on its first edge and the replacement can have its own timer.
            step(&mut w, &mut life);
            let mut first = Explorer::default();
            let mut second = Explorer::default();
            first.pack.items.belt[0] = Some(Stack::one(326));
            second.pack.items.belt[0] = Some(Stack::one(id));
            if new == Dispenser {
                second.pack.items.belt[1] = Some(Stack::one(264));
            }
            use_at(&mut life, &mut w, &mut first, 0, FLOOR);
            assert_eq!(first.pack.items.belt[0], Some(Stack::one(325)));
            assert_eq!(read(&mut w, PART), Water);
            assert_eq!(life.machines.signal(PART), 0);
            assert_eq!(pickups(&life), [Stack::one(item)]);
            if rear {
                assert!(life.machines.interact(&mut w, SWITCH, 1));
            }
            use_at(&mut life, &mut w, &mut second, 0, FLOOR);
            use_at(&mut life, &mut w, &mut second, 1, PART);
            assert_eq!(second.pack.items.belt[..2], [None, None]);
            restore(&mut w, &mut life);
            let mut delivery = None;
            let mut high = vec![];
            for tick in 2..=22 {
                if new == Dispenser && tick == 3 {
                    assert!(life.machines.interact(&mut w, SWITCH, 2));
                }
                step(&mut w, &mut life);
                let stacks = pickups(&life);
                if stacks.contains(&Stack::one(264)) {
                    delivery.get_or_insert(tick);
                }
                if new == Dispenser {
                    assert_eq!(read(&mut w, PART).device_front(), Some([1, 0, 0]));
                    assert_eq!(stacks.len(), 1 + usize::from(tick >= 7));
                } else if life.machines.signal(PART) != 0 {
                    high.push(tick);
                }
                assert_eq!(stacks.iter().filter(|s| s.id == item).count(), 1);
            }
            if new == Dispenser {
                assert_eq!(delivery, Some(7));
            } else {
                assert_eq!(high, (2..21).collect::<Vec<_>>());
            }
            record(
                "wash_replace",
                format!("{old:?}/{new:?}"),
                json!({"material":old.launch_id(),"drops":pickups(&life),
                    "delivery":delivery,"high_ticks":high.len()}),
            );
        }
    }
}

#[test]
fn a_pickup_from_an_older_checkpoint_does_not_own_a_rebuilt_cell() {
    for (item, prior) in [
        (50, 50),
        (77, 77),
        (23, 77),
        (223, 50),
        (50, 223),
        (223, 223),
    ] {
        let (mut w, mut life) = fresh(Generator::CURRENT);
        put(&mut w, FLOOR, Stone);
        let mut a = Explorer::default();
        a.pack.items.belt[0] = Some(Stack::one(item));
        use_at(&mut life, &mut w, &mut a, 0, FLOOR);
        if item == 23 {
            a.pack.items.belt[1] = Some(Stack::one(264));
        }
        if !matches!(item, 50 | 223) {
            use_at(&mut life, &mut w, &mut a, 1, PART);
        }

        life.environment.detached.push((PART, Stack::one(prior)));
        restore(&mut w, &mut life);
        step(&mut w, &mut life);
        assert_eq!(pickups(&life), [Stack::one(prior)]);
        match item {
            50 | 223 => assert_eq!(life.nearest_light(NEAR), Some(PART)),
            77 => assert_eq!(read(&mut w, PART), DownButton),
            _ => assert_eq!(read(&mut w, PART).device_front(), Some([1, 0, 0])),
        }
    }
}

#[test]
fn a_second_chamber_needs_its_own_delay_after_the_last_supply_is_cut() {
    for (side, inlet) in [("side", [15, 116, 1]), ("above", [15, 117, 0])] {
        for mode in ["continuous", "swap", "gap"] {
            let (mut w, mut life) = fresh(Generator::CURRENT);
            let old = [15, 116, -1];
            for at in [old, PART, inlet] {
                around(&mut w, at);
            }
            device(&mut life, &mut w, PART, StoneButton);
            device(&mut life, &mut w, [16, 116, 0], NoteBlock);
            assert!(life.machines.interact(&mut w, PART, 0));
            assert!(life.change(&mut w, old, Water));
            for _ in 0..3 {
                step(&mut w, &mut life);
            }
            if mode == "continuous" {
                assert!(life.change(&mut w, inlet, Water));
            }
            assert!(life.change(&mut w, old, Air));
            if mode == "gap" {
                step(&mut w, &mut life);
            }
            if mode != "continuous" {
                assert!(life.change(&mut w, inlet, Water));
            }
            restore(&mut w, &mut life);
            let mut wash = None;
            while life.time < 23 {
                step(&mut w, &mut life);
                let wet = read(&mut w, PART).is_water();
                if wet && wash.is_none() {
                    wash = Some(life.time);
                    restore(&mut w, &mut life);
                }
                assert_eq!(life.machines.signal(PART) == 0, wet);
                assert_eq!(life.machines.signal([16, 116, 0]) == 0, wet);
                assert_eq!(pickups(&life).len(), usize::from(wet));
            }
            let expected = match mode {
                "continuous" => 5,
                "swap" => 8,
                _ => 9,
            };
            assert_eq!(wash, Some(expected));
            assert_eq!(pickups(&life), [Stack::one(77)]);
            record(
                "wash_inlet",
                format!("{side}/{mode}"),
                json!({"material":77, "washed_at":wash, "drops":pickups(&life)}),
            );
        }
    }
}

#[test]
fn a_retracting_head_reopens_an_empty_or_occupied_outlet_on_the_same_schedule() {
    for old in [Air, RedstoneWire, Repeater] {
        let (mut w, mut life) = fresh(Generator::CURRENT);
        let inlet = [15, 116, 1];
        let lever = [13, 116, 0];
        around(&mut w, inlet);
        put(&mut w, [13, 115, 0], Stone);
        device(&mut life, &mut w, PART, old);
        device(&mut life, &mut w, SWITCH, Piston);
        device(&mut life, &mut w, lever, Lever);
        assert!(life.change(&mut w, inlet, Water));
        step(&mut w, &mut life);
        assert!(life.machines.interact(&mut w, lever, 1));
        step(&mut w, &mut life);
        assert_eq!(read(&mut w, PART).launch_id(), 34);
        assert!(life.machines.interact(&mut w, lever, 2));
        life.tick(&mut w, &[NEAR]);
        assert_eq!(read(&mut w, PART), Air);
        restore(&mut w, &mut life);
        for tick in 1..=5 {
            step(&mut w, &mut life);
            assert_eq!(read(&mut w, PART).is_water(), tick == 5, "{old:?} {tick}");
        }
        assert_eq!(
            pickups(&life),
            crate::placement::pick(old).into_iter().collect::<Vec<_>>()
        );
    }
}

#[test]
fn lost_support_is_saved_before_a_renderer_polls_the_change() {
    for actuator in [Piston, Trapdoor] {
        for (part, item) in [
            (StoneButton, 77),
            (Lever, 69),
            (RedstoneTorch, 76),
            (Repeater, 356),
            (Torch, 50),
        ] {
            let (mut w, mut life) = fresh(Generator::CURRENT);
            let lever = [13, 115, 0];
            if actuator == Piston {
                put(&mut w, [13, 114, 0], Stone);
                device(&mut life, &mut w, [14, 115, 0], Piston);
                device(&mut life, &mut w, lever, Lever);
                assert!(life.machines.interact(&mut w, lever, 0));
                step(&mut w, &mut life);
            } else {
                device(&mut life, &mut w, FLOOR, Trapdoor);
            }
            assert!(read(&mut w, FLOOR).is_solid());
            device(&mut life, &mut w, PART, part);
            step(&mut w, &mut life);
            if actuator == Piston {
                assert!(life.machines.interact(&mut w, lever, life.time));
                life.tick(&mut w, &[NEAR]);
            } else {
                use_at(&mut life, &mut w, &mut Explorer::default(), 0, FLOOR);
            }
            assert!(!read(&mut w, FLOOR).is_solid());
            restore(&mut w, &mut life);
            for _ in 0..3 {
                step(&mut w, &mut life);
            }
            assert_eq!(read(&mut w, PART), Air);
            assert_eq!(life.machines.signal(PART), 0);
            assert_eq!(pickups(&life), [Stack::one(item)]);
            record(
                "wash_support",
                format!("{actuator:?}/{part:?}"),
                json!({"material":part.launch_id(), "drops":pickups(&life)}),
            );
        }
    }
}

#[test]
fn switch_bucket_sources_displace_buttons_once_and_never_replace_plates() {
    for id in [77, 178, 206, 70, 72, 179, 207, 208] {
        for meta in 0..if matches!(id, 72 | 206) { 13 } else { 1 } {
            let b = Block::from_item(id, meta).unwrap();
            let button = b.circuit_id() == 77;
            for (bucket, source) in [(326, Water), (327, Lava)] {
                let (mut w, mut life) = fresh(Generator::CURRENT);
                put(&mut w, FLOOR, Stone);
                device(&mut life, &mut w, PART, b);
                if button {
                    assert!(life.machines.interact(&mut w, PART, 0));
                    step(&mut w, &mut life);
                    assert_eq!(life.machines.signal(PART), 15);
                }
                let mut player = Explorer::default();
                player.pack.items.belt[0] = Some(Stack::one(bucket));
                use_at(&mut life, &mut w, &mut player, 0, FLOOR);
                let want = if button { source } else { b };
                assert_eq!(read(&mut w, PART), want, "{source:?} {b:?}");
                assert_eq!(
                    player.pack.items.belt[0],
                    Some(Stack::one(if button { 325 } else { bucket }))
                );
                assert_eq!(life.machines.signal(PART), 0);
                let drops = pickups(&life);
                if button {
                    assert_eq!(drops, [Stack { id, meta, count: 1 }]);
                    // The pour creates the drop immediately. Its first
                    // world turn determines whether it survives contact.
                    step(&mut w, &mut life);
                    if source == Lava {
                        assert!(pickups(&life).is_empty());
                    } else {
                        assert_eq!(pickups(&life), drops);
                    }
                } else {
                    assert!(drops.is_empty());
                }
            }
        }
    }
}

#[test]
fn switch_streams_respect_pending_pulses_and_the_actual_fluid_delay() {
    for b in [
        StoneButton,
        PolishedBlackstoneButton,
        CherryButton,
        StonePlate,
        WoodPlate,
        PolishedBlackstonePressurePlate,
        CherryPressurePlate,
        LightWeightedPressurePlate,
        HeavyWeightedPressurePlate,
    ] {
        let button = b.circuit_id() == 77;
        for (g, source, delay) in [
            (Generator::CURRENT, Water, 5),
            (Generator::CURRENT, Lava, 30),
            (Generator::Nether, Lava, 10),
        ] {
            for inlet in [[16, 116, 0], [15, 117, 0]] {
                let (mut w, mut life) = fresh(g);
                around(&mut w, PART);
                around(&mut w, inlet);
                device(&mut life, &mut w, PART, b);
                device(&mut life, &mut w, SWITCH, NoteBlock);
                assert!(life.change(&mut w, inlet, source));
                for _ in 0..delay - 2 {
                    step(&mut w, &mut life);
                }
                // The pulse would run past the wave. A removed switch must
                // release its neighbor even when the timer has been restored.
                if button {
                    assert!(life.machines.interact(&mut w, PART, life.time));
                } else {
                    life.machines.contact(&mut w, PART, false, false, life.time);
                }
                step(&mut w, &mut life);
                let power = if matches!(b.launch_id(), 207 | 208) {
                    1
                } else {
                    15
                };
                assert_eq!(
                    life.machines.signal(PART),
                    power,
                    "{b:?} {source:?} {inlet:?}"
                );
                assert_eq!(life.machines.adjacent(&mut w, SWITCH), power);
                assert_eq!(life.machines.signal(SWITCH), 15);
                let ingot = Stack::one(644);
                if button && source == Lava {
                    life.drop_stack([15.5, 116., 0.5], ingot);
                }
                restore(&mut w, &mut life);
                step(&mut w, &mut life);
                if button {
                    let wet = read(&mut w, PART);
                    assert_eq!(
                        wet.launch_id(),
                        if source == Water { 8 } else { 10 },
                        "{b:?} {source:?} {inlet:?}"
                    );
                    assert_eq!(life.machines.signal(PART), 0);
                    assert_eq!(life.machines.adjacent(&mut w, SWITCH), 0);
                    assert_eq!(life.machines.signal(SWITCH), 0);
                    // The button is ordinary loot. Only the protected
                    // control survives a wave of lava at the same cell.
                    let survivor = if source == Lava {
                        ingot
                    } else {
                        crate::placement::pick(b).unwrap()
                    };
                    assert_eq!(pickups(&life), [survivor]);
                } else {
                    assert_eq!(read(&mut w, PART).mining_state(), b);
                    assert_eq!(life.machines.signal(PART), power);
                    assert!(pickups(&life).is_empty());
                }
            }
        }
    }
}
