//! Every material, including transient machine states, must survive a world
//! round trip. Separately exercise every Creative building stack as a player.
use rustcraft_survival::{
    Stack, creative,
    life::{Aim, Body, Command, Explorer, Life, Station},
    placement,
    progress::Mode,
};
use rustcraft_voxel::{Block, World};

fn aim(hit: [i32; 3], adjacent: [i32; 3]) -> Aim {
    Aim {
        feet: [0.5, 110., 2.5],
        direction: [0., -0.5, -0.866],
        slot: 0,
        hit: Some((hit, adjacent)),
        can_place: true,
    }
}

fn round_trip(world: &World) -> World {
    let mut bytes = Vec::new();
    world.snapshot().write_to(&mut bytes).unwrap();
    World::from_bytes(&bytes).unwrap()
}

#[test]
fn every_registered_state_persists_and_has_a_consistent_pick_result() {
    let mut world = World::new(64);
    let cell = |i: usize| [i as i32 % 16, 110, i as i32 / 16];
    for (i, &block) in Block::ALL.iter().enumerate() {
        let [x, y, z] = cell(i);
        world.set(x, y, z, block);
    }
    let mut world = round_trip(&world);
    let mut actor = Explorer::default();
    actor.mode = Mode::Creative;
    let mut life = Life::default();
    for (i, &block) in Block::ALL.iter().enumerate() {
        let [x, y, z] = cell(i);
        assert_eq!(world.get(x, y, z), block);
        let mut target = aim(cell(i), [x, y + 1, z]);
        target.feet = [x as f32 + 0.5, y as f32, z as f32 + 2.5];
        actor.pack.items.belt[0] = None;
        life.act(
            &mut world,
            &mut actor,
            target,
            false,
            Some(Command::PickBlock),
        );
        let picked = actor.pack.items.belt[0];
        if matches!(block.launch_id(), 0 | 8..=11 | 34 | 36 | 51 | 90 | 119) {
            assert!(picked.is_none(), "{block:?}");
        } else {
            assert!(picked.is_some_and(Stack::valid), "{block:?} -> {picked:?}");
        }
        assert_eq!(world.get(x, y, z), block);
    }
    println!(
        "Checked {} saved block states and their pick behavior",
        Block::ALL.len()
    );
}

#[test]
fn every_creative_building_stack_places_picks_and_breaks_without_consumption() {
    let mut world = World::new(64);
    let mut checked = 0;
    for (index, stack, name) in creative::search("") {
        assert!(stack.valid(), "{name}");
        let Some(expected) = placement::block(stack) else {
            assert!(stack.id > 122, "Unmapped building stack {name}");
            continue;
        };
        let mut life = Life::default();
        let mut actor = Explorer::default();
        actor.mode = Mode::Creative;
        for x in -1..=1 {
            for z in -1..=1 {
                for y in 109..=112 {
                    world.set(x, y, z, if y == 109 { Block::Dirt } else { Block::Air });
                }
            }
        }
        let p = [0, 110, 0];
        let support = if matches!(expected.launch_id(), 65 | 96) {
            world.set(0, 110, -1, Block::Stone);
            [0, 110, -1]
        } else {
            [0, 109, 0]
        };
        let target = aim(support, p);
        for cmd in [
            Command::Inventory,
            Command::CreativeSlot(index),
            Command::Close,
        ] {
            life.act(&mut world, &mut actor, target, false, Some(cmd));
        }
        let out = life.act(&mut world, &mut actor, target, false, Some(Command::Use));
        let placed = world.get(0, 110, 0);
        assert_eq!(out.changed, Some(p), "Use {name}, got {placed:?}");
        assert_eq!(placed.launch_id(), expected.launch_id(), "{name}");
        assert_eq!(placed.variant(), expected.variant(), "{name}");
        assert_eq!(actor.pack.items.belt[0], Some(stack), "{name}");
        assert!(matches!(actor.station, Station::Closed));
        actor.pack.items.belt[0] = None;
        let target = aim(p, [0, 110, 1]);
        life.act(
            &mut world,
            &mut actor,
            target,
            false,
            Some(Command::PickBlock),
        );
        let picked = actor.pack.items.belt[0].unwrap_or_else(|| panic!("Pick {name}"));
        assert_eq!((picked.id, picked.meta), (stack.id, stack.meta), "{name}");
        life.act(&mut world, &mut actor, target, true, Some(Command::Attack));
        assert_eq!(world.get(0, 110, 0), Block::Air, "Break {name}");
        checked += 1;
    }
    assert!(checked > 100);
    println!(
        "Checked {checked} building stacks out of {} Creative entries",
        creative::PALETTE.len()
    );
}

#[test]
fn using_flint_and_steel_on_tnt_starts_one_visible_saved_countdown() {
    for mode in [Mode::Creative, Mode::Survival] {
        let mut world = World::new(64);
        let mut life = Life::default();
        let mut actor = Explorer::default();
        actor.mode = mode;
        world.set(0, 110, 0, Block::Tnt);
        world.set(0, 109, 0, Block::Dirt);
        world.set(0, 110, 1, Block::Air);
        let mut target = aim([0, 110, 0], [0, 110, 1]);
        target.can_place = false;
        actor.pack.items.belt[0] = Some(Stack::one(318));
        life.act(&mut world, &mut actor, target, false, Some(Command::Use));
        assert_eq!(world.get(0, 110, 0), Block::Tnt);
        actor.pack.items.belt[0] = Some(Stack::one(259));
        let out = life.act(&mut world, &mut actor, target, false, Some(Command::Use));
        assert_eq!(out.changed, Some([0, 110, 0]));
        assert_eq!(world.get(0, 110, 0), Block::Air);
        assert_eq!(world.get(0, 110, 1), Block::Air);
        assert_eq!(
            actor.pack.items.belt[0].unwrap().damage(),
            u16::from(mode == Mode::Survival)
        );
        assert!(life.take_changes().contains(&[0, 110, 0]));
        for t in 0..80 {
            if t == 40 {
                life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
                world = round_trip(&world);
            }
            let views = life.visible(target.feet);
            assert_eq!(
                views
                    .iter()
                    .filter(|e| matches!(e.body, Body::PrimedTnt(n) if n==80-t))
                    .count(),
                1
            );
            assert!(life.blasts().is_empty());
            life.tick(&mut world, &[target.feet]);
        }
        assert_eq!(life.blasts().len(), 1);
        assert_eq!(life.blast_effects(target.feet), [(80, [0, 110, 0])]);
        assert!(life.blast_effects([60., 110., 0.]).is_empty());
        assert_eq!(world.get(0, 109, 0), Block::Air);
        assert!(
            !life
                .visible(target.feet)
                .iter()
                .any(|e| matches!(e.body, Body::PrimedTnt(_)))
        );
        for _ in 0..9 {
            life.tick(&mut world, &[target.feet]);
        }
        assert!(life.blasts().is_empty());
        assert_eq!(life.blast_effects(target.feet), [(80, [0, 110, 0])]);
        life.tick(&mut world, &[target.feet]);
        assert!(life.blast_effects(target.feet).is_empty());
    }
}
