use rustcraft_voxel::{
    Block, World,
    machines::{Cell, Effect, Machines},
    vehicles::{Fleet, VehicleKind},
};

fn place(world: &mut World, machines: &mut Machines, cell: Cell, block: Block, attachment: Cell) {
    world.set(cell[0], cell[1], cell[2], block);
    machines.edit(world, cell, [1., 0., 0.], attachment);
}

#[test]
fn overdue_tnt_survives_reload_and_finishes_once_in_ignition_order() {
    let mut w = World::new(111);
    let mut m = Machines::default();
    let mut expected = Vec::new();
    for i in 0..150 {
        let p = [i % 15 - 7, 119, i / 15 - 5];
        place(&mut w, &mut m, p, Block::Tnt, [0, -1, 0]);
        let player = (i % 3 != 1).then_some(i as u64);
        assert!(m.prime_from(&mut w, p, u64::from(i >= 140), player));
        expected.push((p, player));
    }
    m.tick(&mut w, 79);
    assert!(m.take_effects().is_empty());
    let mut seen = Vec::new();
    for tick in 80..=83 {
        m.tick(&mut w, tick);
        for effect in m.take_effects() {
            let Effect::Blast(b) = effect else {
                panic!("unexpected effect")
            };
            seen.push((b.at, b.player));
        }
        assert_eq!(seen.len(), expected.len().min((tick as usize - 79) * 64));
        if tick == 80 {
            m = serde_json::from_slice(&serde_json::to_vec(&m).unwrap()).unwrap();
        }
    }
    assert_eq!(seen, expected);
}

#[test]
fn separate_fuses_in_one_cell_keep_their_owners_through_reload_and_chaining() {
    let mut w = World::new(3);
    let mut m = Machines::default();
    let p = [15, 119, 0];
    let other = [17, 119, 0];
    for owner in [Some(0), None, Some(18)] {
        if owner.is_some() {
            place(&mut w, &mut m, p, Block::Tnt, [0, -1, 0]);
            assert!(m.prime_from(&mut w, p, 0, owner));
        } else {
            m.dispense_tnt(&mut w, p, 0);
        }
    }
    place(&mut w, &mut m, other, Block::Tnt, [0, -1, 0]);
    let saved = serde_json::to_value(&m).unwrap();
    assert_eq!(
        saved["fuses"]["80"][1],
        serde_json::json!(p),
        "bare legacy cell"
    );
    m = serde_json::from_value(saved).unwrap();
    m.assign_solo_fuses(41);
    assert!(m.primed(79).eq([(p, 1); 3]));
    m.tick(&mut w, 80);
    let players = m
        .take_effects()
        .into_iter()
        .filter_map(|effect| match effect {
            Effect::Blast(b) => Some((b.at, b.player)),
            _ => None,
        });
    assert!(players.eq([(p, Some(41)), (p, None), (p, Some(18))]));
    m = serde_json::from_slice(&serde_json::to_vec(&m).unwrap()).unwrap();
    m.tick(&mut w, 120);
    assert!(
        matches!(&m.take_effects()[..], [Effect::Blast(b)] if b.at == other && b.player == Some(41))
    );
    assert_eq!(m.primed(120).count(), 0);
}

#[test]
fn eight_inversions_in_the_launch_hundred_tick_window_burn_out_a_torch_across_reload() {
    let mut w = World::new(64);
    let mut m = Machines::default();
    let support = [15, 119, 0];
    let lever = [15, 120, 0];
    let torch = [16, 119, 0];
    place(&mut w, &mut m, support, Block::Stone, [0, -1, 0]);
    place(&mut w, &mut m, lever, Block::Lever, [0, -1, 0]);
    place(&mut w, &mut m, torch, Block::RedstoneTorch, [-1, 0, 0]);
    for t in 0..=114 {
        if (4..=91).contains(&t) && ((t - 4) % 12 == 0 || (t - 4) % 12 == 3) {
            m.interact(&mut w, lever, t);
        }
        m.tick(&mut w, t);
        if t == 8 {
            assert_eq!(w.get(16, 119, 0), Block::UnlitRedstoneTorch);
        }
        if t == 11 {
            assert_eq!(w.get(16, 119, 0), Block::RedstoneTorch);
        }
        if t == 92 {
            m = serde_json::from_slice(&serde_json::to_vec(&m).unwrap()).unwrap();
        }
        if (93..=106).contains(&t) {
            assert_eq!(m.signal(torch), 0, "At tick {t}");
        }
    }
    assert_eq!(m.signal(torch), 15);
}

#[test]
fn quasi_powered_piston_waits_for_a_neighbour_to_change() {
    let mut w = World::new(64);
    let mut m = Machines::default();
    place(&mut w, &mut m, [15, 118, 0], Block::Piston, [0, -1, 0]);
    place(&mut w, &mut m, [17, 119, 0], Block::Stone, [0, -1, 0]);
    place(&mut w, &mut m, [16, 119, 0], Block::Lever, [1, 0, 0]);
    m.tick(&mut w, 0);
    m.interact(&mut w, [16, 119, 0], 1);
    m.tick(&mut w, 1);
    assert_eq!(w.get(16, 118, 0), Block::Air);
    place(&mut w, &mut m, [15, 118, 1], Block::Stone, [0, -1, 0]);
    m.tick(&mut w, 2);
    assert_eq!(w.get(16, 118, 0), Block::PistonHeadEast);
    m.interact(&mut w, [16, 119, 0], 3);
    m.tick(&mut w, 3);
    assert_eq!(w.get(16, 118, 0), Block::PistonHeadEast);
    place(&mut w, &mut m, [15, 118, 1], Block::Air, [0, -1, 0]);
    m.tick(&mut w, 4);
    assert_eq!(w.get(16, 118, 0), Block::Air);
}

#[test]
fn lever_routes_a_moving_furnace_cart_to_either_arm_of_a_junction() {
    for (power, sign) in [(false, 1.), (true, -1.)] {
        let mut w = World::new(64);
        let mut m = Machines::default();
        let mut fleet = Fleet::default();
        for x in -8..=8 {
            w.set(16 + x, 117, 0, Block::Rail);
        }
        for z in -5..0 {
            w.set(16, 117, z, Block::Rail);
        }
        place(&mut w, &mut m, [16, 118, 0], Block::Lever, [0, -1, 0]);
        if power {
            m.interact(&mut w, [16, 118, 0], 0);
        }
        m.tick(&mut w, 0);
        let id = fleet
            .launch(
                &mut w,
                VehicleKind::FurnaceCart,
                [16, 117, -4],
                [0., 0., 1.],
            )
            .unwrap();
        fleet.fuel(id, [0., 0., 1.]);
        for t in 1..40 {
            fleet.tick(&mut w, &mut m, &[[16., 118., 0.]], t);
        }
        let at = fleet.views().next().unwrap().at;
        assert!(sign * (at[0] - 16.5) > 2., "power {power}, cart at {at:?}");
    }
}

#[test]
fn shelter_shields_blocks_and_people_and_charged_blast_reaches_further() {
    let mut world = World::new(716);
    let mut machines = Machines::default();
    for y in 107..=123 {
        for z in -8..=8 {
            world.set(16, y, z, Block::Obsidian);
        }
    }
    world.set(17, 115, 0, Block::Glass);
    world.set(13, 115, 0, Block::Glass);
    let blast = machines.detonate(&mut world, [15, 115, 0], 4, 20);
    assert_eq!(world.get(13, 115, 0), Block::Air);
    assert_eq!(world.get(17, 115, 0), Block::Glass);
    assert_eq!(blast.damage(&mut world, [18.5, 115., 0.5]), 0);
    assert!(blast.damage(&mut world, [12.5, 115., 0.5]) > 0);
    let normal = machines.detonate(&mut world, [1, 115, 0], 3, 30);
    let charged = machines.detonate(&mut world, [1, 115, 0], 6, 30);
    let far = [-6., 115., 0.5];
    assert_eq!(normal.damage(&mut world, far), 0);
    assert!(charged.damage(&mut world, far) > 0);
}

#[test]
fn creeper_aborts_without_sight_and_resumes_its_saved_thirty_tick_fuse() {
    use rustcraft_survival::life::{Body, Creature, Explorer, Life};
    let mut world = World::new(543);
    for x in -2..7 {
        for z in -2..=2 {
            world.set(x, 118, z, Block::Obsidian);
        }
    }
    let mut life = Life::default();
    let target = [2.5, 119., 0.5];
    let origin = [0.5, 119., 0.5];
    life.entity(origin, Body::Creature(Creature::Creeper), 20);
    let id = life.entities[0].id;
    for _ in 0..12 {
        life.tick(&mut world, &[target]);
    }
    for y in 119..=122 {
        world.set(1, y, 0, Block::Obsidian);
    }
    for _ in 0..32 {
        life.tick(&mut world, &[target]);
    }
    assert!(life.entities.iter().any(|e| e.id == id));
    for y in 119..=122 {
        world.set(1, y, 0, Block::Air);
    }
    // The target is acquired on the first tick. Charging starts on the next.
    for _ in 0..16 {
        life.tick(&mut world, &[target]);
    }
    let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    for _ in 0..14 {
        life.tick(&mut world, &[target]);
    }
    assert!(life.entities.iter().any(|e| e.id == id));
    life.tick(&mut world, &[target]);
    assert!(life.entities.iter().all(|e| e.id != id));
    let mut actor = Explorer::default();
    life.tick_actor(&mut world, &mut actor, target, false);
    assert!(actor.vitals.health < 20);
}
