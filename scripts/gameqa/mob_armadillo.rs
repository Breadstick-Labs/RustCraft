use rustcraft_survival::life::form::Roll;
fn armadillo_enclosure(young: bool) -> Game {
    let mut g = Game::new(198);
    g.life.set_world_time(15000);
    for (x, z) in [(7, 6), (9, 6), (8, 5)] {
        for y in 116..=118 {
            g.world.set(x, y, z, Block::Stone);
        }
    }
    g.life.entity(
        [8.5, 116., 6.35],
        if young {
            Body::Young(Creature::Armadillo)
        } else {
            Body::Creature(Creature::Armadillo)
        },
        12,
    );
    g.actor.pack.items.belt[0] = stack(679, 1);
    g.actor.pack.items.belt[1] = stack(375, 1);
    g.actor.pack.items.belt[2] = stack(272, 1);
    g.player.pitch = if young { -0.61 } else { -0.56 };
    g
}

fn scutes(g: &Game) -> u16 {
    let on_floor = g
        .life
        .entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) if s.id == 702 && e.health != 0 => Some(u16::from(s.count)),
            _ => None,
        })
        .sum::<u16>();
    let items = &g.actor.pack.items;
    on_floor
        + items
            .belt
            .iter()
            .chain(&items.bag)
            .flatten()
            .filter(|s| s.id == 702)
            .map(|s| u16::from(s.count))
            .sum::<u16>()
}

#[test]
fn armadillo_brush_distinguishes_both_ages_before_and_after_a_scare() {
    for young in [false, true] {
        let mut g = armadillo_enclosure(young);
        for n in 1..=4 {
            if n == 2 {
                g.press(3, Command::Attack);
                assert_eq!(g.life.entities[0].health, 11);
                assert_eq!(g.life.entities[0].form.armor().roll, Roll::Closing);
                g.wait(13);
                g.press(1, Command::Use);
                assert_eq!(g.actor.pack.items.belt[1], stack(375, 1));
            }
            g.press(0, Command::Use);
            resume_watch(&mut g);
            let expected = if young { 0 } else { n };
            assert_eq!(scutes(&g), expected, "{young} {n}");
            let wear = 16 * expected;
            assert_eq!(
                g.actor.pack.items.belt[0].map(|s| s.damage()),
                (wear < 64).then_some(wear)
            );
            assert_eq!(g.life.entities[0].form.armor().brushed, !young);
            assert_eq!(
                g.life.entities[0].form.armor().roll,
                if n == 1 { Roll::Open } else { Roll::Closed }
            );
        }
    }
}

#[test]
fn armadillo_defense_reduces_the_second_swing_then_opens_after_quiet() {
    for young in [false, true] {
        let mut g = armadillo_enclosure(young);
        g.press(3, Command::Attack);
        g.player.slot = 2;
        g.wait(24);
        resume_watch(&mut g);
        assert_eq!(g.life.entities[0].form.armor().roll, Roll::Closed);
        // Rejoining starts a fresh weapon cooldown even when saved ready.
        g.wait(15);
        g.press(2, Command::Attack);
        assert_eq!(g.life.entities[0].health, 9);
        assert!(g.life.entities[0].form.armor().deflected);
        g.player.feet = [8.5, 116., 15.5];
        for (span, posture) in [
            (49, Roll::Closed),
            (1, Roll::Opening),
            (29, Roll::Opening),
            (1, Roll::Open),
        ] {
            g.wait(span);
            resume_watch(&mut g);
            assert_eq!(
                g.life.entities[0].form.armor().roll,
                posture,
                "{young} {span}"
            );
            assert_eq!(g.life.entities[0].health, 9);
        }
    }
}
