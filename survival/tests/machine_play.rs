use rustcraft_survival::{
    Stack,
    life::{Aim, Command, Explorer, Life},
};
use rustcraft_voxel::{Block, World, maps::WINDOW, vehicles::VehicleKind};

const Y: i32 = 119;
fn aim(h: [i32; 3], p: [i32; 3]) -> Aim {
    Aim {
        feet: [h[0] as f32 - 2., Y as f32, 0.5],
        direction: [1., 0., 0.],
        slot: 0,
        hit: Some((h, p)),
        can_place: true,
    }
}
#[test]
fn placing_switches_with_inventory_preserves_delayed_cross_chunk_piston_after_reload() {
    let (mut w, mut life, mut player) = (World::new(41), Life::default(), Explorer::default());
    for (x, id) in [(13, 69), (14, 331), (15, 331), (16, 356), (17, 29), (18, 1)] {
        w.set(x, Y - 1, 0, Block::Stone);
        player.pack.items.belt[0] = Some(Stack::one(id));
        let p = [x, Y, 0];
        let mut placement = aim([x, Y - 1, 0], p);
        if id == 29 {
            // Stand on the output side so the sticky piston pushes east.
            placement.feet[0] = x as f32 + 3.;
            placement.direction = [-1., 0., 0.];
        }
        assert_eq!(
            life.act(&mut w, &mut player, placement, false, Some(Command::Use))
                .changed,
            Some(p)
        );
        assert!(player.pack.items.belt[0].is_none());
    }
    let click = aim([13, Y, 0], [12, Y, 0]);
    life.act(&mut w, &mut player, click, false, Some(Command::Use));
    life.tick(&mut w, &[]);
    assert_eq!(w.get(15, Y, 0), Block::LitWire);
    assert_eq!(w.get(18, Y, 0), Block::Stone);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    w.save(&path).unwrap();
    let mut w = World::load(&path).unwrap();
    let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    for _ in 0..3 {
        life.tick(&mut w, &[]);
    }
    assert_eq!(w.get(18, Y, 0), Block::PistonHeadEast);
    assert_eq!(w.get(19, Y, 0), Block::Stone);
    assert!(life.take_changes().contains(&[19, Y, 0]));
    life.act(&mut w, &mut player, click, false, Some(Command::Use));
    for _ in 0..3 {
        life.tick(&mut w, &[]);
    }
    assert_eq!(w.get(18, Y, 0), Block::Stone);
    assert_eq!(w.get(19, Y, 0), Block::Air);
}
#[test]
fn cart_consumes_item_obeys_one_rider_and_triggers_detector_across_chunk_border() {
    let (mut w, mut life, mut player) = (World::new(4), Life::default(), Explorer::default());
    for x in 6..=25 {
        w.set(x, Y - 1, 0, Block::Stone);
        let b = if x == 17 {
            Block::DetectorRail
        } else if (7..=15).contains(&x) {
            Block::PoweredRail
        } else {
            Block::Rail
        };
        w.set(x, Y, 0, b);
        life.machines
            .edit(&mut w, [x, Y, 0], [1., 0., 0.], [0, -1, 0]);
    }
    w.set(7, Y, 1, Block::Lever);
    life.machines
        .edit(&mut w, [7, Y, 1], [1., 0., 0.], [0, -1, 0]);
    life.machines.interact(&mut w, [7, Y, 1], 0);
    life.tick(&mut w, &[]);
    assert_eq!(w.get(15, Y, 0), Block::ActiveRail);
    let mut look = aim([7, Y, 0], [7, Y + 1, 0]);
    look.feet = [5.0, Y as f32, 0.5];
    look.direction = [0.91, -0.4146, 0.];
    player.pack.items.belt[0] = Some(Stack::one(328));
    life.act(&mut w, &mut player, look, false, Some(Command::Use));
    assert!(player.pack.items.belt[0].is_none());
    life.act(&mut w, &mut player, look, false, Some(Command::Use));
    player.mount.expect("use boards the cart");
    let cart = life.fleet.views().next().unwrap().id;
    assert!(life.fleet.board(cart, life.time).is_none());
    let mut detected = false;
    for _ in 0..38 {
        life.tick(&mut w, &[look.feet]);
        let seat = life
            .act(&mut w, &mut player, look, false, None)
            .teleport
            .unwrap();
        look.feet = seat;
        detected |= w.get(17, Y, 0) == Block::ActiveDetectorRail;
    }
    assert!(detected);
    assert!(look.feet[0] > 17.);
    let mount = player.mount;
    life.act(&mut w, &mut player, look, false, Some(Command::Use));
    assert_eq!(player.mount, mount);
    life.act(&mut w, &mut player, look, false, Some(Command::Dismount));
    assert!(player.mount.is_none());
}
#[test]
fn boat_cargo_and_filled_map_survive_save() {
    let (mut w, mut life, mut player) = (World::new(2), Life::default(), Explorer::default());
    for x in 8..=40 {
        w.set(x, Y, 0, Block::Water);
    }
    let boat = life
        .fleet
        .launch(&mut w, VehicleKind::Boat, [8, Y, 0], [1., 0., 0.])
        .unwrap();
    let ticket = life.fleet.board(boat, 0).unwrap();
    w.set(9, Y, 2, Block::Rail);
    let cargo = life
        .fleet
        .launch(&mut w, VehicleKind::ChestCart, [9, Y, 2], [1., 0., 0.])
        .unwrap();
    assert!(life.fleet.store(cargo, 264, 0, 64));
    let feet = [10., Y as f32 + 1., 0.5];
    let mut pos = feet;
    for t in 1..=60 {
        pos = life.fleet.steer(ticket, [1., 0., 0.], true, t).unwrap();
        life.fleet.tick(&mut w, &mut life.machines, &[pos], t);
    }
    assert!(pos[0] > 16.);
    player.pack.items.belt[0] = Some(Stack::one(358));
    life.act(
        &mut w,
        &mut player,
        Aim {
            feet,
            ..aim([8, Y, 0], [8, Y + 1, 0])
        },
        false,
        None,
    );
    assert_eq!(player.chart.len(), (WINDOW * WINDOW) as usize);
    assert!(player.chart.iter().any(|&color| color != 0));
    let mut loaded: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    assert_eq!(loaded.fleet.unload(cargo), Some((264, 0, 1)));
    assert!(loaded.fleet.views().any(|v| v.id == boat && v.at[0] > 16.));
    let chart = player.chart.clone();
    loaded.act(
        &mut w,
        &mut player,
        Aim {
            feet,
            ..aim([8, Y, 0], [8, Y + 1, 0])
        },
        false,
        None,
    );
    assert_eq!(chart, player.chart);
}

#[test]
fn a_thrown_pearl_returns_only_its_owner_to_the_first_solid_impact() {
    let (mut w, mut life, mut owner, mut observer) = (
        World::new(5),
        Life::default(),
        Explorer::default(),
        Explorer::default(),
    );
    owner.owner = 9;
    observer.owner = 10;
    let aim = Aim {
        feet: [10.5, 119., 0.5],
        direction: [1., 0., 0.],
        slot: 0,
        hit: None,
        can_place: false,
    };
    for y in 115..124 {
        w.set(16, y, 0, Block::Stone);
    }
    owner.pack.items.belt[0] = Some(Stack::one(368));
    life.act(&mut w, &mut owner, aim, false, Some(Command::Use));
    assert!(owner.pack.items.belt[0].is_none());
    let saved = serde_json::to_vec(&life).unwrap();
    let mut life: Life = serde_json::from_slice(&saved).unwrap();
    for _ in 0..15 {
        life.tick(&mut w, &[aim.feet]);
    }
    assert!(
        life.act(&mut w, &mut observer, aim, false, None)
            .teleport
            .is_none()
    );
    let destination = life
        .act(&mut w, &mut owner, aim, false, None)
        .teleport
        .unwrap();
    assert!((15.0..16.).contains(&destination[0]));
    assert_eq!(owner.vitals.health, 15);
}

#[test]
fn saddle_equips_a_pig_and_its_rider_follows_the_animals_own_route() {
    let (mut w, mut life, mut rider, mut second) = (
        World::new(13),
        Life::default(),
        Explorer::default(),
        Explorer::default(),
    );
    rider.owner = 11;
    second.owner = 12;
    let aim = Aim {
        feet: [10., 119., 0.5],
        direction: [0.90, -0.435, 0.],
        slot: 0,
        hit: None,
        can_place: false,
    };
    life.entities.push(serde_json::from_value(serde_json::json!({"id":77,"at":[12.,119.,0.5],"health":10,"age":0,"body":{"Creature":"Pig"}})).unwrap());
    for x in 6..17 {
        for z in -3..4 {
            w.set(x, 118, z, Block::Stone);
        }
    }
    rider.pack.items.belt[0] = Some(Stack::one(329));
    life.act(&mut w, &mut rider, aim, false, Some(Command::Use));
    assert!(rider.pack.items.belt[0].is_none());
    life.act(&mut w, &mut rider, aim, false, Some(Command::Use));
    assert!(rider.mount.is_some());
    life.act(&mut w, &mut second, aim, false, Some(Command::Use));
    assert!(second.mount.is_none());
    for _ in 0..8 {
        life.tick(&mut w, &[aim.feet]);
        life.act(&mut w, &mut rider, aim, false, None);
    }
    let pig = life.entities.iter().find(|e| e.id == 77).unwrap().at;
    assert_ne!(pig, [12., 119., 0.5]);
    assert_eq!(
        life.act(&mut w, &mut rider, aim, false, None).teleport,
        Some([pig[0], pig[1] + 1., pig[2]])
    );
    let seated = Aim {
        feet: [pig[0], pig[1] + 1., pig[2]],
        ..aim
    };
    life.act(&mut w, &mut rider, seated, false, Some(Command::Use));
    assert!(rider.mount.is_some());
    let exit = life.act(&mut w, &mut rider, seated, false, Some(Command::Dismount));
    assert!(rider.mount.is_none());
    assert_eq!(exit.teleport.unwrap()[1], 119.);
}

#[test]
fn legacy_gauge_is_no_longer_craftable_but_placed_copies_still_work() {
    use rustcraft_survival::{CraftGrid, life::Body, placement};
    let mut grid = CraftGrid::default();
    for (i, id) in [(0, 20), (1, 20), (3, 331), (4, 5)] {
        grid.slots[i] = Some(Stack::one(id));
    }
    let mut w = World::with_generator(64, rustcraft_voxel::Generator::Landmarks);
    let mut life = Life::default();
    let mut player = Explorer::default();
    let lamp = Stack::one(123);
    assert_eq!(grid.collect(false, &mut player.pack.items), None);
    player.pack.items.belt[0] = Some(lamp);
    w.set(16, Y - 1, 0, Block::Stone);
    let pos = [16, Y, 0];
    let target = aim([16, Y - 1, 0], pos);
    assert_eq!(
        life.act(&mut w, &mut player, target, false, Some(Command::Use))
            .changed,
        Some(pos)
    );
    assert_eq!(player.pack.items.belt[0], None);
    for level in 0..=15 {
        let b = Block::tideglass(level);
        assert_eq!(b.emission(), level);
        assert_eq!(placement::pick(b), Some(lamp));
        assert!(rustcraft_voxel::shape::at(b, [Block::Air; 4], true).full());
    }
    for x in 12..16 {
        w.set(x, Y - 1, 0, Block::Stone);
        w.set(
            x,
            Y,
            0,
            if x == 12 {
                Block::Lever
            } else {
                Block::RedstoneWire
            },
        );
        life.machines
            .edit(&mut w, [x, Y, 0], [1., 0., 0.], [0, -1, 0]);
    }
    life.machines.interact(&mut w, [12, Y, 0], 0);
    life.tick(&mut w, &[target.feet]);
    assert_eq!(w.get(16, Y, 0), Block::Tideglass13);
    assert_eq!(w.light_at([16, Y + 1, 0], 0), 12);
    let hit = aim(pos, [16, Y, 1]);
    for _ in 0..64 {
        if life
            .act(&mut w, &mut player, hit, true, None)
            .changed
            .is_some()
        {
            break;
        }
    }
    assert_eq!(w.get(16, Y, 0), Block::Air);
    assert_eq!(life.machines.signal(pos), 0);
    let drops: Vec<_> = life
        .entities
        .iter()
        .filter_map(|e| {
            if let Body::Drop(s) = e.body {
                Some(s)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(drops, [lamp]);
    for _ in 0..25 {
        life.tick(&mut w, &[[16.5, Y as f32, 0.5]]);
        life.tick_actor(&mut w, &mut player, [16.5, Y as f32, 0.5], false);
    }
    assert_eq!(player.pack.items.belt[0], Some(lamp));
}

#[test]
fn pistons_face_the_player_and_push_on_the_same_axis_after_reload() {
    use rustcraft_survival::placement::{pick, target};
    use rustcraft_voxel::player::Player;
    for (id, first) in [(29, 289), (33, 295)] {
        for (index, d) in [
            [1, 0, 0],
            [-1, 0, 0],
            [0, 1, 0],
            [0, -1, 0],
            [0, 0, 1],
            [0, 0, -1],
        ]
        .into_iter()
        .enumerate()
        {
            let mut w = World::new(41);
            let mut life = Life::default();
            let mut actor = Explorer::default();
            let mut player = Player::in_world(&w);
            let at = |i| [15 + i * d[0], Y + i * d[1], 15 + i * d[2]];
            let [x, y, z] = at(-1);
            w.set(x, y, z, Block::Stone);
            let [dx, dy, dz] = d.map(|v| v as f32);
            player.relocate([
                15.5 + 3. * dx,
                Y as f32 + 0.5 + 3. * dy - 1.62,
                15.5 + 3. * dz,
            ]);
            player.yaw = (-dx).atan2(dz);
            player.pitch = (-dy).atan2(dx.hypot(dz));
            let stack = Stack::one(id);
            actor.pack.items.belt[0] = Some(stack);
            let ray = target(&mut w, &player, Some(stack)).unwrap();
            assert_eq!(ray.hit, (at(-1), at(0)));
            let use_aim = Aim {
                feet: player.feet,
                direction: player.forward().into(),
                slot: 0,
                hit: Some(ray.hit),
                can_place: ray.clear_of(&player),
            };
            let action = life.act_from(
                &mut w,
                &mut actor,
                use_aim,
                false,
                Some(Command::Use),
                Some(&player),
            );
            assert_eq!(action.changed, Some(at(0)));
            assert_eq!(actor.pack.items.belt[0], None);
            let base = w.get(15, Y, 15);
            assert_eq!(base.device_front(), Some(d), "{id} {d:?}");
            assert_eq!(base.state_id(), first + index as u16);
            assert_eq!(pick(base), Some(stack));
            w.set(x, y, z, Block::Lever);
            life.machines.edit(&mut w, at(-1), [1., 0., 0.], [0, -1, 0]);
            let [a, b, c] = at(1);
            w.set(a, b, c, Block::Stone);
            let mut bytes = Vec::new();
            w.snapshot().write_to(&mut bytes).unwrap();
            let mut w = World::from_bytes(&bytes).unwrap();
            let mut life: Life =
                serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
            assert_eq!(w.get(15, Y, 15), base);
            for t in [0, 3] {
                assert!(life.machines.interact(&mut w, at(-1), t));
                life.machines.tick(&mut w, t);
                let pulled = t == 3 && id == 29;
                let [u, v, r] = at(2);
                assert_eq!(
                    w.get(u, v, r),
                    if pulled { Block::Air } else { Block::Stone }
                );
                assert_eq!(
                    w.get(a, b, c),
                    if t == 0 {
                        Block::piston_head(d)
                    } else if pulled {
                        Block::Stone
                    } else {
                        Block::Air
                    }
                );
            }
        }
    }
}

#[test]
fn piston_recipes_and_legacy_parts_keep_distinct_inventory_paths() {
    use rustcraft_survival::{CraftGrid, creative, placement};
    let mut grid = CraftGrid {
        slots: [5, 5, 5, 4, 265, 4, 4, 331, 4].map(|id| Some(Stack::one(id))),
    };
    assert_eq!(grid.result(true), Some(Stack::one(33)));
    grid.slots = [None; 9];
    grid.slots[3] = Some(Stack::one(33));
    grid.slots[0] = Some(Stack::one(341));
    assert_eq!(grid.result(false), Some(Stack::one(29)));
    for id in [29, 33, 34, 36] {
        let stack = Stack::one(id);
        let saved: Stack = serde_json::from_slice(&serde_json::to_vec(&stack).unwrap()).unwrap();
        assert_eq!(saved, stack);
        let base = Block::from_launch_id(id).unwrap();
        let mut world = World::new(41);
        world.set(15, Y, 15, base);
        let mut bytes = Vec::new();
        world.snapshot().write_to(&mut bytes).unwrap();
        assert_eq!(World::from_bytes(&bytes).unwrap().get(15, Y, 15), base);
        let portable = matches!(id, 29 | 33);
        assert_eq!(
            creative::search("piston").any(|(_, s, _)| s.id == id && s.meta == 0 && s.count == 64),
            portable
        );
        assert_eq!(placement::pick(base), portable.then_some(stack));
        assert_eq!(placement::block(saved), portable.then_some(base));
    }
}

#[test]
fn dust_use_repeats_and_saved_dot_preserve_the_chosen_shape() {
    let (mut w, mut life, mut actor) = (World::new(814), Life::default(), Explorer::default());
    let wire = [8, Y, 0];
    let support = [8, Y - 1, 0];
    let use_wire = aim(wire, [7, Y, 0]);
    w.set(8, Y - 1, 0, Block::Stone);
    actor.pack.items.belt[0] = Some(Stack::one(331));
    let placed = life.act(
        &mut w,
        &mut actor,
        aim(support, wire),
        false,
        Some(Command::Use),
    );
    assert_eq!(placed.changed, Some(wire));
    assert_eq!(w.get(8, Y, 0), Block::RedstoneWire);
    life.act(&mut w, &mut actor, use_wire, false, Some(Command::Use));
    life.act(
        &mut w,
        &mut actor,
        use_wire,
        false,
        Some(Command::RepeatUse),
    );
    life.tick(&mut w, &[]);
    assert_eq!(w.get(8, Y, 0), Block::RedstoneDot);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    w.save(&path).unwrap();
    let mut w = World::load(&path).unwrap();
    let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    assert_eq!(w.get(8, Y, 0), Block::RedstoneDot);
    let mut view = rustcraft_voxel::player::Player::new(w.seed());
    view.feet = use_wire.feet;
    view.sneaking = true;
    actor.pack.items.belt[0] = Some(Stack::one(1));
    let placed = life.act_from(
        &mut w,
        &mut actor,
        use_wire,
        false,
        Some(Command::Use),
        Some(&view),
    );
    assert_eq!(placed.changed, Some([7, Y, 0]));
    assert_eq!(w.get(8, Y, 0), Block::RedstoneDot);
    life.act(&mut w, &mut actor, use_wire, false, Some(Command::Use));
    assert_eq!(w.get(8, Y, 0), Block::RedstoneWire);
}
