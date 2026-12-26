// A charged strike in the same stone pen, with and without material armor.

fn armor_pen() -> Game {
    let mut g = Game::new(12);
    g.life.set_world_time(18000);
    for z in 5..=7 {
        for x in 7..=9 {
            for y in 116..=118 {
                if y == 118 || x != 8 || z == 5 || (y == 116 && z == 7) {
                    g.world.set(x, y, z, Block::Stone);
                }
            }
        }
    }
    g
}

fn armor_challenge(kind: Creature, iron: bool, reload: bool, remaining: &[u16]) {
    let mut g = armor_pen();
    g.actor.pack.items.belt[0] = stack(272, 1);
    g.player.pitch = -0.08;
    g.life.entity([8.5, 116., 6.5], Body::Creature(kind), 20);
    let e = &mut g.life.entities[0];
    if iron {
        for i in 0..4 {
            e.kit = e
                .kit
                .with_armor(i, rustcraft_survival::life::ArmorMaterial::Iron);
        }
    }
    let id = e.id;
    let hp = |g: &Game| {
        g.life
            .entities
            .iter()
            .find(|e| e.id == id)
            .map_or(0, |e| e.health)
    };
    g.wait(30);
    for (index, &expected) in remaining.iter().enumerate() {
        if index > 0 {
            g.wait(if index == 1 { 11 } else { 12 });
        }
        g.press(0, Command::Attack);
        assert_eq!(
            hp(&g),
            expected,
            "{kind:?}, iron={iron}, reload={reload}, strike {}",
            index + 1
        );
        assert_eq!(g.actor.journal.kills, if expected == 0 { 1 } else { 0 });
        if index == 0 {
            // Neither an early repeat nor a weak strike may spend a second wound.
            g.press(0, Command::Attack);
            assert_eq!(hp(&g), expected);
            assert_eq!(g.actor.journal.kills, 0);
        }
        if reload && index == 1 {
            g.reload();
            assert_eq!(hp(&g), expected);
        }
    }
}

#[test]
fn armor_stone_sword_counts_inherent_defense_once() {
    for reload in [false, true] {
        armor_challenge(Creature::Skeleton, false, reload, &[15, 10, 5, 0]);
        armor_challenge(Creature::Zombie, false, reload, &[16, 11, 6, 1, 0]);
    }
}

#[test]
fn armor_iron_keeps_fractional_wounds_through_restart() {
    for reload in [false, true] {
        armor_challenge(
            Creature::Skeleton,
            true,
            reload,
            &[18, 15, 13, 10, 8, 5, 3, 0],
        );
        armor_challenge(
            Creature::Zombie,
            true,
            reload,
            &[18, 16, 14, 12, 10, 8, 6, 4, 2, 0],
        );
    }
}

#[test]
fn armor_rescue_shield_spill_renews_credit_after_helmet_breaks() {
    use rustcraft_survival::life::{ArmorMaterial, MobKit, Weapon};

    for (wear, helmet) in [(163, ArmorMaterial::Iron), (164, ArmorMaterial::None)] {
        for punch in [false, true] {
            let mut g = armor_pen();
            g.life.time = 3_600_000;
            g.life.rules.difficulty = rustcraft_survival::Difficulty::Hard;
            g.life
                .entity([8.5, 116., 6.5], Body::Creature(Creature::Skeleton), 1);
            g.life.equip_raider(2, Creature::Skeleton);
            g.life.entities[0].kit = MobKit::default()
                .with_weapon(Weapon::Bare)
                .with_armor(0, ArmorMaterial::Iron);
            let mut save = serde_json::to_value(&g.life).unwrap();
            save["helmet_wear"] = serde_json::json!({"1": wear});
            g.life = serde_json::from_value(save).unwrap();

            g.actor.pack.items.belt[0] = stack(663, 1);
            g.actor.pack.items.belt[2] = stack(705, 1);
            g.player.feet[2] = 8.7;
            g.press(2, Command::Toss);
            g.player.feet[2] = 8.9;
            g.player.pitch = -0.08;
            g.player.slot = 0;
            g.wait(49);
            winter_checkpoint(&mut g);
            assert_eq!(saved_equipment(&g, 1, 0), stack(705, 1));
            g.wait(129);
            g.press(0, Command::Attack);
            winter_checkpoint(&mut g);
            assert_eq!(saved_equipment(&g, 1, 0), None);
            assert_eq!(g.life.entities[0].health, 1);

            // The next full hit spends 7.872 of the eight temporary points.
            // A brief window of sunlight breaks only the more worn helmet.
            g.wait(12);
            g.press(0, Command::Attack);
            g.player.slot = 1;
            winter_checkpoint(&mut g);
            g.life.set_world_time(6000);
            g.world.set(8, 118, 6, Block::Air);
            g.wait(7);
            assert_eq!(g.life.entities[0].kit.armor(0), helmet);
            g.world.set(8, 118, 6, Block::Stone);
            winter_checkpoint(&mut g);
            g.wait(10);
            g.step(punch.then_some(Command::Attack));
            winter_checkpoint(&mut g);

            // At death, only the optional fist hit is within the credit window.
            g.player.feet[2] = 12.;
            g.wait(88);
            assert_eq!(g.life.time, 3_600_299);
            assert_eq!(g.life.entities[0].health, 1);
            let rewards = |g: &Game| g.life.encounter.view(g.player.feet).rewards.len();
            assert_eq!(rewards(&g), 0);
            g.world.set(8, 115, 6, Block::Dirt);
            g.world.set(8, 116, 6, Block::WitherRose);
            g.wait(1);
            assert!(!g.life.entities.iter().any(|e| e.id == 1));
            assert_eq!(
                rewards(&g),
                usize::from(punch),
                "wear {wear}, punch {punch}"
            );
            winter_checkpoint(&mut g);
            g.wait(1);
            assert_eq!(rewards(&g), usize::from(punch));
        }
    }
}
