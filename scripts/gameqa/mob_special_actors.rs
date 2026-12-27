// Neither actor can be acquired from a Survival spawn or a spawn egg.
// Exercise existing actors directly, including a reload during the first spell.
#[test]
fn special_actors_keep_giant_idle_and_illusioner_spells_personal() {
    use Creature::{Giant, Illusioner};
    use rustcraft_survival::Difficulty;
    assert!(!rustcraft_survival::eggs::all().any(|egg| matches!(egg.kind, Giant | Illusioner)));

    let mut g = Game::new(1034);
    g.life.rules.difficulty = Difficulty::Hard;
    let pos = [8.5, 116., 5.5];
    g.life.entity(pos, Body::Creature(Giant), 100);
    g.wait(25);
    g.reload();
    g.wait(75);
    let giant = &g.life.entities[0];
    assert!(matches!(giant.body, Body::Creature(Giant)));
    assert_eq!(giant.health, 100);
    assert_eq!(giant.at, pos);
    assert_eq!(g.actor.vitals.health, 20);

    for (difficulty, shot) in [(Difficulty::Hard, 61), (Difficulty::Normal, 41)] {
        let mut g = Game::new(1115);
        g.life.rules.difficulty = difficulty;
        g.life
            .entity([8.5, 116., 2.5], Body::Creature(Illusioner), 32);
        let arrow = |g: &Game| {
            g.life
                .entities
                .iter()
                .any(|e| matches!(e.body, Body::Missile { arrow: true, .. }))
        };
        g.wait(18);
        g.reload();
        g.wait(shot - 19);
        assert!(!arrow(&g));
        assert_eq!(
            g.life.blindness(g.actor.owner) > 0,
            difficulty == Difficulty::Hard
        );
        assert_eq!(g.life.blindness(53), 0);
        g.reload();
        g.wait(1);
        assert!(arrow(&g));
    }
}
