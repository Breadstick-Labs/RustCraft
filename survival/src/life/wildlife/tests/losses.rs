use super::*;
use Creature::*;

mod witch;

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
fn a_ridden_pig_needs_one_continuous_drop_even_after_a_checkpoint() {
    for (drops, earned) in [(vec![5], false), (vec![3, 3], false), (vec![6], true)] {
        let (mut life, mut w) = arena();
        let (mut rider, _) = player(77, 0);
        let id = add(&mut life, Pig, 0, 0);
        life.saddles.insert(id, None);
        assert!(life.mount_pig(&mut w, &mut rider, 0));
        let mut floor = Y - 1;
        for distance in drops {
            for x in -6..=6 {
                for z in -6..=6 {
                    w.set(x, floor, z, Block::Air);
                    w.set(x, floor - distance, z, Block::Stone);
                }
            }
            floor -= distance;
            for step in 0..50 {
                let seat = life.follow_ride(Ride::Pig(id), &rider).unwrap();
                life.tick(&mut w, &[seat]);
                life.record_progress(&mut rider, seat);
                if step == 4 {
                    life = reload(&life);
                    rider = reload(&rider);
                }
                if mob(&life, id).at[1] == (floor + 1) as f32 {
                    break;
                }
            }
            assert_eq!(mob(&life, id).at[1], (floor + 1) as f32);
        }
        assert_eq!(rider.journal.has(crate::progress::Goal::Pig), earned);
    }
}

#[test]
fn lightning_keeps_the_passenger_but_loses_the_saddle_without_loot() {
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
        assert!(matches!(mob(&life, id).body, Body::Creature(Pig)));
        assert!(
            life.visible(near().feet)
                .iter()
                .any(|e| e.id == id && e.saddled())
        );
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
        assert_eq!(items(&life, 329), 0);
        assert_eq!(items(&life, 319) + items(&life, 320), 0);
        assert!(life.defeated.is_empty());
        assert!(life.encounter.view(point(0, 0)).rewards.is_empty());
        life = reload(&life);
        rider = reload(&rider);
        let at = above(mob(&life, id).at, 2.);
        life.tick_actor(&mut w, &mut rider, at, false);
        assert!(matches!(rider.mount, Some(Ride::Pig(p)) if p == id));
        let result = life.act(&mut w, &mut rider, near(), false, None);
        assert_eq!(result.teleport, Some(at));
        assert!(
            life.visible(at)
                .iter()
                .any(|e| e.id == id && matches!(e.body, Body::Creature(Pigman)))
        );
        rider.pack.items.belt[0] = Some(Stack::one(643));
        life.act(&mut w, &mut rider, near(), false, Some(Command::Use));
        assert_eq!(rider.pack.items.belt[0], Some(Stack::one(643)));
        let mut stale = reload(&rider);
        let exit = life.act(&mut w, &mut rider, near(), false, Some(Command::Dismount));
        assert!(rider.mount.is_none() && exit.teleport.is_some());
        life.validate_ride(&mut stale);
        assert!(stale.mount.is_none());
        strike(&mut life, &mut w);
        assert_eq!(items(&life, 329), 0);
    }
}

#[test]
fn a_pig_struck_by_lightning_rolls_one_persistent_weapon_at_either_age() {
    for young in [false, true] {
        for (tick, expected) in [(8, Weapon::GoldenSword), (79, Weapon::GoldenSpear)] {
            let (mut life, mut world) = arena();
            life.rules.spawn_monsters = true;
            life.time = tick;
            let at = point(0, 0);
            life.entity(
                at,
                if young {
                    Body::Young(Pig)
                } else {
                    Body::Creature(Pig)
                },
                Pig.max_hp(),
            );
            let id = life.next_id;
            life.wild_since.insert(id, 0);
            life.strike_creatures(
                &mut world,
                crate::environment::Lightning { at: cell(at), tick },
            );
            let life = reload(&life);
            let target = mob(&life, id);
            assert!(matches!(
                target.body,
                Body::Creature(Pigman) | Body::Young(Pigman)
            ));
            assert_eq!(matches!(target.body, Body::Young(Pigman)), young);
            assert_eq!(target.weapon(), expected);
            assert!(!life.wild_since.contains_key(&id));
            let view = life.visible(at);
            assert!(view[0].valid_for_play());
            assert_eq!(view[0].weapon(), expected);
        }
    }
}

#[test]
fn a_named_piglet_converts_under_a_one_block_ceiling_and_stays_young() {
    let (mut life, mut w) = arena();
    life.rules.spawn_monsters = true;
    life.entity(point(0, 0), Body::Young(Pig), Pig.max_hp());
    let id = life.next_id;
    life.entities[0].age = Pig.growth_ticks() - 1;
    life.entities[0].form = Form::breed(Pig, 2, 1);
    life.names.insert(id, "Plum".into());
    w.set(0, Y + 1, 0, Block::Stone);
    life = reload(&life);
    strike(&mut life, &mut w);
    life = reload(&life);
    life.tick(&mut w, &[point(9, 0)]);
    let piglet = mob(&life, id);
    assert!(matches!(piglet.body, Body::Young(Pigman)));
    assert_eq!(piglet.health, Pigman.max_hp());
    assert_eq!(piglet.form, Form::Natural);
    assert_eq!(life.names[&id], "Plum");
    assert!(
        life.visible(near().feet)
            .iter()
            .any(|e| e.id == id && matches!(e.body, Body::Young(Pigman)))
    );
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
        life.entity(point(0, 0), Body::Creature(Pig), Pig.max_hp());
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
fn only_a_live_passenger_needs_extra_headroom_after_a_strike() {
    for active in [false, true] {
        let (mut life, mut w) = arena();
        life.rules.spawn_monsters = true;
        life.time = 12;
        let id = add(&mut life, Pig, 0, 0);
        let (mut actor, _) = player(11, 0);
        actor.mount = Some(Ride::Pig(id));
        life.saddles
            .insert(id, Some((actor.owner, if active { 12 } else { 6 })));
        w.set(0, Y + 3, 0, Block::Stone);
        strike(&mut life, &mut w);
        life.validate_ride(&mut actor);
        assert_eq!(actor.mount.is_some(), active);
        assert_eq!(life.saddles.contains_key(&id), active);
        assert_eq!(
            matches!(mob(&life, id).body, Body::Creature(Pigman)),
            !active
        );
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
    assert_eq!(life.defeated[0].resident.id, id);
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
                // A punch can leave a fraction on an armored Magma Cube.
                let mut actor = Explorer::default();
                actor.pack.items.belt[0] = Some(Stack::one(272));
                life.act(&mut w, &mut actor, near(), false, Some(Command::Attack));
            } else {
                life.tick(&mut w, &[point(5, 0)]);
            }
            let count = life.entities.len();
            assert!((2..=4).contains(&count));
            assert_eq!(life.defeated.len(), 1);
            assert_eq!(life.defeated[0].resident.id, id);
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
                        assert!(
                            matches!(e.body, Body::Creature(Pigman) | Body::Young(Pigman)),
                            "seed {seed}"
                        );
                        assert_eq!(matches!(e.body, Body::Young(_)), young);
                        assert_eq!(e.health, Pigman.max_hp());
                    } else {
                        assert!(matches!(e.body, Body::Creature(Pig) | Body::Young(Pig)));
                        assert!((4..=5).contains(&e.health));
                    }
                    assert_eq!(items(&life, 329), 0);
                    assert_eq!(life.saddles.contains_key(&id), !monsters && !young);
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
fn the_host_renews_only_the_original_passenger_on_the_exposed_pig() {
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
    assert!(matches!(second.mount,Some(Ride::Pig(id)) if id==exposed));
    assert_eq!(life.saddles.len(), 1);
    assert_eq!(items(&life, 329), 0);
    let mut stolen = reload(&first);
    stolen.mount = second.mount;
    life.validate_ride(&mut stolen);
    assert!(stolen.mount.is_none());
    for _ in 0..7 {
        life.time += 1;
        let renewed = life.act(&mut w, &mut second, near(), false, None);
        assert_eq!(renewed.teleport, Some(above(mob(&life, exposed).at, 2.)));
        life.act(&mut w, &mut first, near(), false, None);
    }
    let mut expired = reload(&second);
    // A stale ticket on the second explorer cannot follow the survivor.
    second.mount = Some(Ride::Pig(covered));
    let invalid = life.act(&mut w, &mut second, near(), false, None);
    assert!(invalid.teleport.is_none());
    assert!(second.mount.is_none());
    let valid = life.act(&mut w, &mut first, near(), false, None);
    assert_eq!(valid.teleport, Some(above(mob(&life, covered).at, 1.)));
    life.time += 6;
    life.reconcile_saddles();
    life.validate_ride(&mut expired);
    assert!(expired.mount.is_none());
}

#[test]
fn lightning_extends_existing_fire_once_per_bolt_even_after_reloading() {
    use crate::travel::Dimension::Overworld;
    for (prior, end) in [
        (None, 68),
        (Some(8), 68),
        (Some(9), 10),
        (Some(600), 601),
        (Some(u64::MAX), u64::MAX),
    ] {
        let (mut life, mut w) = arena();
        life.time = 7;
        life.spawn_creature(point(0, 0), Giant);
        let id = life.next_id;
        if let Some(until) = prior {
            life.burning.insert(id, until);
        }
        strike(&mut life, &mut w);
        assert_eq!(life.burning[&id], end);
        assert_eq!(mob(&life, id).health, Giant.max_hp() - 5);
        life = reload(&life);
        Life::check_actors([(Overworld, &life)].into_iter()).unwrap();
        strike(&mut life, &mut w);
        assert_eq!(life.burning[&id], end.saturating_add(1));
        assert_eq!(mob(&life, id).health, Giant.max_hp() - 10);
    }
}

#[test]
fn rain_clears_a_struck_cows_timer_between_pulses_without_undoing_the_hit() {
    for already_alight in [false, true] {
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
        if already_alight {
            life.burning.insert(id, 600);
        }
        life.tick(&mut w, &[[3., 116., 0.]]);
        assert_eq!(mob(&life, id).health, Cow.max_hp() - 5);
        assert!(!life.burning.contains_key(&id));
        life.environment.weather = crate::environment::Weather::Clear;
        life.time = 19;
        life.tick(&mut w, &[]);
        assert_eq!(mob(&life, id).health, Cow.max_hp() - 5);
    }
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

#[test]
fn lightning_kills_turtles_and_adds_one_bowl_only_for_each_adult() {
    let (mut life, mut w) = arena();
    for (x, body) in [
        (0, Body::Creature(Turtle)),
        (-2, Body::Young(Turtle)),
        (2, Body::Creature(Turtle)),
    ] {
        life.entity(point(x, 0), body, Turtle.max_hp());
    }
    strike(&mut life, &mut w);
    assert_eq!(life.defeated.len(), 3);
    assert_eq!(items(&life, 281), 2);
    // The first adult's ordinary first-tick roll still yields seagrass.
    assert!((1..=4).contains(&items(&life, 4282)));
    life = reload(&life);
    ticks(&mut life, &mut w, point(10, 0), 4);
    assert_eq!(items(&life, 281), 2);
    assert!(
        life.entities
            .iter()
            .all(|e| matches!(e.body, Body::Drop(_)))
    );
}

#[test]
fn shelter_and_unrelated_turtle_deaths_grant_no_lightning_bowl() {
    let (mut life, mut w) = arena();
    life.entity(point(0, 0), Body::Creature(Turtle), Turtle.max_hp());
    w.set(0, Y + 2, 0, Block::Stone);
    life.strike_creatures(
        &mut w,
        crate::environment::Lightning {
            at: [0, Y + 3, 0],
            tick: life.time,
        },
    );
    assert_eq!(life.entities[0].health, Turtle.max_hp());
    let mut e = life.entities.pop().unwrap();
    e.health = 0;
    life.finish_creature(&mut w, e, 3);
    assert_eq!(items(&life, 281), 0);
}

#[test]
fn mooshroom_lightning_flips_each_age_and_coat_once_per_bolt_across_saves() {
    for body in [Body::Creature(Mooshroom), Body::Young(Mooshroom)] {
        for coat in [0, 1] {
            let (mut life, mut w) = arena();
            life.time = 7;
            life.entity(point(1, 0), body, 2);
            let id = life.next_id;
            life.entities[0].paint(coat);
            for (new_bolt, expected) in [(true, coat ^ 1), (false, coat ^ 1), (true, coat)] {
                if new_bolt {
                    strike(&mut life, &mut w);
                } else {
                    // Flash visuals are transient. Replaying the previous
                    // strike after reload must not process a second hit.
                    assert!(life.environment.lightning.is_none());
                    life.environment.lightning = Some(crate::environment::Lightning {
                        at: [0, Y, 0],
                        tick: life.time,
                    });
                    life.tick(&mut w, &[point(9, 0)]);
                }
                life = reload(&life);
                let animal = mob(&life, id);
                assert_eq!(animal.form.coat(), expected);
                assert_eq!(animal.health, 2);
                assert!(matches!(
                    (body, animal.body),
                    (Body::Young(_), Body::Young(Mooshroom))
                        | (Body::Creature(_), Body::Creature(Mooshroom))
                ));
                assert!(!life.burning.contains_key(&id));
            }
        }
    }
}

#[test]
fn mooshroom_lightning_respects_exposure_and_leaves_other_fire_alone() {
    let (mut life, mut w) = arena();
    let exposed = add(&mut life, Mooshroom, 3, 0);
    let outside = add(&mut life, Mooshroom, 4, 0);
    let covered = add(&mut life, Mooshroom, -2, 0);
    let cow = add(&mut life, Cow, -1, 0);
    life.burning.insert(exposed, 100);
    w.set(-2, Y + 2, 0, Block::Stone);
    life.strike_creatures(
        &mut w,
        crate::environment::Lightning {
            at: [0, Y + 3, 0],
            tick: life.time,
        },
    );
    assert_eq!(mob(&life, exposed).form.coat(), 1);
    assert_eq!(mob(&life, exposed).health, 20);
    assert_eq!(life.burning[&exposed], 100);
    for id in [outside, covered] {
        assert_eq!(mob(&life, id).form.coat(), 0);
        assert_eq!(mob(&life, id).health, 20);
        assert!(!life.burning.contains_key(&id));
    }
    assert_eq!(mob(&life, cow).health, 15);
    assert!(life.burning.contains_key(&cow));
}

#[test]
fn only_a_falling_pig_counts_toward_the_riding_goal() {
    use crate::progress::Goal as Award;

    for convert in [false, true] {
        let (mut life, mut w) = arena();
        life.rules.spawn_monsters = true;
        let id = add(&mut life, Pig, 0, 0);
        let (mut rider, _) = player(77, 0);
        rider.mount = Some(Ride::Pig(id));
        life.saddles.insert(id, Some((rider.owner, life.time)));
        if convert {
            strike(&mut life, &mut w);
        }
        let at = life.follow_ride(Ride::Pig(id), &rider).unwrap();
        // Delayed rider coordinates do not change the mount's altitude.
        life.tick_actor(&mut w, &mut rider, above(at, 6.), false);
        life.tick_actor(&mut w, &mut rider, at, false);
        assert!(!rider.journal.has(Award::Pig));
        let mount = life.entities.iter_mut().find(|e| e.id == id).unwrap();
        let ground = mount.at;
        mount.at = above(ground, 6.);
        life.tick_actor(&mut w, &mut rider, above(at, 6.), false);
        life.entities.iter_mut().find(|e| e.id == id).unwrap().at = ground;
        life.tick_actor(&mut w, &mut rider, at, false);
        assert!(rider.mount.is_some());
        assert_eq!(rider.journal.has(Award::Pig), !convert);
    }
}
