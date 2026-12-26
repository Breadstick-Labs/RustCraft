fn sulfur_pen(young: bool) -> (Game, u64) {
    let mut g = Game::new(1);
    g.player.pitch = if young { -0.61 } else { -0.51 };
    g.actor.pack.items.bag.fill(stack(3, 64));
    g.actor.pack.items.belt.fill(stack(3, 64));
    g.actor.gear.offhand = stack(280, 1);
    let body = if young {
        Body::Young(Creature::SulfurCube)
    } else {
        Body::Creature(Creature::SulfurCube)
    };
    g.life
        .entity([8.5, 116., 6.5], body, if young { 4 } else { 8 });
    let id = g.life.entities.last().unwrap().id;
    (g, id)
}

fn sulfur_drops(g: &Game) -> Vec<Stack> {
    g.life
        .entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) if e.at[1] >= 115. && e.health > 0 => Some(s),
            _ => None,
        })
        .collect()
}

#[test]
fn sulfur_cube_materials_require_an_adult_and_keep_the_exact_drop() {
    use rustcraft_survival::life::Swallowed::*;
    for (id, meta, material) in [
        (163, 4, Stone),
        (5, 2, Wood),
        (252, 3, Earth),
        (219, 2, Metal),
        (216, 9, Coral),
        (35, 14, Wool),
        (4171, 0, PackedIce),
        (157, 4, Mushroom),
        (222, 0, Honeycomb),
        (88, 0, SoulSand),
        (46, 0, Tnt),
        (4230, 0, Magma),
        (4172, 0, BlueIce),
    ] {
        let pair = Stack { id, meta, count: 2 };
        assert!(pair.valid_for_transfer());
        let item = Stack { count: 1, ..pair };
        for young in [true, false] {
            let (mut g, cube) = sulfur_pen(young);
            let cargo = |g: &Game| {
                Creature::SulfurCube.swallowed(
                    g.life
                        .entities
                        .iter()
                        .find(|e| e.id == cube)
                        .unwrap()
                        .fleece,
                )
            };
            g.actor.pack.items.belt[0] = Some(pair);
            g.actor.pack.items.belt[1] = stack(359, 1);
            g.press(0, Command::Use);
            assert_eq!(g.actor.gear.offhand, stack(280, 1));
            assert!(sulfur_drops(&g).is_empty());
            if young {
                assert_eq!(g.notice(), Some(Feedback::NeedsAdult), "{pair:?}");
                assert_eq!(g.actor.pack.items.belt[0], Some(pair));
                assert_eq!(cargo(&g), None);
                continue;
            }
            assert_eq!(cargo(&g), Some(material));
            g.reload();
            g.press(0, Command::Use);
            assert_eq!(g.actor.pack.items.belt[0], Some(item));
            assert_eq!(cargo(&g), Some(material));
            assert!(sulfur_drops(&g).is_empty());
            g.press(1, Command::Use);
            assert_eq!(cargo(&g), None);
            assert_eq!(g.actor.pack.items.belt[1].unwrap().damage(), 1);
            assert_eq!(sulfur_drops(&g), [item]);
            g.reload();
            g.press(1, Command::Use);
            assert_eq!(g.actor.pack.items.belt[1].unwrap().damage(), 1);
            assert_eq!(sulfur_drops(&g), [item]);
            assert!(g.actor.pack.items.bag.iter().all(|s| *s == stack(3, 64)));
        }
    }
}

#[test]
fn sulfur_cube_priming_locks_the_payload() {
    let (mut g, id) = sulfur_pen(false);
    g.actor.pack.items.belt[..5].copy_from_slice(&[
        stack(46, 1),
        stack(259, 1),
        stack(5, 2),
        stack(325, 1),
        stack(359, 1),
    ]);
    g.press(0, Command::Use);
    assert_eq!(g.actor.pack.items.belt[0], None);
    g.press(1, Command::Use);
    assert_eq!(g.actor.pack.items.belt[1].unwrap().damage(), 1);
    g.reload();
    let before = g.actor.pack.items.belt;
    for slot in 1..5 {
        g.press(slot, Command::Use);
    }
    assert_eq!(g.actor.pack.items.belt, before);
    assert!(sulfur_drops(&g).is_empty());
    // The first step after loading streams this column back in.
    // Three active steps have elapsed, so leave one on the fuse.
    g.wait(116);
    assert!(g.life.entities.iter().any(|e| e.id == id && e.health > 0));
    g.reload();
    assert!(g.world.loaded_block([8, 116, 6]).is_none());
    g.wait(1);
    assert!(g.world.loaded_block([8, 116, 6]).is_some());
    assert!(g.life.entities.iter().any(|e| e.id == id && e.health > 0));
    g.wait(1);
    assert!(
        !g.life
            .entities
            .iter()
            .any(|e| e.id == id || matches!(e.body, Body::Young(Creature::SulfurCube)))
    );
    assert!(g.actor.vitals.health < 20);
    assert!(
        !g.life
            .entities
            .iter()
            .any(|e| matches!(e.body, Body::Drop(s) if s.id == 46))
    );
}
