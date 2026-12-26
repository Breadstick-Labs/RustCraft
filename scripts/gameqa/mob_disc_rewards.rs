mod disc_rewards {
    use super::*;
    use Creature::*;

    fn records(g: &Game) -> Vec<Stack> {
        g.life
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(s) if (2256..=2269).contains(&s.id) => Some(s),
                _ => None,
            })
            .collect()
    }

    fn collect_once(g: &mut Game, id: u16) {
        g.player.feet = g
            .life
            .entities
            .iter()
            .find(|e| matches!(e.body, Body::Drop(s) if s.id == id))
            .unwrap()
            .at;
        g.wait(20);
        g.reload();
        assert!(records(g).is_empty());
        let items = &g.actor.pack.items;
        assert_eq!(
            items
                .belt
                .iter()
                .chain(&items.bag)
                .flatten()
                .filter(|s| s.id == id)
                .copied()
                .collect::<Vec<_>>(),
            [Stack::one(id)]
        );
    }

    #[test]
    fn a_returned_fireball_needs_a_direct_kill() {
        for (yaw, blocked) in [(1., false), (0., true), (0., false)] {
            let mut g = fireball_lane(Ghast);
            g.wait(34);
            g.reload();
            g.player.yaw = yaw;
            g.press(0, Command::Attack);
            if blocked {
                g.world.set(8, 117, 1, Block::Stone);
            }
            g.reload();
            g.wait(15);
            let hit = yaw == 0. && !blocked;
            assert_eq!(g.actor.journal.kills, u32::from(hit));
            g.reload();
            assert_eq!(
                records(&g).as_slice(),
                hit.then(|| Stack::one(2268)).as_slice()
            );
            if hit {
                collect_once(&mut g, 2268);
            }
        }
    }

    #[test]
    fn only_the_zombie_riding_a_chicken_earns_a_record() {
        for (mount, kind) in [(ZombieHorse, Zombie), (Chicken, Husk), (Chicken, Zombie)] {
            let mut g = mounted_loot::pair(mount, kind, true);
            g.reload();
            g.player.pitch = if mount == Chicken { -0.27 } else { 0.21 };
            g.press(0, Command::Attack);
            assert_eq!(g.actor.journal.kills, 1);
            g.reload();
            assert!(g.life.entities.iter().any(|e| e.id == 1));
            let earns = mount == Chicken && kind == Zombie;
            assert_eq!(
                records(&g).as_slice(),
                earns.then(|| Stack::one(2269)).as_slice()
            );
            if earns {
                collect_once(&mut g, 2269);
            }
        }
    }

    #[test]
    fn killing_the_chicken_first_releases_the_rider_without_a_record() {
        let mut g = mounted_loot::pair(Chicken, Zombie, true);
        g.player.pitch = -0.61;
        g.press(0, Command::Attack);
        g.reload();
        assert!(g.life.jockeys().is_empty());
        assert_eq!(g.actor.journal.kills, 1);
        g.wait(3);
        let at = g.life.entities.iter().find(|e| e.id == 2).unwrap().at;
        g.player.feet = [at[0], at[1], at[2] + 2.];
        g.player.pitch = -0.48;
        g.press(0, Command::Attack);
        g.reload();
        assert_eq!(g.actor.journal.kills, 2);
        assert!(records(&g).is_empty());
    }

    #[test]
    fn rare_records_play_and_eject_once_after_reopening() {
        for id in [2268, 2269] {
            let mut g = Game::new(7);
            let box_at = [8, 117, 6];
            g.world.set(8, 117, 6, Block::Jukebox);
            g.player.pitch = -0.06;
            g.actor.pack.items.belt[0] = stack(id, 1);
            g.press(0, Command::Use);
            assert!(g.actor.pack.items.belt[0].is_none());
            g.reload();
            assert_eq!(g.life.furnishings.records[&box_at].disc, id);
            g.world.column(rustcraft_voxel::ChunkPos::at(8, 6));
            g.wait(if id == 2268 { 5 } else { 6 });
            assert!(g.life.notes.iter().any(|n| n.at == box_at));
            g.press(0, Command::Use);
            assert!(!g.life.furnishings.records.contains_key(&box_at));
            g.reload();
            assert_eq!(records(&g), [Stack::one(id)]);
        }
    }
}
