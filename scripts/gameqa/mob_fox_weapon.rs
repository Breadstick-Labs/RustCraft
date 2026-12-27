// Let the fox take the stack before adding prey. Starting a hunt first
// would correctly make a pickup on the far side of the quarry wait.
fn fox_weapon_hunt(kit: bool, item: Stack, delay: u64) -> Game {
    let mut g = fox_run(1, false, kit, Block::Air);
    g.life.entities.pop();
    g.life.drop_stack([8.5, 116.1, 6.5], item);
    g.wait(16 + delay);
    assert_eq!(fox_mouth(&g), Some(item));
    resume_watch(&mut g);
    let [x, y, z] = g.life.entities[0].at;
    g.life
        .entity([x + 2., y, z], Body::Creature(Creature::Chicken), 4);
    for _ in 0..19 {
        g.wait(1);
        if matches!(
            g.life.visible(g.player.feet)[0].mob_signal(),
            rustcraft_survival::life::MobSignal::Strike(_)
        ) {
            resume_watch(&mut g);
            assert_eq!(fox_mouth(&g), Some(item));
            assert_eq!(fox_goods(&g, item), 0);
            return g;
        }
    }
    panic!("no bite for {item:?}");
}

#[test]
fn fox_weapon_pickup_survives_the_hunt_and_controls_which_drops_cook() {
    let mut hot = Stack {
        meta: 137,
        ..Stack::one(276)
    };
    hot.enchant(
        (0..2048)
            .filter_map(|seed| rustcraft_survival::enchant::roll(276, 30, seed))
            .find(|e| e.level(20) > 0 && e.level(21) == 0)
            .unwrap(),
    );
    for kit in [false, true] {
        for item in [Stack::one(388), Stack::one(267), hot] {
            let g = fox_weapon_hunt(kit, item, 0);
            let chicken = g
                .life
                .entities
                .iter()
                .find(|e| matches!(e.body, Body::Creature(Creature::Chicken)) && e.health > 0);
            assert_eq!(chicken.map(|e| e.health), (item.id == 388).then_some(2));
            assert_eq!(fox_goods(&g, Stack::one(365)), usize::from(item.id == 267));
            assert_eq!(fox_goods(&g, Stack::one(366)), usize::from(item == hot));
        }
    }
}

#[test]
fn fox_weapon_looting_increases_the_harvest_without_cooking_it() {
    let mut blade = Stack::one(276);
    blade.enchant(
        (0..2048)
            .filter_map(|seed| rustcraft_survival::enchant::roll(276, 30, seed))
            .find(|e| e.level(21) == 2 && e.level(20) == 0)
            .unwrap(),
    );
    let mut saw_bonus = false;
    for delay in 0..6 {
        let g = fox_weapon_hunt(delay % 2 == 1, blade, delay);
        let raw = fox_goods(&g, Stack::one(365));
        assert!((1..=3).contains(&raw));
        assert_eq!(fox_goods(&g, Stack::one(366)), 0);
        saw_bonus |= raw > 1;
    }
    assert!(saw_bonus);
}

#[test]
fn fox_weapon_cannot_share_a_second_hand_with_an_infected_villager() {
    let mut g = fox_run(1, false, false, Block::Air);
    g.life.entities.pop();
    let blade = Stack::one(267);
    g.life.drop_stack([8.5, 116.1, 6.5], blade);
    g.wait(16);
    resume_watch(&mut g);
    let [x, y, z] = g.life.entities[0].at;
    let id = g.life.entities[0].id.to_string();
    g.life
        .entity([x + 2., y, z], Body::Creature(Creature::Chicken), 20);
    g.wait(12);
    resume_watch(&mut g);
    assert_eq!(fox_mouth(&g), Some(blade));
    let valid = |life: &Life| {
        Life::check_custody(
            [(g.actor.journey.dimension, life)].into_iter(),
            [&g.actor].into_iter(),
        )
        .is_ok()
    };
    assert!(valid(&g.life));
    let mut save = serde_json::to_value(&g.life).unwrap();
    save["recovery"] = serde_json::json!({
        "patients": { (id): { "cure": null, "gear": {
            "items": [Stack::one(276), null, null, null, null], "taken": 1, "remainder": 0
        } } },
        "grateful": {}, "dizzy": {}, "cages": []
    });
    let edited: Life = serde_json::from_slice(&serde_json::to_vec(&save).unwrap()).unwrap();
    assert!(!valid(&edited));
    let health = |g: &Game| {
        g.life
            .entities
            .iter()
            .find(|e| matches!(e.body, Body::Creature(Creature::Chicken)))
            .unwrap()
            .health
    };
    assert_eq!(health(&g), 20);
    g.wait(1);
    assert_eq!(health(&g), 13);
    assert_eq!(fox_mouth(&g), Some(blade));
}
