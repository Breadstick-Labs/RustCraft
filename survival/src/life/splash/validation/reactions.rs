use super::*;

fn give(a: &mut Explorer, kind: Kind, grade: Grade) {
    let f = Formula::find(kind, grade).unwrap();
    for d in f.doses(Delivery::Drink) {
        a.apply(d);
    }
}

fn affect(l: &mut Life, id: u64, kind: Kind, grade: Grade) {
    for d in Formula::find(kind, grade).unwrap().doses(Delivery::Splash) {
        l.alchemy.absorb(id, d, true);
    }
}

#[test]
fn launch_weakness_keeps_its_penalty_and_remaining_clock_until_replaced() {
    let mut l = Life::default();
    let mut a = Explorer::default();
    let mut d = dose(16456).unwrap();
    assert_eq!(d.effect, Effect::Weakness);
    l.alchemy.burst.push((AIM.feet, d, None));
    l.alchemy.actor(&mut a, AIM.feet, true, &l.combat_roster);
    l.alchemy.absorb(1, d, false);
    (l, a) = reload(&(l, a));
    assert_eq!(a.gear.weakness(), 2);
    assert_eq!(l.alchemy.attack(1, 7, false), 5);
    d.ticks -= 1;
    a.apply(d);
    l.alchemy.absorb(1, d, true);
    assert_eq!(a.gear.weakness(), 2);
    assert_eq!(l.alchemy.attack(1, 7, false), 5);
    let old = a.gear.effects[0].ticks;
    assert_eq!(old, 3601);
    give(&mut a, Kind::Weakness, Grade::Long);
    affect(&mut l, 1, Kind::Weakness, Grade::Long);
    (l, a) = reload(&(l, a));
    let current = a.gear.effects[0].ticks;
    assert_eq!(current, 4800);
    assert_eq!(a.gear.weakness(), 4);
    assert_eq!(l.alchemy.attack(1, 7, false), 3);
    l.alchemy.lift_weakness(1);
    a.gear.clear_effects();
    assert_eq!(l.alchemy.attack(1, 7, false), 7);
    assert_eq!(a.gear.weakness(), 0);
    record(
        "elixir_behavior",
        "Weakness",
        json!({"old":[old,2],"live":[current,4],"saved":true,"cleared":true}),
    );
}

#[test]
fn spectral_arrows_require_an_accepted_hit_but_can_spend_only_temporary_hearts() {
    for immune in [false, true] {
        let mut l = Life::default();
        let mut a = Explorer::default();
        if immune {
            a.hurt(6, 0, true);
        } else {
            a.gear.rescue_hearts();
        }
        l.hit_player_arrow(&mut a, AIM.feet, 2, Some(Stack::one(SPECTRAL)));
        assert_eq!(a.gear.active(Effect::Glowing), (!immune).then_some(0));
        assert_eq!(a.vitals.health, if immune { 14 } else { 20 });
        assert_eq!(a.gear.absorption(), if immune { 0 } else { 6 });
    }
}

#[test]
fn turtle_resistance_and_frozen_buildup_use_fractional_damage_not_truncated_hits() {
    for (grade, damage, velocity) in [(Grade::Base, 2, 0.4), (Grade::Strong, 1, 0.1)] {
        let mut l = Life::default();
        let mut a = Explorer::default();
        l.entity(AIM.feet, Body::Creature(Creature::Cow), 10);
        let id = l.entities[0].id;
        a.vitals.food = 17; // Isolate resistance from natural healing.
        give(&mut a, Kind::TurtleMaster, grade);
        affect(&mut l, id, Kind::TurtleMaster, grade);
        // Each accepted strike is ten ticks apart. Do not count the
        // invulnerable part of an earlier hit as damage resisted.
        for i in 0..5 {
            for _ in 0..10 {
                a.vitals
                    .tick(Difficulty::Normal, false, false, false, false);
            }
            a.hurt(1, 0, false);
            let e = &mut l.entities[0];
            e.health -= l.alchemy.damage(e, 1);
            if i == 1 {
                (l, a) = reload(&(l, a));
            }
        }
        // The five independent reductions leave the base dose just above
        // 18 HP. The HUD rounds both results up to 19.
        assert!((a.vitals.exact_health() - f32::from(20u8 - damage)).abs() < 1e-5);
        assert_eq!(a.vitals.health, 19);
        assert_eq!(l.entities[0].health, 10 - u16::from(damage));
        assert!((a.gear.speed() - velocity).abs() < 0.0001);
        assert!((l.alchemy.speed(id) - velocity).abs() < 0.0001);
        record(
            "elixir_behavior",
            format!("Resistance/{grade:?}"),
            json!({"incoming":5,"loss":damage,"speed":velocity,"saved":true}),
        );
    }
    let mut w = arena();
    let mut a = Explorer::default();
    let mut l = Life::default();
    l.entity(AIM.feet, Body::Creature(Creature::Blaze), 20);
    let id = l.entities[0].id;
    a.vitals.food = 17; // Measure cumulative freezing damage.
    give(&mut a, Kind::Freezing, Grade::Base);
    affect(&mut l, id, Kind::Freezing, Grade::Base);
    for i in 1..=220 {
        a.vitals
            .tick(Difficulty::Normal, false, false, false, false);
        l.tick_effects(&mut a, AIM.feet);
        l.alchemy
            .freeze(&mut w, &mut l.entities[0], conditions::Exposure::Active);
        match i {
            70 => {
                assert_eq!(a.gear.frost(), 70);
                assert_eq!(a.gear.speed(), 0.75);
            }
            140 => {
                assert_eq!(a.gear.frost(), 140);
                assert_eq!(a.gear.speed(), 0.5);
            }
            179 => {
                assert_eq!(a.vitals.health, 20);
                (l, a) = reload(&(l, a));
            }
            180 => {
                assert_eq!(a.vitals.health, 19);
                assert_eq!(l.entities[0].health, 13);
            }
            220 => {
                assert_eq!(a.vitals.health, 17);
                assert_eq!(l.entities[0].health, 5);
            }
            _ => (),
        }
    }
    a.gear.armor[0] = Some(Stack::one(298));
    l.tick_effects(&mut a, AIM.feet);
    assert_eq!(a.gear.frost(), 0);
    assert_eq!(a.gear.speed(), 1.);
    a.gear.armor[0] = None;
    l.tick_effects(&mut a, AIM.feet);
    assert_eq!(a.gear.frost(), 1);
    a.vitals.fire_ticks = 10;
    l.tick_effects(&mut a, AIM.feet);
    assert_eq!(a.gear.frost(), 0);
    l.alchemy
        .freeze(&mut w, &mut l.entities[0], conditions::Exposure::Insulated);
    assert_eq!(l.alchemy.conditions[&id].cold, 0);
    record(
        "elixir_behavior",
        "Freezing",
        json!({"slow":[70,140],"damage":[180,220],"loss":[3,15],"leather":true,"fire":true,"saved":true}),
    );
}

#[test]
fn freezing_in_an_unloaded_pen_uses_exact_heat_after_moves_and_reload() {
    let mut w = World::new(65);
    let [x, z] = w.generator().strongholds(w.seed()).next().unwrap();
    assert_eq!(w.get(x, 24, z), Block::Lava);
    let feet = [x as f32 + 0.5, 24., z as f32 + 0.5];
    let mut l = Life::default();
    l.entity(feet, Body::Creature(Creature::Cow), 10);
    let id = l.entities[0].id;
    affect(&mut l, id, Kind::Freezing, Grade::Base);
    let step = |l: &mut Life, w: &mut World, cold| {
        w.unload(rustcraft_voxel::ChunkPos::at(x, z));
        l.tick(w, &[]);
        assert_eq!(w.loaded_count(), 0);
        assert_eq!(l.alchemy.conditions.get(&id).map_or(0, |c| c.cold), cold);
    };
    step(&mut l, &mut w, 0);
    l.entities[0].at[1] += 1.;
    step(&mut l, &mut w, 1);
    l.entities[0].at = feet;
    step(&mut l, &mut w, 0);
    let mut other = World::new(66);
    step(&mut l, &mut other, 1);
    step(&mut l, &mut w, 0);
    for (block, expected) in [(Block::Air, 1), (Block::Fire, 0), (Block::Air, 1)] {
        assert!(w.set(x, 24, z, block));
        l = reload(&l);
        step(&mut l, &mut w, expected);
        step(&mut l, &mut w, expected * 2);
    }
}

#[test]
fn sleeping_horse_tack_and_burning_reset_frost_without_loading_terrain() {
    let mut w = World::new(65);
    let mut l = Life::default();
    l.entity(AIM.feet, Body::Creature(Creature::Horse), 20);
    let id = l.entities[0].id;
    affect(&mut l, id, Kind::Freezing, Grade::Base);
    for (armor, expected) in [
        (None, 1),
        (Some(horses::Armor::Leather), 0),
        (Some(horses::Armor::Iron), 1),
    ] {
        l.horses.get_mut(&id).unwrap().tack.armor = armor.map(|a| Stack::one(a as u16));
        l.tick(&mut w, &[]);
        assert_eq!(
            l.alchemy.conditions.get(&id).map_or(0, |c| c.cold),
            expected
        );
    }
    l.burning.insert(id, l.time + 5);
    l.tick(&mut w, &[]);
    assert!(!l.alchemy.conditions.contains_key(&id));
    assert_eq!(w.loaded_count(), 0);
}

#[test]
fn sleeping_herd_shares_terrain_once_and_forgets_it_when_freezing_ends() {
    use conditions::Exposure;
    let mut w = World::with_generator(65, rustcraft_voxel::Generator::NetherQuarry);
    let feet = [-1999.5, 31., -16.5];
    assert_eq!(w.get(-2000, 31, -17), Block::Lava);
    w.unload(rustcraft_voxel::ChunkPos::at(-2000, -17));
    let mut l = Life::default();
    for _ in 0..3 {
        l.entity(feet, Body::Creature(Creature::Cow), 10);
        let id = l.entities.last().unwrap().id;
        affect(&mut l, id, Kind::Freezing, Grade::Base);
    }
    let mut terrain = None;
    for e in &mut l.entities {
        l.alchemy
            .freeze(&mut w, e, Exposure::Sleeping(&mut terrain));
        assert_eq!(l.alchemy.conditions[&e.id].cold, 0);
    }
    assert_eq!(terrain.unwrap().loaded_count(), 1);
    assert_eq!(w.loaded_count(), 0);
    let mut terrain = None;
    for e in &mut l.entities {
        l.alchemy
            .freeze(&mut w, e, Exposure::Sleeping(&mut terrain));
    }
    assert!(terrain.is_none());
    assert_eq!(l.alchemy.natural_heat.len(), 3);
    let saved: Life = reload(&l);
    assert!(saved.alchemy.natural_heat.is_empty());
    l.alchemy.clear_creature(l.entities[0].id);
    l.entities.pop();
    l.alchemy.finish_step(&l.entities, 20);
    assert_eq!(l.alchemy.natural_heat.len(), 1);
    for d in l.alchemy.affected.values_mut().flatten() {
        d.ticks = 1;
    }
    l.alchemy.finish_step(&l.entities, 21);
    assert!(l.alchemy.natural_heat.is_empty());
}

#[test]
fn infested_hit_rolls_once_before_armor_and_spawns_in_the_heading() {
    let mut w = arena();
    let mut rolls = [0usize; 3];
    let mut seen = [false; 2];
    for owner in 1..=2500 {
        let mut a = Explorer {
            owner,
            ..Default::default()
        };
        give(&mut a, Kind::Infestation, Grade::Base);
        let mut l = Life::default();
        a.hurt(1, 0, false);
        a = reload(&a);
        let crawling = owner.is_multiple_of(2);
        a.interaction.crawling = crawling;
        l.alchemy.avatar(&mut a, AIM.feet, false);
        l = reload(&l);
        let mut observer = wildlife::Observer::at(AIM.feet);
        observer.owner = owner;
        observer.gaze = [1., 0., 0.];
        l.reactions(&mut w, &[observer]);
        rolls[l.entities.len()] += 1;
        for e in &l.entities {
            assert!(matches!(e.body, Body::Creature(Creature::Silverfish)));
            assert!(e.at[0] > AIM.feet[0]);
            assert_eq!(e.at[1], AIM.feet[1] + if crawling { 0.3 } else { 0.9 });
            seen[usize::from(crawling)] = true;
        }
        let before = l.entities.len();
        l.reactions(&mut w, &[observer]);
        assert_eq!(l.entities.len(), before);
    }
    assert_eq!(seen, [true, true]);
    assert!((2170..2340).contains(&rolls[0]) && rolls[1].min(rolls[2]) > 60);
    record(
        "elixir_behavior",
        "Infested",
        json!({"hits":2500,"rolls":rolls,"facing":true,"saved":true}),
    );
}

#[test]
fn wind_charged_keeps_the_crawling_midpoint_after_death_and_reload() {
    use Block::{LitTwoRedCandle, TwoRedCandle};

    // The floor candle is on the two-block boundary for a crawling player.
    // The raised candle is one block sideways, in reach only when standing.
    for (crawling, floor, raised) in [
        (true, TwoRedCandle, LitTwoRedCandle),
        (false, LitTwoRedCandle, TwoRedCandle),
    ] {
        let mut w = arena();
        let mut l = Life::default();
        let mut a = Explorer::default();
        a.interaction.crawling = crawling;
        give(&mut a, Kind::WindCharging, Grade::Base);
        w.set(-2, 112, 0, LitTwoRedCandle);
        w.set(0, 113, 1, Block::Stone);
        w.set(0, 114, 1, LitTwoRedCandle);

        l.hit_player(&mut a, AIM.feet, 40, false);
        assert_eq!(a.vitals.health, 0);
        l = reload(&l);
        l.reactions(&mut w, &[]);
        assert_eq!(w.get(-2, 112, 0), floor, "crawling={crawling}");
        assert_eq!(w.get(0, 114, 1), raised, "crawling={crawling}");
    }
}

#[test]
fn wind_charged_checks_each_players_midpoint_at_shared_feet() {
    let mut standing = wildlife::Observer::at(AIM.feet);
    standing.owner = 1;
    let mut prone = standing;
    prone.owner = 2;
    prone.height = rustcraft_voxel::player::PRONE_HEIGHT;

    // The burst reaches the standing midpoint 3.1 blocks below it.
    // The prone midpoint is 3.7 blocks away, outside the 3.5 block radius.
    for observers in [[standing, prone], [prone, standing]] {
        let mut w = arena();
        Life::default().burst(&mut w, [0.5, 116., 0.5], &observers);
        assert!(w.pushed_feet(standing.body())[1] > AIM.feet[1]);
        assert_eq!(w.pushed_feet(prone.body()), AIM.feet);
    }
}

#[test]
fn defeat_releases_wind_webs_and_slimes_once_even_across_a_save() {
    let mut w = arena();
    let mut l = Life::default();
    let mut a = Explorer::default();
    for kind in [Kind::WindCharging, Kind::Weaving, Kind::Oozing] {
        give(&mut a, kind, Grade::Base);
    }
    let feet = [1.5, 112., 0.5];
    w.set(-1, 112, 0, Block::Fire);
    w.set(1, 111, -1, Block::Air);
    l.entity([0.5, 112., 1.5], Body::Creature(Creature::Pig), 10);
    l.hit_player(&mut a, AIM.feet, 40, false);
    assert_eq!(a.vitals.health, 0);
    assert_eq!(l.entities.len(), 1);
    l = reload(&l);
    let observers = [wildlife::Observer::at(feet)];
    l.reactions(&mut w, &observers);
    let moved = w.after_push(feet);
    assert!(moved[0] > feet[0] && moved[1] > feet[1]);
    assert!(l.entities[0].at[2] > 1.5);
    assert_ne!(w.get(-1, 112, 0), Block::Fire);
    assert_ne!(w.get(1, 112, -1), Block::Cobweb);
    let count = (-1..=1)
        .flat_map(|x| (-1..=1).map(move |z| (x, z)))
        .filter(|&(x, z)| w.get(x, 112, z) == Block::Cobweb)
        .count();
    assert!((2..=3).contains(&count));
    let slimes = |l: &Life| {
        l.entities
            .iter()
            .filter(|e| matches!(e.body, Body::Creature(Creature::Slime)) && e.health == 4)
            .count()
    };
    assert_eq!(slimes(&l), 2);
    l.reactions(&mut w, &observers);
    assert_eq!(slimes(&l), 2);
    for _ in 0..21 {
        l.entity(AIM.feet, Body::Creature(Creature::Slime), 4);
    }
    let pig = l.entities.remove(0);
    affect(&mut l, pig.id, Kind::Oozing, Grade::Base);
    l.alchemy.shed(&pig);
    l.reactions(&mut w, &observers);
    assert_eq!(slimes(&l), 24);
    record(
        "elixir_behavior",
        "Oozing",
        json!({"count":2,"health":4,"limit":24,"saved":true}),
    );
    record(
        "elixir_behavior",
        "Weaving",
        json!({"count":count,"supported":true,"saved":true}),
    );
    record(
        "elixir_behavior",
        "WindCharged",
        json!({"before":feet,"after":moved,"fire":false,"saved":true}),
    );
}

#[test]
fn immunities_reject_only_the_protected_creatures_on_both_delivery_paths() {
    use Creature::*;
    let cases = [
        (
            Kind::Freezing,
            Effect::Freezing,
            &[Zombie, Skeleton, Pigman, SnowGolem][..],
        ),
        (
            Kind::Poison,
            Effect::Poison,
            &[Zombie, Skeleton, Pigman, Spider, CaveSpider],
        ),
        (
            Kind::Regeneration,
            Effect::Regeneration,
            &[Zombie, Skeleton, Pigman],
        ),
        (Kind::Infestation, Effect::Infested, &[Silverfish]),
        (Kind::Weaving, Effect::Weaving, &[Spider, CaveSpider]),
        (Kind::Oozing, Effect::Oozing, &[Slime]),
    ];
    for (kind, effect, immune) in cases {
        let f = Formula::find(kind, Grade::Base).unwrap();
        for &species in immune.iter().chain([&Cow]) {
            let mut l = Life::default();
            l.entity(AIM.feet, Body::Creature(species), species.max_hp());
            let id = l.entities[0].id;
            l.alchemy.payloads.insert(71, f.stack(Delivery::Tipped));
            assert_eq!(
                l.alchemy
                    .tip_creature(71, &mut l.entities[0], species.max_hp()),
                0
            );
            assert_eq!(
                l.alchemy.active(id, effect).is_none(),
                species != Cow,
                "{species:?} {kind:?}"
            );
            l.alchemy.clear_creature(id);
            l.cast_bottle(
                [0.5, 113.5, 0.5],
                AIM.direction,
                f.stack(Delivery::Splash),
                None,
                [0.; 3],
            );
            let mut w = arena();
            for _ in 0..10 {
                l.step_machines(&mut w, &[AIM.feet]);
                if !l.impacts.is_empty() {
                    break;
                }
            }
            assert!(!l.impacts.is_empty());
            l.release_bottles(&mut w);
            l.alchemy
                .tick(&l.impacts, &mut l.entities, &l.environment.owner, &l.horses);
            assert_eq!(
                l.alchemy.active(id, effect).is_none(),
                species != Cow,
                "{species:?} {kind:?}"
            );
            record(
                "elixir_immunity",
                format!("{effect:?}/{species:?}"),
                json!({"splash":species==Cow,"arrow":species==Cow}),
            );
        }
    }
}

#[test]
fn forbidden_or_malformed_release_state_never_silently_drops_reactions() {
    let mut l = Life::default();
    let mut a = Explorer::default();
    give(&mut a, Kind::Oozing, Grade::Base);
    l.hit_player(&mut a, AIM.feet, 40, false);
    let mut malformed = serde_json::to_value(&l).unwrap();
    let data = &mut malformed["alchemy"];
    assert_eq!(data[0], "projectile_contents");
    let mut untagged = data[1].clone();
    untagged["reactions"][0]["half"] = json!(0.9);
    *data = untagged;
    assert!(serde_json::from_value::<Life>(malformed).is_err());
    let mut malformed = serde_json::to_value(&l).unwrap();
    malformed["alchemy"][1]["reactions"][0]["half"] = json!(-7.);
    assert!(serde_json::from_value::<Life>(malformed).is_err());
    l.rules.difficulty = Difficulty::Peaceful;
    l.reactions(&mut arena(), &[]);
    assert!(l.entities.is_empty());
    l.rules.difficulty = Difficulty::Normal;
    l.reactions(&mut arena(), &[]);
    assert!(l.entities.is_empty());
}

#[test]
fn thermal_contact_resets_the_buildup_even_when_heat_damage_is_resisted() {
    let mut l = Life::default();
    let mut w = arena();
    let mut a = Explorer::default();
    give(&mut a, Kind::Freezing, Grade::Base);
    give(&mut a, Kind::FireResistance, Grade::Base);
    for _ in 0..30 {
        l.tick_actor(&mut w, &mut a, AIM.feet, false);
    }
    assert_eq!(a.gear.frost(), 30);
    w.set(0, 112, 0, Block::Fire);
    l.tick_actor(&mut w, &mut a, AIM.feet, false);
    assert_eq!(a.gear.frost(), 0);
    assert_eq!(a.vitals.health, 20);
    w.set(0, 112, 0, Block::Air);
    l.tick_actor(&mut w, &mut a, AIM.feet, false);
    assert_eq!(a.gear.frost(), 1);
    assert_eq!(a.gear.effects[0].ticks, 868);
}

#[test]
fn death_of_a_wild_creature_releases_its_effects_at_the_world_tick_boundary() {
    let mut l = Life::default();
    let mut w = arena();
    l.time = 40;
    l.entity(AIM.feet, Body::Creature(Creature::Cow), 1);
    let id = l.entities[0].id;
    affect(&mut l, id, Kind::Oozing, Grade::Base);
    l.entities[0].health = 0;
    l.tick(&mut w, &[AIM.feet]);
    assert!(l.alchemy.active(id, Effect::Oozing).is_none());
    assert_eq!(l.alchemy.reactions.len(), 1);
    l = reload(&l);
    l.tick(&mut w, &[AIM.feet]);
    assert!(l.alchemy.reactions.is_empty());
    let survivors = l
        .entities
        .iter()
        .filter(|e| matches!(e.body, Body::Creature(Creature::Slime)))
        .collect::<Vec<_>>();
    assert_eq!(survivors.len(), 2);
    for e in survivors {
        assert_eq!(e.health, 4);
        assert_eq!(
            vitality_cap(e, Creature::Slime, &l.environment.owner, &l.horses),
            4
        );
    }
}

#[test]
fn snowballs_can_trigger_infestation_without_costing_the_target_health() {
    let mut l = Life::default();
    let mut w = arena();
    l.entity([1.5, 112., 0.5], Body::Creature(Creature::Cow), 10);
    let id = l.entities[0].id;
    affect(&mut l, id, Kind::Infestation, Grade::Base);
    let mut triggered = false;
    for _ in 0..120 {
        l.launch_projectile([0.5, 112.5, 0.5], [1., 0., 0.], 332, None);
        l.step_machines(&mut w, &[AIM.feet]);
        assert_eq!(l.entities[0].health, 10);
        if !l.alchemy.reactions.is_empty() {
            triggered = true;
            break;
        }
        l.time += 1;
        l.alchemy.finish_step(&l.entities, l.time);
    }
    assert!(triggered);
    l.reactions(&mut w, &[]);
    let spawned = l
        .entities
        .iter()
        .filter(|e| matches!(e.body, Body::Creature(Creature::Silverfish)))
        .count();
    assert!((1..=2).contains(&spawned));
    record(
        "elixir_behavior",
        "Infested/snowball",
        json!({"health":l.entities[0].health,"spawned":spawned}),
    );
}

#[test]
fn undead_conversion_clears_residual_cold_and_retains_unrelated_statuses() {
    let mut l = Life::default();
    let mut w = arena();
    l.entity(AIM.feet, Body::Creature(Creature::Pig), 10);
    let id = l.entities[0].id;
    for k in [
        Kind::Freezing,
        Kind::Poison,
        Kind::Regeneration,
        Kind::Weakness,
    ] {
        affect(&mut l, id, k, Grade::Base);
    }
    l.alchemy
        .freeze(&mut w, &mut l.entities[0], conditions::Exposure::Active);
    assert_eq!(l.alchemy.conditions[&id].cold, 1);
    l.alchemy.infect(id);
    assert_eq!(l.alchemy.conditions[&id].cold, 0);
    assert_eq!(l.alchemy.affected[&id].len(), 1);
    assert!(l.alchemy.weak(id));
}

#[test]
fn expired_conditions_never_recredit_a_fresh_bottle() {
    let mut l = Life::default();
    let mut a = Explorer::default();
    for k in [Kind::Freezing, Kind::TurtleMaster, Kind::Swiftness] {
        give(&mut a, k, Grade::Base);
    }
    a.hurt(1, 0, false);
    assert_eq!(a.vitals.health, 20);
    for dose in &mut a.gear.effects {
        if dose.effect != Effect::Speed {
            dose.ticks = 1;
        }
    }
    l.tick_effects(&mut a, AIM.feet);
    assert_eq!(a.gear.frost(), 0);
    assert_eq!(a.gear.effects.len(), 1);
    for _ in 0..10 {
        a.vitals
            .tick(Difficulty::Normal, false, false, false, false);
    }
    give(&mut a, Kind::Freezing, Grade::Base);
    give(&mut a, Kind::TurtleMaster, Grade::Base);
    assert_eq!(a.gear.frost(), 0);
    a.hurt(2, 0, false);
    assert_eq!(a.vitals.health, 20);
}
