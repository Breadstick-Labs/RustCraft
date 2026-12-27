use super::*;
use rustcraft_voxel::portals;

const GATE: Cell = [8, 116, 8];

fn layer(nether: bool, rotated: bool) -> (Life, World) {
    let (mut life, mut world) = arena();
    if nether {
        world = World::with_generator(world.seed(), world.generator().nether());
        for z in 3..=12 {
            for x in 3..=12 {
                world.set(x, 115, z, Block::Stone);
                for y in 116..=120 {
                    world.set(x, y, z, Block::Air);
                }
            }
        }
    }
    for ([x, y, z], block) in portals::gate_layout(GATE) {
        let (x, z) = if rotated { (z, x) } else { (x, z) };
        world.set(x, y, z, block);
    }
    life.gates.push(GATE);
    (life, world)
}

fn launch(life: &mut Life, at: Point, velocity: Point) -> u64 {
    let id = life.cast_wind(at, velocity, Some(29));
    let e = life.entities.last_mut().unwrap();
    e.age = 4;
    e.body = Body::Shot {
        kind: ShotKind::WindCharge,
        velocity,
    };
    id
}

fn advance(life: &mut Life, world: &mut World) {
    life.tick(world, &[[11.5, 116., 11.5]]);
}

fn pass(life: &mut Life, world: &mut World) -> WindPassage {
    advance(life, world);
    assert!(life.arrow_flights.is_empty());
    let mut arrivals = life.wind_passages(world);
    assert_eq!(arrivals.len(), 1);
    assert!(life.wind_passages(world).is_empty());
    arrivals.pop().unwrap()
}

#[test]
fn the_transit_tick_counts_once_and_turns_with_the_exit() {
    for (source, dest) in [(false, false), (true, false), (false, true), (true, true)] {
        let (mut src, mut w) = layer(false, source);
        let (mut dst, v) = layer(true, dest);
        let mut start = [8.5, 117., 9.5];
        let mut velocity = FORWARD;
        if source {
            start.swap(0, 2);
            velocity.swap(0, 2);
        }
        launch(&mut src, start, velocity);
        pass(&mut src, &mut w).arrive_loaded(&mut dst, &v);
        let dst = reload(&dst);
        let (e, arrived) = bolt(&dst);
        assert_eq!(e.at, [8.5, 117., 8.5]);
        let flight = dst.arrow_flights[&e.id];
        assert_eq!(flight.wind_owner(), Some(29));
        assert_eq!(flight.wind_start([0.; 3]), e.at);
        assert_eq!(
            arrived,
            if source == dest {
                velocity
            } else {
                [-velocity[2], velocity[1], velocity[0]]
            }
        );
        assert_eq!(e.age, 5);
    }
}

#[test]
fn the_charge_body_can_graze_a_gate_but_an_earlier_collision_wins() {
    for (gap, blocked, enters) in [
        (0.12, false, true),
        (0.16, false, false),
        (0.12, true, false),
    ] {
        let (mut src, mut w) = layer(false, false);
        launch(&mut src, [8.5, 117., 10. + gap], FORWARD);
        if blocked {
            w.set(8, 117, 9, Block::Stone);
        }
        advance(&mut src, &mut w);
        assert_eq!(src.wind_passages(&w).len(), usize::from(enters));
        assert_eq!(src.arrow_flights.is_empty(), enters || blocked);
    }
}

#[test]
fn a_foreign_breeze_id_cannot_shield_a_local_creature_after_restart() {
    let (mut src, mut w) = layer(false, false);
    let (mut dst, mut v) = layer(true, false);
    dst.entity([8.5, 116., 6.5], Body::Creature(Creature::Cow), 10);
    let cow = dst.entities[0].id;
    let id = launch(&mut src, [8.5, 117., 9.5], FORWARD);
    let f = src.arrow_flights.get_mut(&id).unwrap();
    f.source = Some((cow, Creature::Breeze));
    f.wind = None;
    pass(&mut src, &mut w).arrive_loaded(&mut dst, &v);
    let mut dst = reload(&dst);
    let (e, _) = bolt(&dst);
    let f = dst.arrow_flights[&e.id];
    assert_eq!(f.source, None);
    assert_eq!(f.wind_owner(), None);
    assert!(f.wind.is_none());
    for _ in 0..3 {
        advance(&mut dst, &mut v);
    }
    assert_eq!(dst.entities.iter().find(|e| e.id == cow).unwrap().health, 9);
    assert!(dst.arrow_flights.is_empty());
}

#[test]
fn lingering_inside_refreshes_delay_and_clear_turns_allow_reentry() {
    let (mut src, mut w) = layer(false, false);
    let (mut dst, mut v) = layer(true, false);
    let id = launch(&mut src, [8.5, 117., 9.2], [0., 0., -0.15]);
    let f = src.arrow_flights.get_mut(&id).unwrap();
    f.wind = Some(Origin::Dispenser);
    f.deflected = Some(37);
    pass(&mut src, &mut w).arrive_loaded(&mut dst, &v);
    let id = bolt(&dst).0.id;
    for i in 0..11 {
        dst = reload(&dst);
        let f = dst.arrow_flights[&id];
        assert_eq!(f.wind_owner(), Some(37));
        assert!(matches!(f.wind, Some(Origin::Dispenser)));
        assert!(
            matches!(
                (i, f.crossed),
                (0, Some(ReturnDelay::Two))
                    | (1..=9, Some(ReturnDelay::One))
                    | (10, Some(ReturnDelay::Ready))
            ),
            "{i} {:?}",
            f.crossed
        );
        advance(&mut dst, &mut v);
        assert!(dst.wind_passages(&v).is_empty());
    }
    dst.entities.iter_mut().find(|e| e.id == id).unwrap().body = Body::Shot {
        kind: ShotKind::WindCharge,
        velocity: [0., 0., 1.],
    };
    pass(&mut dst, &mut v).arrive_loaded(&mut src, &w);
    let (e, _) = bolt(&src);
    assert_eq!(src.arrow_flights[&e.id].wind_owner(), Some(37));
}

#[test]
fn lost_sources_and_invalid_delays_cannot_be_replayed() {
    let (mut src, mut w) = layer(false, false);
    launch(&mut src, [8.5, 117., 9.5], FORWARD);
    advance(&mut src, &mut w);
    assert_eq!(src.wind_departures.len(), 1);
    assert!(reload(&src).wind_passages(&w).is_empty());
    w.set(8, 116, 8, Block::Air);
    assert!(src.wind_passages(&w).is_empty());
    assert!(serde_json::from_str::<ReturnDelay>(r#""Three""#).is_err());
}

#[test]
fn crossing_keeps_owner_pvp_and_peaceful_immunity_after_reload() {
    for (wild, pvp, target, hit) in [
        (false, true, 29, false),
        (false, false, 42, false),
        (false, true, 42, true),
        (true, true, 42, false),
    ] {
        let (mut src, mut w) = layer(false, false);
        let (mut dst, mut v) = layer(true, false);
        dst.rules.pvp = pvp;
        dst.rules.difficulty = Difficulty::Peaceful;
        let id = launch(&mut src, [8.5, 117., 9.5], FORWARD);
        if wild {
            let f = src.arrow_flights.get_mut(&id).unwrap();
            f.wind = None;
            f.source = Some((1, Creature::Breeze));
        }
        pass(&mut src, &mut w).arrive_loaded(&mut dst, &v);
        let mut dst = reload(&dst);
        let (mut actor, mut p) = player(target, 6.5);
        for _ in 0..3 {
            dst.tick_players(&mut v, [(&actor, &p)]);
            dst.tick_avatar(&mut v, &mut actor, &mut p, false);
        }
        assert_eq!(actor.vitals.health, if hit { 19 } else { 20 });
        assert_eq!(dst.arrow_flights.is_empty(), hit || wild);
    }
}

#[test]
fn a_fast_exit_cannot_tunnel_past_a_wall_and_bursts_only_at_the_destination() {
    let (mut src, mut w) = layer(false, false);
    let (mut dst, mut v) = layer(true, false);
    for world in [&mut w, &mut v] {
        world.set(8, 117, 7, Block::Stone);
        world.set(9, 117, 7, Block::Bell);
    }
    launch(&mut src, [8.5, 117., 9.25], [0., 0., -1.5]);
    pass(&mut src, &mut w).arrive_loaded(&mut dst, &v);
    assert!(src.notes.is_empty() && dst.notes.is_empty());
    assert_eq!(bolt(&dst).0.at, [8.5, 117., 8.5]);
    advance(&mut dst, &mut v);
    assert!(dst.arrow_flights.is_empty());
    assert_eq!(dst.notes.iter().filter(|n| n.at == [9, 117, 7]).count(), 1);
}
