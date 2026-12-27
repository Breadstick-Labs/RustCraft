fn face_mount(g: &mut Game, id: u64, above_feet: f32) {
    let at = g.life.entities.iter().find(|e| e.id == id).unwrap().at;
    let eye = g.player.eye();
    let dx = at[0] - eye.x;
    let dz = at[2] - eye.z;
    g.player.yaw = dx.atan2(-dz);
    g.player.pitch = (at[1] + above_feet - eye.y).atan2(dx.hypot(dz));
}

fn mount_step(g: &mut Game, slot: usize, command: Option<Command>) {
    g.player.slot = slot;
    g.life
        .control_horse(&g.actor, &g.player, Some(([0.; 2], false)));
    if let Some(feet) = g.step(command).teleport {
        g.player.feet = feet;
    }
}

#[test]
fn cargo_and_tack_after_reload() {
    for (kind, food, meals, gear) in [
        (Creature::Donkey, 322, 10, 329),
        (Creature::Llama, 4099, 5, 171),
    ] {
        let mut g = Game::new(63);
        g.life.entity([8.5, 116., 6.5], Body::Creature(kind), 15);
        let id = g.life.entities.last().unwrap().id;
        let items = &mut g.actor.pack.items.belt;
        items[0] = stack(54, 1);
        items[1] = stack(food, meals);
        items[2] = stack(gear, 1);
        items[3] = stack(264, 4);

        // A chest cannot be attached before the animal trusts its rider.
        face_mount(&mut g, id, 1.);
        g.press(0, Command::Use);
        assert_eq!(g.actor.pack.items.belt[0], stack(54, 1));
        for _ in 0..meals {
            face_mount(&mut g, id, 1.);
            g.press(1, Command::Use);
        }
        assert_eq!(g.actor.pack.items.belt[1], None);
        face_mount(&mut g, id, 1.);
        mount_step(&mut g, 1, Some(Command::Use));
        assert!(g.actor.mount.is_some());
        for _ in 0..600 {
            mount_step(&mut g, 1, None);
            let view =
                g.life
                    .horse_view(g.player.feet, &g.life.visible(g.player.feet), &g.actor, []);
            if view.animal(id).unwrap().tame {
                break;
            }
        }
        mount_step(&mut g, 1, Some(Command::Dismount));
        assert_eq!(g.actor.mount, None);
        for slot in [0, 2] {
            face_mount(&mut g, id, 1.);
            g.press(slot, Command::Use);
            assert_eq!(g.actor.pack.items.belt[slot], None);
        }
        face_mount(&mut g, id, 1.);
        mount_step(&mut g, 1, Some(Command::Use));
        mount_step(&mut g, 1, Some(Command::Inventory));
        assert_eq!(g.actor.station, Station::Horse(id));
        let slots = g.life.viewer_storage(&g.actor).unwrap().len() as u8;
        if kind == Creature::Donkey {
            assert_eq!(slots, 15);
        } else {
            assert!((3..=15).contains(&slots) && slots.is_multiple_of(3));
        }
        for index in [slots, slots - 1] {
            mount_step(
                &mut g,
                1,
                Some(Command::MoveStack(Slot::Belt(3), Slot::Chest(index))),
            );
            assert_eq!(
                g.actor.pack.items.belt[3],
                if index == slots { stack(264, 4) } else { None }
            );
        }
        mount_step(&mut g, 1, Some(Command::Close));
        g.reload();
        assert!(g.life.valid_horses());
        let tack = g.life.horse_tack(id).unwrap();
        assert_eq!(tack.armor.or(tack.saddle), stack(gear, 1));
        mount_step(&mut g, 1, Some(Command::Inventory));
        let contents = g.life.viewer_storage(&g.actor).unwrap();
        assert_eq!(contents.len(), slots as usize);
        assert_eq!(contents[slots as usize - 1], stack(264, 4));
        mount_step(&mut g, 1, Some(Command::QuickMove(Slot::Chest(slots - 1))));
        assert!(
            g.life
                .viewer_storage(&g.actor)
                .unwrap()
                .iter()
                .all(Option::is_none)
        );
        mount_step(&mut g, 1, Some(Command::Close));
        mount_step(&mut g, 1, Some(Command::Dismount));
        assert_eq!(g.actor.mount, None);
        g.inventory(&[stack(264, 4)]);
    }
}

#[test]
fn ghastling_to_harness() {
    // This path leaves the growing animal clear of the player and within reach.
    let mut g = Game::new(2);
    let kind = Creature::HappyGhast;
    g.life.entity([8.5, 116., 5.5], Body::Young(kind), 20);
    let id = g.life.entities.last().unwrap().id;
    let harness = Some(Stack {
        meta: 7,
        ..Stack::one(708)
    });
    let items = &mut g.actor.pack.items.belt;
    items[0] = harness;
    items[1..4].fill(stack(332, 16));
    items[4] = stack(329, 1);
    items[5] = stack(359, 1);

    face_mount(&mut g, id, 0.6);
    g.press(0, Command::Use);
    assert_eq!(g.actor.pack.items.belt[0], harness);
    assert!(g.life.horse_tack(id).is_none());
    for slot in 1..4 {
        for _ in 0..16 {
            face_mount(&mut g, id, 0.6);
            g.press(slot, Command::Use);
            assert_eq!(g.notice(), Some(Feedback::Grew));
        }
        assert_eq!(g.actor.pack.items.belt[slot], None);
    }
    g.reload();
    let adult = |g: &Game| {
        g.life
            .entities
            .iter()
            .any(|e| e.id == id && matches!(e.body, Body::Creature(Creature::HappyGhast)))
    };
    assert!(!adult(&g));
    for _ in 0..400 {
        g.step(None);
        if adult(&g) {
            break;
        }
    }
    assert!(adult(&g));
    face_mount(&mut g, id, 1.5);
    g.press(4, Command::Use);
    assert_eq!(g.actor.pack.items.belt[4], stack(329, 1));
    assert_eq!(g.actor.mount, None);
    face_mount(&mut g, id, 1.5);
    g.press(0, Command::Use);
    assert_eq!(
        g.actor.pack.items.belt[0],
        None,
        "{:?}",
        g.life.entities.iter().find(|e| e.id == id)
    );
    g.reload();
    assert!(g.life.valid_horses());
    assert_eq!(g.life.horse_tack(id).unwrap().armor, harness);
    face_mount(&mut g, id, 1.5);
    mount_step(&mut g, 0, Some(Command::Use));
    assert!(g.actor.mount.is_some());
    g.reload();
    assert!(g.life.valid_horses());
    let start = g.player.feet;
    g.player.yaw = 0.;
    for _ in 0..10 {
        g.life
            .control_horse(&g.actor, &g.player, Some(([0., 0.], true)));
        g.player.feet = g.step(None).teleport.expect("aboard");
    }
    assert!(g.player.feet[1] > start[1] + 0.25);
    // A new obstruction at the driver's future head position must stop
    // the turn even with no thrust, including across a save.
    let [x, y, z] = g.life.entities.iter().find(|e| e.id == id).unwrap().at;
    let [bx, by, bz] = [x + 1.7, y + 5., z].map(|v| v.floor() as i32);
    let before = g.player.feet;
    g.player.yaw = std::f32::consts::FRAC_PI_2;
    g.world.set(bx, by, bz, Block::Stone);
    g.reload();
    for _ in 0..25 {
        mount_step(&mut g, 0, None);
        assert_eq!(g.player.feet, before);
    }
    g.world.set(bx, by, bz, Block::Air);
    for _ in 0..25 {
        mount_step(&mut g, 0, None);
    }
    assert!(g.player.feet[0] > x + 1.5);
    mount_step(&mut g, 0, Some(Command::Dismount));
    assert!(g.actor.mount.is_none());
    let landed = g.player.feet;
    g.player.yaw = 0.;
    g.reload();
    for tick in 0..15 {
        Life::refresh_deck(&mut g.player, &g.life.entities);
        for _ in 0..3 {
            let movement = if tick < 4 { [1., 0.] } else { [0., 0.] };
            g.actor
                .move_player(&mut g.world, &mut g.player, movement, false, false, false);
        }
        g.step(None);
        assert!(g.player.grounded());
        assert_eq!(g.player.feet[1], landed[1]);
    }
    assert!(g.player.feet[0] > landed[0] + 0.7);
    face_mount(&mut g, id, 1.5);
    g.press(5, Command::Use);
    assert_eq!(g.actor.pack.items.belt[5].unwrap().damage(), 1);
    assert_eq!(g.life.horse_tack(id).unwrap().armor, None);
    assert_eq!(
        g.life
            .entities
            .iter()
            .filter(|e| matches!(e.body,Body::Drop(piece) if Some(piece)==harness))
            .count(),
        1
    );
}

fn hand_off_lead(g: &mut Game, ghast: u64) {
    g.player.sneaking = true;
    face_mount(g, ghast, 0.5);
    // The ordinary Game command takes no crouch state. Supply the same
    // observer and aim used by the host for secondary use.
    g.wait(1);
    let target = placement::target(&mut g.world, &g.player, None);
    let aim = Aim {
        feet: g.player.feet,
        direction: g.player.forward().into(),
        slot: 0,
        hit: target.map(|t| t.hit),
        can_place: target.is_some_and(|t| t.clear_of(&g.player)),
    };
    g.life.act_from(
        &mut g.world,
        &mut g.actor,
        aim,
        false,
        Some(Command::Use),
        Some(&g.player),
    );
    g.player.sneaking = false;
}

#[test]
fn cargo_boat_to_waterline() {
    use rustcraft_voxel::vehicles::VehicleKind;
    for (transfer, ice) in [(false, false), (true, false), (true, true)] {
        let mut g = Game::new(32);
        for x in 6..=13 {
            for z in 3..=11 {
                for y in 116..=144 {
                    g.world.set(x, y, z, Block::Air);
                }
                g.world.set(x, 115, z, Block::Water);
            }
        }
        let id = g
            .life
            .fleet
            .launch(
                &mut g.world,
                VehicleKind::ChestBoat(621),
                [8, 115, 5],
                [0., 0., -1.],
            )
            .unwrap();
        *g.life.fleet.window_slot(id, 16).unwrap() = (264, 0, 3);
        g.life
            .entity([11.75, 116., 8.5], Body::Creature(Creature::HappyGhast), 20);
        let ghast = g.life.entities[0].id;
        let boat = |g: &Game| g.life.fleet.views().find(|v| v.id == id).unwrap();
        let lines = |g: &Game| {
            g.life
                .lead_views(&g.life.visible(g.player.feet), &g.actor, g.player.feet, [])
                .len()
        };
        let items = &mut g.actor.pack.items.belt;
        items[0] = stack(420, 1);
        items[1] = stack(708, 1);
        items[2] = stack(359, 1);
        face_mount(&mut g, ghast, 1.5);
        g.press(1, Command::Use);
        assert_eq!(g.actor.pack.items.belt[1], None);
        if transfer {
            g.player.yaw = 0.;
            g.player.pitch = -0.43;
            g.press(0, Command::Use);
            assert_eq!(g.actor.pack.items.belt[0], None);
            assert_eq!(lines(&g), 1);
            hand_off_lead(&mut g, ghast);
        }
        assert_eq!(lines(&g), if transfer { 4 } else { 0 });
        face_mount(&mut g, ghast, 1.5);
        mount_step(&mut g, 1, Some(Command::Use));
        assert!(g.actor.mount.is_some());
        let base = g.player.feet[1];
        for t in 0..200 {
            g.life
                .control_horse(&g.actor, &g.player, Some(([0.; 2], true)));
            g.player.feet = g.step(None).teleport.expect("in flight");
            if t == 48 {
                g.reload();
            }
            if g.player.feet[1] > base + 9. {
                break;
            }
        }
        assert!(g.player.feet[1] > base + 9.);
        mount_step(&mut g, 1, Some(Command::Dismount));
        assert!(g.actor.mount.is_none());
        g.reload();
        g.wait(4);
        let high = boat(&g).at[1];
        assert_eq!(high > 118., transfer);
        if transfer {
            assert_eq!(lines(&g), 4);
            face_mount(&mut g, ghast, 3.8);
            g.press(2, Command::Use);
            assert_eq!(g.actor.pack.items.belt[2].unwrap().damage(), 1);
            assert_eq!(lines(&g), 0);
            if ice {
                // A temporary ice ledge catches the load. Removing it after
                // a checkpoint must let the hull reach the water below.
                let [x, y, z] = boat(&g).at.map(|n| n.floor() as i32);
                g.world.set(x, y - 1, z, Block::Ice);
                g.wait(1);
                g.reload();
                assert_eq!(boat(&g).at[1], y as f32);
                g.world.set(x, y - 1, z, Block::Air);
            }
            g.wait(2);
            g.reload();
            assert!(boat(&g).at[1] < high && boat(&g).at[1] > 116.);
        }
        g.wait(20);
        let [x, level, z] = boat(&g).at;
        assert!((level - (g.world.water_surface([x, 115., z]) - 0.04)).abs() < 0.001);
        assert_eq!(
            g.life.fleet.vehicle_chest_slots(id).unwrap()[16],
            (264, 0, 3)
        );
        assert!(g.life.horse_tack(ghast).unwrap().armor.is_some());
    }
}

#[test]
fn walk_the_living_deck() {
    for sneak in [false, true] {
        let mut g = Game::new(42);
        let kind = Creature::HappyGhast;
        g.life.entity([8.5, 116., 5.5], Body::Creature(kind), 20);
        let id = g.life.entities[0].id;
        g.actor.pack.items.belt[0] = Some(Stack {
            meta: 15,
            ..Stack::one(708)
        });
        for expected in [false, true] {
            face_mount(&mut g, id, 1.5);
            mount_step(&mut g, 0, Some(Command::Use));
            assert_eq!(g.actor.mount.is_some(), expected);
            assert!(g.actor.pack.items.belt[0].is_none());
        }
        g.reload();
        mount_step(&mut g, 0, Some(Command::Dismount));
        let top = g.player.feet;
        assert!(g.actor.mount.is_none());
        g.reload();
        g.player.yaw = 0.;
        let mut jumped = false;
        for t in 0..80 {
            Life::refresh_deck(&mut g.player, &g.life.entities);
            let dx = if (22..69).contains(&t) { 1. } else { 0. };
            for frame in 0..3 {
                g.actor.move_player(
                    &mut g.world,
                    &mut g.player,
                    [dx, 0.],
                    t == 2 && frame == 0,
                    sneak,
                    false,
                );
            }
            g.step(None);
            jumped |= g.player.feet[1] > top[1] + 1.;
            if t == 21 || t == 46 && sneak {
                assert!(g.player.grounded());
                assert_eq!(g.player.feet[1], top[1]);
                g.reload();
            }
        }
        assert!(jumped);
        assert_eq!(g.player.feet[1] == top[1], sneak);
        if sneak {
            assert!((2.18..2.30).contains(&(g.player.feet[0] - top[0])));
        } else {
            assert!(g.player.feet[1] < top[1] - 2.);
        }
    }
}

#[test]
fn one_lead_four_straps_one_coil() {
    for adult in [false, true] {
        let mut g = Game::new(32);
        g.life
            .entity([8.5, 116., 5.5], Body::Creature(Creature::Horse), 20);
        let horse = g.life.entities[0].id;
        let body = if adult {
            Body::Creature(Creature::HappyGhast)
        } else {
            Body::Young(Creature::HappyGhast)
        };
        g.life.entity([11.75, 116., 8.5], body, 20);
        let ghast = g.life.entities[1].id;
        g.actor.pack.items.belt[0] = stack(420, 1);
        g.actor.pack.items.belt[1] = stack(359, 1);
        face_mount(&mut g, horse, 0.9);
        g.press(0, Command::Use);
        assert!(g.actor.pack.items.belt[0].is_none());
        g.reload();
        hand_off_lead(&mut g, ghast);
        g.reload();
        let ropes = |g: &Game| {
            g.life
                .lead_views(&g.life.visible(g.player.feet), &g.actor, g.player.feet, [])
        };
        let lines = ropes(&g);
        assert_eq!(lines.len(), if adult { 4 } else { 1 });
        assert!(lines.iter().all(|r| r.local != adult));
        for _ in 0..2 {
            face_mount(&mut g, if adult { ghast } else { horse }, 0.75);
            g.press(1, Command::Use);
            g.reload();
            assert!(ropes(&g).is_empty());
            assert_eq!(g.actor.pack.items.belt[1].unwrap().damage(), 1);
            let coils: u32 = g
                .life
                .entities
                .iter()
                .filter_map(|e| match e.body {
                    Body::Drop(s) if s.id == 420 => Some(u32::from(s.count)),
                    _ => None,
                })
                .sum();
            assert_eq!(coils, 1);
        }
    }
}
