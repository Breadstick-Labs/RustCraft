#[test]
fn tide_template_rolls_once_even_without_player_credit() {
    for (kind, time, expected) in [
        (Creature::ElderGuardian, 7, 1),
        (Creature::ElderGuardian, 2, 0),
        (Creature::Guardian, 7, 0),
    ] {
        let mut g = Game::new(51);
        g.life.time = time;
        g.life.entity([8.5, 116., 4.5], Body::Creature(kind), 1);
        g.life.entities[0].health = 0;
        g.wait(1);
        let count = |g: &Game, id| {
            g.life
                .entities
                .iter()
                .filter_map(|e| match e.body {
                    Body::Drop(s) if s.id == id => Some(u32::from(s.count)),
                    _ => None,
                })
                .sum::<u32>()
        };
        assert_eq!(count(&g, 729), expected);
        assert_eq!(count(&g, 4232), 0);
        g.reload();
        g.wait(4);
        assert_eq!(count(&g, 729), expected);
    }
}

#[test]
fn tide_smith_checks_material_and_cannot_reuse_a_quote() {
    use rustcraft_survival::stonecutting::Target;
    for id in [311, 726] {
        let mut g = Game::new(51);
        g.world.set(10, 116, 8, Block::SmithingTable);
        let armor = Stack {
            meta: 28,
            ..Stack::one(id)
        };
        g.actor.pack.items.belt[..4].copy_from_slice(&[
            stack(729, 2),
            Some(armor),
            stack(266, 2),
            stack(4, 1),
        ]);
        g.player.yaw = std::f32::consts::FRAC_PI_2;
        g.player.pitch = -0.5;
        g.press(4, Command::Use);
        for i in [0, 1, 3] {
            g.press(4, Command::QuickMove(Slot::Belt(i)));
        }
        assert!(g.actor.workshop().is_none());
        assert_eq!(g.actor.pack.items.belt[3], stack(4, 1));
        g.press(4, Command::QuickMove(Slot::Belt(2)));
        let quote = g.actor.workshop().unwrap();
        let target = Target::Slot(Slot::Belt(5));
        let mut forged = quote;
        forged.result = armor;
        g.press(4, forged.command(target));
        assert_eq!(g.actor.workshop(), Some(quote));
        assert_eq!(g.actor.pack.items.belt[5], None);
        g.press(4, quote.command(target));
        g.press(4, quote.command(Target::Slot(Slot::Belt(6))));
        assert_eq!(g.actor.pack.items.belt[6], None);
        assert_eq!(
            g.actor.pack.grid.slots[..3],
            [stack(729, 1), None, stack(266, 1)]
        );
        g.press(4, Command::QuickMove(Slot::Belt(5)));
        assert_eq!(g.actor.pack.grid.slots[1], Some(quote.result));
        assert!(g.actor.workshop().is_none());
        g.press(4, Command::Close);
        g.reload();
        let trimmed = g
            .actor
            .pack
            .items
            .belt
            .iter()
            .flatten()
            .find(|s| s.id == armor.id)
            .unwrap();
        assert_eq!(trimmed.trim().unwrap().name(), "Gold");
        assert_eq!(trimmed.damage(), armor.damage());
        assert_eq!(trimmed.spells(), armor.spells());
    }
}
