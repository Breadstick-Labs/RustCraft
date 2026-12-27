// Exercise the natural lightning roll and both sides of the approach boundary.
#[test]
fn storm_horsemen_keep_their_bows_and_helmets_across_restart() {
    use rustcraft_survival::{
        Difficulty,
        environment::{Precipitation, Weather},
        life::Weapon,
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
