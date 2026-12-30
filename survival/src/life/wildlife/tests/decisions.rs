use super::*;
use Creature::*;
use brain::Focus;

fn reload(life: &Life) -> Life {
    serde_json::from_slice(&serde_json::to_vec(life).unwrap()).unwrap()
}

#[test]
fn daylight_uses_the_whole_column_in_tall_worlds() {
    let mut world = World::with_generator(7, rustcraft_voxel::Generator::Tall);
    let feet = [-0.5, -10., 0.5];
    let roof = world.max_y() - 1;
    for y in -8..=roof {
        world.set(-1, y, 0, Block::Air);
    }
    for (cover, exposed) in [
        (Block::Glass, true),
        (Block::Ice, true),
        (Block::PistonHeadNorth, true),
        (Block::PistonHead, false),
        (Block::Stone, false),
    ] {
        world.set(-1, roof, 0, cover);
        assert_eq!(terrain::exposed(&mut world, feet), exposed, "{cover:?}");
    }
    world.set(-1, roof, 0, Block::Air);
    for cover in [Block::Stone, Block::Farmland, Block::PistonHeadDown] {
        world.set(-1, -8, 0, cover);
        assert!(!terrain::exposed(&mut world, feet), "{cover:?}");
    }
}

#[test]
fn overhead_light_and_archery_are_independent() {
    for kind in [Skeleton, Stray, Bogged] {
        for (roof, height, lit) in [
            (Block::Glass, 3, true),
            (Block::Air, 2, true),
            (Block::Stone, 2, false),
            (Block::Stone, 6, false),
        ] {
            let (mut life, mut w) = arena();
            life.set_world_time(1000);
            for x in -14..=14 {
                for z in -10..=10 {
                    w.set(x, Y + height, z, roof);
                }
            }
            life.spawn_creature(point(0, 0), kind);
            let id = life.entities.last().unwrap().id;
            let target = point(-8, 0);
            let mut shots = 0;
            let mut burning = false;
            let mut pulses = 0;
            for tick in 1..=120 {
                life.tick(&mut w, &[target]);
                if tick == 12 {
                    life = reload(&life);
                }
                let visible = life
                    .visible(target)
                    .into_iter()
                    .find(|e| e.id == id)
                    .unwrap();
                // Once a sunlight check succeeds, its eight-second fire
                // outlasts this trial. The initial delay can vary.
                if burning || !lit {
                    assert_eq!(visible.on_fire(), lit, "{kind:?} {roof:?} tick {tick}");
                }
                burning = visible.on_fire();
                if burning && tick % 20 == 0 {
                    pulses += 1;
                }
                if life
                    .entities
                    .iter()
                    .any(|e| e.age == 0 && matches!(e.body, Body::Missile { arrow: true, .. }))
                {
                    shots += 1;
                    assert_eq!(visible.mob_signal(), MobSignal::Strike(0));
                    assert!(visible.aim_yaw().is_some());
                }
            }
            assert!(shots >= 2, "{roof:?} {shots}");
            assert_eq!(burning, lit, "{kind:?} {roof:?}");
            assert_eq!(mob(&life, id).health, kind.max_hp() - pulses);
        }
    }
}

#[test]
fn shade_stops_renewal_and_water_quenches_the_single_fire_clock() {
    let (mut life, mut w) = arena();
    life.set_world_time(1000);
    let id = add(&mut life, Zombie, 0, 0);
    let viewer = point(8, 0);
    life.burning.insert(id, 40);
    ticks(&mut life, &mut w, viewer, 20);
    assert_eq!(mob(&life, id).health, 19);
    let end = life.burning[&id];
    assert!((161..=life.time + 160).contains(&end));
    life.set_world_time(16000);
    life.tick(&mut w, &[viewer]);
    assert_eq!(life.burning[&id], end);
    let [x, y, z] = cell(mob(&life, id).at);
    w.set(x, y, z, Block::Water);
    life.tick(&mut w, &[viewer]);
    assert!(!life.burning.contains_key(&id));
    assert!(!life.visible(viewer).iter().any(|e| e.on_fire()));
}

#[test]
fn cave_spider_bites_obey_difficulty_and_engagement_survives_brightening() {
    for (difficulty, poison) in [
        (Difficulty::Easy, 0),
        (Difficulty::Normal, 140),
        (Difficulty::Hard, 300),
    ] {
        for armored in [false, true] {
            let (mut life, mut w) = arena();
            life.rules.difficulty = difficulty;
            let id = add(&mut life, CaveSpider, 1, 0);
            let (mut a, p) = player(42, 0);
            if armored {
                a.gear.armor = [310, 311, 312, 313].map(|item| Some(Stack::one(item)));
            }
            life.tick_players(&mut w, [(&a, &p)]);
            life.set_world_time(1000);
            life.brains.get_mut(&id).unwrap().next_attack = life.time + 1;
            life.tick_players(&mut w, [(&a, &p)]);
            life.tick_actor(&mut w, &mut a, p.feet, false);
            assert!(a.vitals.exact_health() < 20.);
            assert_eq!(a.poison, poison);
        }
    }
}

#[test]
fn wolves_hunt_skeletons_and_only_assist_their_own_player() {
    let (mut life, mut w) = arena();
    let wolf = add(&mut life, Wolf, 0, 0);
    let bone = add(&mut life, Skeleton, 5, 0);
    let (a, p) = player(42, -1);
    life.tick_players(&mut w, [(&a, &p)]);
    assert!(matches!(life.brains[&wolf].plan.focus,Some(Focus::Creature(id)) if id==bone));
    life.environment.owner.insert(wolf, a.owner);
    let sheep = add(&mut life, Sheep, 0, 3);
    life.alarm(sheep, 77, p.feet);
    assert!(life.brains[&wolf].defend.is_none());
    life.alarm(sheep, 42, p.feet);
    life = reload(&life);
    life.tick_players(&mut w, [(&a, &p)]);
    assert!(matches!(life.brains[&wolf].plan.focus,Some(Focus::Creature(id)) if id==sheep));
    life.environment.sitting.insert(wolf);
    life.tick_players(&mut w, [(&a, &p)]);
    assert_eq!(life.brains[&wolf].plan.goal, Goal::Sit);
}

#[test]
fn only_the_seated_riders_carrot_steers_the_pig() {
    let (mut life, mut w) = arena();
    let id = add(&mut life, Pig, 0, 0);
    let (mut a, mut p) = player(42, 0);
    let (mut b, mut q) = player(33, 1);
    life.saddles.insert(id, Some((42, life.time)));
    a.mount = Some(Ride::Pig(id));
    p.yaw = std::f32::consts::FRAC_PI_2;
    q.yaw = -p.yaw;
    for actor in [&mut a, &mut b] {
        actor.pack.items.belt[0] = Some(Stack::one(643));
    }
    for _ in 0..12 {
        life.saddles.insert(id, Some((a.owner, life.time)));
        life.tick_players(&mut w, [(&b, &q), (&a, &p)]);
    }
    assert!(mob(&life, id).at[0] > 1.5);
    let use_item = Aim {
        feet: p.feet,
        ..aim(0.)
    };
    for _ in 0..2 {
        life.act(&mut w, &mut a, use_item, false, Some(Command::Use));
    }
    assert_eq!(a.pack.items.belt[0].unwrap().damage(), 7);
    assert!(reload(&life).brains[&id].boost_until > life.time);
}

#[test]
fn forced_fuse_survives_retreat_and_reload() {
    let (mut life, mut w) = arena();
    add(&mut life, Creeper, 0, 0);
    let (mut a, p) = player(7, 12);
    a.pack.items.belt[0] = Some(Stack::one(259));
    assert!(life.pet_use(&mut a, 0, 0, 259));
    assert_eq!(a.pack.items.belt[0].unwrap().damage(), 1);
    ticks(&mut life, &mut w, p.feet, 15);
    life = reload(&life);
    ticks(&mut life, &mut w, p.feet, 15);
    assert!(
        !life
            .entities
            .iter()
            .any(|e| matches!(e.body, Body::Creature(Creeper)))
    );
}

#[test]
fn ink_is_a_short_lived_attack_response_independent_of_glow() {
    let (mut life, mut w) = arena();
    for x in -6..=6 {
        for z in -6..=6 {
            for y in Y..Y + 3 {
                w.set(x, y, z, Block::Water);
            }
        }
    }
    let id = add(&mut life, Squid, 0, 0);
    let viewer = point(2, 0);
    life.alarm(id, 0, viewer);
    life.tick(&mut w, &[viewer]);
    assert_eq!(life.brains[&id].plan.goal, Goal::Flee);
    let view = |l: &Life| l.visible(viewer).into_iter().find(|e| e.id == id).unwrap();
    assert_eq!(view(&life).ink_age(), Some(1));
    assert_eq!(mob(&life, id).form, Form::Natural);
    life = reload(&life);
    ticks(&mut life, &mut w, viewer, 19);
    assert_eq!(view(&life).ink_age(), None);
}

#[test]
fn a_surviving_silverfish_wakes_stone_once_and_can_hide_without_loot() {
    let (mut life, mut w) = arena();
    let id = add(&mut life, Silverfish, 0, 0);
    w.set(2, Y - 1, 0, Block::InfestedStone);
    let viewer = point(-5, 0);
    life.alarm(id, 0, viewer);
    ticks(&mut life, &mut w, viewer, 10);
    life = reload(&life);
    ticks(&mut life, &mut w, viewer, 10);
    assert_eq!(w.get(2, Y - 1, 0), Block::Air);
    assert_eq!(
        life.entities
            .iter()
            .filter(|e| matches!(e.body, Body::Creature(Silverfish)))
            .count(),
        2
    );
    let pos = cell(mob(&life, id).at);
    life.resolve_actions(
        &mut w,
        vec![Action::Burrow(id, [pos[0], pos[1] - 1, pos[2]])],
    );
    assert!(
        !life
            .entities
            .iter()
            .any(|e| e.id == id || matches!(e.body, Body::Drop(_)))
    );
    assert_eq!(w.get(pos[0], pos[1] - 1, pos[2]), Block::InfestedStone);
}

#[test]
fn wet_snow_golems_take_damage_and_cannot_place_snow_in_water() {
    let (mut life, mut w) = arena();
    let id = add(&mut life, SnowGolem, 0, 0);
    life.time = 19;
    w.set(0, Y, 0, Block::Water);
    life.tick(&mut w, &[point(8, 0)]);
    assert_eq!(mob(&life, id).health, 19);
    assert_eq!(w.get(0, Y, 0), Block::Water);
}

#[test]
fn spider_light_observes_the_level_twelve_boundary_without_fetching_terrain() {
    for kind in [Spider, CaveSpider] {
        for (light, hostile) in [(11, true), (12, false)] {
            let (mut life, mut world) = arena();
            life.rules.advance_time = false;
            life.set_world_time(18_000);
            let id = add(&mut life, kind, 13, 0);
            world.set(13 + 15 - light, Y, 0, Block::Glowstone);
            let before = world.loaded_positions().count();
            let mut life = reload(&life);
            life.tick(&mut world, &[point(10, 0)]);
            assert_eq!(world.loaded_positions().count(), before);
            assert_eq!(
                matches!(life.brains[&id].plan.focus, Some(Focus::Player(_))),
                hostile,
                "{kind:?} at {light}"
            );
        }
    }
}

#[test]
fn bright_spiders_still_acquire_under_a_dark_roof_at_noon() {
    for kind in [Spider, CaveSpider] {
        let (mut life, mut w) = arena();
        life.set_world_time(1000);
        for x in -10..=10 {
            for z in -10..=10 {
                w.set(x, Y + 3, z, Block::Stone);
            }
        }
        let id = add(&mut life, kind, 0, 0);
        life.tick(&mut w, &[point(3, 0)]);
        assert!(matches!(
            life.brains[&id].plan.focus,
            Some(Focus::Player(_))
        ));
    }
}

#[test]
fn silverfish_burrow_and_wake_only_in_full_hosts_including_oriented_deepslate() {
    use Block::*;
    let (mut life, mut world) = arena();
    let origin = [0, Y, 0];
    world.set(0, Y - 1, 0, SmoothStone);
    world.set(-1, Y, 0, MossyCobblestone);
    world.set(0, Y, -1, StoneBrickStairs);
    world.set(1, Y, 0, CobbledDeepslate);
    let id = add(&mut life, Silverfish, 0, 0);
    for at in [[0, Y - 1, 0], [-1, Y, 0], [0, Y, -1], [1, Y, 0]] {
        life.resolve_actions(&mut world, vec![Action::Burrow(id, at)]);
        assert_eq!(mob(&life, id).health, 20);
    }
    world.set(10, Y + 6, 0, InfestedStoneBricks);
    world.set(11, Y, 0, InfestedStoneBricks);
    for &occupied in Block::ALL {
        let Some(host) = occupied.infested_host() else {
            continue;
        };
        world.set(0, Y + 1, 0, host);
        let id = life.entities[0].id;
        life.resolve_actions(&mut world, vec![Action::Burrow(id, [0, Y + 1, 0])]);
        assert!(life.entities.is_empty(), "{host:?}");
        assert_eq!(world.get(0, Y + 1, 0), occupied);
        life.resolve_actions(&mut world, vec![Action::Wake(origin, 0)]);
        assert_eq!(world.get(0, Y + 1, 0), Air);
        assert_eq!(life.entities.len(), 1);
        assert_ne!(life.entities[0].id, id);
        assert!(matches!(life.entities[0].body, Body::Creature(Silverfish)));
    }
    world.set(10, Y + 5, 0, InfestedCrackedStoneBricks);
    life.resolve_actions(&mut world, vec![Action::Wake(origin, 0)]);
    assert_eq!(world.get(10, Y + 5, 0), Air);
    assert_eq!(world.get(10, Y + 6, 0), InfestedStoneBricks);
    assert_eq!(world.get(11, Y, 0), InfestedStoneBricks);
}

#[test]
fn infested_blast_releases_only_surviving_residents_and_respects_peaceful() {
    for difficulty in [Difficulty::Peaceful, Difficulty::Normal] {
        let (mut life, mut world) = arena();
        life.rules.difficulty = difficulty;
        for &occupied in Block::ALL.iter().filter(|b| b.infested_host().is_some()) {
            world.set(0, Y, 0, occupied);
            let blast = life.machines.detonate(&mut world, [0, Y, 0], 2, 1);
            assert_eq!(blast.broken.get(&[0, Y, 0]), Some(&occupied));
            life.apply_blast(&mut world, blast);
            assert_eq!(world.get(0, Y, 0), Block::Air);
            assert_eq!(
                life.entities.len(),
                usize::from(difficulty != Difficulty::Peaceful)
            );
            for e in life.entities.drain(..) {
                assert!(matches!(e.body, Body::Creature(Silverfish)));
                assert_eq!(e.health, Silverfish.max_hp());
            }
        }
    }
}

#[test]
fn silverfish_that_survive_harming_or_poison_call_for_help_once_after_reload() {
    use crate::alchemy::{Delivery, Dose, Effect, Formula, Grade, Kind};
    for (kind, grade, health) in [
        (Kind::Harming, Grade::Base, 2),
        (Kind::Harming, Grade::Strong, 0),
        (Kind::Poison, Grade::Base, 7),
    ] {
        let (mut life, mut world) = arena();
        let at = point(0, 0);
        life.spawn_creature(at, Silverfish);
        let id = life.entities[0].id;
        let viewer = point(-5, 0);
        world.set(2, Y - 1, 0, Block::InfestedMossyStoneBricks);
        if kind == Kind::Poison {
            life.alchemy.sting(
                id,
                Dose {
                    effect: Effect::Poison,
                    ticks: 25,
                    amplifier: 0,
                    splash: false,
                },
            );
        } else {
            let stack = Formula::find(kind, grade).unwrap().stack(Delivery::Splash);
            life.alchemy.payloads.insert(71, stack);
            life.impacts.push(Impact {
                projectile: 71,
                item: 373,
                at,
                owner: Some(1),
            });
            life.release_bottles(&mut world);
        }
        life.alchemy.tick(
            &life.impacts,
            &mut life.entities,
            &life.environment.owner,
            &life.horses,
        );
        assert_eq!(mob(&life, id).health, health);
        life.wildlife_step(&mut world, &[Observer::at(viewer)]);
        life.alchemy.finish_step(&life.entities, life.time);
        life = reload(&life);
        ticks(&mut life, &mut world, viewer, 18);
        assert_eq!(world.get(2, Y - 1, 0), Block::InfestedMossyStoneBricks);
        ticks(&mut life, &mut world, viewer, 1);
        let expected = if health == 0 {
            Block::InfestedMossyStoneBricks
        } else {
            Block::Air
        };
        assert_eq!(world.get(2, Y - 1, 0), expected, "{kind:?} {grade:?}");
    }
}

mod calls;
