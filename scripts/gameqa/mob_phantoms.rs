fn restless_night(awake: u32, time: u64) -> Game {
    // The first watch for this player rolls the last of 72,001 outcomes.
    let mut g = Game::new(32_409);
    g.life.rules.spawn_monsters = true;
    g.life.rules.difficulty = rustcraft_survival::Difficulty::Hard;
    g.life.set_world_time(time);
    let mut save = serde_json::to_value(&g.actor).unwrap();
    save["awake_ticks"] = awake.into();
    g.actor = serde_json::from_value(save).unwrap();
    g
}

#[test]
fn phantom_watch_checks_personal_rest_and_the_open_column() {
    let dusk = 2_400_000 + 12_686;
    for (debt, time, roof, dx, expected) in [
        (71_999, dusk, Block::Air, 0, 0),
        (72_000, dusk, Block::Air, 0, 0),
        (72_001, dusk - 1, Block::Air, 0, 0),
        (72_001, 12_686, Block::Air, 0, 0),
        (72_001, dusk, Block::Stone, 0, 0),
        (72_001, dusk, Block::Glass, 0, 1),
        (72_001, dusk, Block::Stone, 1, 1),
        (72_001, dusk, Block::Air, 0, 1),
    ] {
        let mut g = restless_night(debt, time);
        g.world.set(8 + dx, 120, 8, roof);
        // A cat can break a dive but cannot prevent an eligible night flight.
        g.life
            .entity([7.5, 116., 8.5], Body::Creature(Creature::Cat), 10);
        g.wait(1);
        let ids = |g: &Game| {
            g.life
                .entities
                .iter()
                .filter(|e| matches!(e.body, Body::Creature(Creature::Phantom)))
                .map(|e| e.id)
                .collect::<Vec<_>>()
        };
        let flight = ids(&g);
        assert_eq!(flight.len(), expected, "{debt} {time} {roof:?} {dx}");
        g.reload();
        g.wait(1);
        assert_eq!(ids(&g), flight);
    }

    for (time, debt) in [(6000, 72_001), (18_000, 0)] {
        let mut g = restless_night(72_000, time);
        g.world.set(8, 116, 6, Block::Bed);
        g.player.pitch = -0.55;
        g.press(0, Command::Use);
        assert_eq!(g.actor.interaction.resting(), debt == 0);
        g.reload();
        assert_eq!(serde_json::to_value(&g.actor).unwrap()["awake_ticks"], debt);
    }
}

#[test]
fn phantom_dive_checks_new_cats_on_the_next_pass() {
    use rustcraft_survival::life::{FelinePose, MobSignal};
    for (meta, kind) in [(136, Creature::Cat), (133, Creature::Ocelot)] {
        let mut g = Game::new(73);
        g.life.set_world_time(18_000);
        g.life.rules.spawn_animals = true;
        g.life
            .entity([8.5, 126., 2.5], Body::Creature(Creature::Phantom), 20);
        g.player.pitch = -0.6;
        g.actor.pack.items.belt[0] = Some(Stack {
            meta,
            ..Stack::one(383)
        });
        g.wait(13);
        g.press(0, Command::Use);
        assert_eq!(g.actor.pack.items.belt[0], None);
        g.wait(20);
        g.reload();
        for t in 34..=43 {
            let view = g.life.visible(g.player.feet);
            let body = |k| {
                view.iter()
                    .find(|e| matches!(e.body, Body::Creature(b) if b == k))
                    .unwrap()
            };
            assert_eq!(
                body(kind).feline_pose() == FelinePose::Hiss,
                kind == Creature::Cat && (35..43).contains(&t),
                "{kind:?} t{t}"
            );
            assert_eq!(
                body(Creature::Phantom).mob_signal() == MobSignal::Follow,
                kind != Creature::Cat || t < 35,
                "{kind:?} t{t}"
            );
            g.wait(1);
        }
        g.wait(45);
        assert_eq!(g.actor.vitals.health == 20, kind == Creature::Cat);
    }
}
