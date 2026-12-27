// Keep the golem in reach without pinning its position between steps.
fn copper_yard(stage: u8) -> Game {
    let mut g = Game::new(726);
    for (x, z) in [(7, 6), (9, 6), (8, 5), (8, 7)] {
        g.world.set(x, 116, z, Block::Stone);
    }
    g.player.pitch = -0.28;
    g.life
        .entity([8.5, 116., 6.5], Body::Creature(Creature::CopperGolem), 12);
    g.life.entities[0].form = Form::Copper {
        stage,
        carrying: false,
    };
    g.actor.pack.items.belt[0] = Some(Stack::one(603));
    g.actor.pack.items.belt[1] = Some(Stack::one(258));
    g
}

#[test]
fn copper_wax_and_axe_protect_one_stage_at_a_time() {
    for stage in 0..4 {
        let mut g = copper_yard(stage);
        g.press(0, Command::Use);
        assert_eq!(g.actor.pack.items.belt[0], None);
        g.reload();
        g.world.column(rustcraft_voxel::ChunkPos::at(8, 6));
        g.actor.pack.items.belt[0] = Some(Stack::one(603));
        g.life.time += 2_000_000;
        g.press(0, Command::Use);
        assert_eq!(g.actor.pack.items.belt[0], Some(Stack::one(603)));
        assert_eq!(g.life.entities[0].form.coat(), stage);
        g.press(1, Command::Use);
        assert_eq!(g.actor.pack.items.belt[1].unwrap().damage(), 1);
        assert_eq!(g.life.entities[0].form.coat(), stage);
        g.reload();
        g.world.column(rustcraft_voxel::ChunkPos::at(8, 6));
        g.press(1, Command::Use);
        assert_eq!(
            g.actor.pack.items.belt[1].unwrap().damage(),
            1 + u16::from(stage > 0)
        );
        assert_eq!(g.life.entities[0].form.coat(), stage.saturating_sub(1));
    }
}

#[test]
fn copper_clock_survives_partial_age_and_the_statue_returns_once() {
    let mut g = copper_yard(0);
    for (x, z) in [(7, 6), (9, 6), (8, 5), (8, 7)] {
        g.world.set(x, 117, z, Block::Stone);
    }
    g.wait(1);
    for stage in 1..=3 {
        g.life.time += 300_000;
        assert_eq!(g.life.entities[0].form.coat(), stage - 1);
        g.reload();
        g.world.column(rustcraft_voxel::ChunkPos::at(8, 6));
        g.wait(1);
        assert_eq!(g.life.entities[0].form.coat(), stage - 1);
        g.life.time += 252_000;
        g.wait(1);
        assert_eq!(g.life.entities[0].form.coat(), stage);
    }
    // On this seed the first winning draw is fifteen active ticks later.
    g.wait(14);
    assert_eq!(g.world.get(8, 116, 6), Block::Air);
    assert_eq!(g.life.entities[0].form.coat(), 3);
    g.reload();
    g.world.column(rustcraft_voxel::ChunkPos::at(8, 6));
    g.wait(1);
    assert_eq!(g.world.get(8, 116, 6).copper_statue().unwrap().finish, 3);
    assert!(g.life.entities.is_empty());
    g.reload();
    g.world.column(rustcraft_voxel::ChunkPos::at(8, 6));
    g.world.set(8, 116, 7, Block::Air);
    g.world.set(8, 117, 7, Block::Air);
    g.player.pitch = -0.5;
    for stage in (0..3).rev() {
        assert_eq!(g.press(1, Command::Use).changed, Some([8, 116, 6]));
        assert_eq!(
            g.world.get(8, 116, 6).copper_statue().unwrap().finish,
            stage
        );
        assert!(g.life.entities.is_empty());
    }
    g.reload();
    g.world.column(rustcraft_voxel::ChunkPos::at(8, 6));
    assert_eq!(g.press(1, Command::Use).changed, Some([8, 116, 6]));
    assert_eq!(g.world.get(8, 116, 6), Block::Air);
    g.press(1, Command::Use);
    assert_eq!(g.actor.pack.items.belt[1].unwrap().damage(), 4);
    assert_eq!(g.life.entities.len(), 1);
    assert!(matches!(
        g.life.entities[0].body,
        Body::Creature(Creature::CopperGolem)
    ));
    assert_eq!(g.life.entities[0].form.coat(), 0);
}

#[test]
fn copper_cast_seals_the_chest_and_leaves_the_golem_unwaxed() {
    for head in [86, 4256, 91] {
        let mut g = Game::new(726);
        g.world.set(8, 116, 6, Block::WaxedWeatheredCopper);
        g.actor.pack.items.belt[0] = Some(Stack::one(head));
        g.actor.pack.items.belt[1] = Some(Stack::one(258));
        g.player.pitch = -0.30;
        g.press(0, Command::Use);
        assert_eq!(g.actor.pack.items.belt[0], None);
        g.reload();
        let chest = g.world.get(8, 116, 6);
        if head == 86 {
            assert_eq!(chest, Block::WaxedWeatheredCopper);
            assert!(g.life.entities.is_empty());
            continue;
        }
        assert_eq!(chest.launch_id(), 241);
        assert_eq!(chest.chest_turn(), 2);
        assert_eq!(chest.patina(), Block::WaxedWeatheredCopper.patina());
        assert_eq!(g.life.entities.len(), 1);
        assert!(matches!(
            g.life.entities[0].body,
            Body::Creature(Creature::CopperGolem)
        ));
        assert_eq!(g.life.entities[0].form.coat(), 2);
        g.player.pitch = -0.06;
        g.press(1, Command::Use);
        assert_eq!(g.life.entities[0].form.coat(), 1);
        assert_eq!(g.world.get(8, 116, 6), chest);
        g.player.pitch = -0.62;
        g.press(1, Command::Use);
        assert_eq!(
            g.world.get(8, 116, 6).patina(),
            Block::WeatheredCopper.patina()
        );
        assert_eq!(g.actor.pack.items.belt[1].unwrap().damage(), 2);
    }
}

#[test]
fn copper_cast_pairs_only_matching_chests_and_keeps_their_contents() {
    for (neighbor, turn) in [
        (Block::WaxedExposedCopper, 2),
        (Block::ExposedCopper, 2),
        (Block::WaxedExposedCopper, 0),
    ] {
        let mut g = Game::new(726);
        let other = [9, 116, 6];
        let single = Block::CopperChest
            .with_patina(neighbor.patina().unwrap())
            .unwrap()
            .chest_pose(turn, 0);
        assert!(g.life.change(&mut g.world, other, single));
        g.player.feet[0] = 9.5;
        g.player.pitch = -0.64;
        g.actor.pack.items.belt[3] = stack(264, 5);
        g.press(0, Command::Use);
        assert_eq!(g.actor.station, Station::Chest(other));
        g.press(0, Command::MoveStack(Slot::Belt(3), Slot::Chest(3)));
        g.press(0, Command::Close);
        assert_eq!(g.actor.pack.items.belt[3], None);
        g.player.feet[0] = 8.5;
        g.player.pitch = -0.30;
        g.world.set(8, 116, 6, Block::WaxedOxidizedCopper);
        g.actor.pack.items.belt[0] = Some(Stack::one(91));
        g.press(0, Command::Use);
        g.reload();
        let made = g.world.get(8, 116, 6);
        assert_eq!(made.chest_turn(), 2);
        assert_eq!(g.life.entities[0].form.coat(), 3);
        assert_eq!(g.life.chest(other).unwrap()[3], stack(264, 5));
        g.player.feet[0] = 9.5;
        g.player.pitch = -0.64;
        g.press(0, Command::Use);
        assert_eq!(g.actor.station, Station::Chest(other));
        let slots = g.life.chest_view(other).unwrap();
        assert_eq!(slots.iter().flatten().count(), 1);
        if turn == 2 {
            assert_eq!(slots.len(), 54);
            assert_eq!(
                made.chest_partner([8, 116, 6]),
                Some((other, g.world.get(9, 116, 6)))
            );
            assert_eq!(made.patina(), neighbor.patina());
        } else {
            assert_eq!(slots.len(), 27);
            assert_eq!(g.world.get(9, 116, 6), single);
            assert_eq!(made.patina(), Block::WaxedOxidizedCopper.patina());
        }
        let slot = slots.iter().position(Option::is_some).unwrap() as u8;
        g.press(0, Command::MoveStack(Slot::Chest(slot), Slot::Belt(3)));
        g.press(0, Command::Close);
        assert_eq!(g.actor.pack.items.belt[3], stack(264, 5));
        assert_eq!(g.life.chest(other).unwrap()[3], None);
    }
}
