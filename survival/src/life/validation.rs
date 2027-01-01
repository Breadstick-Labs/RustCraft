//! Damage and healing meet at both command and world-tick boundaries.
mod arrival;
mod attachments;
mod candle_cakes;
mod candles;
mod cart_focus;
mod combat_goals;
mod completion;
mod drinks;
mod exit;
mod gravity;
mod height;
mod liquids;
mod maps;
mod metabolism;
mod mining_preview;
mod notes;
mod passage;
mod pressure;
mod receipts;
mod signs;
mod sites;
mod stations;
mod tnt;
mod uses;
mod weather;
mod wharf;
use super::*;
use crate::{
    alchemy::{Effect, dose},
    progress::Mode,
    travel::Dimension,
    validation::record,
};
use rustcraft_voxel::{Generator, machines::Blast};
use serde_json::json;

const AIM: Aim = Aim {
    feet: [0.5, 116., 0.5],
    direction: [0., 0., -1.],
    slot: 0,
    hit: None,
    can_place: false,
};

fn reload<T: Serialize + serde::de::DeserializeOwned>(value: &T) -> T {
    serde_json::from_slice(&serde_json::to_vec(value).unwrap()).unwrap()
}

fn drops(life: &Life) -> Vec<u16> {
    let mut items = life
        .entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) => Some(s.id),
            _ => None,
        })
        .collect::<Vec<_>>();
    items.sort_unstable();
    items
}

fn splash(life: &mut Life, metadata: &[u16]) {
    let impacts = metadata
        .iter()
        .enumerate()
        .map(|(n, &meta)| {
            let projectile = 50 + n as u64;
            life.alchemy.bottles.insert(projectile, meta);
            Impact {
                projectile,
                item: 373,
                at: AIM.feet,
                owner: Some(1),
            }
        })
        .collect::<Vec<_>>();
    life.alchemy.tick(
        &impacts,
        &mut life.entities,
        &life.environment.owner,
        &life.horses,
    );
    life.alchemy.finish_step(&life.entities, life.time);
}

#[test]
fn every_fatal_route_settles_once_before_a_checkpoint() {
    for mode in [Mode::Survival, Mode::Hardcore] {
        for cause in [
            "direct",
            "drink",
            "splash",
            "bed",
            "pearl",
            "blast",
            "starvation",
        ] {
            let mut w = if cause == "bed" {
                World::with_generator(79, Generator::Nether)
            } else {
                World::new(79)
            };
            let mut life = Life::default();
            life.rules.difficulty = Difficulty::Hard;
            let mut actor = Explorer {
                mode,
                owner: 1,
                poison: 101,
                ..Default::default()
            };
            actor.vitals.health = 10;
            actor.pack.items.belt[0] = Some(Stack {
                meta: 8236,
                ..Stack::one(373)
            });
            actor.pack.items.bag[0] = Some(Stack::one(264));
            actor.pack.grid.slots[2] = Some(Stack::one(4));
            actor.pack.cursor = Some(Stack::one(17));
            actor.gear.armor[0] = Some(Stack::one(298));
            actor.gear.levels = 11;
            actor.apply(dose(8194).unwrap());
            let mut location = AIM.feet;
            match cause {
                "direct" => {
                    actor.station = Station::Pack;
                    life.hit_player(&mut actor, AIM.feet, 100, false);
                }
                "drink" => {
                    life.act(&mut w, &mut actor, AIM, false, Some(Command::Use));
                    for _ in 0..32 {
                        assert_eq!(actor.vitals.health, 10);
                        assert_eq!(actor.journal.deaths, 0);
                        life.time += 1;
                        life.act(&mut w, &mut actor, AIM, false, None);
                    }
                }
                "splash" => {
                    splash(&mut life, &[16428, 16389]);
                    life.tick_actor(&mut w, &mut actor, AIM.feet, false);
                }
                "bed" => {
                    actor.journey.teleported(Dimension::Nether);
                    let pos = [0, 116, -2];
                    // An exposed player and an isolated chamber keep the
                    // blast lethal and the drops limited to the inventory.
                    for x in -1..=1 {
                        for y in 115..=118 {
                            for z in -3..=1 {
                                let wall = x != 0 || y == 115 || y == 118 || z == -3 || z == 1;
                                w.set(x, y, z, if wall { Block::Obsidian } else { Block::Air });
                            }
                        }
                    }
                    w.set(0, 116, -2, Block::Bed);
                    let aim = Aim {
                        hit: Some((pos, [0, 117, -2])),
                        ..AIM
                    };
                    let out = life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
                    assert_eq!(out.changed, Some(pos));
                }
                "pearl" => {
                    actor.vitals.health = 5;
                    location = [7.5, 100., 0.5];
                    life.arrivals.insert(actor.owner, location);
                    life = reload(&life);
                    let out = life.act(&mut w, &mut actor, AIM, false, None);
                    assert_eq!(out.teleport, Some(location));
                }
                "blast" => {
                    actor.interaction.activity = Activity::Eating {
                        started: 0,
                        slot: 0,
                        item: 366,
                    };
                    life.apply_blast(
                        &mut w,
                        Blast {
                            at: cell(AIM.feet),
                            center: AIM.feet,
                            power: 3.,
                            ..Default::default()
                        },
                    );
                    life.tick_actor(&mut w, &mut actor, AIM.feet, false);
                }
                "starvation" => {
                    actor.vitals.health = 1;
                    actor.vitals.food = 0;
                    // The next regeneration pulse is one tick too late.
                    for _ in 0..79 {
                        actor
                            .vitals
                            .tick(Difficulty::Hard, false, false, false, false);
                    }
                    let mut healing = dose(8193).unwrap();
                    healing.ticks = 51;
                    actor.apply(healing);
                    life.tick_actor(&mut w, &mut actor, AIM.feet, false);
                }
                _ => unreachable!(),
            }
            assert_eq!(actor.vitals.health, 0, "{mode:?}/{cause}");
            assert_eq!(actor.journal.deaths, 1);
            assert_eq!(actor.gear.levels, 0);
            assert!(actor.gear.effects.is_empty());
            assert!(actor.gear.armor.iter().all(Option::is_none));
            assert!(actor.pack.death_drops().is_empty());
            assert!(matches!(actor.station, Station::Closed));
            assert_eq!(actor.interaction.activity, Activity::Idle);
            assert_eq!(actor.poison, 0);
            assert!(life.entities.iter().all(|e| e.at == location));
            let item = if cause == "drink" { 374 } else { 373 };
            assert_eq!(drops(&life), [4, 17, 264, 298, item]);

            actor = reload(&actor);
            life = reload(&life);
            for _ in 0..3 {
                life.tick_actor(&mut w, &mut actor, location, false);
                life.hit_player(&mut actor, location, 100, false);
                life.act(&mut w, &mut actor, AIM, false, Some(Command::Use));
            }
            let out = life.act(&mut w, &mut actor, AIM, false, Some(Command::Respawn));
            if mode == Mode::Hardcore {
                assert!(out.travel.is_none() && out.teleport.is_none());
                assert_eq!(actor.vitals.health, 0);
            } else {
                if cause == "bed" {
                    assert_eq!(out.travel.unwrap().dest, Dimension::Overworld);
                } else {
                    assert!(out.teleport.is_some());
                }
                life.tick_actor(&mut w, &mut actor, [24., 116., 24.], false);
                assert_eq!(actor.vitals.health, 20);
                assert_eq!(actor.vitals.food, 20);
            }
            assert_eq!(actor.journal.deaths, 1);
            assert_eq!(drops(&life), [4, 17, 264, 298, item]);
            record(
                "fatal",
                format!("{mode:?}/{cause}"),
                json!({
                    "deaths":actor.journal.deaths, "after_respawn":actor.vitals.health,
                    "drops":drops(&life), "poison":actor.poison, "saved":true
                }),
            );
        }
    }
}

#[test]
fn lethal_contact_prevents_scheduled_recovery() {
    for food in 18..=20 {
        for (health, submerged, fire, burn, lava) in [
            (1, true, false, false, false),
            (2, true, false, false, false),
            (1, false, true, false, false),
            (1, false, false, true, false),
            (1, false, false, false, true),
            (2, false, false, false, true),
            (4, false, false, false, true),
        ] {
            let mut v = Vitals::default();
            v.health = health;
            v.food = food;
            v.saturation = 0.; // Schedule slow healing on tick 80.
            for _ in 0..79 {
                v.tick(Difficulty::Hard, false, false, false, false);
            }
            v.air = -19;
            v.fire_ticks = if burn { 20 } else { 0 };
            for mut check in [v.clone(), reload(&v)] {
                check.tick(Difficulty::Hard, submerged, false, fire, lava);
                check.heal(6);
                assert_eq!(check.health, 0);
            }
            v.tick(Difficulty::Hard, false, true, false, false);
            assert_eq!(v.health, health + 1);
        }
    }
}

#[test]
fn a_new_life_cannot_receive_the_previous_lifes_teleport_or_status() {
    let mut w = World::new(10);
    let mut life = Life::default();
    let mut a = Explorer {
        owner: 7,
        ..Default::default()
    };
    let old = life.throw_item(AIM.feet, AIM.direction, 368, Some(a.owner));
    let other = life.throw_item(AIM.feet, AIM.direction, 368, Some(8));
    life.arrivals.insert(a.owner, [12.; 3]);
    a.mount = Some(Ride::Pig(5));
    life.saddles.insert(5, Some((a.owner, 0)));
    life.hit_player(&mut a, AIM.feet, 100, false);
    assert!(a.mount.is_none() && life.saddles[&5].is_none());
    assert!(life.arrivals.is_empty());
    assert!(!life.throwers.contains_key(&old));
    assert_eq!(life.throwers[&other], 8);
    // A pre-fix checkpoint may still carry unclaimed items and statuses.
    a.poison = 101;
    a.gear.armor[0] = Some(Stack::one(298));
    a.pack.items.belt[0] = Some(Stack::one(264));
    a.last_height = Some(230.);
    a.gear.effects.push(dose(8196).unwrap());
    life.act(&mut w, &mut a, AIM, false, Some(Command::Respawn));
    assert_eq!(a.poison, 0);
    assert_eq!(drops(&life), [264, 298]);
    assert!(a.gear.armor[0].is_none() && a.pack.items.belt[0].is_none());
    assert!(a.last_height.is_none() && a.gear.effects.is_empty());
    assert!(
        life.act(&mut w, &mut a, AIM, false, None)
            .teleport
            .is_none()
    );
    life.hit_player(&mut a, AIM.feet, 100, false);
    assert_eq!(a.journal.deaths, 2);
}

#[test]
fn overlapping_effects_run_one_clock_per_dose_and_one_pulse_per_effect() {
    let mut life = Life::default();
    let mut a = Explorer::default();
    a.vitals.health = 8;
    let mut long = dose(8193).unwrap();
    long.ticks = 100;
    let mut short = dose(8225).unwrap();
    short.ticks = 25;
    a.apply(long);
    a.apply(short);
    a.apply(long);
    a = reload(&a);
    life.tick_effects(&mut a, AIM.feet);
    assert_eq!(a.vitals.health, 9);
    assert_eq!(a.condition_label().as_deref(), Some("Regen II 2s"));
    for _ in 1..25 {
        life.tick_effects(&mut a, AIM.feet);
    }
    assert_eq!(a.gear.active(Effect::Regeneration), Some(0));
    assert_eq!(a.gear.effects.len(), 1);
    assert_eq!(a.gear.effects[0].ticks, 75);
    assert_eq!(a.condition_label().as_deref(), Some("Regen 4s"));
    a.apply(short);
    a.pack.items.belt[0] = Some(Stack::one(335));
    a.consume_meal(0, 335, 0);
    assert!(a.gear.effects.is_empty());

    life.spawn_creature(AIM.feet, Creature::Cow);
    let id = life.entities[0].id;
    splash(&mut life, &[16418, 16386]);
    life = reload(&life);
    assert_eq!(life.alchemy.speed(id), 1.4);
    for _ in 1..1351 {
        splash(&mut life, &[]);
    }
    assert_eq!(life.alchemy.speed(id), 1.2);
    for _ in 1351..2701 {
        splash(&mut life, &[]);
    }
    assert_eq!(life.alchemy.speed(id), 1.);
}

#[test]
fn healing_preserves_tame_wolves_and_the_two_hp_split_forms() {
    use Creature::*;
    let mut life = Life::default();
    for (body, hp) in [
        (Body::Creature(Wolf), 7),
        (Body::Creature(Wolf), 19),
        (Body::Creature(Wolf), 39),
        (Body::Young(Slime), 1),
        (Body::Young(MagmaCube), 1),
        (Body::Young(Chicken), 1),
        (Body::Creature(Enderman), 38),
    ] {
        life.entity(AIM.feet, body, hp);
    }
    life.environment.owner.insert(life.entities[1].id, 9);
    life.environment.owner.insert(life.entities[2].id, 9);
    life = reload(&life);
    splash(&mut life, &[16389, 16385]);
    for _ in 0..50 {
        splash(&mut life, &[]);
    }
    assert_eq!(
        life.entities.iter().map(|e| e.health).collect::<Vec<_>>(),
        [8, 26, 40, 2, 2, 4, 40]
    );
}

#[test]
fn one_fatal_impact_on_a_healing_tick_has_one_observer_record_and_one_reward() {
    for timed in [true, false] {
        let mut life = Life::default();
        let mut w = World::new(79);
        w.set(0, 115, 0, Block::Stone);
        w.set(0, 116, 0, Block::Air);
        life.time = 510;
        life.spawn_creature(AIM.feet, Creature::Chicken);
        let id = life.entities[0].id;
        if timed {
            splash(&mut life, &[16385]);
            for _ in 1..26 {
                splash(&mut life, &[]);
            }
        }
        life.throw_bottle(AIM.feet, [0., -1., 0.], 16428, Some(1));
        life.throw_bottle(AIM.feet, [0., -1., 0.], 16389, Some(2));
        life = reload(&life);
        life.tick(&mut w, &[[6., 116., 0.5]]);
        assert!(!life.entities.iter().any(|e| e.id == id));
        let visible = life.visible(AIM.feet);
        assert_eq!(visible.iter().filter(|e| e.id == id).count(), 1);
        assert!(visible.iter().any(|e| e.id == id && e.health == 0));
        life = reload(&life);
        for _ in 0..13 {
            life.tick(&mut w, &[[6., 116., 0.5]]);
        }
        assert_eq!(life.encounter.view(AIM.feet).rewards.len(), 1);
        assert_eq!(drops(&life).iter().filter(|&&id| id == 365).count(), 1);
        assert!(!life.visible(AIM.feet).iter().any(|e| e.id == id));
    }
}

#[test]
fn an_uncredited_death_on_the_last_burn_tick_keeps_the_saddle_and_cooked_drop_once() {
    let mut life = Life::default();
    let mut w = World::new(79);
    life.time = 19;
    life.spawn_creature(AIM.feet, Creature::Pig);
    let id = life.entities[0].id;
    life.saddles.insert(id, None);
    life.burning.insert(id, 21);
    life.apply_blast(
        &mut w,
        Blast {
            at: cell(AIM.feet),
            center: AIM.feet,
            power: 3.,
            ..Default::default()
        },
    );
    assert_eq!(life.entities[0].health, 0);
    life = reload(&life);
    for _ in 0..2 {
        life.tick(&mut w, &[]);
    }
    assert_eq!(drops(&life), [320, 329]);
    assert!(life.encounter.view(AIM.feet).rewards.is_empty());
    assert!(!life.saddles.contains_key(&id));
}

#[test]
fn creative_actions_cannot_enter_the_death_screen_before_maintenance() {
    let mut w = World::new(23);
    let mut life = Life::default();
    let mut a = Explorer {
        mode: Mode::Creative,
        ..Default::default()
    };
    a.vitals.health = 3;
    let bottle = Some(Stack {
        meta: 8236,
        ..Stack::one(373)
    });
    a.pack.items.belt[0] = bottle;
    life.act(&mut w, &mut a, AIM, false, Some(Command::Use));
    assert!(a.interaction.eating());
    for _ in 0..32 {
        life.time += 1;
        life.act(&mut w, &mut a, AIM, false, None);
    }
    assert!(!a.interaction.eating());
    assert_eq!(a.vitals.health, 3);
    assert_eq!(a.pack.items.belt[0], bottle);
    life.arrivals.insert(a.owner, AIM.feet);
    let out = life.act(&mut w, &mut a, AIM, false, None);
    assert_eq!(out.teleport, Some(AIM.feet));
    assert_eq!(a.vitals.health, 3);
    assert_eq!(a.journal.deaths, 0);
    assert!(life.entities.is_empty());
}

#[test]
fn pearl_arrival_uses_fall_enchantments_and_resistance_without_armor_wear() {
    for (spell, resist, hp) in [
        (None, false, 15.),
        (Some(2), false, 17.4),
        (Some(0), false, 15.8),
        (None, true, 17.),
    ] {
        let mut life = Life::default();
        let mut w = World::new(4);
        let mut a = Explorer::default();
        let mut boots = Stack::one(313);
        if let Some(id) = spell {
            let mut spells = boots.spells();
            spells.add(id, 4);
            boots.enchant(spells);
        }
        a.gear.armor[3] = Some(boots);
        if resist {
            a.gear.absorb(
                crate::alchemy::Dose {
                    effect: Effect::Resistance,
                    ticks: 100,
                    amplifier: 1,
                    splash: false,
                },
                true,
            );
        }
        life.arrivals.insert(a.owner, AIM.feet);
        let out = life.act(&mut w, &mut a, AIM, false, None);
        assert_eq!(out.teleport, Some(AIM.feet));
        assert!(
            (a.vitals.exact_health() - hp).abs() < 1e-4,
            "{spell:?} {resist}"
        );
        assert_eq!(a.gear.armor[3], Some(boots));
        assert_eq!(serde_json::to_value(&a.vitals).unwrap()["exhaustion"], 0.);
    }
}

#[test]
fn fire_resistance_protects_through_the_last_tick_without_quenching_existing_burns() {
    let mut life = Life::default();
    let mut w = World::new(4);
    w.set(0, 115, 0, Block::Stone);
    for y in 116..128 {
        w.set(0, y, 0, Block::Air);
    }
    life.time = 19;
    life.set_world_time(6000);
    life.spawn_creature(AIM.feet, Creature::Zombie);
    let id = life.entities[0].id;
    life.burning.insert(id, 70);
    splash(&mut life, &[16387]);
    life = reload(&life);
    life.tick(&mut w, &[AIM.feet]);
    assert_eq!(life.entities[0].health, 20);
    assert_eq!(life.burning.get(&id), Some(&70));
    // Isolate the impact from the zombie's own pending melee strike.
    let mut life = Life::default();
    let mut a = Explorer::default();
    let mut last = dose(8195).unwrap();
    last.ticks = 1;
    a.apply(last);
    a.vitals.fire_ticks = 20;
    life.impacts.push(Impact {
        projectile: 3,
        item: 377,
        at: AIM.feet,
        owner: None,
    });
    life.tick_actor(&mut w, &mut a, AIM.feet, false);
    assert_eq!((a.vitals.health, a.vitals.fire_ticks), (20, 19));
    assert!(a.gear.effects.is_empty());
    life.tick_actor(&mut w, &mut a, AIM.feet, false);
    assert_eq!((a.vitals.health, a.vitals.fire_ticks), (16, 80));
}

#[test]
fn horse_snapshot_cannot_evict_an_occupied_seat_when_the_farm_is_full() {
    let mut life = Life::default();
    let mut viewer = Explorer::default();
    let anchor = [0.5, 116., 0.5];
    life.horse_arrival(
        anchor,
        false,
        horses::Coat::wild(5),
        horses::Traits::wild(7),
    );
    let id = life.entities[0].id;
    assert!(life.horses.get_mut(&id).unwrap().board(
        crate::life::Creature::Horse,
        viewer.owner,
        life.time,
        false,
        0
    ));
    viewer.mount = Some(Ride::Horse(id));
    let feet = [anchor[0], anchor[1] + horses::SEAT, anchor[2]];
    for _ in 0..Life::VIEW_LIMIT {
        life.entity(feet, Body::Creature(Creature::Chicken), 4);
    }
    let entities = life.visible(feet);
    assert_eq!(entities.len(), Life::VIEW_LIMIT);
    let view = life.horse_view(feet, &entities, &viewer, []);
    assert!(view.valid(&entities, &viewer, 0));
    assert_eq!(view.animal(id).unwrap().rider, Some(0));
}
