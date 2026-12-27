#[test]
fn mule_crosses_keep_one_unclaimed_foal_after_a_restart() {
    use Creature::{Donkey, Horse, Mule};
    for (left, right, child) in [
        (Horse, Donkey, Some(Mule)),
        (Donkey, Horse, Some(Mule)),
        (Donkey, Donkey, Some(Donkey)),
        (Mule, Donkey, None),
        (Donkey, Mule, None),
    ] {
        let mut g = Game::new(63);
        for (kind, x) in [(left, 7.75), (right, 9.25)] {
            g.life.entity([x, 116., 6.5], Body::Creature(kind), 15);
        }
        // Train both adults first so each gets one courtship meal on the same clock.
        g.actor.pack.items.belt[0] = stack(322, 22);
        let approach = |g: &mut Game, id| {
            let [x, y, z] = g.life.entities.iter().find(|e| e.id == id).unwrap().at;
            g.player.feet = [x, y, z + 2.];
            face_mount(g, id, 1.);
        };
        for id in [1, 2] {
            for _ in 0..10 {
                approach(&mut g, id);
                g.press(0, Command::Use);
            }
            approach(&mut g, id);
            mount_step(&mut g, 1, Some(Command::Use));
            assert!(g.actor.mount.is_some());
            for _ in 0..600 {
                mount_step(&mut g, 1, None);
                if g.life
                    .horse_view(g.player.feet, &g.life.visible(g.player.feet), &g.actor, [])
                    .animal(id)
                    .unwrap()
                    .tame
                {
                    break;
                }
            }
            mount_step(&mut g, 1, Some(Command::Dismount));
            assert!(g.actor.mount.is_none());
        }
        g.inventory(&[stack(322, 2)]);
        for id in [1, 2] {
            approach(&mut g, id);
            g.press(0, Command::Use);
        }
        g.inventory(&[]);
        g.wait(25);
        g.reload();
        assert!(
            !g.life
                .entities
                .iter()
                .any(|e| matches!(e.body, Body::Young(_)))
        );
        g.wait(35);
        g.reload();
        g.wait(25);
        let calves = g
            .life
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Young(k) => Some((k, e)),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(
            calves.len(),
            usize::from(child.is_some()),
            "{left:?} + {right:?}"
        );
        let visible = g.life.visible(g.player.feet);
        let view = g.life.horse_view(g.player.feet, &visible, &g.actor, []);
        assert!(g.life.valid_horses() && view.valid(&visible, &g.actor, 0));
        for id in [1, 2] {
            assert!(view.animal(id).unwrap().tame);
        }
        if let Some(expected) = child {
            let (kind, young) = calves[0];
            assert_eq!(kind, expected);
            let foal = view.animal(young.id).unwrap();
            assert!(!foal.tame);
            assert_eq!(foal.tack, Default::default());
            assert_eq!(foal.cargo_slots, 0);
            assert!((15..=30).contains(&foal.max_health));
            assert_eq!(foal.max_health, young.health);
        }
    }
}

#[test]
fn evoker_reward_only_rescues_its_holder_once_after_reload() {
    use Creature::{Evoker, Pillager};
    const TOTEM: u16 = 705;
    for (kind, held) in [(Evoker, true), (Evoker, false), (Pillager, false)] {
        let mut g = Game::new(37);
        g.actor.vitals.health = 1;
        for (x, z) in [(7, 11), (9, 11), (8, 10), (8, 12)] {
            g.world.set(x, 116, z, Block::Stone);
        }
        g.world.set(8, 116, 11, Block::Lava);
        g.life.entity([8.5, 116., 6.5], Body::Creature(kind), 1);
        g.press(0, Command::Attack);
        assert_eq!(g.actor.journal.kills, 1);
        let drops = |g: &Game| {
            g.life
                .entities
                .iter()
                .filter_map(|e| match e.body {
                    Body::Drop(s) if s.id == TOTEM => Some(s),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let earned = kind == Evoker;
        let reward: Vec<_> = earned.then(|| Stack::one(TOTEM)).into_iter().collect();
        assert_eq!(drops(&g), reward);
        g.reload();
        assert_eq!(drops(&g), reward);
        g.player.feet = [8.5, 116., 6.5];
        g.wait(20);
        assert!(drops(&g).is_empty());
        let items = &g.actor.pack.items;
        let slots = items
            .belt
            .iter()
            .enumerate()
            .filter_map(|(i, s)| (*s == stack(TOTEM, 1)).then_some(i))
            .collect::<Vec<_>>();
        assert_eq!(slots.len(), usize::from(earned));
        assert!(!items.bag.iter().flatten().any(|s| s.id == TOTEM));
        assert_eq!(g.actor.vitals.health, 1);
        g.reload();
        g.player.slot = if held {
            slots[0]
        } else {
            g.actor
                .pack
                .items
                .belt
                .iter()
                .position(Option::is_none)
                .unwrap()
        };
        assert_eq!(
            g.actor.pack.items.belt[g.player.slot],
            held.then(|| Stack::one(TOTEM))
        );
        g.player.feet = [8.5, 116., 11.5];
        g.wait(1);
        if !held {
            assert_eq!(g.actor.vitals.health, 0);
            assert!(!g.actor.journal.used.contains_key(&TOTEM));
            continue;
        }
        assert!(g.actor.vitals.health > 0);
        assert_eq!(g.actor.gear.absorption(), 8);
        assert_eq!(g.actor.journal.used[&TOTEM], 1);
        assert!(g.actor.pack.items.belt[slots[0]].is_none());
        g.reload();
        g.wait(20);
        assert!(g.actor.vitals.health > 0);
        assert_eq!(g.actor.journal.used[&TOTEM], 1);
        assert!(
            g.actor
                .pack
                .items
                .belt
                .iter()
                .chain(&g.actor.pack.items.bag)
                .flatten()
                .all(|s| s.id != TOTEM)
        );
        assert!(drops(&g).is_empty());
    }
}
