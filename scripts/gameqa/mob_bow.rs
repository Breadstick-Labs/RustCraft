fn last_bow(power: u64, fiery: bool, infinity: bool) -> Stack {
    let bow = Stack {
        meta: 383 | (power << 19) | (u64::from(fiery) << 24) | (u64::from(infinity) << 25),
        ..Stack::one(261)
    };
    assert!(bow.valid());
    bow
}

#[test]
fn last_bow_keeps_its_enchantments_after_breaking_in_flight() {
    for (power, fire, loss) in [(0, false, 3), (5, false, 7), (5, true, 7)] {
        let mut g = Game::new(39);
        g.life
            .entity([8.5, 116., 4.5], Body::Creature(Creature::Pillager), 24);
        g.actor.pack.items.belt[0] = Some(last_bow(power, fire, true));
        g.actor.gear.offhand = Some(Stack::one(262));
        g.player.pitch = -0.12;
        g.press(0, Command::Use);
        g.wait(9);
        g.press(0, Command::ReleaseWeapon);
        g.inventory(&[]);
        assert_eq!(g.actor.gear.offhand, Some(Stack::one(262)));
        g.reload();
        assert_eq!(
            g.life
                .visible(g.player.feet)
                .iter()
                .filter(|e| e.arrow_sample().is_some())
                .count(),
            1
        );
        g.press(0, Command::ReleaseWeapon);
        g.wait(3);
        assert_eq!(g.life.entities[0].health, 24 - loss);
        g.reload();
        // Impact is close enough to the first burn pulse to suppress it.
        // The next pulse must survive another save even with the bow gone.
        assert!(g.life.time < 20);
        g.wait(20 - g.life.time);
        assert_eq!(g.life.entities[0].health, 24 - loss);
        g.reload();
        g.wait(19);
        assert_eq!(g.life.entities[0].health, 24 - loss);
        g.wait(1);
        assert_eq!(g.life.time, 40);
        assert_eq!(g.life.entities[0].health, 24 - loss - u16::from(fire));
        g.inventory(&[]);
        assert_eq!(g.actor.gear.offhand, Some(Stack::one(262)));
    }
}

#[test]
fn infinity_reclaims_only_the_ammunition_that_was_paid() {
    use rustcraft_survival::alchemy::{Delivery, Formula, SPECTRAL};
    let regular = Stack::one(262);
    let mut empty = Game::new(39);
    let tool = Some(last_bow(5, false, true));
    empty.actor.pack.items.belt[0] = tool;
    empty.press(0, Command::Use);
    empty.wait(9);
    empty.press(0, Command::ReleaseWeapon);
    empty.reload();
    empty.inventory(&[tool]);
    assert!(empty.life.entities.is_empty());
    for (ammo, infinity) in [
        (regular, false),
        (regular, true),
        (Stack::one(SPECTRAL), true),
        (
            Formula::from_index(7).unwrap().stack(Delivery::Tipped),
            true,
        ),
    ] {
        let mut g = Game::new(39);
        g.world.set(8, 117, 5, Block::Glass);
        g.actor.pack.items.belt[0] = Some(last_bow(5, false, infinity));
        g.actor.gear.offhand = Some(ammo);
        g.press(0, Command::Use);
        g.wait(9);
        g.press(0, Command::ReleaseWeapon);
        let free = ammo == regular && infinity;
        g.inventory(&[]);
        assert_eq!(g.actor.gear.offhand, free.then_some(ammo));
        g.reload();
        g.wait(4);
        g.reload();
        assert!(
            g.life
                .visible(g.player.feet)
                .iter()
                .any(|e| e.arrow_impact_age().is_some())
        );
        let mut mined = false;
        for _ in 0..50 {
            if g.press(0, Command::Attack).changed == Some([8, 117, 5]) {
                mined = true;
                break;
            }
        }
        assert!(mined);
        g.wait(1);
        g.reload();
        g.player.feet[2] = 6.25;
        g.wait(30);
        assert_eq!(g.actor.gear.offhand, free.then_some(ammo));
        g.inventory(&[(!free).then_some(ammo)]);
    }
}

#[test]
fn flame_from_a_skeleton_survives_reload_and_short_fire_resistance() {
    for (ticks, health, fire) in [(0, 13, 74), (36, 13, 74), (200, 14, 74)] {
        let mut g = Game::new(7);
        for x in 1..=14 {
            for z in -10..=12 {
                g.world.set(x, 115, z, Block::Stone);
                for y in 116..=120 {
                    g.world.set(x, y, z, Block::Air);
                }
            }
        }
        g.player.feet = [7.5, 116., -4.5];
        g.life.rules.difficulty = rustcraft_survival::Difficulty::Hard;
        g.life.time = 3_600_000;
        g.life.set_world_time(17_999);
        g.life
            .entity([7.5, 116., 7.5], Body::Creature(Creature::Skeleton), 20);
        // This equipment roll gives the archer a Flame bow.
        g.life.equip_raider(20, Creature::Skeleton);
        if ticks != 0 {
            g.actor
                .gear
                .effects
                .push(rustcraft_survival::alchemy::Dose {
                    effect: Effect::FireResistance,
                    ticks,
                    amplifier: 0,
                    splash: false,
                });
        }
        g.wait(25);
        assert_eq!(g.actor.vitals.health, 20);
        assert!(
            g.life
                .visible(g.player.feet)
                .iter()
                .any(|e| e.arrow_sample().is_some())
        );
        g.reload();
        g.wait(6);
        assert_eq!(
            (g.actor.vitals.health, g.actor.vitals.fire_ticks),
            (14, 100)
        );
        g.reload();
        g.wait(26);
        assert_eq!(
            (g.actor.vitals.health, g.actor.vitals.fire_ticks),
            (health, fire)
        );
    }
}

#[test]
fn punch_on_a_saved_arrow_respects_knockback_resistance() {
    // Measure the contact step, including the victim's own movement. An
    // iron golem can walk but must follow the same path for all three ranks.
    for (kind, expected) in [
        (Creature::Pillager, Some([0.56, 1.16, 1.76])),
        (Creature::Ravager, Some([0.14, 0.35, 0.56])),
        (Creature::IronGolem, None),
    ] {
        let mut unenchanted = None;
        for rank in 0..=2 {
            let mut g = Game::new(39);
            g.life.entity([8.5, 116., 4.5], Body::Creature(kind), 24);
            let id = g.life.entities[0].id;
            let mut bow = last_bow(0, false, false);
            bow.meta |= rank << 22;
            assert!(bow.valid());
            g.actor.pack.items.belt[0] = Some(bow);
            g.actor.gear.offhand = Some(Stack::one(262));
            g.player.pitch = -0.12;
            g.press(0, Command::Use);
            g.wait(9);
            g.press(0, Command::ReleaseWeapon);
            g.inventory(&[]);
            assert!(g.actor.gear.offhand.is_none());
            let target = |g: &Game| {
                let e = g.life.entities.iter().find(|e| e.id == id).unwrap();
                (e.health, e.at)
            };
            let (before, after) = (0..5)
                .find_map(|_| {
                    let (hp, at) = target(&g);
                    g.reload();
                    g.step(None);
                    let (remaining, landed) = target(&g);
                    (remaining < hp).then_some((at, landed))
                })
                .expect("arrow must reach its victim after reload");
            assert_eq!(target(&g).0, 21);
            if let Some(displacement) = expected {
                assert!(
                    (before[2] - after[2] - displacement[rank as usize]).abs() < 0.001,
                    "{kind:?} rank {rank}"
                );
            } else {
                assert_eq!((before, after), *unenchanted.get_or_insert((before, after)));
            }
        }
    }
}

#[test]
fn a_level_shot_hits_the_villager_but_clears_the_child() {
    let mut hits = Vec::new();
    for (young, side, wall, pitch) in [
        (false, 0., false, 0.),
        (true, 0., false, 0.),
        (false, 0.62, false, -0.4),
        (false, 0., true, 0.),
        (false, 0., false, -0.4),
    ] {
        let mut g = Game::new(39);
        g.player.pitch = pitch;
        g.actor.pack.items.belt[0] = Some(last_bow(0, false, false));
        g.actor.gear.offhand = Some(Stack::one(262));
        g.press(0, Command::Use);
        g.wait(14);
        let kind = Creature::Villager;
        let body = if young {
            Body::Young(kind)
        } else {
            Body::Creature(kind)
        };
        g.life.entity([8.5 + side, 116., 6.4], body, 20);
        let target = g.life.entities.last().unwrap().id;
        if wall {
            g.world.set(8, 117, 7, Block::Stone);
        }
        g.press(0, Command::ReleaseWeapon);
        g.reload();
        g.wait(3);
        let e = g.life.entities.iter().find(|e| e.id == target).unwrap();
        hits.push(e.health < 20);
        assert!(g.actor.gear.offhand.is_none());
    }
    assert_eq!(hits, [true, false, false, false, true]);
}
