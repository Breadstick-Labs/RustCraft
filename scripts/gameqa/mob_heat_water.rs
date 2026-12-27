#[test]
fn contact_heat_quenches_a_burning_pig_after_a_saved_bucket_pour() {
    for pour in [false, true] {
        let mut g = Game::new(37);
        for (x, z) in [(7, 5), (9, 5), (8, 4), (8, 6)] {
            g.world.set(x, 116, z, Block::Stone);
            g.world.set(x, 117, z, Block::Stone);
        }
        g.world.set(8, 115, 5, Block::Netherrack);
        g.world.set(8, 116, 5, Block::Fire);
        g.life
            .entity([8.5, 116., 5.5], Body::Creature(Creature::Pig), 10);
        let id = g.life.entities[0].id;
        let health = |g: &Game| g.life.entities.iter().find(|e| e.id == id).unwrap().health;
        let burning = |g: &Game| {
            serde_json::to_value(&g.life).unwrap()["burning"][id.to_string()].is_number()
        };
        g.wait(1);
        assert_eq!(health(&g), 9);
        assert!(burning(&g));
        g.world.set(8, 116, 5, Block::Air);
        // Aim down at the pen floor. Both runs start the next tick in air.
        g.player.feet = [8.5, 118., 5.5];
        g.player.pitch = -std::f32::consts::FRAC_PI_2;
        g.actor.pack.items.belt[0] = stack(326, 1);
        g.press(usize::from(!pour), Command::Use);
        assert_eq!(
            g.actor.pack.items.belt[0],
            stack(if pour { 325 } else { 326 }, 1)
        );
        g.reload();
        assert_eq!(
            g.world.get(8, 116, 5),
            if pour { Block::Water } else { Block::Air }
        );
        assert!(burning(&g));
        g.wait(1);
        assert_eq!(burning(&g), !pour);
        assert_eq!(health(&g), 9);
        g.reload();
        g.world.get(8, 116, 5);
        g.wait(17);
        assert_eq!(health(&g), if pour { 9 } else { 8 });
        assert_eq!(burning(&g), !pour);
    }
}
