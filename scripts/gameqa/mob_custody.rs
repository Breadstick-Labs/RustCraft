#[test]
fn undead_audit_filled_box_survives_one_carrier_and_rejects_a_duplicate() {
    use rustcraft_survival::travel::Dimension;
    for (seed, takes) in [(1, false), (2, true)] {
        let mut g = winter_zombie(seed);
        g.life.entities[0].health = 1;
        let id = g.life.entities[0].id;
        let box_at = [10, 116, 8];
        assert!(g.life.change(&mut g.world, box_at, Block::ShulkerBox));
        snow_pen(&mut g);
        g.actor.pack.items.belt[0] = stack(264, 3);
        g.actor.pack.items.belt[1] = stack(278, 1);
        g.actor.pack.items.belt[2] = stack(276, 1);
        g.player.yaw = std::f32::consts::FRAC_PI_2;
        g.player.pitch = -0.5;
        g.press(3, Command::Use);
        assert_eq!(g.actor.station, Station::Chest(box_at));
        g.press(3, Command::MoveStack(Slot::Belt(0), Slot::Chest(26)));
        g.press(3, Command::Close);
        assert_eq!(g.actor.pack.items.belt[0], None);
        winter_checkpoint(&mut g);
        for _ in 0..30 {
            if g.press(1, Command::Attack).changed == Some(box_at) {
                break;
            }
        }
        assert_eq!(g.world.get(10, 116, 8), Block::Air);
        g.player.feet = [10.5, 116., 8.5];
        g.wait(14);
        winter_checkpoint(&mut g);
        let ticket = g.actor.pack.items.belt[0].unwrap();
        assert!(ticket.is_shulker_box() && ticket.meta != 0);
        g.player.feet = [8.5, 116., 7.7];
        g.player.yaw = 0.;
        g.player.pitch = 0.;
        g.press(0, Command::Toss);
        g.player.feet[2] = 8.2;
        g.wait(49);
        winter_checkpoint(&mut g);
        assert_eq!(saved_equipment(&g, id, 0), takes.then_some(ticket));
        let count = |g: &Game| {
            g.life
                .entities
                .iter()
                .filter(|e| matches!(e.body,Body::Drop(item) if item==ticket))
                .count()
        };
        assert_eq!(count(&g), usize::from(!takes));
        let mut duplicate = g.actor.clone();
        duplicate.pack.items.belt[0] = Some(ticket);
        assert!(
            Life::check_custody(
                [(Dimension::Overworld, &g.life)].into_iter(),
                [&duplicate].into_iter()
            )
            .is_err()
        );
        g.player.pitch = -0.1;
        g.player.slot = 2;
        g.wait(13); // A just-switched sword no longer takes a whole point.
        g.press(2, Command::Attack);
        g.wait(2);
        winter_checkpoint(&mut g);
        assert!(!g.life.entities.iter().any(|e| e.id == id));
        assert_eq!(count(&g), 1);
        g.player.feet = [8.5, 116., 5.5];
        g.wait(16);
        winter_checkpoint(&mut g);
        assert_eq!(count(&g), 0);
        let slot = g
            .actor
            .pack
            .items
            .belt
            .iter()
            .position(|s| *s == Some(ticket))
            .unwrap();
        g.player.feet = [8.5, 116., 8.5];
        g.player.yaw = std::f32::consts::FRAC_PI_2;
        g.player.pitch = -0.68;
        assert_eq!(g.press(slot, Command::Use).changed, Some(box_at));
        winter_checkpoint(&mut g);
        g.player.pitch = -0.5;
        g.press(3, Command::Use);
        assert_eq!(g.actor.station, Station::Chest(box_at));
        g.press(
            3,
            Command::MoveStack(Slot::Chest(26), Slot::Belt(slot as u8)),
        );
        g.press(3, Command::Close);
        winter_checkpoint(&mut g);
        assert_eq!(g.actor.pack.items.belt[slot], stack(264, 3));
    }
}
