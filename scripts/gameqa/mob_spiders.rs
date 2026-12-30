fn name_spider_pair(g: &mut Game, id: u64, text: &str, pitch: f32) {
    use rustcraft_survival::stonecutting::Target;
    g.world.set(10, 116, 8, Block::Anvil);
    g.actor.pack.items.belt[0] = stack(421, 1);
    g.actor.gear.levels = 1;
    g.player.yaw = std::f32::consts::FRAC_PI_2;
    g.player.pitch = -0.5;
    g.press(0, Command::Use);
    g.press(0, Command::MoveStack(Slot::Belt(0), Slot::Grid(0)));
    let offer = g.actor.tag_offer(text).unwrap();
    assert!(offer.affordable);
    g.press(0, offer.command(Target::Slot(Slot::Belt(0))));
    g.press(0, Command::Close);
    g.player.yaw = 0.;
    g.player.pitch = pitch;
    assert_eq!(g.life.name_for(id), None);
    g.press(0, Command::Use);
    assert_eq!(g.life.name_for(id), Some(text));
}

fn spider_egg(seed: u64, meta: u64, peaceful: bool) -> Game {
    let mut g = Game::new(seed);
    for y in 116..=118 {
        g.world.set(8, y, 4, Block::Stone);
    }
    g.life.set_world_time(18000);
    g.life.rules.spawn_monsters = true;
    if peaceful {
        g.life.rules.difficulty = rustcraft_survival::Difficulty::Peaceful;
    }
    let egg = Stack {
        meta,
        ..Stack::one(383)
    };
    g.actor.pack.items.belt[0] = Some(egg);
    g.player.pitch = -0.68;
    g.press(0, Command::Use);
    assert_eq!(g.actor.pack.items.belt[0], peaceful.then_some(egg));
    g.life.rules.spawn_monsters = false;
    g.actor.mode = rustcraft_survival::progress::Mode::Creative;
    g.reload();
    assert_eq!(g.actor.pack.items.belt[0], peaceful.then_some(egg));
    g
}

#[test]
fn spider_egg_and_both_survivors() {
    use rustcraft_survival::life::Weapon;
    for (seed, meta, kind) in [(10, 52, Creature::Spider), (9, 59, Creature::CaveSpider)] {
        let g = spider_egg(seed, meta, false);
        assert_eq!(g.life.entities.len(), 1);
        assert!(matches!(g.life.entities[0].body, Body::Creature(k) if k == kind));
        assert!(g.life.jockeys().is_empty());
    }
    assert!(spider_egg(9, 52, true).life.entities.is_empty());
    for kill_rider in [true, false] {
        let mut g = spider_egg(9, 52, false);
        let [pair] = *g.life.jockeys() else {
            panic!("expected a mounted archer")
        };
        let archer = &g.life.entities[1];
        assert_eq!(archer.id, pair.rider);
        assert!(matches!(archer.body, Body::Creature(Creature::Skeleton)));
        assert_eq!(archer.weapon(), Weapon::Bow);
        let kit = archer.kit;
        name_spider_pair(&mut g, pair.mount, "Silk", -0.58);
        name_spider_pair(&mut g, pair.rider, "Bow", 0.);
        g.reload();
        assert_eq!(g.life.jockeys(), [pair]);
        assert_eq!(g.life.name_for(pair.mount), Some("Silk"));
        assert_eq!(g.life.entities[1].kit, kit);
        g.actor.pack.items.belt[1] = stack(276, 1);
        let (victim, survivor) = if kill_rider {
            (pair.rider, pair.mount)
        } else {
            (pair.mount, pair.rider)
        };
        g.player.pitch = if kill_rider { 0. } else { -0.58 };
        for _ in 0..5 {
            g.wait(14);
            g.press(1, Command::Attack);
            if !g.life.entities.iter().any(|e| e.id == victim) {
                break;
            }
        }
        g.reload();
        assert!(g.life.jockeys().is_empty());
        assert!(!g.life.entities.iter().any(|e| e.id == victim));
        let left = g.life.entities.iter().find(|e| e.id == survivor).unwrap();
        if kill_rider {
            assert_eq!(left.health, 16);
            assert_eq!(g.life.name_for(left.id), Some("Silk"));
        } else {
            assert_eq!(left.health, 20);
            assert_eq!(left.kit, kit);
            assert_eq!(g.life.name_for(left.id), Some("Bow"));
        }
    }
}

#[test]
fn spider_passenger_leaves_in_deep_water() {
    let mut g = spider_egg(9, 52, false);
    let [pair] = *g.life.jockeys() else {
        panic!("expected a mounted archer")
    };
    let kit = g.life.entities[1].kit;
    g.world.set(8, 116, 6, Block::Water);
    g.wait(1);
    g.reload();
    assert_eq!(g.life.jockeys(), [pair]);
    for y in 117..=118 {
        g.world.set(8, y, 6, Block::Water);
    }
    g.wait(1);
    assert!(g.life.jockeys().is_empty());
    g.reload();
    for y in 116..=118 {
        g.world.set(8, y, 6, Block::Air);
    }
    g.wait(2);
    assert!(g.life.jockeys().is_empty());
    assert_eq!(g.life.entities.len(), 2);
    assert_eq!(g.life.entities[0].id, pair.mount);
    assert_eq!(g.life.entities[1].id, pair.rider);
    assert_eq!(g.life.entities[1].kit, kit);
}

#[test]
fn spider_swapped_order_loses_only_the_link_when_immersed() {
    let mut g = spider_egg(9, 52, false);
    let pair = g.life.jockeys()[0];
    let kit = g.life.entities[1].kit;
    g.life.entities.reverse();
    g.reload();
    g.wait(1);
    g.reload();
    assert_eq!(g.life.jockeys(), [pair]);
    assert_eq!(g.life.jockey_on(pair.mount), Some(pair.rider));
    assert_eq!(g.life.jockey_on(pair.rider), None);
    for x in 7..=9 {
        for z in 5..=7 {
            for y in 116..=118 {
                g.world.set(x, y, z, Block::Water);
            }
        }
    }
    g.wait(1);
    g.reload();
    assert!(g.life.jockeys().is_empty());
    assert_eq!(g.life.entities.len(), 2);
    let rider = g.life.entities.iter().find(|e| e.id == pair.rider).unwrap();
    assert!(matches!(rider.body, Body::Creature(Creature::Skeleton)));
    assert_eq!(rider.kit, kit);
    assert_eq!(rider.health, 20);
    let mount = g.life.entities.iter().find(|e| e.id == pair.mount).unwrap();
    assert!(matches!(mount.body, Body::Creature(Creature::Spider)));
    assert_eq!(mount.health, 16);
}
