//! One survival run with drops on both sides of a save boundary.
use super::*;
use rustcraft_survival::progress::Goal;

#[test]
fn simultaneous_pickups_unlock_before_opening_the_pack_and_pay_once() {
    let mut g = Game::new(316);
    for id in [264, 667, 668, 669, 670, 671, 4224, 4225, 4228, 680] {
        g.life.drop_stack(g.player.feet, Stack::one(id));
    }
    let completed = [
        Goal::Diamonds,
        Goal::NetheriteHoe,
        Goal::NetheriteArmor,
        Goal::Froglights,
    ];
    g.wait(9);
    g.reload();
    for goal in completed {
        assert!(!g.actor.journal.has(goal), "before pickup {goal:?}");
    }
    assert_eq!(g.actor.journal.count(Goal::SalvageSherd), 0);
    assert_eq!((g.actor.gear.levels, g.actor.gear.progress), (0, 0));

    let mut expected = Explorer::default();
    expected.gear.gain(200);
    for _ in 0..3 {
        g.wait(1);
        let j = &g.actor.journal;
        for goal in completed {
            assert!(j.has(goal), "after pickup {goal:?}");
        }
        for goal in [Goal::Pack, Goal::Iron, Goal::Nether, Goal::SalvageSherd] {
            assert!(!j.has(goal), "unrelated event {goal:?}");
        }
        assert_eq!(j.count(Goal::SalvageSherd), 1);
        assert_eq!(
            (g.actor.gear.levels, g.actor.gear.progress),
            (expected.gear.levels, expected.gear.progress),
        );
        g.reload();
    }
    g.press(0, Command::Inventory);
    assert!(g.actor.journal.has(Goal::Pack));
    assert!(!g.actor.journal.has(Goal::Wood));
    g.press(0, Command::Close);
    g.reload();
    assert!(g.actor.journal.has(Goal::Pack));
}
