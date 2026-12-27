fn fox_run(seed: u64, white: bool, young: bool, snow: Block) -> Game {
    let mut g = Game::new(seed);
    g.player.feet = [8.5, 116., 13.5];
    g.player.sneaking = true;
    for x in -3..=21 {
        for z in 0..=15 {
            g.world.set(x, 115, z, Block::Stone);
            g.world.set(x, 116, z, snow);
            for y in 117..=122 {
                g.world.set(x, y, z, Block::Air);
            }
        }
    }
    let y = if snow == Block::SnowLayer {
        116.0625
    } else {
        116.
    };
    let body = if young {
        Body::Young(Creature::Fox)
    } else {
        Body::Creature(Creature::Fox)
    };
    g.life.entity([8.5, y, 6.5], body, 10);
    g.life.entities[0].fleece = u8::from(white);
    g.life
        .entity([16.5, y, 6.5], Body::Creature(Creature::Chicken), 4);
    g
}

// The held sneak key is an input. Restore the two columns in view
// and press it again before the first tick in the reopened world.
fn resume_watch(g: &mut Game) {
    g.reload();
    for x in 0..=1 {
        g.world.column(rustcraft_voxel::ChunkPos { x, z: 0 });
    }
    g.player.sneaking = true;
}

#[test]
fn foxes_choose_their_prey() {
    use rustcraft_survival::life::MobSignal;
    for white in [false, true] {
        for kit in [false, true] {
            for screened in [false, true] {
                let mut g = fox_run(1, white, kit, Block::Air);
                g.world.set(0, 116, 6, Block::Water);
                g.life
                    .entity([0.5, 116., 6.5], Body::Creature(Creature::Cod), 3);
                if screened {
                    for z in 0..=15 {
                        g.world
                            .set(if white { 4 } else { 12 }, 116, z, Block::Fence);
                    }
                }
                let wants_fish = white != screened;
                g.wait(1);
                assert_eq!(
                    g.life.visible(g.player.feet)[0].mob_signal(),
                    MobSignal::Follow
                );
                assert_eq!(g.life.entities[0].at[0] < 8.5, wants_fish);
                g.wait(19);
                resume_watch(&mut g);
                g.wait(if wants_fish { 20 } else { 40 });
                let fox = &g.life.visible(g.player.feet)[0];
                assert!(matches!(fox.mob_signal(), MobSignal::Strike(_)));
                let chicken = &g.life.entities[1];
                let cod = &g.life.entities[2];
                assert_eq!(
                    (chicken.health, cod.health),
                    if wants_fish { (4, 1) } else { (2, 3) }
                );
            }
        }
    }
    // A standing stranger takes priority over the hunt.
    let mut g = fox_run(1, false, false, Block::Air);
    g.player.sneaking = false;
    g.wait(1);
    assert_eq!(
        g.life.visible(g.player.feet)[0].mob_signal(),
        MobSignal::Flee
    );
}

#[test]
fn fox_pounce_misses_the_moving_target() {
    use rustcraft_survival::life::MobSignal;
    for layer in [false, true] {
        let mut g = fox_run(
            2,
            false,
            false,
            if layer { Block::SnowLayer } else { Block::Air },
        );
        g.wait(20);
        assert!(matches!(
            g.life.visible(g.player.feet)[0].mob_signal(),
            MobSignal::Draw(0..=6)
        ));
        resume_watch(&mut g);
        g.wait(25);
        let fox = &g.life.visible(g.player.feet)[0];
        assert!(matches!(fox.mob_signal(), MobSignal::Draw(7..=19)));
        assert!(fox.at[1] > 120.);
        let hen = g.life.entities[1].at;
        resume_watch(&mut g);
        g.wait(11);
        assert!(g.life.entities[1].at[0] < hen[0]);
        assert_eq!(g.life.entities[1].health, 4);
        let landed = g.life.entities[0].at;
        assert!(landed[1] < 116.1);
        for tick in 0..42 {
            let fox = &g.life.visible(g.player.feet)[0];
            assert_eq!(
                fox.mob_signal() == MobSignal::Draw(20),
                layer,
                "tick {tick}"
            );
            if layer {
                assert_eq!(fox.at, landed);
                assert_eq!(g.life.entities[1].health, 4);
            }
            if tick == 11 {
                resume_watch(&mut g);
            }
            g.wait(1);
        }
        assert_ne!(g.life.entities[0].at, landed);
        if layer {
            assert_eq!(
                g.life.visible(g.player.feet)[0].mob_signal(),
                MobSignal::Follow
            );
        }
    }
}
