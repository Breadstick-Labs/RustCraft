use super::*;
use crate::{
    alchemy::{BREATH, Delivery, Formula, Grade, Kind, LINGERING, TIPPED},
    progress::Mode,
    validation::record,
};
use serde_json::json;

mod crops;
mod crowds;
mod ice;
mod impact;
mod motion;
mod reactions;
mod shell;
mod witch;

const AIM: Aim = Aim {
    feet: [0.5, 112., 0.5],
    direction: [0., -1., 0.],
    slot: 0,
    hit: None,
    can_place: false,
};

fn arena() -> World {
    let mut world = World::new(1438);
    for x in -3..=3 {
        for z in -3..=3 {
            world.set(x, 111, z, Block::Stone);
            for y in 112..=115 {
                world.set(x, y, z, Block::Air);
            }
        }
    }
    world
}

fn reload<T: serde::Serialize + serde::de::DeserializeOwned>(v: &T) -> T {
    serde_json::from_slice(&serde_json::to_vec(v).unwrap()).unwrap()
}

#[test]
fn actual_drinks_and_throws_survive_reload_and_apply_at_the_right_instant() {
    let mut w = arena();
    for formula in Formula::all() {
        for form in [Delivery::Drink, Delivery::Splash, Delivery::Lingering] {
            let mut life = Life::default();
            let mut actor = Explorer {
                owner: 71,
                ..Default::default()
            };
            actor.vitals.health = 12;
            let stack = formula.stack(form);
            actor.pack.items.belt[0] = Some(stack);
            life.act(&mut w, &mut actor, AIM, false, Some(Command::Use));
            let mut delay = 0;
            let mut impact = 0;
            if form == Delivery::Drink {
                for tick in 1..=32 {
                    assert_eq!(actor.pack.items.belt[0], Some(stack));
                    assert!(actor.gear.effects.is_empty());
                    assert_eq!(actor.vitals.health, 12);
                    life.time = tick;
                    life.act(&mut w, &mut actor, AIM, false, None);
                }
                if formula.kind() == Kind::Harming && formula.grade() == Grade::Strong {
                    // Twelve points of damage are lethal at this starting health.
                    // The returned bottle should already be on the ground.
                    assert_eq!(actor.pack.items.belt[0], None);
                    assert_eq!(
                        life.entities
                            .iter()
                            .filter(|e| matches!(e.body,Body::Drop(s) if s==Stack::one(374)))
                            .count(),
                        1
                    );
                } else {
                    assert_eq!(actor.pack.items.belt[0], Some(Stack::one(374)));
                }
            } else {
                assert_eq!(actor.pack.items.belt[0], None);
                assert_eq!(
                    life.alchemy.payloads.values().copied().collect::<Vec<_>>(),
                    [stack]
                );
                assert!(serde_json::to_value(&life).unwrap()["alchemy"].is_array());
                life = reload(&life);
                while life.impacts.is_empty() {
                    life.tick(&mut w, &[AIM.feet]);
                    assert!(life.time < 10, "{stack:?}");
                }
                impact = life.time;
                if form == Delivery::Lingering && formula.kind() != Kind::Water {
                    assert_eq!(life.alchemy.clouds.len(), 1);
                    for elapsed in 0..20 {
                        life.alchemy
                            .live_actor(&mut actor, AIM.feet, true, &life.combat_roster);
                        assert_eq!(actor.vitals.health, 12);
                        assert!(actor.gear.effects.is_empty());
                        if elapsed == 12 {
                            life = reload(&life);
                        }
                        life.tick(&mut w, &[AIM.feet]);
                    }
                    delay = life.time - impact;
                } else {
                    assert!(life.alchemy.clouds.is_empty());
                }
                life.alchemy
                    .live_actor(&mut actor, AIM.feet, true, &life.combat_roster);
            }
            let mut hp = 12;
            let mut doses = Vec::new();
            for dose in formula.doses(form) {
                let strength =
                    (1 << dose.amplifier) * if form == Delivery::Lingering { 1 } else { 2 };
                match dose.effect {
                    Effect::Healing => hp += 2 * strength,
                    Effect::Harming => hp -= 3 * strength,
                    _ => doses.push(dose),
                }
            }
            assert_eq!(actor.vitals.health, hp, "{stack:?}");
            assert_eq!(actor.gear.effects, doses, "{stack:?}");
            let restored: Explorer = reload(&actor);
            assert_eq!(restored.gear.effects, doses);
            record(
                "elixir_use",
                format!("{}/{}", stack.id, stack.meta),
                json!({
                    "delay":delay,"ticks":life.time,"impact":impact,"health":actor.vitals.health,
                    "effects":actor.gear.effects,"held":actor.pack.items.belt[0],"reloaded":true
                }),
            );
        }
    }
}

#[test]
fn legacy_and_live_flights_do_not_retime_each_other() {
    let mut world = arena();
    let mut life = Life::default();
    let older = crate::alchemy::dose(16386).unwrap();
    assert_eq!(older.ticks, 2701);
    life.throw_bottle([0.5, 113., 0.5], AIM.direction, 16386, Some(10));
    let previous = serde_json::to_value(&life).unwrap();
    assert!(previous["alchemy"]["bottles"].is_object());
    life = serde_json::from_value(previous).unwrap();
    let mut actor = Explorer::default();
    actor.gear.effects.push(older);
    let restored: Explorer = reload(&actor);
    assert_eq!(restored.gear.effects, [older]);
    let mut a = Explorer::default();
    for _ in 0..4 {
        life.tick(&mut world, &[AIM.feet]);
        life.alchemy
            .actor(&mut a, AIM.feet, true, &life.combat_roster);
    }
    let legacy = a.gear.effects[0].ticks;
    assert!((2000..=2701).contains(&legacy));
    life.cast_bottle(
        [0.5, 113., 0.5],
        AIM.direction,
        Stack {
            meta: 16386,
            ..Stack::one(373)
        },
        Some(10),
        [0.; 3],
    );
    life = reload(&life);
    for _ in 0..4 {
        life.tick(&mut world, &[AIM.feet]);
        life.alchemy
            .live_actor(&mut a, AIM.feet, true, &life.combat_roster);
    }
    assert_eq!(a.gear.effects[0].ticks, 3600);
    assert_eq!(restored.gear.effects[0].ticks, 2701);
}

#[test]
fn half_potency_cloud_reapplies_only_after_cooldown_and_exhausts() {
    let mut world = arena();
    let mut l = Life::default();
    let mut a = Explorer::default();
    let flask = Formula::find(Kind::Healing, Grade::Base)
        .unwrap()
        .stack(Delivery::Lingering);
    l.alchemy.clouds.push(Cloud::new(AIM.feet, flask, Some(5)));
    a.vitals.health = 1;
    for t in 1..=125 {
        l.tick(&mut world, &[AIM.feet]);
        l.alchemy
            .live_actor(&mut a, AIM.feet, true, &l.combat_roster);
        if t == 21 {
            l = reload(&l);
        }
        assert_eq!(a.vitals.health, 1 + 2 * (t / 20).min(5), "tick {t}");
    }
    assert!(l.alchemy.clouds.is_empty());
}

#[test]
fn defensive_and_breakable_glass_are_not_inventories() {
    let mut l = Life::default();
    l.cast_bottle(
        AIM.feet,
        AIM.direction,
        Stack::one(LINGERING),
        Some(1),
        [0.; 3],
    );
    let mut malformed = serde_json::to_value(&l).unwrap();
    malformed["alchemy"][1]["payloads"]["1"] = json!({"id":1,"meta":0,"count":1});
    assert!(serde_json::from_value::<Life>(malformed.clone()).is_err());
    malformed["alchemy"] = malformed["alchemy"][1].take();
    assert!(serde_json::from_value::<Life>(malformed).is_err());
    let mut w = arena();
    let mut a = Explorer {
        mode: Mode::Creative,
        ..Default::default()
    };
    a.pack.items.belt[0] = Some(Stack::one(LINGERING));
    l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(LINGERING)));
    assert_eq!(l.alchemy.payloads.len(), 2);
}

#[test]
fn a_dragon_projectile_retains_breath_and_the_speed_of_its_generation() {
    for legacy in [false, true] {
        let mut l = Life::default();
        let mut w = arena();
        let from = [0.5, 115., 0.5];
        let viewer = [0.5, 115., -4.5];
        if legacy {
            l.entity(
                from,
                Body::Thrown {
                    velocity: [0.9, 0., 0.],
                    item: 373,
                },
                1,
            );
            l.alchemy.payloads.insert(l.next_id, Stack::one(BREATH));
        } else {
            l.cast_dragon_fireball(from, [10.5, 115., 0.5]);
        }
        let id = l.next_id;
        let a = Explorer::default();
        for pos in if legacy { [1.4, 2.3] } else { [0.69, 0.9655] } {
            l = reload(&l);
            l.tick(&mut w, &[viewer]);
            let entities = l.visible(viewer);
            let shot = entities.iter().find(|e| e.id == id).unwrap();
            assert_eq!(
                matches!(
                    shot.body,
                    Body::Shot {
                        kind: ShotKind::DragonFireball,
                        ..
                    }
                ),
                !legacy
            );
            assert!((shot.at[0] - pos).abs() < 0.0001);
            let mut view = l.elixir_view(viewer, &entities, &a, []);
            assert_eq!(view.projectile(id), Some(Stack::one(BREATH)));
            assert!(view.valid(&entities, 0, l.time));
            if !legacy {
                view.shots.clear();
                assert!(!view.valid(&entities, 0, l.time));
            }
        }
    }
}

#[test]
fn a_fixed_breath_cloud_can_be_bottled_but_cannot_outlive_its_perch() {
    let mut l = Life::default();
    let mut w = arena();
    let mut a = Explorer::default();
    a.pack.items.belt[0] = Some(Stack::one(374));
    let p = AIM.feet;
    l.exhale(Some(p));
    let viewer = [p[0] + 9., p[1], p[2]];
    for _ in 0..20 {
        l.tick(&mut w, &[viewer]);
    }
    l = reload(&l);
    let view = l.elixir_view(viewer, &[], &a, []);
    assert_eq!(view.clouds.len(), 1);
    assert_eq!(view.clouds[0].radius, 5.);
    assert!(view.valid(&[], 0, l.time));
    l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(BREATH)));
    for _ in 0..17 {
        l.tick(&mut w, &[viewer]);
    }
    assert_eq!(l.alchemy.clouds[0].radius(), 4.5);
    l.exhale(None);
    assert!(l.alchemy.clouds.is_empty());
}

#[test]
fn dragon_fireball_creates_collectable_breath_and_preserves_surplus_glass() {
    let mut l = Life::default();
    let mut w = arena();
    let mut a = Explorer::default();
    a.pack.items.belt[0] = Some(Stack {
        count: 2,
        ..Stack::one(374)
    });
    l.cast_dragon_fireball([0.5, 115., 0.5], AIM.feet);
    l = reload(&l);
    for _ in 0..27 {
        l.tick(&mut w, &[AIM.feet]);
    }
    assert_eq!(l.alchemy.clouds.len(), 1);
    let initial = l.alchemy.clouds[0].radius();
    l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(374)));
    assert_eq!(a.pack.items.belt[1], Some(Stack::one(BREATH)));
    assert_eq!(l.alchemy.clouds[0].radius(), initial - 0.5);
    l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(BREATH)));
    record(
        "elixir_ingredient",
        BREATH,
        json!({"filled":2,"drop":initial-l.alchemy.clouds[0].radius(),"reloaded":true}),
    );
}

#[test]
fn the_first_water_splash_keeps_its_place_among_lethal_potion_hits() {
    for (first, second, effect, expected) in [
        (Some(17), Some(18), Kind::Water, Some(17)),
        (Some(17), Some(19), Kind::Water, Some(17)),
        (Some(18), Some(17), Kind::Harming, Some(18)),
        (None, Some(17), Kind::Water, None),
        (Some(19), Some(17), Kind::Water, None),
    ] {
        let mut l = Life::default();
        l.set_combat_roster([17, 18].into_iter());
        l.entity(AIM.feet, Body::Creature(Creature::Blaze), 1);
        l.entity(AIM.feet, Body::Creature(Creature::Blaze), 2);
        for (owner, kind) in [(first, Kind::Water), (second, effect)] {
            l.alchemy.sprays.push(Spray {
                at: AIM.feet,
                margin: 0.,
                formula: Formula::find(kind, Grade::Base).unwrap(),
                owner,
                witch: None,
            });
        }
        let kills = l.apply_bottles();
        let credit = |index: usize| {
            kills
                .iter()
                .find(|kill| kill.victim.id == l.entities[index].id)
                .map(|kill| kill.owner)
        };
        assert_eq!(l.entities[0].health, 0);
        assert_eq!(credit(0), expected);
        if effect == Kind::Water {
            assert_eq!(l.entities[1].health, 1);
            assert_eq!(credit(1), None);
        } else {
            assert_eq!(l.entities[1].health, 0);
            assert_eq!(credit(1), second);
        }
    }
}

#[test]
fn a_second_spray_in_the_same_turn_keeps_the_last_connected_attacker() {
    use crate::progress::Goal;
    for second in [None, Some(18)] {
        let mut l = Life::default();
        let mut w = World::new(92);
        let mut first = Explorer {
            owner: 17,
            ..Default::default()
        };
        l.entity(AIM.feet, Body::Creature(Creature::Pillager), 10);
        l.set_combat_roster(std::iter::once(first.owner));
        for (owner, grade) in [(Some(first.owner), Grade::Base), (second, Grade::Strong)] {
            l.alchemy.sprays.push(Spray {
                at: AIM.feet,
                margin: 0.,
                formula: Formula::find(Kind::Harming, grade).unwrap(),
                owner,
                witch: None,
            });
        }
        // The six-point first dose earns ordinary credit. Only the
        // unclaimed second dose is lethal, so there is no direct kill.
        assert!(l.apply_bottles().is_empty());
        let victim = l.entities.remove(0);
        assert_eq!(victim.health, 0);
        l.finish_creature(&mut w, victim, 0);
        l.deliver_progress(&mut first);
        assert!(first.journal.has(Goal::Enemy));
        assert!(!first.journal.has(Goal::Hero));
    }
}

#[test]
fn a_thrower_who_left_cannot_replace_a_live_attacker_at_splash_impact() {
    use crate::progress::Goal;
    for connected in [true, false] {
        let mut l = Life::default();
        let mut victim = Explorer {
            owner: 11,
            ..Default::default()
        };
        let mut first = Explorer {
            owner: 17,
            ..Default::default()
        };
        let mut thrower = Explorer {
            owner: 23,
            ..Default::default()
        };
        assert!(l.hit_player_from(&mut victim, AIM.feet, 1, false, Some(first.owner)));
        l.alchemy.sprays = vec![Spray {
            at: AIM.feet,
            margin: 0.,
            formula: Formula::find(Kind::Harming, Grade::Strong).unwrap(),
            owner: Some(thrower.owner),
            witch: None,
        }];
        let players = [victim.owner, first.owner, thrower.owner];
        l.set_combat_roster(players.into_iter().take(if connected { 3 } else { 2 }));
        l.alchemy
            .live_actor(&mut victim, AIM.feet, true, &l.combat_roster);
        assert_eq!(victim.vitals.health, 8);
        assert!(l.hit_player(&mut victim, AIM.feet, 100, false));
        assert!(victim.journal.has(Goal::Adventure));
        l.deliver_progress(&mut first);
        l.deliver_progress(&mut thrower);
        assert_eq!(first.journal.has(Goal::Adventure), !connected);
        assert_eq!(thrower.journal.has(Goal::Adventure), connected);
    }
}

#[test]
fn splash_uses_nearest_body_surface_and_clips_short_effects_without_changing_their_grade() {
    let mut state = Alchemy::default();
    let f = Formula::find(Kind::Slowness, Grade::Strong).unwrap();
    for (distance, ticks) in [(0., 400), (2., 200), (3.78, 22), (3.8, 0), (4., 0)] {
        let mut a = Explorer {
            owner: 5,
            ..Default::default()
        };
        state.sprays = vec![Spray {
            // Measure from the nearest surface of the bottle.
            at: [0.3 + 0.125 + distance, 1.8, 0.],
            margin: 0.,
            formula: f,
            owner: Some(9),
            witch: None,
        }];
        state.live_actor(&mut a, [0.; 3], false, &Default::default());
        assert!(a.gear.effects.is_empty());
        state.live_actor(&mut a, [0.; 3], true, &Default::default());
        assert_eq!(a.gear.effects.first().map_or(0, |d| d.ticks), ticks);
        if ticks > 0 {
            assert_eq!(a.gear.active(Effect::Slowness), Some(3));
        }
    }
}

#[test]
fn water_douses_the_cross_at_impact_and_hurts_only_sensitive_targets() {
    for form in [Delivery::Splash, Delivery::Lingering] {
        let mut w = arena();
        let mut l = Life::default();
        let flask = Formula::find(Kind::Water, Grade::Base).unwrap().stack(form);
        let mut a = Explorer::default();
        a.vitals.fire_ticks = 100;
        let fires = [[0, 0], [1, 0], [-1, 0], [0, 1], [0, -1], [1, 1]];
        for [x, z] in fires {
            w.set(x, 112, z, Block::Fire);
        }
        for k in [
            Creature::Blaze,
            Creature::Enderman,
            Creature::SnowGolem,
            Creature::Sheep,
        ] {
            l.entity([1.5, 112., 0.5], Body::Creature(k), k.max_hp());
            l.burning.insert(l.next_id, 200);
        }
        l.cast_bottle([0.5, 113., 0.5], AIM.direction, flask, Some(1), [0.; 3]);
        let id = l.next_id;
        l.impacts.push(Impact {
            projectile: id,
            item: 373,
            at: AIM.feet,
            owner: Some(1),
        });
        l.release_bottles(&mut w);
        l.alchemy
            .tick(&l.impacts, &mut l.entities, &l.environment.owner, &l.horses);
        l.alchemy
            .live_actor(&mut a, AIM.feet, true, &l.combat_roster);
        for [x, z] in fires {
            assert_eq!(w.get(x, 112, z) == Block::Fire, x == 1 && z == 1);
        }
        assert_eq!(a.vitals.fire_ticks, 0);
        assert!(l.burning.is_empty());
        assert!(l.alchemy.clouds.is_empty());
        for e in l.entities.iter().take(4) {
            let Body::Creature(k) = e.body else { panic!() };
            assert_eq!(e.health, k.max_hp() - u16::from(k != Creature::Sheep));
        }
    }
}

fn shoot(w: &mut World, l: &mut Life, ammo: Stack, creative: bool) -> u64 {
    let mut a = Explorer {
        owner: 9,
        ..Default::default()
    };
    if creative {
        a.mode = Mode::Creative;
    }
    a.pack.items.belt[0] = Some(Stack::one(261));
    a.pack.items.bag[0] = Some(Stack { count: 2, ..ammo });
    a.pack.items.bag[1] = Some(Stack::one(262));
    let aim = Aim {
        direction: [1., 0., 0.],
        ..AIM
    };
    assert!(l.wield(&mut a, aim, Some(Command::Use), [0.; 3]));
    l.time += 20;
    assert!(l.wield(&mut a, aim, Some(Command::ReleaseWeapon), [0.; 3]));
    assert_eq!(
        a.pack.items.bag[0].unwrap().count,
        if creative { 2 } else { 1 }
    );
    assert_eq!(a.pack.items.bag[1], Some(Stack::one(262)));
    let _ = w;
    l.next_id
}

fn ammunition() -> impl Iterator<Item = Stack> {
    Formula::all()
        .map(|f| f.stack(Delivery::Tipped))
        .chain([Stack::one(SPECTRAL), Stack::one(262)])
}

#[test]
fn player_arrow_uses_selected_ammo_after_reload_and_applies_the_higher_hit() {
    let mut w = arena();
    for ammo in ammunition() {
        let mut l = Life::default();
        let mut a = Explorer {
            owner: 29,
            ..Default::default()
        };
        let target = [2.5, 112., 0.5];
        let shot = shoot(&mut w, &mut l, ammo, false);
        l = reload(&l);
        l.rules.pvp = false;
        assert!(l.hit_arrows(&mut w, &[(a.owner, target)]).is_empty());
        l.rules.pvp = true;
        let results = l.hit_arrows(&mut w, &[(a.owner, target)]);
        let [(owner, physical, held)] = results[..] else {
            panic!("missed {ammo:?}")
        };
        assert_eq!(owner, a.owner);
        assert_eq!(held, (ammo.id != 262).then_some(ammo));
        assert!(!l.alchemy.payloads.contains_key(&shot));
        l.hit_player_arrow(&mut a, target, physical, held);
        let mut health = 20 - physical;
        let mut doses = Vec::new();
        for d in coating::doses(ammo) {
            match d.effect {
                Effect::Healing => health = (health + (4 << d.amplifier)).min(20),
                Effect::Harming => health = 20 - physical.max(6 << d.amplifier),
                _ => doses.push(d),
            }
        }
        assert_eq!(a.vitals.health, health);
        assert_eq!(a.gear.effects, doses);
        let restored: Explorer = reload(&a);
        assert_eq!(restored.gear.effects, doses);
        record(
            "elixir_shot",
            format!("{}/{}", ammo.id, ammo.meta),
            json!({
                "physical":physical,"health":a.vitals.health,"effects":a.gear.effects,
                "reloaded":true,"owner":owner
            }),
        );
    }
}

#[test]
fn tipped_shaft_ages_on_the_wall_without_duplicating_or_losing_ammo() {
    let mut w = arena();
    w.set(2, 113, 0, Block::Log);
    let target = [2., 112., 0.5];
    for ammo in ammunition() {
        let mut l = Life::default();
        let id = shoot(&mut w, &mut l, ammo, false);
        l.tick(&mut w, &[AIM.feet]);
        assert_eq!(l.lodged_arrows.len(), 1);
        assert!(l.entities.is_empty());
        let mut l: Life = reload(&l);
        for _ in 0..599 {
            l.tick_lodged(&w);
        }
        let mut before = reload(&l);
        let mut a = Explorer::default();
        a.pack.items.belt.fill(Some(Stack::one(1)));
        a.pack.items.bag.fill(Some(Stack::one(1)));
        before.collect_arrows(&mut a, target);
        assert_eq!(before.lodged_arrows.len(), 1);
        a.pack.items.belt[0] = None;
        before.collect_arrows(&mut a, target);
        before.collect_arrows(&mut a, target);
        assert_eq!(a.pack.items.belt[0], Some(ammo));
        assert!(!before.alchemy.payloads.contains_key(&id));
        assert!(before.lodged_arrows.is_empty());
        l.tick_lodged(&w);
        let mut after = Explorer::default();
        l.collect_arrows(&mut after, target);
        let item = if ammo.id == TIPPED {
            Stack::one(262)
        } else {
            ammo
        };
        assert_eq!(after.pack.items.belt[0], Some(item));
        assert!(l.alchemy.payloads.is_empty());
        record(
            "elixir_pickup",
            format!("{}/{}", ammo.id, ammo.meta),
            json!({
                "tick599": a.pack.items.belt[0], "tick600":after.pack.items.belt[0]
            }),
        );
    }
}

#[test]
fn arrows_affect_mobs_without_changing_instant_inversion_or_cure_immunity() {
    let mut w = arena();
    for ammo in ammunition() {
        for kind in [Creature::Pigman, Creature::Creeper, Creature::Enderman] {
            let mut l = Life::default();
            let shot = shoot(&mut w, &mut l, ammo, false);
            let point = [2.5, 112., 0.5];
            // Align with the existing swept arrow samples at shoulder height.
            if let Body::Thrown { velocity, .. } = &mut l.entities[0].body {
                velocity[1] = -0.9;
            }
            let hp = kind.max_hp();
            l.entity(point, Body::Creature(kind), hp);
            let victim = l.next_id;
            let mut l: Life = reload(&l);
            l.step_machines(&mut w, &[AIM.feet]);
            assert!(l.impacts.iter().any(|hit| hit.projectile == shot));
            let target = l.entities.iter().find(|e| e.id == victim).unwrap();
            assert!(!l.alchemy.payloads.contains_key(&shot));
            let effects = l.alchemy.affected.get(&victim).cloned().unwrap_or_default();
            let mut expected = Vec::new();
            if kind == Creature::Enderman {
                assert_eq!(target.health, hp);
                assert!(effects.is_empty());
                assert!(!l.creature_recovery.contains_key(&victim));
                assert!(l.brains.contains_key(&victim));
                record(
                    "elixir_creature_shot",
                    format!("{}/{}/{kind:?}", ammo.id, ammo.meta),
                    json!({
                        "effects":effects, "health":target.health, "damage":hp - target.health
                    }),
                );
                continue;
            }
            let physical = l.creature_recovery[&victim].1;
            let undead = kind == Creature::Pigman;
            // The pigman has two points of inherent defense. All
            // of these arrow strengths leave part of one point unpaid.
            assert!(physical > 0 && physical < 63);
            let mut health = hp - u16::from(physical) + u16::from(undead);
            for d in coating::doses(ammo) {
                match d.effect {
                    Effect::Healing | Effect::Harming => {
                        if (d.effect == Effect::Harming) ^ undead {
                            assert!(physical >= (6 << d.amplifier));
                        } else {
                            health = hp.min(health + (4 << d.amplifier));
                        }
                    }
                    Effect::Regeneration | Effect::Poison | Effect::Freezing if undead => {}
                    _ => expected.push(d),
                }
            }
            assert_eq!(target.health, health, "{kind:?} {ammo:?}");
            assert_eq!(effects, expected);
            record(
                "elixir_creature_shot",
                format!("{}/{}/{kind:?}", ammo.id, ammo.meta),
                json!({
                    "effects":effects, "health":target.health,"damage":physical
                }),
            );
        }
    }
}

#[test]
fn wild_growth_direct_arrow_recovers_one_flower_above_an_intact_branch() {
    let mut w = arena();
    w.set(2, 111, 0, Block::EndStone);
    w.set(2, 112, 0, Block::ChorusPlant);
    w.set(2, 113, 0, Block::DeadChorusFlower);
    let mut l = Life::default();
    shoot(&mut w, &mut l, Stack::one(262), false);
    for _ in 0..3 {
        l.tick(&mut w, &[AIM.feet]);
    }
    assert_eq!(w.get(2, 112, 0), Block::ChorusPlant);
    assert_eq!(w.get(2, 113, 0), Block::Air);
    let flowers = l
        .entities
        .iter()
        .filter(|e| matches!(e.body,Body::Drop(s) if s==Stack::one(4301)))
        .count();
    assert_eq!(flowers, 1);
}
