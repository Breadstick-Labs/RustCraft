// A naturally admitted trader and two escorts. The observer stays put and
// never opens the market, even across the two saves.
#[test]
fn trader_drink_ends_at_dawn_with_both_escorts() {
    use rustcraft_survival::life::MobSignal;
    use rustcraft_voxel::{ChunkPos, Column};
    let mut g = Game::new(7);
    g.player.relocate([0.5, 116., 0.5]);
    for x in -2..=1 {
        for z in -1..=0 {
            g.world
                .install(ChunkPos { x, z }, Column::empty_for(g.world.generator()));
        }
    }
    for x in -24..=24 {
        for z in -10..=10 {
            g.world.set(x, 115, z, Block::Stone);
        }
    }
    g.life.time = 11_807_999;
    g.life.set_world_time(12521);
    g.life.rules.spawn_animals = true;
    g.wait(1);
    g.life.rules.spawn_animals = false;
    let trader = g
        .life
        .entities
        .iter()
        .find(|e| matches!(e.body, Body::Creature(Creature::WanderingTrader)))
        .unwrap()
        .id;
    let escorts: Vec<_> = g
        .life
        .entities
        .iter()
        .filter(|e| matches!(e.body, Body::Creature(Creature::TraderLlama)))
        .map(|e| e.id)
        .collect();
    assert_eq!(escorts.len(), 2);
    let witness = |g: &Game, age: Option<u8>, milk, hidden| {
        let feet = g.player.feet;
        let visible = g.life.visible(feet);
        let e = visible
            .iter()
            .find(|e| e.id == trader && e.health > 0)
            .unwrap();
        if let Some(n) = age {
            assert_eq!(e.mob_signal(), MobSignal::Drink(n));
        } else {
            assert!(!matches!(e.mob_signal(), MobSignal::Drink(_)));
        }
        assert_eq!(e.trader_milk(), milk);
        let elixirs = g
            .life
            .elixir_view(feet, &visible, &g.actor, std::iter::empty());
        assert_eq!(elixirs.creature(trader).invisible, hidden);
        for id in &escorts {
            assert!(visible.iter().any(|e| e.id == *id && e.health > 0));
            assert!(!elixirs.creature(*id).invisible);
        }
        assert_eq!(g.life.lead_views(&visible, &g.actor, feet, []).len(), 2);
    };
    witness(&g, None, false, false);
    for milk in [false, true] {
        if milk {
            g.life.set_world_time(23477);
        }
        g.wait(1);
        witness(&g, Some(0), milk, milk);
        g.wait(16);
        g.reload();
        for x in [-1, 0] {
            for z in [-1, 0] {
                g.world.get(x, 116, z);
            }
        }
        witness(&g, Some(16), milk, milk);
        g.wait(15);
        witness(&g, Some(31), milk, milk);
        g.wait(1);
        witness(&g, None, false, !milk);
    }
}

fn trader_drink_counter() -> Game {
    let mut g = Game::new(7);
    for [x, z] in [[7, 6], [9, 6], [8, 5], [8, 7]] {
        g.world.set(x, 116, z, Block::Stone);
    }
    g.world.set(8, 118, 6, Block::Stone);
    g.life.entity(
        [8.5, 116., 6.5],
        Body::Creature(Creature::WanderingTrader),
        1,
    );
    g
}

#[test]
fn trader_drink_shortens_new_searches_only() {
    use rustcraft_survival::{life::MobSignal, progress::Mode};
    for (hidden, early, offset, expected) in [
        (true, false, 3, false),
        (true, false, 2, true),
        (true, true, 3, true),
        (false, false, 3, true),
    ] {
        let mut g = trader_drink_counter();
        g.actor.mode = Mode::Creative;
        if hidden {
            g.life.set_world_time(15000);
        }
        g.wait(31);
        let admit = |g: &mut Game| {
            let [x, y, z] = g.life.entities[0].at;
            g.life.entity(
                [x + offset as f32, y, z],
                Body::Creature(Creature::Vindicator),
                20,
            );
        };
        if early {
            g.world.set(9, 116, 6, Block::Air);
            admit(&mut g);
        }
        g.wait(2);
        g.reload();
        g.world.get(8, 116, 6);
        g.world.set(9, 116, 6, Block::Air);
        if !early {
            admit(&mut g);
        }
        g.wait(1);
        let visible = g.life.visible(g.player.feet);
        assert_eq!(
            g.life
                .elixir_view(g.player.feet, &visible, &g.actor, std::iter::empty())
                .creature(g.life.entities[0].id)
                .invisible,
            hidden
        );
        let hunter = visible
            .iter()
            .find(|e| matches!(e.body, Body::Creature(Creature::Vindicator)))
            .unwrap();
        assert_eq!(
            matches!(
                hunter.mob_signal(),
                MobSignal::Follow | MobSignal::Strike(_)
            ),
            expected,
            "{hidden} {early} {offset}"
        );
    }
}

#[test]
fn trader_drink_in_hand_is_credited_once() {
    use rustcraft_survival::alchemy::{Delivery, Formula, Grade, Kind};
    let potion = Formula::find(Kind::Invisibility, Grade::Base)
        .unwrap()
        .stack(Delivery::Drink);
    // Identical hit time and seller ID. Only the two interrupted drinks
    // expose a hand slot. A neighboring roll at 51 also misses.
    for (night, dawn, hit, expected) in [
        (40, false, 50, Some(potion)),
        (0, true, 50, Some(Stack::one(335))),
        (0, false, 50, None),
        (60, false, 50, None),
        (40, false, 51, None),
    ] {
        let mut g = trader_drink_counter();
        g.player.pitch = -0.2;
        for tick in 0..hit - 1 {
            if tick == night {
                g.life.set_world_time(15000);
            }
            if dawn && tick == 35 {
                g.life.set_world_time(3000);
            }
            g.wait(1);
        }
        g.reload();
        g.world.get(8, 116, 6);
        g.press(0, Command::Attack);
        assert_eq!(g.actor.journal.kills, 1);
        g.reload();
        g.world.get(8, 116, 6);
        g.wait(1);
        let drops: Vec<_> = g
            .life
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(s) if matches!(s.id, 335 | 373) => Some(s),
                _ => None,
            })
            .collect();
        assert_eq!(
            drops,
            expected.into_iter().collect::<Vec<_>>(),
            "{night} {dawn} {hit}"
        );
    }
}
