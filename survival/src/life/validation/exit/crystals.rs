use super::*;
use crate::progress::Goal;

fn healing() -> (Life, World, Point) {
    let mut w = World::with_generator(1, Generator::End);
    let crystal = Dragon::crystal_positions(1)[0];
    let mut dragon = Dragon::new(1);
    dragon.position = crystal;
    for _ in 0..10 {
        dragon.tick(&mut w, &[[0., 65., 0.]]);
    }
    assert_eq!(dragon.beam(1), Some(crystal));
    dragon.health = 10;
    let mut life = Life::default();
    life.encounter.dragon = Some(dragon);
    let [x, y, z] = cell(crystal);
    for dx in -4..=5 {
        for dy in 0..=2 {
            w.set(x + dx, y + dy, z, Air);
        }
    }
    (life, w, crystal)
}

#[test]
fn only_lethal_healing_crystal_recoil_can_credit_a_bystander() {
    for (difficulty, shooter, expected) in [
        (Difficulty::Normal, None, Some(23)),
        (Difficulty::Peaceful, None, None),
        (Difficulty::Normal, Some(37), Some(37)),
        (Difficulty::Peaceful, Some(37), Some(37)),
        (Difficulty::Normal, Some(8), Some(23)),
        (Difficulty::Peaceful, Some(8), None),
    ] {
        let (mut life, mut w, crystal) = healing();
        life.rules.difficulty = difficulty;
        let [x, y, z] = crystal.map(f32::floor);
        // 37 is closer to the crystal's center. 23 is closer to its block.
        // The other two players are ineligible even though they are nearer.
        let mut players = [(37, 4.2), (13, 2.), (17, -2.), (23, -4.)].map(|(owner, dx)| {
            let mut a = Explorer {
                owner,
                ..Default::default()
            };
            if owner == 13 {
                a.mode = Mode::Creative;
            }
            if owner == 17 {
                a.vitals.health = 0;
            }
            let mut p = Player::new(1);
            p.relocate([x + dx, y, z]);
            (a, p)
        });
        life.launch_projectile(crystal, [0.5, 0., 0.], 262, shooter);
        // Player 8 left after shooting, before impact.
        life.set_combat_roster(players.iter().map(|(a, _)| a.owner));
        life.tick_players(&mut w, players.iter().map(|(a, p)| (a, p)));
        assert_eq!(life.encounter.dragon.as_ref().unwrap().health, 0);
        for (a, _) in &mut players {
            life.deliver_progress(a);
            assert_eq!(a.journal.has(Goal::DragonKill), expected == Some(a.owner));
            assert_eq!(a.journal.has(Goal::Enemy), expected == Some(a.owner));
            assert!(!a.journal.has(Goal::ShootArrow));
        }
        let mut life: Life = reload(&life);
        life.tick_players(&mut w, players.iter().map(|(a, p)| (a, p)));
        assert_eq!(life.blasts().len(), 1);
        assert_eq!(life.blasts()[0].player, shooter.filter(|&id| id != 8));
        assert!(life.encounter.crystal_owners.is_empty());
    }
}

#[test]
fn an_unowned_arrow_that_kills_the_dragon_directly_has_no_winner() {
    let (mut life, mut w, _) = healing();
    let dragon = life.encounter.dragon.as_mut().unwrap();
    dragon.health = 1;
    dragon.position = [0., 110., 0.];
    let head = dragon.head();
    let mut visitor = Explorer {
        owner: 45,
        ..Default::default()
    };
    let mut p = Player::new(1);
    p.relocate([0., 110., 6.]);
    life.launch_projectile(head, [1., 0., 0.], 262, None);
    life.tick_players(&mut w, [(&visitor, &p)]);
    assert_eq!(life.encounter.dragon.as_ref().unwrap().health, 0);
    life.deliver_progress(&mut visitor);
    assert!(!visitor.journal.has(Goal::DragonKill));
    assert!(!visitor.journal.has(Goal::Adventure));
}

#[test]
fn a_crystal_blast_kill_keeps_its_own_breaker_without_awarding_a_dragon_kill() {
    for source in [Some(0), None] {
        let (mut life, mut w, crystal) = healing();
        life.encounter.dragon.as_mut().unwrap().health = 100;
        let mut actor = Explorer::default();
        life.launch_projectile(crystal, [0.5, 0., 0.], 262, source);
        let mut player = Player::new(1);
        player.relocate([crystal[0] - 4., crystal[1], crystal[2]]);
        life.tick_players(&mut w, [(&actor, &player)]);
        assert_eq!(life.encounter.dragon.as_ref().unwrap().health, 90);
        life.deliver_progress(&mut actor);
        assert!(!actor.journal.has(Goal::Adventure));
        let mut life: Life = reload(&life);
        actor.owner = 68;
        life.assign_solo_owner(actor.owner);
        life.entity(crystal, Body::Creature(Creature::Zombie), 1);
        life.tick_players(&mut w, [(&actor, &player)]);
        assert_eq!(life.blasts().len(), 1);
        assert_eq!(life.blasts()[0].player, source.map(|_| actor.owner));
        life.deliver_progress(&mut actor);
        assert_eq!(actor.journal.has(Goal::Enemy), source.is_some());
        assert!(!actor.journal.has(Goal::ShootArrow));
        assert!(!actor.journal.has(Goal::DragonKill));
    }
}
