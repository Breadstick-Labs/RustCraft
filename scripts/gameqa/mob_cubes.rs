// A wounded parent keeps one ordinary sword strike lethal at every size.
// A real contact lands before the strike, then the offspring and XP replay.
fn cube_encounter(kind: Creature, size: u8, damage: f32) {
    let mut g = Game::new(95);
    g.life.rules.difficulty = rustcraft_survival::Difficulty::Hard;
    g.actor.pack.items.belt[0] = stack(276, 1);
    g.life.entity([8.5, 116., 7.5], Body::Creature(kind), 1);
    let parent = g.life.entities.last_mut().unwrap();
    assert!(parent.set_cube_size(size));
    parent.health = 1;
    let id = parent.id;
    g.player.pitch = -0.75;
    g.press(0, Command::Attack);
    assert_eq!(
        g.actor.vitals.exact_health(),
        20. - damage,
        "{kind:?} {size}"
    );
    assert!(
        !g.life.entities.iter().any(|e| e.id == id),
        "{kind:?} {size}"
    );
    let children = |g: &Game| {
        g.life
            .entities
            .iter()
            .filter_map(|e| Some((e.id, e.cube_size()?, e.health, e.at)))
            .collect::<Vec<_>>()
    };
    let born = children(&g);
    if size == 1 {
        assert!(born.is_empty());
    } else {
        assert!((2..=4).contains(&born.len()));
        for &(_, n, hp, _) in &born {
            assert_eq!((n, hp), (size / 2, u16::from(size / 2).pow(2)));
        }
    }
    g.reload();
    assert_eq!(g.actor.vitals.exact_health(), 20. - damage);
    assert_eq!(children(&g), born);
    g.wait(2);
    assert_eq!(g.actor.gear.progress, u32::from(size), "{kind:?} {size}");
    g.reload();
    g.wait(2);
    assert_eq!(g.actor.gear.progress, u32::from(size));
}

#[test]
fn slime_trial_sizes_split_but_the_smallest_cannot_bite() {
    for (size, damage) in [(1, 0.), (2, 3.), (3, 4.5), (4, 6.)] {
        cube_encounter(Creature::Slime, size, damage);
    }
}

#[test]
fn magma_cube_splits_keep_their_size_on_reload() {
    for (size, damage) in [(1, 4.5), (2, 6.), (4, 9.)] {
        cube_encounter(Creature::MagmaCube, size, damage);
    }
}
