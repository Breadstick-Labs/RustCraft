#[test]
fn covered_campfire_controls_the_honey_alarm() {
    for fire in [Block::Campfire, Block::SoulCampfire] {
        for (cover, next, lit, alarm) in [
            (Block::Air, Block::Air, true, false),
            (Block::Stone, Block::Air, true, false),
            (Block::Stone, Block::Stone, true, true),
            (Block::Air, Block::Stone, true, true),
            (Block::Stone, Block::Air, false, true),
        ] {
            for tool in [374, 359] {
                let mut g = Game::new(57);
                g.life.set_world_time(18000);
                g.life
                    .entity([7.5, 119.2, 6.5], Body::Creature(Creature::Bee), 10);
                g.world.set(8, 114, 6, fire.with_campfire_lit(lit));
                g.world.set(8, 115, 6, cover);
                g.world.set(8, 116, 6, next);
                let home = [8, 119, 6];
                assert!(g.life.change(&mut g.world, home, Block::Beehive5));
                for _ in 0..24 {
                    g.wait(1);
                    if g.life.bee_count(home) == 1 {
                        break;
                    }
                }
                assert_eq!(g.life.bee_count(home), 1, "no entrance");
                g.actor.pack.items.belt[0] = stack(tool, 1);
                g.player.pitch = (119.5 - g.player.eye().y).atan2(2.);
                g.reload();
                g.press(0, Command::Use);
                assert_eq!(g.world.get(8, 119, 6).honey(), Some(0));
                if tool == 374 {
                    assert_eq!(g.actor.pack.items.belt[0], stack(620, 1));
                } else {
                    assert_eq!(g.actor.pack.items.belt[0].unwrap().damage(), 1);
                }
                g.reload();
                assert_eq!(
                    g.life.bee_count(home),
                    usize::from(!alarm),
                    "{fire:?} {cover:?} {next:?} {lit} {tool}"
                );
                assert_eq!(
                    g.life
                        .entities
                        .iter()
                        .any(|e| e.bee() && e.form.bee().angry),
                    alarm,
                    "{fire:?} {cover:?} {next:?} {lit} {tool}"
                );
            }
        }
    }
}

#[test]
fn harvesting_a_vacant_hive_leaves_a_nearby_forager_alone() {
    let mut g = Game::new(57);
    g.life
        .entity([6.5, 117., 6.5], Body::Creature(Creature::Bee), 10);
    g.world.set(8, 119, 6, Block::Beehive5);
    g.actor.pack.items.belt[0] = stack(374, 1);
    g.player.pitch = (119.5 - g.player.eye().y).atan2(2.);
    g.press(0, Command::Use);
    assert_eq!(g.actor.pack.items.belt[0], stack(620, 1));
    g.reload();
    let bee = g.life.entities.iter().find(|e| e.bee()).unwrap();
    assert!(!bee.form.bee().angry);
}
