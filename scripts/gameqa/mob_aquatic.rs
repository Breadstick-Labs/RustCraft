#[test]
fn aquatic_named_buckets_wait_for_room_after_restart() {
    use rustcraft_survival::{
        fish::{Fish, Pattern, Size, Tropical},
        stonecutting::Target,
        travel::Dimension,
    };
    use std::f32::consts::{FRAC_PI_2, PI};
    let salmon = Fish::Salmon(Size::Large);
    let tropical = Fish::Tropical(Tropical::new(Pattern::Betty, 15, 12).unwrap());
    // Give each animal two HP. Tadpoles record ticks lived, young
    // axolotls record ticks left until adulthood. Adults have zero left.
    let tadpole = Stack {
        meta: (4 << 3) | (200 << 7),
        ..Stack::one(525)
    };
    let axolotls = (0..5).flat_map(|coat| {
        [0, 7].map(|left| Stack {
            meta: coat | (12 << 3) | (left << 7),
            ..Stack::one(524)
        })
    });
    for plain in [
        salmon.bucket(2).unwrap(),
        tropical.bucket(2).unwrap(),
        tadpole,
    ]
    .into_iter()
    .chain(axolotls)
    {
        assert!(plain.valid());
        let large = plain.id == rustcraft_survival::fish::SALMON_BUCKET;
        let left = if plain.id == 524 { plain.meta >> 7 } else { 0 };
        let check = |g: &Game, lived: u64| {
            assert_eq!(g.life.entities.len(), 1);
            let e = &g.life.entities[0];
            assert_eq!(e.health, 2);
            if plain == tadpole {
                assert!(matches!(e.body, Body::Young(Creature::Frog)));
                assert_eq!(serde_json::to_value(e).unwrap()["age"], 200 + lived);
            } else if plain.id == 524 {
                assert_eq!(e.fleece & 15, (plain.meta & 7) as u8);
                if lived < left {
                    assert!(matches!(e.body, Body::Young(Creature::Axolotl)));
                    assert_eq!(
                        serde_json::to_value(e).unwrap()["age"],
                        24_000 - left + lived
                    );
                } else {
                    assert!(matches!(e.body, Body::Creature(Creature::Axolotl)));
                }
            } else {
                assert_eq!(
                    g.life.fish_at(e),
                    Some(if large { salmon } else { tropical })
                );
            }
            e.id
        };
        let mut g = Game::new(407);
        g.world.set(10, 116, 8, Block::Anvil);
        // The south cell is clear but its east neighbor clips a large salmon.
        g.world.set(9, 116, 10, Block::Stone);

        g.actor.pack.items.belt[0] = stack(421, 1);
        g.actor.pack.items.belt[1] = Some(plain);
        g.actor.pack.items.belt[2] = stack(326, 1);
        g.actor.gear.levels = 1;
        g.player.yaw = FRAC_PI_2;
        g.player.pitch = -0.5;
        g.press(0, Command::Use);
        g.press(0, Command::MoveStack(Slot::Belt(0), Slot::Grid(0)));
        let offer = g.actor.tag_offer("Ripple").unwrap();
        assert!(offer.affordable);
        g.press(0, offer.command(Target::Slot(Slot::Belt(0))));
        g.press(0, Command::Close);
        g.player.yaw = 0.;
        g.player.pitch = -0.64;
        g.press(1, Command::Use);
        let first = check(&g, 0);
        g.press(0, Command::Use);
        assert_eq!(g.life.name_for(first), Some("Ripple"));
        g.press(2, Command::Use);
        assert!(g.life.entities.is_empty());
        let named = g.actor.pack.items.belt[2].unwrap();
        assert_eq!(g.notice(), Some(Feedback::DrewWater));
        assert!(named.has_payload() && named.valid_for_transfer());
        assert_eq!(named.id, plain.id);
        assert_ne!(named, plain);
        let valid = |g: &Game, actor: &Explorer| {
            Life::check_custody(
                [(Dimension::Overworld, &g.life)].into_iter(),
                [actor].into_iter(),
            )
            .is_ok()
        };
        let stale = serde_json::to_vec(&g.actor).unwrap();
        // Spend longer in the bucket than a juvenile has left to grow.
        g.wait(37);
        g.reload();
        g.inventory(&[None, stack(325, 1), Some(named)]);
        assert!(valid(&g, &g.actor));
        g.player.yaw = PI;
        // For smaller animals aim at the occupied cell beneath our feet.
        if !large {
            g.player.pitch = -1.5;
        }
        let blocked = if large { 10 } else { 8 };
        let target = placement::target(&mut g.world, &g.player, Some(named)).unwrap();
        assert_eq!(target.hit.1, [8, 116, blocked]);
        assert_eq!(target.clear_of(&g.player), large);
        g.press(2, Command::Use);
        assert_eq!(g.world.get(8, 116, blocked), Block::Air);
        assert!(g.life.entities.is_empty());
        g.inventory(&[None, stack(325, 1), Some(named)]);
        g.reload();
        g.player.yaw = 0.;
        g.player.pitch = -0.64;
        g.press(2, Command::Use);
        g.inventory(&[None, stack(325, 1), stack(325, 1)]);
        let released = check(&g, 2);
        assert_ne!(first, released);
        g.reload();
        assert!(valid(&g, &g.actor));
        assert!(!valid(&g, &serde_json::from_slice(&stale).unwrap()));
        g.press(2, Command::Use);
        assert_eq!(check(&g, 3), released);
        assert_eq!(g.life.name_for(released), Some("Ripple"));
        assert_eq!(g.life.name_for(first), None);

        // Creative needs a second slot for a named catch. Try again after
        // reloading with a single opening, then release that exact animal.
        let catch = |g: &mut Game| {
            // Swimmers can drift between attempts. Aim at the animal again.
            let [x, y, z] = g.life.entities[0].at;
            let eye = g.player.eye();
            let (dx, dz) = (x - eye.x, z - eye.z);
            g.player.yaw = dx.atan2(-dz);
            g.player.pitch = (y + 0.14 - eye.y).atan2(dx.hypot(dz));
            g.press(2, Command::Use);
        };
        g.actor.mode = rustcraft_survival::progress::Mode::Creative;
        g.actor.pack.items.belt.fill(stack(326, 1));
        g.actor.pack.items.bag.fill(stack(326, 1));
        catch(&mut g);
        assert_eq!(check(&g, 4), released);
        assert_eq!(g.life.name_for(released), Some("Ripple"));
        assert!(valid(&g, &g.actor));
        g.reload();
        g.actor.pack.items.belt[0] = None;
        catch(&mut g);
        assert!(g.life.entities.is_empty());
        assert_eq!(g.actor.pack.items.belt[2], stack(326, 1));
        assert_eq!(g.actor.pack.items.belt[0].unwrap().id, plain.id);
        assert!(valid(&g, &g.actor));
        g.reload();
        g.player.yaw = 0.;
        g.player.pitch = -0.64;
        g.press(0, Command::Use);
        let returned = check(&g, 5);
        assert_ne!(released, returned);
        assert_eq!(g.life.name_for(returned), Some("Ripple"));
        assert_eq!(g.actor.pack.items.belt[0], stack(325, 1));
        assert!(valid(&g, &g.actor));
        if left > 0 {
            g.wait(1);
            assert_eq!(check(&g, 6), returned);
            g.reload();
            g.wait(1);
            assert_eq!(check(&g, 7), returned);
            assert_eq!(g.life.name_for(returned), Some("Ripple"));
        }
    }
}

#[test]
fn aquatic_adding_water_on_the_last_dry_turn_saves_the_squid() {
    for kind in [Creature::Squid, Creature::GlowSquid] {
        for rescue in [false, true] {
            let mut g = Game::new(414);
            g.life.entity([8.5, 116., 6.5], Body::Creature(kind), 10);
            g.actor.pack.items.belt[0] = stack(326, 1);
            g.player.pitch = -0.64;
            g.wait(318);
            g.reload();
            if rescue {
                g.press(0, Command::Use);
                g.inventory(&[stack(325, 1)]);
            } else {
                g.wait(1);
            }
            assert_eq!(g.life.entities[0].health, 10);
            assert_eq!(
                g.world.get(8, 116, 6),
                if rescue { Block::Water } else { Block::Air }
            );
            g.reload();
            g.wait(1);
            assert_eq!(g.life.entities[0].health, if rescue { 10 } else { 8 });
        }
    }
}

#[test]
fn aquatic_puffer_ignores_creative_and_counts_close_turns_across_restart() {
    use rustcraft_survival::{
        fish::{Fish, Puff},
        progress::Mode,
    };
    for (mode, turns, expected) in [
        (Mode::Survival, 40, Puff::Warning),
        (Mode::Survival, 41, Puff::Full),
        (Mode::Creative, 41, Puff::Calm),
    ] {
        let mut g = Game::new(831);
        for (x, z) in [(7, 6), (9, 6), (8, 5), (8, 7)] {
            g.world.set(x, 116, z, Block::Stone);
        }
        g.world.set(8, 116, 6, Block::Water);
        g.life
            .entity([8.5, 116., 6.5], Body::Creature(Creature::Pufferfish), 3);
        g.actor.mode = mode;
        let puff = |g: &Game| g.life.fish_at(&g.life.entities[0]).unwrap();
        g.wait(1);
        assert_eq!(puff(&g), Fish::Pufferfish(Puff::Calm));
        g.wait(39);
        assert_eq!(
            puff(&g),
            Fish::Pufferfish(if mode == Mode::Creative {
                Puff::Calm
            } else {
                Puff::Warning
            })
        );
        g.reload();
        if turns == 41 {
            g.wait(1);
        }
        g.player.feet[2] = 12.5;
        g.wait(42 - turns);
        assert_eq!(puff(&g), Fish::Pufferfish(expected));
    }
}

#[test]
fn aquatic_only_water_supports_frogspawn_until_hatching() {
    use std::f32::consts::PI;
    // This seed puts the hatch on the earliest legal tick.
    let mut g = Game::new(11639);
    g.world.set(8, 115, 6, Block::Water);
    g.actor.pack.items.belt[0] = stack(4374, 1);
    g.player.pitch = -0.64;
    g.player.yaw = PI;
    g.press(0, Command::Use);
    assert_eq!(g.world.get(8, 116, 10), Block::Air);
    g.inventory(&[stack(4374, 1)]);
    g.player.yaw = 0.;
    g.press(0, Command::Use);
    g.inventory(&[]);
    g.wait(3599);
    assert_eq!(g.world.get(8, 116, 6), Block::Frogspawn);
    g.reload();
    assert_eq!(g.world.get(8, 116, 6), Block::Frogspawn);
    g.wait(1);
    assert_eq!(g.world.get(8, 116, 6), Block::Air);
    let frogs = |g: &Game| {
        g.life
            .entities
            .iter()
            .filter(|e| matches!(e.body, Body::Young(Creature::Frog)) && e.health == 6)
            .count()
    };
    let n = frogs(&g);
    assert!((2..=5).contains(&n));
    g.reload();
    g.wait(1);
    assert_eq!(frogs(&g), n);
}
