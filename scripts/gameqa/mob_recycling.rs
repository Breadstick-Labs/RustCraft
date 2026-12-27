#[test]
fn recycle_a_worn_spear_after_reload() {
    const SITE: [i32; 3] = [10, 116, 8];
    for (id, nugget) in [(535, 606), (536, 452), (537, 371)] {
        let mut g = Game::new(39);
        g.world.set(10, 116, 8, Block::Furnace);
        g.player.yaw = std::f32::consts::FRAC_PI_2;
        g.player.pitch = -0.5;
        let worn = Some(Stack {
            meta: 1,
            ..Stack::one(id)
        });
        g.actor.pack.items.belt[0] = worn;
        g.actor.pack.items.belt[1] = stack(263, 1);
        g.actor.pack.items.belt[2] = stack(538, 1);
        g.press(3, Command::Use);
        assert_eq!(g.actor.station, Station::Furnace(SITE));
        g.press(3, Command::MoveStack(Slot::Belt(2), Slot::SmeltInput));
        g.press(3, Command::QuickMove(Slot::Belt(1)));
        g.wait(3);
        let f = g.life.furnace_at(SITE).unwrap();
        assert_eq!(
            (f.input, f.fuel, f.cook_ticks),
            (stack(538, 1), stack(263, 1), 0)
        );
        g.press(3, Command::MoveStack(Slot::SmeltInput, Slot::Belt(2)));
        g.press(3, Command::QuickMove(Slot::Belt(0)));
        assert_eq!(g.life.furnace_at(SITE).unwrap().input, worn);
        g.inventory(&[None, None, stack(538, 1)]);
        g.press(3, Command::Close);
        g.wait(198);
        g.reload();
        let [x, y, z] = SITE;
        assert!(g.world.loaded_block(SITE).is_none());
        let heat = g.life.furnace_at(SITE).unwrap().burn_left;
        g.life.tick(&mut g.world, &[]);
        assert_eq!(g.life.furnace_at(SITE).unwrap().burn_left, heat);
        assert_eq!(g.world.get(x, y, z), Block::Furnace.furnace_state(true));
        let f = g.life.furnace_at(SITE).unwrap();
        assert_eq!((f.input, f.output, f.cook_ticks), (worn, None, 199));
        g.wait(1);
        let f = g.life.furnace_at(SITE).unwrap();
        assert_eq!((f.input, f.output), (None, stack(nugget, 1)));
        g.press(3, Command::Use);
        g.press(3, Command::QuickMove(Slot::SmeltResult));
        g.press(3, Command::QuickMove(Slot::SmeltResult));
        g.press(3, Command::Close);
        g.inventory(&[stack(nugget, 1), None, stack(538, 1)]);
    }
}
