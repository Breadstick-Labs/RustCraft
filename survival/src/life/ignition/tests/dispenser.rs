use super::*;

const DEVICE: Cell = [5, 116, 5];
// A lever on top also powers the cell above the target, firing a second dispenser.
const SWITCH: Cell = [5, 116, 6];
const NORTH: Point = [0., 0., -1.];

fn rig(block: Block, item: u16) -> (Life, World) {
    let (mut life, mut w, _) = setup();
    w.set(5, 116, 4, block);
    for (site, b) in [(DEVICE, Block::Dispenser), (SWITCH, Block::Lever)] {
        assert!(life.change(&mut w, site, b));
        life.machines.edit(&mut w, site, NORTH, [0, -1, 0]);
    }
    assert!(life.machines.load_dispenser(&mut w, DEVICE, item, 0, 1));
    assert!(life.machines.interact(&mut w, SWITCH, life.time));
    (life, w)
}

fn fire(life: &mut Life, w: &mut World) {
    for _ in 0..6 {
        life.time += 1;
        life.step_machines(w, &[]);
    }
    assert!(
        life.entities
            .iter()
            .all(|e| !matches!(e.body, Body::Drop(_)))
    );
    *life = serde_json::from_slice(&serde_json::to_vec(life).unwrap()).unwrap();
}

#[test]
fn flint_stays_in_the_magazine_and_only_wears_on_a_successful_spark() {
    let wet = Block::RedCandle.with_candles(3, false, true).unwrap();
    for (block, after, wear) in [
        (Block::Air, Block::Fire, 1),
        (Block::CandleCake, Block::LitCandleCake, 1),
        (
            Block::RedCandle,
            Block::RedCandle.ignite_candle().unwrap(),
            1,
        ),
        (wet, wet, 0),
        (Block::Stone, Block::Stone, 0),
        (Block::LitCandleCake, Block::LitCandleCake, 0),
    ] {
        let (mut life, mut w) = rig(block, 259);
        fire(&mut life, &mut w);
        assert_eq!(at(&mut w, TARGET), after);
        assert!(life.machines.dispenser_stacks(DEVICE).eq([(259, wear, 1)]));
    }
    let (mut life, mut w) = rig(Block::Air, 259);
    w.set(5, 115, 4, Block::SoulSand);
    fire(&mut life, &mut w);
    assert_eq!(at(&mut w, TARGET), Block::SoulFire);
}

#[test]
fn charges_prime_without_erasing_the_outlet_but_flint_consumes_placed_tnt() {
    for block in [Block::Tnt, Block::UnstableTnt] {
        let (mut life, mut w) = rig(block, 259);
        fire(&mut life, &mut w);
        assert_eq!(at(&mut w, TARGET), Block::Air);
        assert!(life.machines.dispenser_stacks(DEVICE).eq([(259, 1, 1)]));
        assert!(
            life.machines
                .primed(life.time)
                .map(|(at, _)| at)
                .eq([TARGET])
        );
    }
    let (mut life, mut w) = rig(Block::Dispenser, 46);
    life.machines.edit(&mut w, TARGET, NORTH, [0, -1, 0]);
    assert!(life.machines.load_dispenser(&mut w, TARGET, 332, 0, 1));
    fire(&mut life, &mut w);
    assert_eq!(life.machines.signal(DEVICE), 15);
    assert_eq!(life.machines.signal(TARGET), 0);
    assert_eq!(at(&mut w, TARGET).launch_id(), 23);
    assert!(life.machines.dispenser_stacks(TARGET).eq([(332, 0, 1)]));
    assert!(life.machines.dispenser_stacks(DEVICE).next().is_none());
    let fuses: Vec<_> = life.machines.primed(life.time).collect();
    assert!(matches!(fuses.as_slice(), [(TARGET, 77..=80)]), "{fuses:?}");
}

#[test]
fn a_dispensed_charge_uses_an_ownerless_flight_and_ignites_the_first_wall() {
    let (mut life, mut w) = rig(Block::Air, 385);
    life.rules.mob_griefing = false;
    life.rules.difficulty = Difficulty::Peaceful;
    w.set(5, 116, 2, Block::Stone);
    fire(&mut life, &mut w);
    assert!(life.machines.dispenser_stacks(DEVICE).next().is_none());
    let shot = life
        .entities
        .iter()
        .find(|e| {
            matches!(
                e.body,
                Body::Shot {
                    kind: ShotKind::SmallFireball,
                    ..
                }
            )
        })
        .unwrap();
    assert_eq!(shot.at, center(TARGET));
    let flight = &life.arrow_flights[&shot.id];
    assert!(flight.mechanical_fire && flight.source.is_none());
    for _ in 0..4 {
        life.time += 1;
        life.step_spells(&mut w, &[wildlife::Observer::at(USE.feet)]);
    }
    assert_eq!(w.get(5, 116, 2), Block::Stone);
    assert_eq!(w.get(5, 116, 3), Block::Fire);
}
