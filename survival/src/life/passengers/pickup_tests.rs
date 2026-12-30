use super::*;
use Creature::*;

const CART_ONLY: [Creature; 28] = [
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
];
const SHARED: [Creature; 11] = [
    Chicken, Pig, Wolf, Cat, Cow, Sheep, Mooshroom, Goat, Zombie, Skeleton, Villager,
];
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

fn push_along_z(life: &mut Life, w: &mut World, [x, y, z]: [f32; 3]) {
    for i in 0..3 {
        let start = z - 0.85 + 0.2 * i as f32;
        life.fleet.push_carts([x, y, start], [x, y, start + 0.2]);
        life.time += 1;
        life.fleet
            .tick(w, &mut life.machines, &[[x, y, z]], life.time);
    }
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
        assert_eq!(
            life.fleet.pickup_candidates().next().is_some(),
            kind == VehicleKind::Cart
        );
        let [x, y, z] = life.fleet.views().next().unwrap().at;
        push_along_z(&mut life, w, [x, y, z]);
        assert!(
            life.fleet.views().next().unwrap().at[2] > z + 0.1,
            "{kind:?}"
        );
    }
    life
}

#[test]
fn an_enderman_can_dodge_the_archer_only_after_leaving_the_minecart() {
    use crate::progress::Goal;
    use rustcraft_voxel::player::Player;

    for seated in [true, false] {
        let mut w = pickup_world();
        let mut life = pickup_fixture(&mut w, VehicleKind::Cart);
        let at = life.fleet.views().next().unwrap().at;
        life.entity(at, Body::Creature(Enderman), 40);
        let id = life.entities[0].id;
        life.ride_passengers(&mut w, &[at]);
        assert!(life.passengers.contains_key(&id));
        if !seated {
            assert!(life.unseat_creature(id));
        }
        let [x, y, z] = life.entities[0].at;
        let mut a = Explorer {
            owner: 18,
            ..Default::default()
        };
        let mut avatar = Player::new(1);
        avatar.feet = [x - 3., y, z];
        // Clear the line of sight above the cart in the generated world.
        for x in 2..=5 {
            for y in 116..=119 {
                w.set(x, y, z.floor() as i32, Block::Air);
            }
        }
        life.launch_projectile([x - 3., y + 2., z], [3., 0., 0.], 262, Some(a.owner));
        let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        life.tick_players(&mut w, [(&a, &avatar)]);
        life.deliver_progress(&mut a);
        let target = life.entities.iter().find(|e| e.id == id).unwrap();
        assert_eq!(target.health < 40, seated);
        assert_eq!(a.journal.has(Goal::ShootArrow), seated);
        assert_eq!(
            life.recent_hits.credited_player(id, life.time),
            seated.then_some(a.owner)
        );
    }
}

#[test]
fn every_supported_mob_boards_and_reloads_on_each_hull_and_a_rolling_cart() {
    let riders: Vec<_> = SHARED
        .into_iter()
        .flat_map(|c| [Body::Creature(c), Body::Young(c)])
        .chain([Body::Creature(Pig)])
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
            let saddled = index + 1 == riders.len();
            if saddled {
                life.saddles.insert(mob, None);
            }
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
            assert_eq!(life.saddles.contains_key(&mob), saddled);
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
                .any(|e| { e.id == pig && e.saddled() && e.at == front })
        );
    }
}

#[test]
fn automatic_pickup_skips_unsupported_bodies_and_unavailable_vehicles() {
    let mut w = pickup_world();
    let mut life = pickup_fixture(&mut w, VehicleKind::Boat);
    let view = life.fleet.views().next().unwrap();
    let at = view.at;
    for c in CART_ONLY {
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
        Body::Creature(Creature::Creeper),
        Body::FallingBlock { id: 12, descent: 0 },
        Body::PrimedTnt(10),
        Body::ShulkerBullet { velocity: [0.; 3] },
    ] {
        assert!(!body.can_ride_vehicle(), "{body:?}");
        assert_eq!(
            body.can_ride_cart(),
            matches!(body, Body::Creature(Creature::Creeper)),
            "{body:?}"
        );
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

fn stationary_cart() -> (Life, World) {
    let mut w = pickup_world();
    for x in 3..=7 {
        for z in -4..=4 {
            w.set(x, 114, z, Block::Stone);
            for y in 115..=121 {
                if x != 5 || y != 115 {
                    w.set(x, y, z, Block::Air);
                }
            }
        }
    }
    let mut life = Life::default();
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    life.fleet
        .launch(&mut w, VehicleKind::Cart, [5, 115, 0], [0., 0., 1.])
        .unwrap();
    (life, w)
}

#[test]
fn a_stationary_cart_collects_an_overlapping_or_falling_mob() {
    for height in [3., 0.] {
        let (mut life, mut w) = stationary_cart();
        let cart = life.fleet.views().next().unwrap();
        life.entity([5.5, 115. + height, 0.5], Body::Creature(Creature::Cow), 8);
        let id = life.entities[0].id;
        for t in 0..24 {
            life.tick(&mut w, &[[5.5, 115., -3.5]]);
            if t == 0 {
                assert_eq!(life.vehicle_passenger(id), height == 0., "height {height}");
            }
        }
        assert!(life.vehicle_passenger(id), "height {height}");
        assert_eq!(Some(life.entities[0].at), cart.seat(0));
    }
}

#[test]
fn a_player_can_push_a_mob_into_a_stationary_cart() {
    use rustcraft_voxel::player::Player;
    let (mut life, mut w) = stationary_cart();
    let mut actor = Explorer::default();
    let mut player = Player::new(61);
    player.relocate([5.5, 115., -1.18]);
    player.yaw = std::f32::consts::PI;
    life.entity([5.5, 115., -0.46], Body::Creature(Creature::Cow), 8);
    let id = life.entities[0].id;
    for step in 0..3 {
        let walking = step > 0;
        let walk = [0., f32::from(walking)];
        for _ in 0..3 {
            actor
                .move_player(&mut w, &mut player, walk, false, false, false)
                .apply(&mut actor);
        }
        life.control_carts(&mut actor, &player, walk);
        life.tick_players(&mut w, [(&actor, &player)]);
        life.tick_avatar(&mut w, &mut actor, &mut player, walking);
        if step == 0 {
            assert!(!life.vehicle_passenger(id));
        }
        if life.vehicle_passenger(id) {
            break;
        }
    }
    assert!(
        life.vehicle_passenger(id),
        "mob {:?}, player {:?}",
        life.entities[0].at,
        player.feet
    );
    assert_eq!(life.fleet.views().next().unwrap().at[2], 0.5);
}

#[test]
fn a_cart_can_take_a_spider_along_its_wide_edge() {
    let (mut life, mut w) = stationary_cart();
    life.entity([6.38, 115., 0.5], Body::Creature(Creature::Spider), 8);
    life.tick(&mut w, &[[5.5, 115., -3.5]]);
    assert!(life.vehicle_passenger(life.entities[0].id));
}

#[test]
fn every_mobile_species_can_ride_a_stationary_cart_through_a_save() {
    let (empty, mut w) = stationary_cart();
    let cart = empty.fleet.views().next().unwrap();
    for (body, equipped) in Creature::ALL
        .iter()
        .copied()
        .flat_map(|c| [Body::Creature(c), Body::Young(c)])
        .map(|b| (b, false))
        .chain([(Body::Creature(Creeper), true), (Body::Creature(Pig), true)])
    {
        let mut life = empty.clone();
        if matches!(body, Body::Creature(k) | Body::Young(k) if k.is_display()) {
            assert!(!body.can_ride_in(VehicleKind::Cart));
            continue;
        }
        assert!(body.can_ride_in(VehicleKind::Cart));
        assert!(!body.can_ride_in(VehicleKind::ChestCart));
        life.entity([5.5, 115., 0.5], body, 8);
        let id = life.entities[0].id;
        if equipped {
            if matches!(body, Body::Creature(Pig)) {
                life.saddles.insert(id, None);
            } else {
                life.creepers.entry(id).or_default().powered = true;
            }
        }
        let observers = [[5.5, 115., -3.5]];
        life.tick(&mut w, &observers);
        assert!(life.vehicle_passenger(id), "{body:?}");
        let ticket = life.passengers[&id];
        assert_eq!(Some(life.entities[0].at), cart.seat(0), "{body:?}");
        let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        life.sync_passengers();
        assert_eq!(life.passengers.get(&id), Some(&ticket), "{body:?}");
        if equipped {
            let actor = life
                .visible(observers[0])
                .into_iter()
                .find(|e| e.id == id && matches!(e.body, Body::Creature(_)))
                .unwrap();
            assert_eq!(actor.powered(), matches!(body, Body::Creature(Creeper)));
            assert_eq!(actor.saddled(), matches!(body, Body::Creature(Pig)));
        }
        life.tick(&mut w, &observers);
        assert_eq!(life.passengers.get(&id), Some(&ticket), "{body:?}");
        assert_eq!(Some(life.entities[0].at), cart.seat(0), "{body:?}");
        assert!(life.fleet.board_cart(&mut w, cart.id, life.time).is_none());
    }
}

#[test]
fn rolling_cart_reaches_farther_but_cannot_claim_a_dead_or_high_mob() {
    let (mut life, mut w) = stationary_cart();
    life.entity([5.5, 115., 0.5], Body::Creature(Cow), 0);
    life.entity([5.5, 116., 0.5], Body::Creature(Cow), 8);
    life.entity([6.29, 115., 0.5], Body::Young(Chicken), 8);
    let id = life.entities[2].id;
    let center = [5.5, 115.14, 0.5];
    life.ride_passengers(&mut w, &[center]);
    assert!(life.passengers.is_empty());
    push_along_z(&mut life, &mut w, center);
    life.ride_passengers(&mut w, &[center]);
    assert!(life.vehicle_passenger(id));
}

#[test]
fn a_powered_activator_ejects_and_denies_automatic_reboarding() {
    let (mut life, mut w) = stationary_cart();
    let at = [5.5, 115., 0.5];
    life.entity(at, Body::Creature(Wolf), 8);
    life.entity(at, Body::Creature(Cow), 8);
    life.ride_passengers(&mut w, &[at]);
    let ticket = life.passengers[&life.entities[0].id];
    w.set(5, 115, 0, Block::activator(false, None, true, false));
    life.fleet.activators(&w, &[at]);
    life.ride_passengers(&mut w, &[at]);
    assert!(life.passengers.is_empty());
    assert_eq!(life.fleet.rider_position(ticket), None);
    life.ride_passengers(&mut w, &[at]);
    assert!(life.passengers.is_empty());
    w.set(5, 115, 0, Block::activator(false, None, false, false));
    life.ride_passengers(&mut w, &[at]);
    assert!(life.vehicle_passenger(life.entities[1].id));
}

#[test]
fn cart_cannot_take_a_trap_horse_or_split_its_jockey_pair() {
    let (mut life, mut w) = stationary_cart();
    let at = [5.5, 115., 0.5];
    life.storm_arrival(at);
    let horse = life.entities[0].id;
    life.ride_passengers(&mut w, &[at]);
    assert!(life.passengers.is_empty());
    life.entity(at, Body::Creature(Skeleton), 8);
    let rider = life.entities[1].id;
    life.horses.get_mut(&horse).unwrap().jockey = Some(rider);
    life.ride_passengers(&mut w, &[at]);
    assert!(life.passengers.is_empty());
}

#[test]
fn a_horse_cannot_be_both_mount_and_passenger() {
    let (mut life, mut w) = stationary_cart();
    let at = [5.5, 115., 0.5];
    life.entity(at, Body::Creature(Horse), 8);
    let id = life.entities[0].id;
    let mut mounted = life.clone();
    assert!(
        mounted
            .horses
            .get_mut(&id)
            .unwrap()
            .board(Creature::Horse, 2, 0, false, 4)
    );
    mounted.ride_passengers(&mut w, &[at]);
    assert!(mounted.passengers.is_empty());
    life.ride_passengers(&mut w, &[at]);
    assert!(life.vehicle_passenger(id));
    let mut actor = Explorer::default();
    let aim = Aim {
        feet: [5.5, 115., -1.],
        direction: [0., 0., 1.],
        hit: None,
        slot: 0,
        can_place: false,
    };
    life.horse_use(&mut w, &mut actor, aim, 0, None).unwrap();
    assert!(actor.mount.is_none());
    assert!(life.horses[&id].rider().is_none());
}

#[test]
fn adjacent_carts_share_neither_claims_nor_reach_across_a_lane() {
    let (mut life, mut w) = stationary_cart();
    let first = life.fleet.views().next().unwrap();
    for z in -2..=3 {
        w.set(6, 115, z, Block::Rail);
    }
    let second = life
        .fleet
        .launch(&mut w, VehicleKind::Cart, [6, 115, 0], [0., 0., 1.])
        .unwrap();
    let at = [6.5, 115., 0.5];
    life.entity(at, Body::Creature(Spider), 8);
    life.entity(at, Body::Creature(Cow), 8);
    life.ride_passengers(&mut w, &[at]);
    let ticket = life.passengers[&life.entities[0].id];
    assert_eq!(life.fleet.rider_view(ticket).unwrap().id, second);
    assert_eq!(life.passengers.len(), 1);
    life.entities[1].at = [6., 115., 0.5];
    life.ride_passengers(&mut w, &[at]);
    let other = life.passengers[&life.entities[1].id];
    assert_ne!(ticket, other);
    assert_eq!(life.fleet.rider_view(other).unwrap().id, first.id);
    assert_eq!(life.fleet.rider_view(ticket).unwrap().id, second);
}

#[test]
fn seated_swimmers_keep_their_air_clock_and_release_the_ticket_on_death() {
    for (kind, air) in [(GlowSquid, 380), (Squid, 380), (Cod, 340)] {
        let (mut life, mut w) = stationary_cart();
        let cart = life.fleet.views().next().unwrap();
        let observer = [[5.5, 115., -3.5]];
        life.entity(cart.at, Body::Creature(kind), 8);
        let id = life.entities[0].id;
        // Breathe on a waterlogged rail for longer than a full air supply.
        w.set(5, 115, 0, Block::activator(false, None, false, true));
        for _ in 0..=air {
            life.tick(&mut w, &observer);
            assert_eq!(Some(life.entities[0].at), cart.seat(0), "{kind:?}");
        }
        let ticket = life.passengers[&id];
        assert!(w.get(5, 115, 0).is_waterlogged());
        // Drying out costs health without making the passenger leave the cart.
        w.set(5, 115, 0, Block::Rail);
        for t in 1..air {
            life.tick(&mut w, &observer);
            assert_eq!(life.passengers.get(&id), Some(&ticket), "{kind:?} tick {t}");
            assert_eq!(Some(life.entities[0].at), cart.seat(0));
        }
        life.tick(&mut w, &observer);
        assert!(!life.vehicle_passenger(id), "{kind:?}");
        assert!(life.fleet.rider_position(ticket).is_none());
    }
}

#[test]
fn walking_cannot_drive_a_mob_through_a_wall_or_pull_it_from_behind() {
    let (mut life, mut w) = stationary_cart();
    life.entity([5.5, 115., -1.31], Body::Creature(Cow), 8);
    let origin = life.entities[0].at;
    let from = [5.5, 115., -1.99];
    let to = [5.5, 115., -1.78];
    life.nudge_cart_mobs(&mut w, to, from);
    assert_eq!(life.entities[0].at, origin);
    w.set(5, 115, -1, Block::Stone);
    life.nudge_cart_mobs(&mut w, from, to);
    assert_eq!(life.entities[0].at, origin);
    w.set(5, 115, -1, Block::Air);
    life.nudge_cart_mobs(&mut w, from, to);
    assert!(life.entities[0].at[2] > origin[2]);
}

#[test]
fn rolling_cart_side_reach_cannot_steal_a_direct_pickup_on_the_next_lane() {
    let mut w = pickup_world();
    let mut life = pickup_fixture(&mut w, VehicleKind::Cart);
    for z in -2..=3 {
        w.set(6, 114, z, Block::Stone);
        w.set(6, 115, z, Block::Rail);
    }
    let second = life
        .fleet
        .launch(&mut w, VehicleKind::Cart, [6, 115, 0], [0., 0., 1.])
        .unwrap();
    let at = [6.5, 115., 0.5];
    life.entity(at, Body::Creature(Spider), 8);
    life.ride_passengers(&mut w, &[at]);
    let ticket = life.passengers[&life.entities[0].id];
    assert_eq!(life.fleet.rider_view(ticket).unwrap().id, second);
}

#[test]
fn wide_mob_stays_on_the_track_it_lands_on_in_either_order() {
    for direction in [-1, 1] {
        let (mut life, mut w) = stationary_cart();
        let x = 5 + direction;
        w.set(x, 115, 0, Block::Rail);
        let second = life
            .fleet
            .launch(&mut w, VehicleKind::Cart, [x, 115, 0], [0., 0., 1.])
            .unwrap();
        for target in [5, x] {
            let mut test = life.clone();
            let at = [target as f32 + 0.5, 115., 0.5];
            for _ in 0..2 {
                test.entity(at, Body::Creature(HappyGhast), 8);
            }
            for _ in 0..2 {
                test.ride_passengers(&mut w, &[at]);
            }
            assert_eq!(test.passengers.len(), 1);
            let ticket = test.passengers[&test.entities[0].id];
            assert_eq!(
                test.fleet.rider_view(ticket).unwrap().id == second,
                target == x
            );
        }
    }
}

#[test]
fn an_ejected_mob_cannot_switch_to_an_adjacent_cart_for_sixty_ticks() {
    let (mut life, mut w) = stationary_cart();
    // Force the exit onto the adjacent track. Even an empty cart must
    // wait to collect this mob, including across a save and load.
    for x in 4..=6 {
        for z in -1..=1 {
            if z != 0 || x == 6 {
                for y in 115..=117 {
                    w.set(x, y, z, Block::Stone);
                }
            }
        }
    }
    w.set(4, 115, 0, Block::Rail);
    let first = life.fleet.views().next().unwrap();
    let next = life
        .fleet
        .launch(&mut w, VehicleKind::Cart, [4, 115, 0], [0., 0., 1.])
        .unwrap();
    let observers = [[5.5, 115., -3.5]];
    life.entity(first.at, Body::Creature(Cow), 10);
    let cow = life.entities[0].id;
    life.tick(&mut w, &observers);
    assert_eq!(
        life.fleet.rider_view(life.passengers[&cow]).unwrap().id,
        first.id
    );
    w.set(5, 115, 0, Block::activator(false, None, true, false));
    life.tick(&mut w, &observers);
    assert!(!life.vehicle_passenger(cow));
    assert!((life.entities[0].at[0] - 4.5).abs() < 0.1);
    let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    assert_eq!(life.cart_ejections.get(&cow), Some(&life.time));
    let mut removed = life.clone();
    removed.fleet.break_vehicle(first.id);
    removed.fleet.break_vehicle(next);
    let mut empty = World::new(61);
    for elapsed in 1..=60 {
        life.entities[0].at = [4.5, 115., 0.5];
        life.tick(&mut w, &observers);
        assert_eq!(life.vehicle_passenger(cow), elapsed == 60, "tick {elapsed}");
        removed.tick(&mut empty, &observers);
    }
    assert!(removed.cart_ejections.is_empty());
    assert!(life.cart_ejections.is_empty());
    assert_eq!(
        life.fleet.rider_view(life.passengers[&cow]).unwrap().id,
        next
    );
}

#[test]
fn passenger_must_already_be_a_goat_in_the_boat_the_player_boards() {
    for kind in [Goat, Sheep] {
        let mut w = pickup_world();
        let mut l = pickup_fixture(&mut w, VehicleKind::Boat);
        let at = l.fleet.views().next().unwrap().at;
        l.entity(at, Body::Creature(kind), 10);
        l.ride_passengers(&mut w, &[at]);
        assert_eq!(l.passengers.len(), 1);
        let mut a = Explorer::default();
        let aim = Aim {
            feet: [at[0], at[1] - 1.4, at[2] + 2.],
            direction: [0., 0., -1.],
            slot: 0,
            hit: None,
            can_place: false,
        };
        l.vehicle_use(&mut w, &mut a, aim, None).unwrap();
        assert!(matches!(a.mount, Some(Ride::Craft(_))));
        assert_eq!(a.journal.has(crate::progress::Goal::GoatBoat), kind == Goat);
    }
}
