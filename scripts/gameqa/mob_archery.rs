#[test]
fn shield_at_contact_after_an_archer_draws() {
    use Creature::{Bogged, Parched, Skeleton, Stray};
    // Seed 1093 hits the target at ten blocks. In 64 the first shot misses.
    // Reload while the archer is drawing, then raise the shield before or
    // after release. Mere presence of the item must not block a shot.
    for (kind, seed, guard, release, wear) in [
        (Skeleton, 1093, 19, 21, 5),
        (Stray, 1093, 19, 21, 5),
        (Parched, 1093, 19, 21, 5),
        (Bogged, 1093, 19, 21, 5),
        (Skeleton, 1093, 23, 21, 0),
        (Skeleton, 64, 19, 27, 0),
    ] {
        let mut g = Game::new(seed);
        g.life.rules.difficulty = rustcraft_survival::Difficulty::Normal;
        g.life.set_world_time(15000);
        for x in -12..=12 {
            for z in -26..=16 {
                let ground = if x % 5 == 0 || z % 5 == 0 {
                    Block::Planks
                } else {
                    Block::Stone
                };
                g.world.set(x, 115, z, ground);
                for y in 116..=120 {
                    g.world.set(x, y, z, Block::Air);
                }
            }
        }
        g.player.feet = [0.5, 116., 0.5];
        g.player.pitch = -0.058;
        g.actor.owner = 1;
        g.actor.pack.items.belt[0] = stack(700, 1);
        g.life.entity([0.5, 116., -9.5], Body::Creature(kind), 20);
        g.wait(18);
        g.reload();
        let mut arrows = std::collections::BTreeSet::new();
        for tick in 19..=35 {
            g.step((tick == guard).then_some(Command::Use));
            let fired = g.life.entities.iter().any(|e| {
                matches!(e.body, Body::Missile { arrow: true, .. }) && arrows.insert(e.id)
            });
            assert_eq!(fired, tick == release, "{kind:?} at {tick}");
            let damage = if guard == 23 && tick >= 26 { 4 } else { 0 };
            assert_eq!(
                g.actor.vitals.health,
                20 - damage,
                "{kind:?} seed {seed} guard {guard} at {tick}"
            );
            assert!(g.actor.gear.effects.is_empty());
            assert_eq!(
                g.actor.pack.items.belt[0].unwrap().damage(),
                if tick < 26 { 0 } else { wear },
                "{kind:?} guard {guard} at {tick}"
            );
        }
        g.reload();
        g.wait(1);
        assert_eq!(g.actor.pack.items.belt[0].unwrap().damage(), wear);
    }
}
