use super::*;

#[test]
fn appearance_substitutions_keep_their_status_and_validate_before_rendering() {
    let mut life = Life::default();
    let at = AIM.feet;
    life.entity(at, Body::Creature(Creature::Pig), 10);
    life.entity(at, Body::Creature(Creature::Creeper), 20);
    let pig = life.entities[0].id;
    let creeper = life.entities[1].id;
    life.saddles.insert(pig, None);
    life.creepers.entry(creeper).or_default().powered = true;
    for id in [pig, creeper] {
        life.alchemy.affected.insert(
            id,
            vec![Dose {
                effect: Effect::Glowing,
                ticks: 200,
                amplifier: 0,
                splash: false,
            }],
        );
    }
    let mut entities = life.visible(at);
    assert!(entities.iter().any(|e| e.saddled()));
    assert!(entities.iter().any(|e| e.powered()));
    let scene = life.elixir_view(at, &entities, &Explorer::default(), []);
    assert_eq!(scene.creatures.len(), 2);
    assert!(scene.creature(pig).glowing && scene.creature(creeper).glowing);
    assert!(scene.valid(&entities, 0, life.time));
    entities.iter_mut().find(|e| e.id == pig).unwrap().body = Body::Drop(Stack::one(262));
    assert!(!scene.valid(&entities, 0, life.time));
}

fn intercept(x: f32) -> (Point, u16, u16) {
    let mut life = Life::default();
    let mut w = arena();
    let mut owner = Explorer {
        owner: 71,
        ..Default::default()
    };
    let mut ally = Explorer {
        owner: 72,
        ..Default::default()
    };
    let mut a = Player::new(1438);
    let mut b = Player::new(1438);
    a.relocate([x, AIM.feet[1], AIM.feet[2]]);
    b.relocate([1.5, 112., 0.5]);
    let flask = Formula::find(Kind::Swiftness, Grade::Base)
        .unwrap()
        .stack(Delivery::Splash);
    life.cast_bottle(
        [0.5, 113.5, 0.5],
        [1., 0., 0.],
        flask,
        Some(owner.owner),
        [0.; 3],
    );
    life.tick_players(&mut w, [(&owner, &a), (&ally, &b)]);
    assert_eq!(life.impacts.len(), 1);
    assert!((life.impacts[0].at[0] - 1.2).abs() < 0.001);
    life.alchemy
        .live_actor(&mut ally, b.feet, true, &life.combat_roster);
    life.alchemy
        .live_actor(&mut owner, a.feet, true, &life.combat_roster);
    (
        life.impacts[0].at,
        ally.gear.effects[0].ticks,
        owner.gear.effects[0].ticks,
    )
}

#[test]
fn other_players_intercept_a_throw_during_its_release_window() {
    // The bottle has a 0.125 radius. Check both a stationary thrower and
    // a step back that leaves 0.4 blocks between the two surfaces.
    let (at, direct, nearby) = intercept(0.375);
    assert_eq!((direct, nearby), (3600, 3240));
    assert_eq!(intercept(0.5), (at, 3600, 3353));
    record(
        "elixir_impact",
        "peer",
        json!({"at":at,"direct":direct,"nearby":nearby}),
    );
}

#[test]
fn bottle_accelerates_and_drags_before_crossing_each_segment() {
    let mut w = arena();
    let mut life = Life::default();
    let flask = Formula::find(Kind::Swiftness, Grade::Base)
        .unwrap()
        .stack(Delivery::Lingering);
    let start = [0.5, 113.5, 0.5];
    let actor = [-2.0, 112., 0.5];
    // Prescribe the initial velocity to isolate acceleration and drag.
    life.launch_bottle(start, [1.375, 0., 0.], flask, None);
    let mut p = start;
    let mut v = [1.375, 0., 0.];
    for _ in 0..2 {
        v[1] -= 0.05;
        for i in 0..3 {
            v[i] *= 0.99;
            p[i] += v[i];
        }
        life.tick(&mut w, &[actor]);
        let shot = life
            .entities
            .iter()
            .find(|e| matches!(e.body, Body::Thrown { item: 373, .. }))
            .unwrap();
        assert!(dist(shot.at, p) < 1e-9);
        life = reload(&life);
    }
    record(
        "elixir_impact",
        "flight",
        json!({"at":p,"velocity":v,"reloaded":true}),
    );
}

#[test]
fn an_eye_level_lingering_hit_releases_at_the_targets_feet() {
    let mut w = arena();
    let mut life = Life::default();
    let owner = Explorer {
        owner: 7,
        ..Default::default()
    };
    let mut target = Explorer {
        owner: 9,
        ..Default::default()
    };
    let mut a = Player::new(1438);
    let mut b = Player::new(1438);
    a.relocate(AIM.feet);
    b.relocate([1.5, 112., 0.5]);
    let s = Formula::find(Kind::Leaping, Grade::Base)
        .unwrap()
        .stack(Delivery::Lingering);
    life.cast_bottle(
        [0.5, 113.5, 0.5],
        [1., 0., 0.],
        s,
        Some(owner.owner),
        [0.; 3],
    );
    life.tick_players(&mut w, [(&owner, &a), (&target, &b)]);
    assert_eq!(life.alchemy.clouds.len(), 1);
    assert_eq!(life.alchemy.clouds[0].at, b.feet);
    life = reload(&life);
    for _ in 0..20 {
        life.tick_players(&mut w, [(&owner, &a), (&target, &b)]);
        life.alchemy
            .live_actor(&mut target, b.feet, true, &life.combat_roster);
    }
    assert_eq!(target.gear.effects[0].ticks, 900);
    record(
        "elixir_impact",
        "feet",
        json!({"cloud":life.alchemy.clouds[0].at,
        "target":b.feet,"duration":900}),
    );
}

#[test]
fn only_a_self_detonating_affected_creeper_leaves_one_shared_cloud() {
    let mut w = arena();
    let mut l = Life::default();
    let explosion = [1.5, 112., 0.5];
    l.entity(explosion, Body::Creature(Creature::Creeper), 20);
    let id = l.entities[0].id;
    l.legacy_fuses.insert(id, 29);
    l.prepare_creepers(true).unwrap();
    let mut plain = reload(&l);
    plain.tick(&mut arena(), &[AIM.feet]);
    assert!(plain.entities.iter().all(|e| e.id != id));
    assert!(plain.alchemy.clouds.is_empty());
    let dose = |effect, ticks| Dose {
        effect,
        ticks,
        amplifier: 0,
        splash: false,
    };
    let mark = dose(Effect::Glowing, 143);
    let speed = dose(Effect::Speed, 330);
    l.alchemy.absorb(id, mark, true);
    l.alchemy.absorb(id, speed, true);
    let mut killed = reload(&l);
    killed.entities[0].health = 0;
    killed.tick(&mut arena(), &[AIM.feet]);
    assert!(killed.alchemy.clouds.is_empty());
    l.tick(&mut w, &[AIM.feet]);
    assert_eq!(l.alchemy.clouds.len(), 1);
    let mut malformed = serde_json::to_value(&l).unwrap();
    malformed["alchemy"][1]["clouds"][0]["inherited"][0]["ticks"] = json!(201);
    assert!(serde_json::from_value::<Life>(malformed).is_err());
    l = reload(&l);
    let mut actor = Explorer::default();
    for _ in 0..9 {
        l.release_bottles(&mut w);
        l.alchemy
            .live_actor(&mut actor, AIM.feet, true, &l.combat_roster);
        assert!(actor.gear.effects.is_empty());
    }
    l.release_bottles(&mut w);
    let scene = l.elixir_view(AIM.feet, &[], &actor, []);
    assert!(scene.valid(&[], 0, l.time));
    assert_eq!(scene.clouds.len(), 1);
    assert_eq!(scene.clouds[0].source, Stack::one(SPECTRAL));
    assert_eq!(scene.clouds[0].radius, 2.5);
    l.alchemy
        .live_actor(&mut actor, AIM.feet, true, &l.combat_roster);
    assert_eq!(actor.gear.effects, [mark, speed]);
    assert_eq!(l.alchemy.clouds[0].radius(), 2.);
    l = reload(&l);
    l.alchemy
        .live_actor(&mut actor, AIM.feet, true, &l.combat_roster);
    assert_eq!(l.alchemy.clouds[0].radius(), 2.);
    record(
        "elixir_impact",
        "creeper",
        json!({
            "effects":actor.gear.effects,"initial":scene.clouds[0].radius,
            "after":l.alchemy.clouds[0].radius(),"reload":true,"wait":10
        }),
    );
}

#[test]
fn a_water_bottle_pours_on_the_top_or_side_before_the_throw_action() {
    let cases = hand_pour(Block::Dirt);
    record("elixir_mud", "hand", json!({"cases":cases}));
}

#[test]
fn garden_soils_receive_water_but_keep_potions_and_thrown_impacts_distinct() {
    for soil in [Block::RootedDirt, Block::CoarseDirt] {
        assert_eq!(hand_pour(soil), 36);
        dispenser_pour(soil);
    }
}

fn hand_pour(soil: Block) -> usize {
    let mut cases = 0;
    for (id, meta, water) in [
        (373, 0, true),
        (373, 16384, true),
        (LINGERING, 0, true),
        (373, 8193, false),
        (373, 16385, false),
        (LINGERING, 29, false),
    ] {
        let stack = Stack {
            meta,
            ..Stack::one(id)
        };
        assert!(stack.valid());
        for mode in [Mode::Survival, Mode::Creative] {
            for face in [-1, 0, 1] {
                let mut l = Life::default();
                let mut a = Explorer {
                    mode,
                    ..Explorer::default()
                };
                let mut w = World::new(389);
                let cell = [0, 112, 0];
                let aim = Aim {
                    feet: [0.5, 112., 2.5],
                    direction: [0., 0., -1.],
                    hit: Some((cell, [0, 112 + face, i32::from(face == 0)])),
                    ..AIM
                };
                w.set(0, 112, 0, soil);
                a.pack.items.belt[0] = Some(stack);
                let out = l.act(&mut w, &mut a, aim, false, Some(Command::Use));
                if water && face >= 0 {
                    assert_eq!(out.changed, Some(cell));
                    assert_eq!(at(&mut w, cell), Block::Mud);
                    let held = if mode == Mode::Creative {
                        stack
                    } else {
                        Stack::one(374)
                    };
                    assert_eq!(a.pack.items.belt[0], Some(held));
                    assert!(l.alchemy.payloads.is_empty());
                    assert!(l.entities.is_empty());
                } else {
                    assert_eq!(at(&mut w, cell), soil);
                    if crate::alchemy::throwable(stack) {
                        assert_eq!(l.alchemy.payloads.values().next(), Some(&stack));
                        assert_eq!(
                            a.pack.items.belt[0],
                            (mode == Mode::Creative).then_some(stack)
                        );
                    }
                }
                cases += 1;
            }
        }
    }
    cases
}

#[test]
fn a_dispenser_pours_plain_water_but_breaks_thrown_bottles_against_the_dirt() {
    dispenser_pour(Block::Dirt);
}

fn dispenser_pour(soil: Block) {
    for (id, meta) in [(373, 0), (373, 16384), (LINGERING, 0)] {
        let mut w = arena();
        let mut l = Life::default();
        let station = [0, 112, 0];
        let lever = [0, 113, 0];
        for (p, b) in [(station, Block::Dispenser), (lever, Block::Lever)] {
            w.set(p[0], p[1], p[2], b);
            l.machines.edit(&mut w, p, [0., 0., -1.], [0, -1, 0]);
        }
        w.set(0, 112, -1, soil);
        assert!(l.machines.load_dispenser(&mut w, station, id, meta, 1));
        l.machines.interact(&mut w, lever, 0);
        let mut l = reload(&l);
        let mut impact = false;
        for _ in 0..8 {
            l.tick(&mut w, &[[0.5, 112., 2.5]]);
            impact |= l
                .impacts
                .iter()
                .any(|hit| hit.item == 373 && hit.owner.is_none());
        }
        let held: Vec<_> = l.machines.stored_stacks().collect();
        let thrown = id == LINGERING || meta != 0;
        if thrown {
            assert_eq!(at(&mut w, [0, 112, -1]), soil);
            assert!(held.is_empty());
        } else {
            assert_eq!(at(&mut w, [0, 112, -1]), Block::Mud);
            assert_eq!(held, [(374, 0, 1)]);
        }
        assert_eq!(impact, thrown);
        assert!(l.alchemy.clouds.is_empty());
        assert!(l.alchemy.payloads.is_empty());
        if soil == Block::Dirt {
            record(
                "elixir_mud",
                format!("{id}/{meta}"),
                json!({"thrown":impact,"held":held}),
            );
        }
    }
}

#[test]
fn every_dispensed_arrow_preserves_its_item_through_flight_reload_and_pickup() {
    let mut first = None;
    for ammo in ammunition() {
        let mut w = arena();
        let mut l = Life::default();
        let station = [0, 112, 0];
        let lever = [0, 113, 0];
        for (p, b) in [(station, Block::Dispenser), (lever, Block::Lever)] {
            w.set(p[0], p[1], p[2], b);
            l.machines.edit(&mut w, p, [0., 0., -1.], [0, -1, 0]);
        }
        for y in 112..=114 {
            w.set(0, y, -3, Block::Stone);
        }
        assert!(
            l.machines
                .load_dispenser(&mut w, station, ammo.id, ammo.meta, 64)
        );
        l.machines.interact(&mut w, lever, 0);
        let bystander = [0.5, 112., 2.5];
        for _ in 0..8 {
            l.tick(&mut w, &[bystander]);
            if l.entities.iter().any(|e| e.arrow_sample().is_some()) {
                break;
            }
        }
        let shot = l
            .entities
            .iter()
            .find(|e| e.arrow_sample().is_some())
            .unwrap();
        let position = shot.at;
        let velocity = [position[0] - 0.5, position[1] - 112.6, position[2] + 0.2];
        assert!(velocity[0].abs() < 0.114 && velocity[1].abs() < 0.114);
        assert!((velocity[2] + 1.1).abs() < 0.114);
        assert_ne!(velocity, [0., 0., -1.1]);
        assert_eq!(*first.get_or_insert(velocity), velocity);
        let (dragged, _) = shot.arrow_sample().unwrap();
        for i in 0..3 {
            let gravity = if i == 1 { 0.05 } else { 0. };
            assert!((dragged[i] - (velocity[i] * 0.99 - gravity)).abs() < 0.0001);
        }
        assert!(!l.throwers.contains_key(&shot.id));
        if ammo.meta == 0 {
            let mut trial = l.clone();
            let mut target = Explorer::default();
            trial.tick_actor(&mut w, &mut target, [position[0], 112., position[2]], false);
            let damage = 20 - target.vitals.health;
            assert_eq!(
                damage,
                (2. * velocity.iter().map(|v| v * v).sum::<f32>().sqrt()).ceil() as u8
            );
            assert_eq!(
                target.gear.active(Effect::Glowing),
                (ammo.id == SPECTRAL).then_some(0)
            );
            assert!(trial.alchemy.payloads.is_empty());
            record(
                "elixir_dispenser_hit",
                ammo.id,
                json!({"velocity":velocity,"damage":damage,"effects":target.gear.effects}),
            );
        }
        assert_eq!(l.machines.stored_stacks().count(), 0);
        let mut l: Life = reload(&l);
        l.tick(&mut w, &[bystander]);
        assert_eq!(l.lodged_arrows.len(), 1);
        for _ in 0..10 {
            l.tick_lodged(&w);
        }
        let mut a = Explorer::default();
        l.collect_arrows(&mut a, [0.5, 112., -1.75]);
        assert!(l.lodged_arrows.is_empty());
        assert_eq!(a.pack.items.belt[0], Some(ammo));
        assert!(l.alchemy.payloads.is_empty());
        record(
            "elixir_dispenser_arrow",
            format!("{}/{}", ammo.id, ammo.meta),
            json!({"position":position,"velocity":velocity,"next":dragged,"recovered":a.pack.items.belt[0]}),
        );
    }
}

#[test]
fn dispenser_damage_uses_impact_speed_before_drag_and_gravity() {
    for (speed, damage) in [(0.4, 1), (0.5001, 2), (1.002, 3), (1.9, 4), (2.1, 5)] {
        let mut l = Life::default();
        let mut w = arena();
        let mut a = Explorer::default();
        l.launch_projectile([0.5, 113., 0.5], [speed, 0., 0.], 262, None);
        let feet = [0.5 + speed, 112., 0.5];
        l.tick(&mut w, &[feet]);
        l.tick_actor(&mut w, &mut a, feet, false);
        assert_eq!(a.vitals.health, 20 - damage);
        l.tick_actor(&mut w, &mut a, feet, false);
        assert_eq!(a.vitals.health, 20 - damage);
    }
}
