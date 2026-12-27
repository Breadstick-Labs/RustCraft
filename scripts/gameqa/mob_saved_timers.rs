#[test]
fn sulfur_cube_reload_rejects_impossible_fuses_and_pickup_delays() {
    for (field, max) in [("primer", 120), ("pickup_delay", 100)] {
        let (mut g, id) = sulfur_pen(false);
        let slots = if field == "primer" {
            [stack(46, 1), stack(259, 1)]
        } else {
            [stack(5, 1), stack(359, 1)]
        };
        g.actor.pack.items.belt[..2].copy_from_slice(&slots);
        g.press(0, Command::Use);
        g.press(1, Command::Use);
        g.reload();
        let mut save = serde_json::to_value(&g.life).unwrap();
        let key = id.to_string();
        assert_eq!(save["families"][field][&key], max);
        for left in [1, max - 1, max, 0, max + 1, 255] {
            save["families"][field][&key] = serde_json::json!(left);
            let loaded = serde_json::from_value::<Life>(save.clone());
            assert_eq!(loaded.is_ok(), (1..=max).contains(&left), "{field} {left}");
            if let Ok(l) = loaded {
                assert_eq!(
                    serde_json::to_value(l).unwrap()["families"][field][&key],
                    left
                );
            }
        }
        save["families"].as_object_mut().unwrap().remove(field);
        assert!(serde_json::from_value::<Life>(save).is_ok());
    }
}

#[test]
fn silverfish_restore_bounds_an_alarm_without_postponing_an_earlier_hit() {
    for delay in [1, 19, 20, 21, 4096, u64::MAX - 1] {
        let mut g = Game::new(113);
        let home = [10, 115, 6];
        g.world.set(home[0], home[1], home[2], Block::InfestedStone);
        g.life
            .entity([8.5, 116., 6.5], Body::Creature(Creature::Silverfish), 8);
        let id = g.life.entities[0].id.to_string();
        g.player.pitch = -0.68;
        g.press(0, Command::Attack);
        let mut save = serde_json::to_value(&g.life).unwrap();
        assert_eq!(save["brains"][&id]["wake_at"], g.life.time + 20);
        save["brains"][&id]["wake_at"] = serde_json::json!(g.life.time + delay);
        g.life = serde_json::from_value(save).unwrap();
        g.reload();
        // Load the home block before the first turn to measure only active AI ticks.
        assert_eq!(g.world.get(home[0], home[1], home[2]), Block::InfestedStone);
        g.wait(delay.min(20) - 1);
        assert_eq!(
            g.world.loaded_block(home),
            Some(Block::InfestedStone),
            "{delay}"
        );
        g.wait(1);
        assert_eq!(g.world.loaded_block(home), Some(Block::Air), "{delay}");
    }
}
