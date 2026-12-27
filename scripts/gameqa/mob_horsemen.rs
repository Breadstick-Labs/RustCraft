// Exercise the natural lightning roll and both sides of the approach boundary.
fn summon_storm_horsemen() -> (Game, i32, u64) {
    use rustcraft_survival::{
        Difficulty,
        environment::{Precipitation, Weather},
    };

    // The next storm draw at this seed falls 27 blocks east and 9 south.
    let mut g = Game::new(25);
    g.life.time = 68_891;
    g.life.rules.difficulty = Difficulty::Normal;
    g.life.environment.tick(&mut g.world, g.life.time, &[]);
    g.life.environment.weather = Weather::Thunder;
    let x = (2..128)
        .find(|&x| {
            Weather::Thunder.precipitation(&mut g.world, [x as f32 + 0.5, 116., 6.5])
                == Some(Precipitation::Rain)
        })
        .unwrap();
    for i in x - 4..=x + 4 {
        for z in 2..=10 {
            g.world.set(i, 115, z, Block::Stone);
        }
    }
    let at = [x as f32 + 0.5, 116., 6.5];
    g.player.feet = [at[0] - 27., 116., at[2] - 9.];
    g.wait(1);
    assert_eq!(g.life.environment.lightning.unwrap().at, [x, 116, 6]);
    assert_eq!(g.world.get(x, 116, 6), Block::Air);
    g.player.feet = [at[0] + 10., 116., at[2]];
    g.wait(1);
    let shown = g.life.visible(g.player.feet);
    let horses = g.life.horse_view(g.player.feet, &shown, &g.actor, []);
    assert_eq!(horses.animals.len(), 1);
    assert_eq!(horses.animals[0].jockey, None);
    let original = horses.animals[0].id;
    g.reload();
    assert_eq!(g.world.get(x, 115, 6), Block::Stone);
    g.player.feet[0] -= 1.;
    g.wait(1);

    (g, x, original)
}

#[test]
fn storm_horsemen_keep_their_bows_and_helmets_across_restart() {
    use rustcraft_survival::life::Weapon;
    let (mut g, x, original) = summon_storm_horsemen();

    let pairs = |g: &Game| {
        let shown = g.life.visible(g.player.feet);
        let horses = g.life.horse_view(g.player.feet, &shown, &g.actor, []);
        let gear = g.life.village_view(g.player.feet, g.actor.owner, &shown);
        assert!(horses.valid(&shown, &g.actor, 0));
        assert!(gear.equipment_matches(&shown));
        assert_eq!(horses.animals.len(), 4);
        assert!(horses.animal(original).is_some());
        let mut pairs = std::collections::BTreeMap::new();
        for h in &horses.animals {
            let id = h.jockey.unwrap();
            let rider = shown.iter().find(|e| e.id == id).unwrap();
            assert!(matches!(rider.body, Body::Creature(Creature::Skeleton)));
            assert_eq!(rider.weapon(), Weapon::Bow);
            let (_, sheen) = gear.equipment_for(id);
            assert_eq!(sheen & 3, 3);
            assert!(pairs.insert(id, (h.id, rider.kit, sheen)).is_none());
        }
        pairs
    };
    let before = pairs(&g);
    g.reload();
    assert_eq!(g.world.get(x, 115, 6), Block::Stone);
    g.wait(1);
    assert_eq!(pairs(&g), before);
}

#[test]
fn storm_horsemen_resist_healing_until_the_sixtieth_tick() {
    use rustcraft_survival::alchemy::{Delivery, Formula, Grade, Kind};

    for (delivery, delay, age, original_hp, wounded_mounts, wounded_riders) in [
        (Delivery::Splash, 55, 59, 10, 0, 0),
        (Delivery::Splash, 56, 60, 10, 2, 3),
        (Delivery::Lingering, 0, 26, 9, 0, 0),
        (Delivery::Lingering, 60, 86, 15, 1, 0),
    ] {
        let (mut g, x, original) = summon_storm_horsemen();
        let started = g.life.time;
        g.wait(delay);
        g.reload();
        assert_eq!(g.world.get(x, 115, 6), Block::Stone);
        let at = g
            .life
            .entities
            .iter()
            .find(|e| e.id == original)
            .unwrap()
            .at;
        g.player.feet = [at[0], at[1], at[2] - 3.6];
        g.player.yaw = std::f32::consts::PI;
        g.player.pitch = -1.23;
        g.actor.pack.items.belt[0] = Some(
            Formula::find(Kind::Healing, Grade::Strong)
                .unwrap()
                .stack(delivery),
        );
        g.press(0, Command::Use);
        assert!(g.actor.pack.items.belt[0].is_none());
        if delivery == Delivery::Lingering {
            g.wait(6);
            g.reload();
            assert_eq!(g.world.get(x, 115, 6), Block::Stone);
            g.wait(19);
        } else {
            g.wait(3);
            assert!(g.life.impacts.iter().any(|hit| hit.item == 373));
        }
        assert_eq!(g.life.time - started, age);
        let horses = g
            .life
            .entities
            .iter()
            .filter(|e| matches!(e.body, Body::Creature(Creature::SkeletonHorse)))
            .collect::<Vec<_>>();
        let riders = g
            .life
            .entities
            .iter()
            .filter(|e| matches!(e.body, Body::Creature(Creature::Skeleton)))
            .collect::<Vec<_>>();
        assert_eq!((horses.len(), riders.len()), (4, 4));
        // The original horse has no protection. It moves clear of the late
        // cloud while one newly spawned mount remains inside the radius.
        assert_eq!(
            horses.iter().find(|e| e.id == original).unwrap().health,
            original_hp,
            "age {age}"
        );
        assert_eq!(
            horses
                .iter()
                .filter(|e| e.id != original && e.health < 15)
                .count(),
            wounded_mounts,
            "age {age}"
        );
        assert_eq!(
            riders.iter().filter(|e| e.health < 20).count(),
            wounded_riders,
            "age {age}"
        );
    }
}

#[test]
fn storm_horsemen_resist_golems_and_wolves_until_the_sixtieth_tick() {
    for (attacker, hp) in [(Creature::IronGolem, 100), (Creature::Wolf, 8)] {
        for delay in [58, 59] {
            let (mut g, x, original) = summon_storm_horsemen();
            g.wait(delay);
            g.reload();
            assert_eq!(g.world.get(x, 115, 6), Block::Stone);
            let mut at = g
                .life
                .entities
                .iter()
                .find(|e| e.id == original)
                .unwrap()
                .at;
            at[0] += 1.4;
            g.life.entity(at, Body::Creature(attacker), hp);
            g.wait(1);
            let riders = g
                .life
                .entities
                .iter()
                .filter(|e| matches!(e.body, Body::Creature(Creature::Skeleton)))
                .collect::<Vec<_>>();
            assert_eq!(riders.len(), 4);
            assert_eq!(
                riders.iter().any(|e| e.health < 20),
                delay == 59,
                "{attacker:?} delay {delay}"
            );
        }
    }
}

#[test]
fn storm_horseman_keeps_the_arrival_deadline_after_losing_his_mount() {
    for age in [59, 60] {
        let (mut g, x, original) = summon_storm_horsemen();
        let started = g.life.time;
        let shown = g.life.visible(g.player.feet);
        let horses = g.life.horse_view(g.player.feet, &shown, &g.actor, []);
        let rider = horses.animal(original).unwrap().jockey.unwrap();

        // A charged Smite strike can kill the original horse immediately.
        // The newly arrived skeleton has its own protection.
        let mut sword = Stack::one(276);
        sword.enchant(
            (0..4096)
                .filter_map(|seed| rustcraft_survival::enchant::roll(276, 30, seed))
                .find(|s| s.level(17) >= 4)
                .unwrap(),
        );
        g.actor.pack.items.belt[0] = Some(sword);
        g.wait(15);
        let at = |g: &Game, id| g.life.entities.iter().find(|e| e.id == id).unwrap().at;
        let [hx, hy, hz] = at(&g, original);
        g.player.feet = [hx, hy, hz + 2.];
        g.player.pitch = -0.65;
        g.press(0, Command::Attack);
        assert!(!g.life.entities.iter().any(|e| e.id == original));

        // Stand clear of the archers while the sword recharges.
        g.player.feet = [x as f32 + 32., 116., 6.5];
        g.reload();
        assert_eq!(g.world.get(x, 115, 6), Block::Stone);
        g.wait(age - (g.life.time - started) - 1);
        let hp = |g: &Game| {
            g.life
                .entities
                .iter()
                .find(|e| e.id == rider)
                .unwrap()
                .health
        };
        let [sx, sy, sz] = at(&g, rider);
        g.player.feet = [sx, sy, sz + 1.5];
        g.player.pitch = 0.;
        assert_eq!(hp(&g), 20);
        g.press(0, Command::Attack);
        assert_eq!(g.life.time - started, age);
        assert_eq!(hp(&g) < 20, age == 60, "arrival age {age}");
    }
}
