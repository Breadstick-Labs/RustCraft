#[test]
fn guardian_beam_crossing_and_cover() {
    use Creature::{ElderGuardian, Guardian};
    use rustcraft_survival::{Difficulty, life::MobSignal};

    for (kind, hp, duration, damage) in [(Guardian, 30, 90, 6), (ElderGuardian, 80, 70, 8)] {
        let mut g = Game::new(73);
        g.life.rules.difficulty = Difficulty::Normal;
        g.life.entity([8.5, 116., 5.5], Body::Creature(kind), hp);
        let id = g.life.entities[0].id;
        let seen = |g: &Game| {
            g.life
                .visible(g.player.feet)
                .into_iter()
                .find(|e| e.id == id)
                .unwrap()
        };

        // Exactly three blocks. Even an Elder needs a more distant
        // target before it can start a new beam.
        for t in 1..=duration {
            g.wait(1);
            assert!(seen(&g).beam_line().is_none(), "{kind:?} acquired at t={t}");
            assert_eq!(g.actor.vitals.health, 20);
        }
        g.player.feet[2] = 8.501;
        g.wait(9);
        assert!(seen(&g).beam_line().is_none());
        g.wait(1);
        assert_eq!(seen(&g).mob_signal(), MobSignal::Draw(0));
        g.wait(20);
        g.reload();
        g.player.feet[2] = 8.5;
        g.wait(1);
        assert_eq!(seen(&g).beam_line().is_some(), kind == ElderGuardian);
        g.wait(duration - 32);
        assert_eq!(g.actor.vitals.health, 20);
        g.wait(1);
        assert_eq!(
            seen(&g).mob_signal() == MobSignal::Strike(0),
            kind == ElderGuardian
        );
        let health = if kind == ElderGuardian {
            20 - damage
        } else {
            20
        };
        assert_eq!(g.actor.vitals.health, health);

        // A completed or interrupted beam never starts again this close.
        g.wait(duration);
        assert_eq!(g.actor.vitals.health, health);
        assert!(seen(&g).beam_line().is_none());
        g.player.feet[2] = 11.5;
        g.wait(duration - 1);
        assert!(seen(&g).beam_line().is_some());
        for y in 116..=118 {
            g.world.set(8, y, 8, Block::Glass);
        }
        g.reload();
        g.wait(1);
        assert!(seen(&g).beam_line().is_none());
        assert_eq!(g.actor.vitals.health, health);
        for y in 116..=118 {
            g.world.set(8, y, 8, Block::Air);
        }
        g.wait(duration - 1);
        assert_eq!(g.actor.vitals.health, health);
        g.wait(1);
        assert_eq!(seen(&g).mob_signal(), MobSignal::Strike(0));
        assert_eq!(g.actor.vitals.health, health - damage);
    }
}
