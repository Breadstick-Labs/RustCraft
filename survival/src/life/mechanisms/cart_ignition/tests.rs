use super::*;
use rustcraft_voxel::Generator;

const WATCH: [Point; 1] = [[8.5, 116., 12.]];
const START: Point = [8.5, 116.5, 8.5];

fn scene(carts: &[(VehicleKind, i32)]) -> (World, Life) {
    let mut w = World::with_generator(11, Generator::End);
    let mut life = Life::default();
    life.rules.pvp = true;
    for x in 8..=15 {
        w.set(x, 115, 8, Block::Stone);
        w.set(x, 116, 8, Block::RailEastWest);
    }
    for &(kind, x) in carts {
        life.fleet
            .launch(&mut w, kind, [x, 116, 8], [1., 0., 0.])
            .unwrap();
    }
    (w, life)
}

fn arrow(life: &mut Life, speed: f32, hot: bool) -> u64 {
    let id = life.launch_projectile(START, [speed, 0., 0.], 262, Some(3));
    if hot {
        life.entities.last_mut().unwrap().form = Form::Arrow { fire_ticks: 100 };
    }
    id
}

#[test]
fn pvp_respects_the_nearest_cart_without_shielding_a_closer_player() {
    for hot in [false, true] {
        for (cart, player, shield) in [(9, 10.5, true), (10, 9.5, false)] {
            let (mut w, mut life) = scene(&[(VehicleKind::TntCart, cart)]);
            arrow(&mut life, 2.5, hot);
            let hits = life.hit_arrows(&mut w, &[(4, [player, 116., 8.5])]);
            life.dispenser_flight(&mut w, &WATCH, &[]);
            assert_eq!(hits.is_empty(), shield);
            assert_eq!(life.blasts.len(), usize::from(hot && shield));
            assert_eq!(life.fleet.views().count(), usize::from(!shield));
        }
    }
}

#[test]
fn either_arrow_stops_at_the_chest_even_with_tnt_further_down_the_track() {
    for hot in [false, true] {
        // Insert the far cart first so storage order cannot decide the hit.
        for x in [10, 12] {
            let (mut w, mut life) =
                scene(&[(VehicleKind::TntCart, x), (VehicleKind::ChestCart, 9)]);
            let id = arrow(&mut life, 2.2, hot);
            life.alchemy.payloads.insert(id, Stack::one(262));
            life.tick(&mut w, &WATCH);
            assert!(!life.throwers.contains_key(&id));
            assert!(!life.alchemy.payloads.contains_key(&id));
            assert!(!life.entities.iter().any(|e| e.id == id));
            assert!(life.blasts.is_empty());
            life.tick(&mut w, &WATCH);
            assert!(life.blasts.is_empty());
            assert_eq!(
                life.fleet.views().map(|v| v.kind).collect::<Vec<_>>(),
                vec![VehicleKind::TntCart]
            );
        }
    }
}

#[test]
fn cold_dispenser_arrow_breaks_stationary_tnt_once_without_a_blast() {
    let (mut w, mut life) = scene(&[(VehicleKind::TntCart, 9)]);
    life.launch_projectile(START, [3., 0., 0.], 262, None);
    life.tick(&mut w, &WATCH);
    assert!(life.blasts.is_empty());
    assert_eq!(life.fleet.views().count(), 0);
    assert_eq!(
        life.entities
            .iter()
            .filter(|e| matches!(
                e.body,
                Body::Drop(Stack {
                    id: 407,
                    count: 1,
                    ..
                })
            ))
            .count(),
        1
    );
}

#[test]
fn primed_cart_shot_preserves_slope_and_upper_and_lower_supports() {
    let (mut w, mut life) = scene(&[(VehicleKind::TntCart, 9)]);
    w.set(9, 116, 8, Block::ActiveActivatorRailEastWest);
    w.set(10, 116, 8, Block::RailUpEast);
    w.set(11, 116, 8, Block::Dirt);
    w.set(11, 117, 8, Block::RailEastWest);
    assert!(life.fleet.tick_explosives(&w, &WATCH, 1).is_empty());
    arrow(&mut life, 2.5, true);
    life.tick(&mut w, &WATCH);
    assert_eq!(life.blasts.len(), 1);
    assert_eq!(w.get(10, 115, 8), Block::Stone);
    assert_eq!(w.get(10, 116, 8), Block::RailUpEast);
    assert_eq!(w.get(11, 116, 8), Block::Dirt);
    assert_eq!(w.get(11, 117, 8), Block::RailEastWest);
}

#[test]
fn skeleton_arrow_stops_at_a_cart_before_the_wall() {
    for hot in [false, true] {
        let (mut w, mut life) = scene(&[(VehicleKind::TntCart, 9)]);
        w.set(10, 116, 8, Block::Stone);
        life.entity(
            START,
            Body::Missile {
                arrow: true,
                velocity: [2.5, 0., 0.],
            },
            1,
        );
        life.entities.last_mut().unwrap().form = Form::Arrow {
            fire_ticks: if hot { 100 } else { 0 },
        };
        life.tick(&mut w, &WATCH);
        assert_eq!(life.blasts.len(), usize::from(hot));
        assert_eq!(life.fleet.views().count(), 0);
        assert!(life.lodged_arrows.is_empty());
    }
}

#[test]
fn fast_fire_shot_cannot_prime_tnt_a_tick_after_crossing_a_wall_or_cart() {
    for item in [51, 377] {
        for wall in [true, false] {
            let (mut w, mut life) = scene(&[(VehicleKind::TntCart, 12)]);
            if wall {
                w.set(9, 116, 8, Block::Stone);
            } else {
                life.fleet
                    .launch(&mut w, VehicleKind::ChestCart, [9, 116, 8], [1., 0., 0.])
                    .unwrap();
            }
            let id = life.launch_projectile(START, [2.2, 0., 0.], item, None);
            life.tick(&mut w, &WATCH);
            assert!(!life.entities.iter().any(|e| e.id == id));
            life.tick(&mut w, &WATCH);
            assert!(life.blasts.is_empty());
            let (_, fuse) = life
                .fleet
                .occupied_views()
                .find(|(v, _)| v.kind == VehicleKind::TntCart)
                .unwrap();
            assert_eq!(fuse.flashes(), 0, "item {item}, wall {wall}");
        }
    }
}

#[test]
fn observer_sweep_reserves_only_the_first_contact_for_the_defender() {
    for (cart, player_x, shield) in [(9, 10.5, true), (10, 9.5, false)] {
        let (mut w, mut life) = scene(&[(VehicleKind::ChestCart, cart)]);
        let mut defender = Explorer {
            owner: 4,
            ..Explorer::default()
        };
        let mut player = Player::new(w.seed());
        player.feet = [player_x, 116., 8.5];
        let id = arrow(&mut life, 2.5, true);
        life.tick_players(&mut w, [(&defender, &player)]);
        let pending = life.arrow_flights.get(&id).and_then(|f| f.pending);
        assert_eq!(pending, (!shield).then_some((life.time, defender.owner)));
        assert_eq!(life.fleet.views().count(), usize::from(!shield));
        life.tick_avatar(&mut w, &mut defender, &mut player, false);
        assert_eq!(defender.vitals.health, if shield { 20 } else { 15 });
    }
}

#[test]
fn ghast_and_blaze_shots_reach_only_the_first_cart_and_keep_the_ghast_blast() {
    for (kind, source) in [
        (ShotKind::SmallFireball, Creature::Blaze),
        (ShotKind::Fireball, Creature::Ghast),
    ] {
        for shield in [false, true] {
            let (mut w, mut life) = scene(&[(VehicleKind::TntCart, 12)]);
            life.rules.difficulty = Difficulty::Normal;
            if shield {
                life.fleet
                    .launch(&mut w, VehicleKind::ChestCart, [9, 116, 8], [1., 0., 0.])
                    .unwrap();
            }
            life.entity(
                START,
                Body::Shot {
                    kind,
                    velocity: [5., 0., 0.],
                },
                1,
            );
            let id = life.next_id;
            life.arrow_flights.entry(id).or_default().source = Some((99, source));
            life.tick(&mut w, &WATCH);
            assert!(!life.arrow_flights.contains_key(&id));
            assert!(!life.entities.iter().any(|e| e.id == id));
            let (_, fuse) = life
                .fleet
                .occupied_views()
                .find(|(v, _)| v.kind == VehicleKind::TntCart)
                .unwrap();
            assert_eq!(fuse.flashes() != 0, !shield, "{kind:?}");
            assert_eq!(life.blasts.len(), usize::from(kind == ShotKind::Fireball));
        }
    }
}

#[test]
fn hot_live_arrow_looks_airborne_until_it_lodges() {
    let (mut w, mut life) = scene(&[]);
    w.set(11, 116, 8, Block::Stone);
    let id = arrow(&mut life, 1.5, true);
    life.tick(&mut w, &WATCH);
    assert!(
        life.entities
            .iter()
            .any(|e| e.id == id && e.form.fire_ticks() > 0)
    );
    let snapshot = |world: &Life| {
        world
            .visible(START)
            .into_iter()
            .find(|e| e.id == id && e.arrow_sample().is_some())
            .unwrap()
            .arrow_impact_age()
    };
    assert_eq!(snapshot(&life), None);
    life.tick(&mut w, &WATCH);
    assert_eq!(snapshot(&life), Some(0));
}

#[test]
fn diagonal_arrow_crosses_brief_fire_or_water_before_the_hull_only() {
    // Cross x=9, then z=8 just 0.1125 blocks later. The cart starts
    // at x=10.01. The full shot would also enter the cell at x=11.
    for mirror in [false, true] {
        let sign = if mirror { -1. } else { 1. };
        let axis = |x| if mirror { -1 - x } else { x };
        for (first, corner, behind, hot) in [
            (Block::Fire, Block::Water, Block::Fire, false),
            (Block::Water, Block::Fire, Block::Water, true),
            (Block::Fire, Block::Air, Block::Water, true),
            (Block::Water, Block::Air, Block::Fire, false),
        ] {
            let mut life = Life::default();
            let mut w = World::with_generator(11, Generator::End);
            w.set(axis(8), 116, axis(7), first);
            w.set(axis(9), 116, axis(7), corner);
            w.set(axis(11), 116, axis(8), behind);
            w.set(axis(10), 115, axis(8), Block::Stone);
            w.set(axis(10), 116, axis(8), Block::RailEastWest);
            life.fleet
                .launch(
                    &mut w,
                    VehicleKind::TntCart,
                    [axis(10), 116, axis(8)],
                    [sign, 0., 0.],
                )
                .unwrap();
            life.launch_projectile(
                [8.5 * sign, 116.5, 7.93 * sign],
                [2.8 * sign, 0., 0.32 * sign],
                262,
                None,
            );
            life.tick(&mut w, &WATCH);
            assert_eq!(life.fleet.views().count(), 0, "missed hull");
            assert_eq!(
                life.blasts.len(),
                usize::from(hot),
                "mirror={mirror} {first:?} {corner:?} {behind:?}"
            );
        }
    }
}

#[test]
fn crossing_a_grid_vertex_does_not_visit_the_side_cells() {
    let mut w = World::with_generator(11, Generator::End);
    w.set(0, 115, -1, Block::Fire);
    w.set(-1, 116, 0, Block::Water);
    let mut life = Life::default();
    let a = [-0.5, 115.5, -0.5];
    let b = [0.5, 116.5, 0.5];
    for (start, dest) in [(a, b), (b, a)] {
        life.launch_projectile(start, [0.; 3], 262, None);
        let arrow = life.entities.last_mut().unwrap();
        arrow.form = Form::Arrow { fire_ticks: 50 };
        heat_arrow(&mut w, life.environment.weather, arrow, dest);
        assert_eq!(arrow.form.fire_ticks(), 49);
    }
}

#[test]
fn flame_persists_until_exposed_to_rain_or_water() {
    use crate::environment::{Precipitation, Weather};
    let mut w = (1..=64)
        .map(World::new)
        .find(|w| Weather::Rain.local(w, 0, 0) == Some(Precipitation::Rain))
        .unwrap();
    let mut life = Life::default();
    let start = [0.5, 116.5, 0.5];
    life.launch_projectile(start, [0.; 3], 262, None);
    let arrow = life.entities.last_mut().unwrap();
    arrow.form = Form::Arrow {
        fire_ticks: u8::MAX,
    };
    w.set(0, 116, 0, Block::Air);
    w.set(0, 117, 0, Block::Stone);
    for _ in 0..300 {
        heat_arrow(&mut w, Weather::Rain, arrow, start);
    }
    assert_eq!(arrow.form.fire_ticks(), u8::MAX);
    w.set(0, 117, 0, Block::Air);
    heat_arrow(&mut w, Weather::Clear, arrow, start);
    assert_eq!(arrow.form.fire_ticks(), u8::MAX);
    heat_arrow(&mut w, Weather::Thunder, arrow, start);
    assert_eq!(arrow.form.fire_ticks(), 0);
    w.set(1, 116, 0, Block::Lava);
    heat_arrow(&mut w, Weather::Rain, arrow, [1.5, 116.5, 0.5]);
    assert_eq!(arrow.form.fire_ticks(), 100);
    w.set(2, 116, 0, Block::Water);
    heat_arrow(&mut w, Weather::Clear, arrow, [2.5, 116.5, 0.5]);
    assert_eq!(arrow.form.fire_ticks(), 0);
}
