fn night_walker(block: Block, health: u16) -> Game {
    // This seed draws the west cell on tick one and the south cell on two.
    let mut g = Game::new(4_167_013);
    g.life.set_world_time(18000);
    g.life
        .entity([8.5, 116., 6.5], Body::Creature(Creature::Enderman), health);
    g.world.set(6, 116, 6, block);
    g
}

#[test]
fn enderman_moves_one_block_through_a_checkpoint() {
    for (source, cover, enabled, success) in [
        (Block::Gravel, Block::Air, true, true),
        (Block::Gravel, Block::Glass, true, false),
        (Block::Stone, Block::Air, true, false),
        (Block::Gravel, Block::Air, false, false),
    ] {
        let mut g = night_walker(source, 40);
        g.world.set(7, 116, 6, cover);
        g.life.rules.mob_griefing = enabled;
        g.wait(1);
        g.reload();
        assert_eq!(
            g.world.get(6, 116, 6),
            if success { Block::Air } else { source }
        );
        assert_eq!(g.life.entities[0].enderman_block().is_some(), success);
        assert_eq!(g.world.get(8, 116, 7), Block::Air);
        g.wait(1);
        g.reload();
        assert_eq!(
            g.world.get(8, 116, 7),
            if success { source } else { Block::Air }
        );
        assert_eq!(g.life.entities[0].enderman_block(), None);
        assert_eq!(g.world.get(7, 116, 6), cover);
    }
}

#[test]
fn enderman_drops_the_block_when_placement_is_blocked() {
    let mut g = night_walker(Block::Gravel, 1);
    g.world.set(8, 115, 7, Block::Bedrock);
    g.wait(1);
    g.reload();
    assert_eq!(g.world.get(6, 116, 6), Block::Air);
    g.press(0, Command::Attack);
    g.reload();
    g.wait(2);
    assert_eq!(g.world.get(8, 116, 7), Block::Air);
    assert!(
        !g.life
            .entities
            .iter()
            .any(|e| matches!(e.body, Body::Creature(Creature::Enderman)))
    );
    let gravel = placement::pick(Block::Gravel).unwrap();
    assert_eq!(
        g.life
            .entities
            .iter()
            .filter(|e| matches!(e.body,Body::Drop(s) if s==gravel))
            .count(),
        1
    );
}

#[test]
fn enderman_stare_requires_unmasked_sight() {
    for (masked, ticks, angry) in [(true, 5, false), (false, 4, false), (false, 5, true)] {
        let mut g = night_walker(Block::Air, 40);
        g.player.pitch = (0.93_f32 / 2.).atan();
        if masked {
            g.actor.gear.armor[0] = stack(4256, 1);
        }
        g.wait(3);
        g.reload();
        g.wait(ticks - 3);
        g.player.pitch = 0.;
        g.wait(20);
        assert_eq!(g.actor.vitals.health < 20, angry);
    }
}

#[test]
fn enderman_evades_a_snowball_but_retaliates_against_a_masked_attacker() {
    for (strike, miss) in [(false, true), (false, false), (true, false)] {
        let mut g = night_walker(Block::Air, 40);
        g.actor.gear.armor[0] = stack(4256, 1);
        if strike {
            g.press(0, Command::Attack);
        } else {
            if miss {
                g.player.yaw = std::f32::consts::FRAC_PI_2;
            }
            g.actor.pack.items.belt[0] = stack(332, 1);
            g.press(0, Command::Use);
            assert_eq!(g.actor.pack.items.belt[0], None);
        }
        g.reload();
        g.wait(3);
        let walker = g
            .life
            .entities
            .iter()
            .find(|e| matches!(e.body, Body::Creature(Creature::Enderman)))
            .unwrap();
        assert_eq!(walker.health < 40, strike);
        if !strike {
            assert_eq!((walker.at[0] - 8.5).hypot(walker.at[2] - 6.5) > 3., !miss);
        }
        g.wait(25);
        assert_eq!(g.actor.vitals.health < 20, strike);
    }
}

#[test]
fn enderman_growth_cannot_create_a_carried_block() {
    let mut g = night_walker(Block::Air, 1);
    g.life.entities[0].body = Body::Young(Creature::Enderman);
    let mut save = serde_json::to_value(&g.life).unwrap();
    save["entities"][0]["age"] = 23_999.into();
    for code in [19, 255] {
        save["entities"][0]["form"] =
            serde_json::to_value(Form::CarriedBlock { slot: code }).unwrap();
        assert!(
            serde_json::from_value::<Life>(save.clone()).is_err(),
            "{code}"
        );
    }
    save["entities"][0]["form"] = serde_json::to_value(Form::Natural).unwrap();
    g.life = serde_json::from_value(save).unwrap();
    g.wait(1);
    g.reload();
    assert!(matches!(
        g.life.entities[0].body,
        Body::Creature(Creature::Enderman)
    ));
    assert_eq!(g.life.entities[0].enderman_block(), None);
    g.press(0, Command::Attack);
    g.wait(1);
    let gravel = placement::pick(Block::Gravel).unwrap();
    assert!(
        !g.life
            .entities
            .iter()
            .any(|e| matches!(e.body,Body::Drop(s) if s==gravel))
    );
    assert!(
        !g.life
            .entities
            .iter()
            .any(|e| matches!(e.body, Body::Creature(Creature::Enderman)))
    );
}
