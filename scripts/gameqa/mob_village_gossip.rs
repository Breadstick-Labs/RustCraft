// Keep the original seller, profession and counter across real infections.
fn village_gossip_cure(g: &mut Game) {
    g.life.rules.difficulty = rustcraft_survival::Difficulty::Hard;
    g.world.set(8, 116, 5, Block::Air);
    g.world.set(8, 118, 5, Block::Stone);
    assert!(cure_job_entity(g, 1).villager().is_some());
    g.life
        .entities
        .iter_mut()
        .find(|e| e.id == 1)
        .unwrap()
        .health = 1;
    g.life
        .entity([8.5, 116., 5.5], Body::Creature(Creature::Zombie), 20);
    let attacker = g.life.entities.last().unwrap().id;
    g.player.relocate([8.5, 116., 52.5]);
    for _ in 0..80 {
        g.wait(1);
        if cure_job_entity(g, 1).zombie_villager().is_some() {
            break;
        }
    }
    assert!(cure_job_entity(g, 1).zombie_villager().is_some());
    g.life.entities.retain(|e| e.id != attacker);
    g.world.set(8, 116, 5, Block::Stone);
    g.player.relocate([8.5, 116., 8.5]);
    g.actor.pack.items.belt[1] = Some(Stack {
        meta: 16392,
        ..Stack::one(373)
    });
    g.actor.pack.items.belt[2] = stack(322, 1);
    g.press(1, Command::Use);
    g.wait(14);
    g.press(2, Command::Use);
    assert_eq!(g.actor.pack.items.belt[2], None);
    // Advance the long treatment to its final tick, then resume the save.
    let mut save = serde_json::to_value(&g.life).unwrap();
    let cure = &mut save["recovery"]["patients"]["1"]["cure"];
    assert_eq!(cure["owner"], g.actor.owner);
    assert!((3600..=6000).contains(&cure["left"].as_u64().unwrap()));
    cure["left"] = 1.into();
    g.life = serde_json::from_value(save).unwrap();
    g.reload();
    g.world.get(8, 116, 6);
    g.wait(22);
    assert!(cure_job_entity(g, 1).villager().is_some());
}

fn village_gossip_stall() -> Game {
    let mut g = village_trade_stall(Block::BrewingStand);
    // Lock the profession with a sale before the first infection.
    g.actor.pack.items.belt[0] = stack(367, 32);
    g.press(0, Command::Use);
    g.inventory(&[stack(388, 1)]);
    village_gossip_cure(&mut g);
    g
}

#[test]
fn village_gossip_reinfection_restores_one_personal_discount() {
    let mut g = village_gossip_stall();
    let buyer = g.actor.owner;
    for round in 1..=2 {
        if round == 2 {
            g.wait(40);
            village_gossip_cure(&mut g);
        }
        assert_eq!(village_price_of_flesh(&g, 1, buyer), (26, false));
        assert_eq!(village_price_of_flesh(&g, 1, buyer + 1), (32, false));
    }
    g.actor.pack.items.belt[3] = stack(367, 25);
    g.press(3, Command::Use);
    assert_eq!(g.actor.pack.items.belt[3], stack(367, 25));
    g.actor.pack.items.belt[3] = stack(367, 27);
    g.press(3, Command::Use);
    assert_eq!(g.actor.pack.items.belt[3], stack(367, 1));
    g.life.time += 6 * 24_000;
    g.reload();
    assert_eq!(village_price_of_flesh(&g, 1, buyer), (27, false));
    g.life.time += 40 * 24_000;
    g.reload();
    assert_eq!(village_price_of_flesh(&g, 1, buyer), (27, false));
    assert_eq!(village_price_of_flesh(&g, 1, buyer + 1), (32, false));
}

#[test]
fn village_gossip_travels_only_through_an_open_window() {
    let mut g = village_gossip_stall();
    let buyer = g.actor.owner;
    for z in [5, 7] {
        g.world.set(6, 116, z, Block::Stone);
    }
    g.world.set(5, 116, 6, Block::BrewingStand);
    g.world.set(6, 118, 6, Block::Stone);
    g.life
        .entity([6.5, 116., 6.5], Body::Creature(Creature::Villager), 20);
    let neighbor = g.life.entities.last().unwrap().id;
    g.wait(22);
    let price = |g: &Game| village_price_of_flesh(g, neighbor, buyer);
    assert_eq!(price(&g), (32, false));
    g.life.set_world_time(10_000);
    g.life.time = 1198;
    g.wait(1);
    assert_eq!(price(&g), (32, false));
    g.world.set(7, 117, 6, Block::Stone);
    g.wait(40);
    assert_eq!(price(&g), (32, false));
    g.world.set(7, 117, 6, Block::Air);
    for _ in 0..12 {
        g.wait(1);
        if price(&g).0 < 32 {
            break;
        }
        g.life.time += 1199;
    }
    g.reload();
    assert_eq!(price(&g), (31, false));
    assert_eq!(village_price_of_flesh(&g, neighbor, buyer + 1), (32, false));
    assert_eq!(village_price_of_flesh(&g, 1, buyer), (26, false));
    g.life.time += 24_000;
    g.reload();
    assert_eq!(price(&g), (32, false));
    assert_eq!(village_price_of_flesh(&g, 1, buyer), (26, false));
}
