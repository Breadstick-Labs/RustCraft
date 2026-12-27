mod sniffer_family {
    use super::*;
    use Creature::Sniffer;
    use rustcraft_survival::orchard::{PITCHER_POD, TORCHFLOWER_SEEDS};
    use rustcraft_voxel::{Block::*, Generator};

    fn pen(g: &mut Game, ground: Block) {
        for x in 1..=15 {
            for z in 1..=15 {
                g.world.set(x, 199, z, ground);
                if matches!(x, 1 | 15) || matches!(z, 1 | 15) {
                    for y in 200..203 {
                        g.world.set(x, y, z, Stone);
                    }
                }
            }
        }
        g.player.relocate([8.5, 203., 15.5]);
    }

    fn drops(g: &Game) -> Vec<Stack> {
        g.life
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(s) => Some(s),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_brushed_egg_keeps_each_crack_deadline_and_hatches_once() {
        let mut g = Game::new(3905553);
        g.world = World::with_generator(3905553, Generator::Watersheds);
        let ruin = [-824, 55, 1765];
        assert_eq!(g.world.block_state(ruin), WarmRuinSand);
        g.player.relocate([-823.5, 56., 1765.5]);
        g.player.pitch = -1.55;
        g.actor.pack.items.belt[0] = Some(Stack::one(679));
        g.press(0, Command::Use);
        assert!(drops(&g).is_empty());
        for _ in 1..96 {
            g.press(0, Command::RepeatUse);
        }
        assert_eq!(g.world.block_state(ruin), Sand);
        assert_eq!(drops(&g), [Stack::one(4375)]);
        g.wait(10);
        assert_eq!(g.actor.pack.items.belt[1], Some(Stack::one(4375)));
        assert!(drops(&g).is_empty());

        pen(&mut g, MossBlock);
        g.player.relocate([8.5, 200., 10.5]);
        g.player.yaw = 0.;
        g.player.pitch = -0.68;
        g.press(1, Command::Use);
        assert_eq!(g.actor.pack.items.belt[1], None);
        g.player.relocate([8.5, 203., 15.5]);
        // Swapping the support before a tick may affect only the next stage.
        for (egg, base, floor) in [
            (SnifferEgg, 4000, Dirt),
            (SnifferEgg1, 8000, PaleMossBlock),
            (SnifferEgg2, 8000, MossBlock),
        ] {
            assert_eq!(g.world.get(8, 200, 8), egg);
            let saved = serde_json::to_value(&g.life).unwrap();
            let delay = saved["environment"]["incubation"][0][1]["remaining"]
                .as_u64()
                .unwrap();
            assert!((base..base + 300).contains(&delay));
            g.world.set(8, 199, 8, floor);
            g.wait(delay - 1);
            g.reload();
            assert_eq!(g.world.get(8, 200, 8), egg);
            assert!(g.life.entities.is_empty());
            g.wait(1);
        }
        assert_eq!(g.world.get(8, 200, 8), Air);
        let [child] = g.life.entities.as_slice() else {
            panic!("one snifflet expected")
        };
        let id = child.id;
        assert!(matches!(child.body, Body::Young(Sniffer)));

        // The full-age survival route runs in archaeology. Resume the final
        // two growth ticks here, including the juvenile's last active tick.
        let mut state = serde_json::to_value(&g.life).unwrap();
        state["entities"][0]["age"] = 47_998.into();
        g.life = serde_json::from_value(state).unwrap();
        g.reload();
        g.world.get(8, 200, 8);
        g.wait(1);
        assert!(matches!(g.life.entities[0].body, Body::Young(Sniffer)));
        g.wait(1);
        assert!(matches!(g.life.entities[0].body, Body::Creature(Sniffer)));
        assert_eq!(g.life.entities[0].id, id);
        g.wait(700);
        let [seed] = drops(&g)[..] else {
            panic!("expected just one seed")
        };
        assert!([Stack::one(PITCHER_POD), Stack::one(TORCHFLOWER_SEEDS)].contains(&seed));
    }

    #[test]
    fn exposed_soil_yields_a_single_seed_then_cools_down_across_reload() {
        let mut rewards = Vec::new();
        for seed in [1, 4] {
            let mut g = Game::new(seed);
            pen(&mut g, Mycelium);
            g.life.entity([8.5, 200., 8.5], Body::Creature(Sniffer), 14);
            g.wait(600);
            assert!(drops(&g).is_empty());
            pen(&mut g, Dirt);
            for _ in 0..1000 {
                g.wait(1);
                if !drops(&g).is_empty() {
                    break;
                }
            }
            let [item] = drops(&g)[..] else {
                panic!("one drop expected for {seed}")
            };
            rewards.push(item.id);
            assert_eq!(item, Stack::one(item.id));
            g.reload();
            g.world.get(8, 200, 8);
            let remaining = |g: &Game| {
                let saved = serde_json::to_value(&g.life).unwrap();
                saved["brains"]["1"]["digging"]["wait"].as_u64().unwrap()
            };
            assert_eq!(remaining(&g), 9600);
            g.wait(300);
            assert_eq!(remaining(&g), 9300);
            assert_eq!(drops(&g), [item]);
        }
        rewards.sort_unstable();
        assert_eq!(rewards, [PITCHER_POD, TORCHFLOWER_SEEDS]);
    }
}
