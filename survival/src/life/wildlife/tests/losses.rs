use super::*;
use Creature::*;

fn reload<T: Serialize + serde::de::DeserializeOwned>(value: &T) -> T {
    serde_json::from_slice(&serde_json::to_vec(value).unwrap()).unwrap()
}

fn items(life: &Life, id: u16) -> usize {
    life.entities
        .iter()
        .map(|e| match e.body {
            Body::Drop(s) if s.id == id => usize::from(s.count),
            _ => 0,
        })
        .sum()
}

fn near() -> Aim {
    Aim {
        feet: point(0, 2),
        direction: [0., -0.5, -0.8660254],
        ..aim(0.)
    }
}

fn strike(life: &mut Life, w: &mut World) {
    life.environment.lightning = Some(crate::environment::Lightning {
        at: [0, Y, 0],
        tick: life.time + 1,
    });
    life.tick(w, &[point(9, 0)]);
}

#[test]
fn pigs_only_accept_a_single_unmodified_saddle() {
    let (mut life, mut w) = arena();
    life.spawn_creature(point(0, 0), Pig);
    let id = life.next_id;
    let (mut rider, _) = player(77, 0);
    for (count, meta) in [(0, 0), (2, 0), (1, 1), (1, 999_999)] {
        let bad = Stack {
            id: 329,
            count,
            meta,
        };
        assert!(!bad.valid());
        assert!(serde_json::from_value::<Stack>(serde_json::to_value(bad).unwrap()).is_err());
        rider.pack.items.belt[0] = Some(bad);
        life.act(&mut w, &mut rider, near(), false, Some(Command::Use));
        assert_eq!(rider.pack.items.belt[0], Some(bad));
        assert!(!life.saddles.contains_key(&id));
    }
    rider.pack.items.belt[0] = Some(reload(&Stack::one(329)));
    life.act(&mut w, &mut rider, near(), false, Some(Command::Use));
    assert!(rider.pack.items.belt[0].is_none());
    assert_eq!(life.saddles[&id], None);
}

#[test]
fn lightning_releases_the_rider_and_saddle_once_and_drops_no_pork() {
    for reload_first in [false, true] {
        let (mut life, mut w) = arena();
        life.rules.spawn_monsters = true;
        life.time = 7;
        life.spawn_creature(point(0, 0), Pig);
        let id = life.next_id;
        let (mut rider, _) = player(77, 0);
        for hand in [
            Some(Stack::one(329)),
            Some(Stack::one(crate::alchemy::CARROT)),
            None,
        ] {
            rider.pack.items.belt[0] = hand;
            life.act(&mut w, &mut rider, near(), false, Some(Command::Use));
        }
        assert!(life.environment.love.contains_key(&id));
        assert!(matches!(rider.mount,Some(Ride::Pig(p)) if p==id));
        life.burning.insert(id, 600);
        if reload_first {
            life = reload(&life);
            rider = reload(&rider);
        }
        strike(&mut life, &mut w);
        let changed = mob(&life, id);
        assert!(matches!(changed.body, Body::Creature(Pigman)));
        assert_eq!(changed.health, Pigman.max_hp());
        assert!(life.saddles.is_empty());
        assert!(!life.environment.love.contains_key(&id));
        assert!(!life.burning.contains_key(&id));
        assert_eq!(items(&life, 329), 1);
        assert_eq!(items(&life, 319) + items(&life, 320), 0);
        assert!(life.defeated.is_empty());
        assert!(life.encounter.view(point(0, 0)).rewards.is_empty());
        life = reload(&life);
        rider = reload(&rider);
        let at = above(point(0, 0), 1.);
        life.tick_actor(&mut w, &mut rider, at, false);
        assert!(rider.mount.is_none());
        let result = life.act(&mut w, &mut rider, near(), false, None);
        assert!(result.teleport.is_none());
        strike(&mut life, &mut w);
        assert_eq!(items(&life, 329), 1);
    }
}

#[test]
fn a_strike_is_ordinary_damage_if_monsters_are_disallowed_or_would_clip_the_roof() {
    for (peaceful, enabled, roof) in [
        (true, true, false),
        (false, false, false),
        (false, true, true),
    ] {
        let (mut life, mut w) = arena();
        life.time = 7;
        life.rules.spawn_monsters = enabled;
        if peaceful {
            life.rules.difficulty = Difficulty::Peaceful;
        }
        if roof {
            w.set(0, Y + 1, 0, Block::Slab);
        }
        let body = if roof {
            Body::Young(Pig)
        } else {
            Body::Creature(Pig)
        };
        life.entity(point(0, 0), body, Pig.max_hp());
        let id = life.next_id;
        if !roof {
            life.saddles.insert(id, None);
        }
        strike(&mut life, &mut w);
        let pig = mob(&life, id);
        assert!(matches!(pig.body, Body::Creature(Pig) | Body::Young(Pig)));
        assert_eq!(pig.health, 5);
        assert_eq!(life.saddles.contains_key(&id), !roof);
        assert_eq!(items(&life, 329), 0);
    }
}

#[test]
fn a_late_peer_change_or_expired_saddle_cannot_publish_a_stale_pig_ride() {
    let (mut life, mut w) = arena();
    life.entity(point(0, 0), Body::Creature(Pig), 10);
    let id = life.next_id;
    life.time = 9;
    for change in [
        "held",
        "owner",
        "missing",
        "killed",
        "turned",
        "dead rider",
        "expired",
        "future",
    ] {
        let mut l = reload(&life);
        let (mut actor, _) = player(1, 0);
        actor.mount = Some(Ride::Pig(id));
        actor.pig_peak = Some(172.);
        let mut ticket = (actor.owner, 4);
        match change {
            "owner" => ticket.0 += 1,
            "missing" => l.entities.clear(),
            "killed" => l.entities[0].health = 0,
            "turned" => l.entities[0].body = Body::Creature(Pigman),
            "dead rider" => actor.vitals.health = 0,
            "expired" => ticket.1 -= 1,
            "future" => ticket.1 = 10,
            _ => (),
        }
        l.saddles.insert(id, Some(ticket));
        l.validate_ride(&mut actor);
        assert_eq!(actor.mount.is_some(), change == "held", "{change}");
        assert_eq!(actor.pig_peak.is_some(), change == "held");
        if change == "expired" || change == "future" {
            let result = l.act(&mut w, &mut actor, near(), false, None);
            assert!(result.teleport.is_none());
            l.reconcile_saddles();
            assert!(l.saddles[&id].is_none());
        }
    }
}

#[test]
fn a_checkpoint_with_a_stale_pigman_seat_returns_the_saddle_and_cannot_teleport_a_rider() {
    let (mut life, mut w) = arena();
    let (mut actor, _) = player(1, 0);
    life.spawn_creature(point(0, 0), Pigman);
    let id = life.next_id;
    life.saddles.insert(id, Some((actor.owner, life.time)));
    actor.mount = Some(Ride::Pig(id));
    life = reload(&life);
    let result = life.act(&mut w, &mut actor, near(), false, None);
    assert!(result.teleport.is_none());
    assert!(actor.mount.is_none());
    life.tick(&mut w, &[]);
    assert_eq!(items(&life, 329), 1);
    life = reload(&life);
    life.tick(&mut w, &[]);
    assert_eq!(items(&life, 329), 1);
    assert!(life.saddles.is_empty());
}

#[test]
fn a_fatal_strike_returns_the_saddle_once_through_the_world_removal_path() {
    let (mut life, mut w) = arena();
    life.rules.difficulty = Difficulty::Peaceful;
    life.entity(point(0, 0), Body::Creature(Pig), 5);
    let id = life.next_id;
    life.saddles.insert(id, None);
    strike(&mut life, &mut w);
    assert_eq!(items(&life, 329), 1);
    assert!((1..=3).contains(&items(&life, 320)));
    assert_eq!(items(&life, 319), 0);
    assert!(life.saddles.is_empty());
    assert_eq!(life.defeated.len(), 1);
    assert_eq!(life.defeated[0].1.id, id);
    life = reload(&life);
    ticks(&mut life, &mut w, point(10, 0), 4);
    assert_eq!(items(&life, 329), 1);
    assert!(life.entities.iter().all(|e| e.id != id));
}

#[test]
fn cube_children_share_the_original_clearance_in_a_tight_corridor() {
    for kind in [Slime, MagmaCube] {
        for direct in [true, false] {
            let (mut life, mut w) = arena();
            for x in [-1, 1] {
                w.set(x, Y, 0, Block::Stone);
            }
            life.entity(point(0, 0), Body::Creature(kind), u16::from(direct));
            let id = life.next_id;
            if direct {
                life.act(
                    &mut w,
                    &mut Explorer::default(),
                    near(),
                    false,
                    Some(Command::Attack),
                );
            } else {
                life.tick(&mut w, &[point(5, 0)]);
            }
            let count = life.entities.len();
            assert!((2..=4).contains(&count));
            assert_eq!(life.defeated.len(), 1);
            assert_eq!(life.defeated[0].1.id, id);
            let mut positions = Vec::new();
            for e in &life.entities {
                assert!(matches!(e.body,Body::Young(k) if k==kind));
                assert_eq!((e.health, e.age), (2, 0));
                let child = Mob::unowned(kind, e.at, true);
                assert!(terrain::fits(&mut w, child, e.at), "{kind:?} at {:?}", e.at);
                assert!(positions.iter().all(|&other| !child.overlaps(other)));
                positions.push(child);
            }
            life = reload(&life);
            life.tick(&mut w, &[]);
            assert_eq!(life.entities.len(), count);
        }
    }
}

#[test]
fn environmental_deaths_release_companions_and_do_not_pay_twice() {
    let (mut life, mut w) = arena();
    let wolf = add(&mut life, Wolf, -1, 0);
    life.environment.owner.insert(wolf, 31);
    life.environment.sitting.insert(wolf);
    life.entities[0].health = 1;
    life.entity(point(0, 0), Body::Creature(Chicken), 1);
    life.entity(point(1, 0), Body::Young(Chicken), 1);
    strike(&mut life, &mut w);
    assert_eq!(items(&life, 366), 1);
    assert_eq!(items(&life, 365), 0);
    assert_eq!(life.defeated.len(), 3);
    assert!(life.environment.owner.is_empty());
    assert!(life.environment.sitting.is_empty());
    assert!(life.encounter.view(point(0, 0)).rewards.is_empty());
    life = reload(&life);
    ticks(&mut life, &mut w, point(8, 0), 40);
    assert_eq!(items(&life, 366), 1);
    assert!(life.defeated.is_empty());
}

#[test]
fn active_and_distant_adult_hens_leave_one_meal_each_across_fire_and_direct_hits() {
    let (_, mut w) = arena();
    for t in 0..64 {
        for cooked in [false, true] {
            let mut life = Life {
                time: t,
                ..Default::default()
            };
            life.rules.spawn_monsters = false;
            life.rules.spawn_animals = false;
            life.entity(point(0, 0), Body::Creature(Chicken), 1);
            if cooked {
                life.burning.insert(life.next_id, t + 30);
            }
            if t % 2 == 0 {
                life.act(
                    &mut w,
                    &mut Explorer::default(),
                    near(),
                    false,
                    Some(Command::Attack),
                );
            } else {
                life.entities[0].health = 0;
                life.tick(&mut w, &[]);
            }
            assert_eq!(items(&life, 365), usize::from(!cooked));
            assert_eq!(items(&life, 366), usize::from(cooked));
            assert!(items(&life, 288) <= 2);
            assert_eq!(life.defeated.len(), 1);
            assert_eq!(
                life.encounter.view(point(0, 0)).rewards.len(),
                usize::from(t % 2 == 0)
            );
            life = reload(&life);
            life.tick(&mut w, &[]);
            assert_eq!(items(&life, 365) + items(&life, 366), 1);
        }
    }
}

#[test]
fn actual_storm_ticks_handle_both_ages_at_the_ignition_site() {
    use crate::environment::Weather;
    use rustcraft_voxel::climate::Biome;
    for seed in [0, 1, 7, 64, 77, 9472, 123456789, u64::MAX] {
        let mut w = World::with_generator(seed, Generator::Uplands);
        let x = (0..512)
            .find(|&x| {
                !matches!(
                    w.surface(x, 0).biome,
                    Biome::Desert | Biome::SandstoneBluffs
                )
            })
            .unwrap();
        let t = (2..12000)
            .find(|tick| mix(seed ^ tick).is_multiple_of(960))
            .unwrap();
        let roll = mix(seed ^ t);
        let viewer = point(
            x - ((roll >> 24) % 65) as i32 + 32,
            32 - ((roll >> 40) % 65) as i32,
        );
        for young in [false, true] {
            for monsters in [false, true] {
                for checkpoint in [false, true] {
                    let mut life = Life::default();
                    // Start the first weather interval before forcing thunder.
                    life.tick(&mut w, &[]);
                    life.environment.weather = Weather::Thunder;
                    life.time = t - 1;
                    life.rules.spawn_monsters = monsters;
                    w.set(x, Y - 1, 0, Block::Log);
                    for y in Y..HEIGHT as i32 {
                        w.set(x, y, 0, Block::Air);
                    }
                    life.entity(
                        point(x, 0),
                        if young {
                            Body::Young(Pig)
                        } else {
                            Body::Creature(Pig)
                        },
                        Pig.max_hp(),
                    );
                    let id = life.next_id;
                    if !young {
                        life.saddles.insert(id, None);
                    }
                    if checkpoint {
                        life = reload(&life);
                    }
                    life.tick(&mut w, &[viewer]);
                    assert_eq!(
                        life.environment.lightning.map(|s| s.at),
                        Some([x, Y, 0]),
                        "seed {seed}"
                    );
                    assert_eq!(w.get(x, Y, 0), Block::Fire);
                    let e = mob(&life, id);
                    if monsters {
                        assert!(matches!(e.body, Body::Creature(Pigman)), "seed {seed}");
                        assert_eq!(e.health, Pigman.max_hp());
                    } else {
                        assert!(matches!(e.body, Body::Creature(Pig) | Body::Young(Pig)));
                        assert!((4..=5).contains(&e.health));
                    }
                    assert_eq!(items(&life, 329), usize::from(monsters && !young));
                }
            }
        }
    }
}

#[test]
fn fireproof_creatures_take_the_direct_hit_without_a_lingering_burn() {
    for kind in [Blaze, Ghast, MagmaCube, Pigman] {
        let (mut life, mut w) = arena();
        life.spawn_creature(point(0, 0), kind);
        if kind == MagmaCube {
            // Use the full sixteen-health body so the initial five-point
            // strike leaves a survivor for the burn-duration check.
            assert!(life.entities[0].set_cube_size(4));
        }
        let id = life.next_id;
        strike(&mut life, &mut w);
        assert!(!life.burning.contains_key(&id));
        assert_eq!(mob(&life, id).health, kind.max_hp() - 5);
        for _ in 0..45 {
            life.tick(&mut w, &[]);
        }
        assert_eq!(mob(&life, id).health, kind.max_hp() - 5);
    }
}

#[test]
fn the_host_releases_only_the_exposed_rider() {
    let (mut life, mut w) = arena();
    life.rules.spawn_monsters = true;
    life.time = 7;
    let (mut first, p) = player(11, 0);
    let (mut second, q) = player(22, 2);
    let covered = add(&mut life, Pig, 0, 0);
    let exposed = add(&mut life, Pig, 2, 0);
    for (actor, id) in [(&mut first, covered), (&mut second, exposed)] {
        actor.mount = Some(Ride::Pig(id));
        life.saddles.insert(id, Some((actor.owner, life.time)));
    }
    w.set(0, Y + 2, 0, Block::Stone);
    life.environment.lightning = Some(crate::environment::Lightning {
        at: [1, Y + 3, 0],
        tick: life.time + 1,
    });
    life.tick_players(&mut w, [(&first, &p), (&second, &q)]);
    life = reload(&life);
    life.tick_actor(&mut w, &mut second, q.feet, false);
    life.tick_actor(&mut w, &mut first, p.feet, false);
    assert!(matches!(mob(&life, covered).body, Body::Creature(Pig)));
    assert!(matches!(mob(&life, exposed).body, Body::Creature(Pigman)));
    assert!(matches!(first.mount,Some(Ride::Pig(id)) if id==covered));
    assert!(second.mount.is_none());
    assert_eq!(life.saddles.len(), 1);
    assert_eq!(items(&life, 329), 1);
    // A stale ticket on the second explorer cannot follow the survivor.
    second.mount = Some(Ride::Pig(covered));
    let invalid = life.act(&mut w, &mut second, near(), false, None);
    assert!(invalid.teleport.is_none());
    assert!(second.mount.is_none());
    let valid = life.act(&mut w, &mut first, near(), false, None);
    assert_eq!(valid.teleport, Some(above(mob(&life, covered).at, 1.)));
}

#[test]
fn rain_clears_a_struck_cows_timer_between_pulses_without_undoing_the_hit() {
    let mut w = World::new(79);
    w.set(0, 115, 0, Block::Stone);
    let mut life = Life::default();
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    life.tick(&mut w, &[]);
    life.environment.weather = crate::environment::Weather::Thunder;
    life.environment.lightning = Some(crate::environment::Lightning {
        at: [0, 116, 0],
        tick: 2,
    });
    life.spawn_creature([0.5, 116., 0.5], Cow);
    let id = life.next_id;
    life.tick(&mut w, &[[3., 116., 0.]]);
    assert_eq!(mob(&life, id).health, Cow.max_hp() - 5);
    assert!(!life.burning.contains_key(&id));
    life.environment.weather = crate::environment::Weather::Clear;
    life.time = 19;
    life.tick(&mut w, &[]);
    assert_eq!(mob(&life, id).health, Cow.max_hp() - 5);
}

#[test]
fn rain_does_not_load_a_distant_pen() {
    let mut life = Life::default();
    let mut w = World::new(79);
    life.environment.weather = crate::environment::Weather::Rain;
    life.spawn_creature([0.5, 116., 0.5], Cow);
    let id = life.next_id;
    life.burning.insert(id, 79);
    life.time = 20;
    life.wildlife_step(&mut w, &[]);
    assert_eq!(w.loaded_count(), 0);
    assert_eq!(mob(&life, id).health, Cow.max_hp() - 1);
    assert!(life.burning.contains_key(&id));
}

#[test]
fn turtle_seagrass_can_be_collected_after_reload() {
    let (mut life, mut w) = arena_in(rustcraft_voxel::Generator::Tall);
    let feet = point(0, 0);
    life.time = 6;
    life.entity(feet, Body::Creature(Turtle), 0);
    life = reload(&life);
    let turtle = life.entities.pop().unwrap();
    life.finish_creature(&mut w, turtle, 0);
    assert_eq!(items(&life, 4282), 2);
    life = reload(&life);
    ticks(&mut life, &mut w, feet, 21);
    let mut actor = Explorer::default();
    life.tick_actor(&mut w, &mut actor, feet, false);
    assert_eq!(items(&life, 4282), 0);
    assert_eq!(
        actor.pack.items.belt[0],
        Some(Stack {
            count: 2,
            ..Stack::one(4282)
        })
    );
}
