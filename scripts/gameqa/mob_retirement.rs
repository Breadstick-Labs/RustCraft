fn check_retirement_save(g: &Game) -> std::io::Result<()> {
    Life::check_custody(
        std::iter::once((g.actor.journey.dimension, &g.life)),
        std::iter::once(&g.actor),
    )
}

#[test]
fn retiring_a_wild_scavenger_allows_an_immediate_save() {
    // A natural zombie that rolled pickup ability but hasn't taken an item yet.
    let mut g = Game::new(13);
    g.life.set_world_time(18000);
    g.life
        .entity([8.5, 116., 6.5], Body::Creature(Creature::Zombie), 20);
    let mut data = serde_json::to_value(&g.life).unwrap();
    data["wild_since"] = serde_json::json!({"1":0});
    data["recovery"] = serde_json::json!({
        "patients":{}, "grateful":{}, "dizzy":{}, "cages":[],
        "scavengers":{"1":{"items":[null,null,null,null,null],"taken":0,"remainder":0}}
    });
    g.life = serde_json::from_value(data).unwrap();
    g.player.relocate([137., 116., 6.5]);
    check_retirement_save(&g).unwrap();
    g.reload();
    g.wait(1);
    // A cold column must keep both the mob and its record.
    let present = |g: &Game| g.life.entities.iter().any(|e| e.id == 1);
    let tracked =
        |g: &Game| !serde_json::to_value(&g.life).unwrap()["recovery"]["scavengers"]["1"].is_null();
    assert!(present(&g) && tracked(&g));
    check_retirement_save(&g).unwrap();
    g.world.get(8, 116, 6);
    g.wait(1);
    assert!(!present(&g));
    check_retirement_save(&g).unwrap();
    assert!(!tracked(&g));
    g.reload();
    assert!(!present(&g) && !tracked(&g));
    check_retirement_save(&g).unwrap();
}

#[test]
fn changing_trial_omen_retires_only_the_old_wave_before_saving() {
    for (egg, kind) in [
        (27, Creature::Zombie),
        (127, Creature::Bee),
        (166, Creature::Allay),
    ] {
        for drink in [false, true] {
            let mut g = Game::new(13);
            g.life.rules.spawn_monsters = true;
            g.life.rules.spawn_animals = true;
            g.life.set_world_time(18000);
            let pos = [10, 116, 8];
            assert!(
                g.life
                    .change(&mut g.world, pos, Block::EmptySpawner.trial_pose(false, 0))
            );
            g.player.yaw = std::f32::consts::FRAC_PI_2;
            g.player.pitch = -0.5;
            // Configure the trial, then finish drinking just after reload.
            g.actor.pack.items.belt[0] = Some(Stack {
                meta: egg,
                ..Stack::one(383)
            });
            assert_eq!(g.press(0, Command::Use).changed, Some(pos));
            g.wait(10);
            g.player.pitch = 0.;
            g.player.yaw = 0.;
            if drink {
                g.actor.pack.items.belt[1] = stack(677, 1);
                g.press(1, Command::Use);
            } else {
                g.wait(1);
            }
            g.wait(32);
            check_retirement_save(&g).unwrap();
            g.reload();
            let member = |g: &Game| {
                g.life.entities.iter().any(|e| {
                    e.id == 1
                        && matches!(e.body,Body::Creature(k) if k==kind)
                        && (egg != 27 || e.zombie_villager().is_some())
                })
            };
            assert!(member(&g));
            g.wait(1);
            assert_eq!(g.world.get(10, 116, 8).trial_state().unwrap().1, drink);
            assert_eq!(member(&g), !drink);
            check_retirement_save(&g).unwrap();
            g.reload();
            assert_eq!(member(&g), !drink);
            check_retirement_save(&g).unwrap();
        }
    }
}
