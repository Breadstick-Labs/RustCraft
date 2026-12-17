use super::*;

#[test]
fn downward_spill_stays_on_the_accessible_side_of_the_floor() {
    let p = [15, 110, 15];
    let switch = [15, 111, 15];
    let mut world = World::new(915);
    for x in 12..=18 {
        for z in 12..=20 {
            for y in 106..=114 {
                world.set(x, y, z, if y == 109 { Block::Stone } else { Block::Air });
            }
        }
    }
    for stack in [
        Stack {
            id: 35,
            meta: 11,
            count: 1,
        },
        Stack {
            id: 373,
            meta: 8193,
            count: 1,
        },
    ] {
        let mut life = Life::default();
        life.rules.spawn_animals = false;
        life.rules.spawn_monsters = false;
        for (pos, b) in [(p, Block::Dispenser), (switch, Block::Lever)] {
            world.set(pos[0], pos[1], pos[2], b);
            life.machines
                .edit(&mut world, pos, [0., -1., 0.], [0, -1, 0]);
        }
        assert!(life.machines.load_dispenser(
            &mut world,
            p,
            stack.id,
            stack.meta,
            crate::item(stack.id).unwrap().limit
        ));
        life.machines.interact(&mut world, switch, 0);
        let mut actor = Explorer::default();
        let mut player = Player::in_world(&world);
        player.relocate([15.5, 110., 18.5]);
        player.yaw = 0.;
        for t in 1..=40 {
            life.tick_players(&mut world, [(&actor, &player)]);
            if t == 5 {
                for _ in 0..2 {
                    life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
                }
            }
            player.step(&mut world, [0., 1.].into(), false, 0.05);
            life.tick_avatar(&mut world, &mut actor, &mut player, true);
            let held = actor
                .pack
                .items
                .belt
                .iter()
                .chain(&actor.pack.items.bag)
                .flatten()
                .filter(|&&s| s == stack)
                .count();
            let drops = life
                .entities
                .iter()
                .filter(|e| matches!(e.body,Body::Drop(s) if s==stack))
                .count();
            assert_eq!(held + drops, usize::from(t >= 5));
            assert_eq!(held, usize::from(t >= 14));
        }
        assert_eq!(world.get(15, 109, 15), Block::Stone);
    }
}

#[test]
fn only_a_blocked_downward_outlet_redirects_the_new_stack() {
    let mut world = World::new(915);
    let q = [15, 109, 15];
    let down = [0, -1, 0];
    for b in [Block::Air, Block::Water, Block::Rail] {
        world.set(15, 109, 15, b);
        assert_eq!(loose_outlet(&mut world, q, down), center(q));
    }
    world.set(15, 111, 15, Block::Air);
    for b in [Block::Stone, Block::Chest, Block::Slab] {
        world.set(15, 109, 15, b);
        assert_eq!(loose_outlet(&mut world, q, down), center([15, 111, 15]));
        for dir in [[1, 0, 0], [0, 1, 0], [0, 0, 0]] {
            assert_eq!(loose_outlet(&mut world, q, dir), center(q));
        }
    }
    world.set(15, 111, 15, Block::Stone);
    assert_eq!(loose_outlet(&mut world, q, down), center([15, 110, 15]));
}

#[test]
fn dispenser_hatches_only_the_selected_species_in_front_and_consumes_one_egg() {
    let mut world = World::new(915);
    // Skip the opening tick's natural spawns.
    let mut life = Life {
        time: 10,
        ..Life::default()
    };
    let p = [15, 110, 15];
    let switch = [15, 111, 15];
    for (pos, b) in [(p, Block::Dispenser), (switch, Block::Lever)] {
        world.set(pos[0], pos[1], pos[2], b);
        life.machines
            .edit(&mut world, pos, [0., 0., -1.], [0, -1, 0]);
    }
    for z in 13..=17 {
        world.set(15, 109, z, Block::Stone);
    }
    assert!(life.machines.load_dispenser(&mut world, p, 383, 91, 64));
    life.machines.interact(&mut world, switch, 0);
    for _ in 0..5 {
        life.tick(&mut world, &[[15.5, 110., 18.5]]);
    }
    assert_eq!(life.entities.len(), 1);
    let sheep = &life.entities[0];
    assert!(matches!(sheep.body, Body::Creature(Creature::Sheep)));
    assert_eq!(cell(sheep.at), [15, 110, 14]);
    life.machines.interact(&mut world, switch, 0);
    for _ in 0..5 {
        life.tick(&mut world, &[[15.5, 110., 18.5]]);
    }
    life.machines.interact(&mut world, switch, 0);
    for _ in 0..5 {
        life.tick(&mut world, &[[15.5, 110., 18.5]]);
    }
    assert_eq!(life.entities.len(), 1);
}
