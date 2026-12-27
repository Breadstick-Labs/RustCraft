// Resident placement is the initial fixture. Each memory is earned in play.
fn village_guard_square(row: &[i32], beds: usize) -> Game {
    let mut g = Game::new(7);
    g.player.relocate([8.5, 116., 11.5]);
    g.life.rules.advance_time = false;
    g.life.time = 99;
    g.life.set_world_time(15000);
    for x in -6..=25 {
        for z in -6..=18 {
            g.world.set(x, 115, z, Block::Stone);
            for y in 116..=124 {
                g.world.set(x, y, z, Block::Air);
            }
        }
    }
    for (i, &x) in row.iter().enumerate() {
        if i < beds {
            g.world.set(x, 116, 6, Block::BedHeadNorth);
            g.world.set(x, 116, 7, Block::BedFootNorth);
        }
        g.life.entity(
            [x as f32 + 0.5, 116., 5.5],
            Body::Creature(Creature::Villager),
            20,
        );
    }
    g.wait(1);
    for (&x, e) in row.iter().zip(&g.life.entities).take(beds) {
        assert_eq!(e.at, [x as f32 + 0.5, 116.6875, 6.5]);
    }
    g
}

fn village_reload_square(g: &mut Game) {
    g.reload();
    for x in [-1, 0, 16] {
        for z in [-1, 0, 16] {
            g.world.get(x, 116, z);
        }
    }
}

fn village_guards(g: &Game) -> Vec<u64> {
    g.life
        .entities
        .iter()
        .filter(|e| matches!(e.body, Body::Creature(Creature::IronGolem)))
        .map(|e| e.id)
        .collect()
}

#[test]
fn village_guard_waking_without_leaving_the_bed() {
    let pillow = [8.5, 116.6875, 6.5];
    for body in [
        Body::Creature(Creature::Villager),
        Body::Young(Creature::Villager),
    ] {
        let mut g = village_guard_square(&[], 0);
        g.world.set(8, 116, 6, Block::BedHeadNorth);
        g.world.set(8, 116, 7, Block::BedFootNorth);
        g.life.entity([8.5, 116., 5.5], body, 20);
        let sleeping = |g: &Game| {
            let view = g.life.visible(g.player.feet);
            assert_eq!(view.len(), 1);
            assert_eq!(view[0].id, g.life.entities[0].id);
            assert!(
                serde_json::to_value(&g.life.entities[0])
                    .unwrap()
                    .get("pose")
                    .is_none()
            );
            view[0].villager_sleeping()
        };
        g.life.time = 198;
        g.wait(1);
        assert!(!sleeping(&g));
        g.wait(1);
        assert_eq!(g.life.entities[0].at, pillow);
        assert!(sleeping(&g));
        village_reload_square(&mut g);
        assert!(sleeping(&g));
        g.player.relocate([8.5, 116., 8.5]);
        g.player.pitch = -0.58;
        g.press(0, Command::Use);
        assert!(!g.actor.interaction.resting());
        assert_eq!(g.life.entities[0].at, pillow);
        assert!(!sleeping(&g));
        village_reload_square(&mut g);
        assert_eq!(g.life.entities[0].at, pillow);
        assert!(!sleeping(&g));
    }
}

#[test]
fn village_guard_sleep_and_alarm() {
    let mut g = village_guard_square(&[8], 1);
    village_reload_square(&mut g);
    g.player.relocate([8.5, 116., 8.5]);
    g.player.pitch = -0.58;
    g.press(0, Command::Use);
    assert!(!g.actor.interaction.resting());
    g.press(0, Command::Use);
    assert!(g.actor.interaction.resting());

    for (residents, beds, expected) in [(2, 2, 0), (3, 2, 0), (3, 3, 1)] {
        let mut g = village_guard_square(&[6, 7, 8][..residents], beds);
        g.life.time = 192;
        g.life
            .entity([3.5, 116., 5.5], Body::Creature(Creature::Husk), 20);
        g.wait(7);
        assert!(village_guards(&g).is_empty());
        village_reload_square(&mut g);
        g.wait(1);
        let guards = village_guards(&g);
        assert_eq!(guards.len(), expected, "{residents} people, {beds} beds");
        if let Some(id) = guards.first() {
            let [x, y, z] = g.life.entities.iter().find(|e| e.id == *id).unwrap().at;
            assert!(
                (-2.5..=17.5).contains(&x)
                    && (110.0..=122.0).contains(&y)
                    && (-2.5..=15.5).contains(&z)
            );
            g.life.entities.retain(|e| e.id != *id);
            village_reload_square(&mut g);
            g.life.time = 299;
            g.wait(1);
            assert!(village_guards(&g).is_empty());
        }
    }
}

#[test]
fn village_guard_conversation_needs_a_clear_path() {
    // Only the residents at x=8 and x=10 are close enough to talk.
    for n in [4, 5] {
        let mut g = village_guard_square(&[8, 10, 3, 13, 16][..n], n);
        g.life.time = 1199;
        g.life.set_world_time(5000);
        for y in 116..=119 {
            g.world.set(9, y, 6, Block::Stone);
        }
        g.wait(1);
        assert!(village_guards(&g).is_empty());
        village_reload_square(&mut g);
        for y in 116..=119 {
            g.world.set(9, y, 6, Block::Air);
        }
        g.wait(1);
        let ids = village_guards(&g);
        assert_eq!(ids.len(), usize::from(n == 5));
        village_reload_square(&mut g);
        g.wait(1);
        assert_eq!(village_guards(&g), ids);
    }

    // Detect a passing guard at night, talk for the first time the next day.
    for (age, expected) in [(599, 0), (600, 1)] {
        let mut g = village_guard_square(&[8, 10, 3, 13, 16], 5);
        g.life.time = 799;
        g.life
            .entity([9.5, 116., 11.5], Body::Creature(Creature::IronGolem), 100);
        g.wait(1);
        assert_eq!(village_guards(&g).len(), 1);
        g.life
            .entities
            .retain(|e| !matches!(e.body, Body::Creature(Creature::IronGolem)));
        village_reload_square(&mut g);
        g.life.time = 799 + age;
        g.life.set_world_time(5000);
        g.wait(1);
        assert_eq!(village_guards(&g).len(), expected, "age {age}");
    }
}

#[test]
fn village_guard_generated_beds() {
    use rustcraft_voxel::Generator::{Trials, Watersheds};
    for (generator, [x, y, z]) in [(Trials, [1213, 71, 871]), (Watersheds, [1660, 68, 2790])] {
        let mut g = Game::new(3_905_553);
        g.world = World::with_generator(3_905_553, generator);
        assert_eq!(g.world.get(x, y, z), Block::WhiteBedHeadNorth);
        assert_eq!(g.world.get(x, y, z + 1), Block::WhiteBedFootNorth);
        let px = x as f32 + 0.5;
        let pz = z as f32 + 0.5;
        g.player.relocate([px, y as f32, pz + 4.]);
        g.life.time = 99;
        g.life.set_world_time(15000);
        g.life.entity(
            [px, y as f32 + 0.5625, pz + 1.],
            Body::Creature(Creature::Villager),
            20,
        );
        g.wait(1);
        let asleep = [px, y as f32 + 0.6875, pz];
        assert_eq!(g.life.entities[0].at, asleep);
        g.reload();
        g.world.get(x, y, z);
        g.world.get(x, y, z + 1);
        g.wait(1);
        assert_eq!(g.life.entities[0].at, asleep);
    }
}
