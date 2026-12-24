use super::*;
use rustcraft_voxel::vehicles::VehicleKind;

// A water cell and a straight run of rail suffice for every hull. Only
// the empty fleet is cloned, so no case can inherit a previous ticket.
fn pickup_world() -> World {
    let mut w = World::new(61);
    w.set(0, 115, 0, Block::Water);
    for z in -2..=3 {
        w.set(5, 114, z, Block::Stone);
        w.set(5, 115, z, Block::Rail);
    }
    w
}

fn pickup_fixture(w: &mut World, kind: VehicleKind) -> Life {
    let mut life = Life::default();
    let origin = if kind.boat() {
        [0, 115, 0]
    } else {
        [5, 115, 0]
    };
    life.fleet.launch(w, kind, origin, [0., 0., 1.]).unwrap();
    if !kind.boat() {
        assert!(life.fleet.pickup_candidates().next().is_none());
        let [x, y, z] = life.fleet.views().next().unwrap().at;
        life.fleet.push_carts([x, y, z - 0.85], [x, y, z - 0.55]);
        life.time += 1;
        life.fleet
            .tick(w, &mut life.machines, &[[x, y, z]], life.time);
        assert!(
            life.fleet.views().next().unwrap().at[2] > z + 0.1,
            "{kind:?}"
        );
    }
    life
}

#[test]
fn every_supported_mob_boards_and_reloads_on_each_hull_and_a_rolling_cart() {
    use Creature::*;
    let riders: Vec<_> = [
        Chicken, Pig, Wolf, Cow, Sheep, Mooshroom, Zombie, Skeleton, Villager,
    ]
    .into_iter()
    .flat_map(|c| [Body::Creature(c), Body::Young(c)])
    .chain([Body::SaddledPig])
    .collect();
    let mut w = pickup_world();
    for item in [328, 333].into_iter().chain(621..=641) {
        let kind = VehicleKind::from_item(item).unwrap();
        assert_eq!(kind.item(), item);
        let pair = matches!(item, 333 | 632..=641);
        assert_eq!(kind.seat_count(), if pair { 2 } else { 1 });
        let empty = pickup_fixture(&mut w, kind);
        let view = empty.fleet.views().next().unwrap();
        let front = view.seat(0).unwrap();
        for (index, &body) in riders.iter().enumerate() {
            let mut life = empty.clone();
            life.entity(view.at, body, 5);
            let mob = life.entities[0].id;
            life.ride_passengers(&mut w, &[view.at]);
            assert_eq!(life.passengers.len(), 1, "{kind:?} {body:?}");
            let ticket = life.passengers[&mob];
            assert_eq!(life.entities[0].at, front);

            // Renew existing claims only. Repeating pickup here could hide
            // a lost ticket by issuing another one to the same nearby mob.
            let bytes = serde_json::to_vec(&life).unwrap();
            let mut life: Life = serde_json::from_slice(&bytes).unwrap();
            life.sync_passengers();
            assert_eq!(
                life.passengers.get(&mob),
                Some(&ticket),
                "{kind:?} {body:?}"
            );
            assert_eq!(life.fleet.rider_kind(ticket), Some(kind));
            assert_eq!(life.fleet.rider_position(ticket), Some(front));
            assert_eq!(life.entities[0].at, front);
            assert_eq!(
                serde_json::to_value(life.entities[0].body).unwrap(),
                serde_json::to_value(body).unwrap()
            );

            if pair {
                let (human, at) = life.fleet.board_boat(&mut w, view.id, life.time).unwrap();
                life.sync_passengers();
                assert_ne!(human, ticket);
                assert_eq!(at, front);
                assert_eq!(life.fleet.rider_position(human), Some(front));
                assert_eq!(life.fleet.rider_position(ticket), view.seat(1));
                assert_eq!(life.entities[0].at, view.seat(1).unwrap());
                life.fleet.dismount(human);
                life.sync_passengers();
                assert_eq!(life.fleet.rider_position(human), None);
                assert_eq!(life.entities[0].at, front);
            }

            life.entity(view.at, riders[(index + 1) % riders.len()], 5);
            life.ride_passengers(&mut w, &[view.at]);
            assert_eq!(
                life.passengers.len(),
                kind.seat_count(),
                "{kind:?} {body:?}"
            );
            assert_eq!(life.fleet.rider_position(ticket), Some(front));
            if kind.boat() {
                assert!(life.fleet.board_boat(&mut w, view.id, life.time).is_none());
            } else {
                assert!(life.fleet.board_cart(&mut w, view.id, life.time).is_none());
            }
            if pair {
                let second = life.entities[1].id;
                let rear = life.passengers[&second];
                assert_ne!(rear, ticket);
                assert_eq!(life.fleet.rider_position(rear), view.seat(1));
                assert_eq!(life.entities[1].at, view.seat(1).unwrap());
                life.entities[0].health = 0;
                life.sync_passengers();
                assert_eq!(life.passengers.len(), 1);
                assert_eq!(life.passengers[&second], rear);
                assert_eq!(life.fleet.rider_position(ticket), None);
                assert_eq!(life.fleet.rider_position(rear), Some(front));
                assert_eq!(life.entities[1].at, front);
            }
        }

        // Normal survival saves keep the saddle separate from the pig.
        // A pig already carrying a rider cannot itself be picked up.
        let mut life = empty;
        life.entity(view.at, Body::Creature(Pig), 5);
        let pig = life.entities[0].id;
        life.saddles.insert(pig, Some((42, life.time)));
        life.ride_passengers(&mut w, &[view.at]);
        assert!(life.passengers.is_empty());
        life.saddles.insert(pig, None);
        life.ride_passengers(&mut w, &[view.at]);
        let ticket = life.passengers[&pig];
        let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        life.sync_passengers();
        assert_eq!(life.passengers.get(&pig), Some(&ticket));
        assert_eq!(life.saddles.get(&pig), Some(&None));
        assert!(
            life.visible(view.at)
                .iter()
                .any(|e| { e.id == pig && matches!(e.body, Body::SaddledPig) && e.at == front })
        );
    }
}

#[test]
fn automatic_pickup_skips_unsupported_bodies_and_unavailable_vehicles() {
    use Creature::*;
    let mut w = pickup_world();
    let mut life = pickup_fixture(&mut w, VehicleKind::Boat);
    let view = life.fleet.views().next().unwrap();
    let at = view.at;
    // Current simulation scope. Expanding support requires moving the
    // corresponding species into the positive matrix.
    for c in [
        Spider,
        Creeper,
        Squid,
        SnowGolem,
        CaveSpider,
        Silverfish,
        Slime,
        Enderman,
        Blaze,
        Ghast,
        Pigman,
        MagmaCube,
        Horse,
        TropicalFish,
        Cod,
        Salmon,
        Pufferfish,
        GlowSquid,
        Bee,
        Husk,
        Stray,
        Bogged,
        Breeze,
        HappyGhast,
        Frog,
        Sniffer,
        Turtle,
        Shulker,
    ] {
        for body in [Body::Creature(c), Body::Young(c)] {
            assert!(!body.can_ride_vehicle(), "{body:?}");
            life.entity(at, body, 5);
        }
    }
    for body in [
        Body::Drop(Stack::one(1)),
        Body::Missile {
            velocity: [0.; 3],
            arrow: true,
        },
        Body::Vehicle(VehicleKind::Boat, 0.),
        Body::Thrown {
            velocity: [0.; 3],
            item: 344,
        },
        Body::ChargedCreeper,
        Body::FallingBlock { id: 12, descent: 0 },
        Body::PrimedTnt(10),
        Body::ShulkerBullet { velocity: [0.; 3] },
    ] {
        assert!(!body.can_ride_vehicle(), "{body:?}");
    }
    let chicken = Body::Creature(Chicken);
    life.entity(at, chicken, 0);
    life.entity([at[0] + 1., at[1], at[2]], chicken, 5);
    life.entity([at[0], at[1] + 1., at[2]], chicken, 5);
    life.ride_passengers(&mut w, &[at]);
    assert!(life.passengers.is_empty());
    life.entity(at, chicken, 5);
    life.ride_passengers(&mut w, &[[200., 115., 0.]]);
    assert!(life.passengers.is_empty());
    let (human, _) = life.fleet.board_boat(&mut w, view.id, life.time).unwrap();
    life.ride_passengers(&mut w, &[at]);
    assert!(life.passengers.is_empty());
    life.fleet.dismount(human);
    life.ride_passengers(&mut w, &[at]);
    assert!(life.vehicle_passenger(life.entities.last().unwrap().id));

    for kind in [
        VehicleKind::ChestCart,
        VehicleKind::FurnaceCart,
        VehicleKind::HopperCart { enabled: true },
        VehicleKind::HopperCart { enabled: false },
    ] {
        let mut life = pickup_fixture(&mut w, kind);
        let at = life.fleet.views().next().unwrap().at;
        life.entity(at, chicken, 5);
        life.ride_passengers(&mut w, &[at]);
        assert!(life.passengers.is_empty(), "{kind:?}");
    }
}
