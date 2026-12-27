#[test]
fn fox_defends_a_feeder_with_the_sword_it_picked_up_before_a_save() {
    use rustcraft_survival::Difficulty;
    for (attacker, shield) in [(91, false), (91, true), (47, false)] {
        let mut g = Game::new(123);
        g.life.rules.difficulty = Difficulty::Normal;
        g.life.rules.pvp = true;
        g.life.set_world_time(15000);
        g.player.sneaking = true;
        g.player.pitch = -0.49;
        for x in [7.5, 8.5] {
            g.life
                .entity([x, 116., 6.5], Body::Creature(Creature::Fox), 10);
        }
        for (feeder, x) in [(42, 7.5), (47, 8.5)] {
            g.actor.owner = feeder;
            g.player.feet[0] = x;
            g.actor.pack.items.belt[0] = Some(Stack::one(199));
            g.press(0, Command::Use);
            assert!(g.actor.pack.items.belt[0].is_none());
        }
        g.wait(51);
        let mut sword = Stack {
            meta: 42,
            ..Stack::one(276)
        };
        sword.enchant(
            (0..4096)
                .filter_map(|seed| rustcraft_survival::enchant::roll(276, 30, seed))
                .find(|s| s.level(20) == 1 && s.level(16) == 0)
                .unwrap(),
        );
        g.player.feet[2] = 11.5;
        for at in g.life.entities.iter().map(|e| e.at).collect::<Vec<_>>() {
            g.life.drop_stack(at, sword);
        }
        g.wait(20);
        resume_watch(&mut g);
        let visible = g.life.visible(g.player.feet);
        let kit = visible
            .iter()
            .find(|e| matches!(e.body, Body::Young(Creature::Fox)))
            .unwrap();
        let view = g.life.village_view(g.player.feet, 42, &visible);
        assert_eq!(view.fox_item(kit.id), Some(sword));
        let [x, y, z] = kit.at;
        let id = kit.id;
        g.actor.owner = 42;
        g.player.feet = [x + 2., y, z];
        let mut foe = Explorer::default();
        foe.owner = attacker;
        let mut q = Player::new(123);
        q.feet = [x, y, z + 1.];
        q.sneaking = true;
        if shield {
            foe.pack.items.belt[0] = stack(700, 1);
            let aim = Aim {
                feet: q.feet,
                direction: [0., 0., -1.],
                hit: None,
                can_place: true,
                slot: 0,
            };
            g.life
                .act(&mut g.world, &mut foe, aim, false, Some(Command::Use));
            for _ in 0..5 {
                g.life
                    .tick_players(&mut g.world, [(&g.actor, &g.player), (&foe, &q)]);
            }
        }
        assert!(g.life.hit_player(&mut g.actor, g.player.feet, 1, false));
        g.life.defend_player(42, attacker, g.player.feet);
        resume_watch(&mut g);
        for _ in 0..10 {
            g.life
                .tick_players(&mut g.world, [(&g.actor, &g.player), (&foe, &q)]);
            g.life.tick_actor(&mut g.world, &mut foe, q.feet, false);
            if foe.vitals.health < 20 {
                break;
            }
        }
        let blocked = shield || attacker == 47;
        assert_eq!(foe.vitals.health, if blocked { 20 } else { 12 });
        assert_eq!(foe.vitals.fire_ticks, if blocked { 0 } else { 80 });
        if shield {
            assert_eq!(foe.pack.items.belt[0].unwrap().meta, 9);
        }
        resume_watch(&mut g);
        let visible = g.life.visible(g.player.feet);
        assert_eq!(
            g.life
                .village_view(g.player.feet, 42, &visible)
                .fox_item(id),
            Some(sword)
        );
    }
}
