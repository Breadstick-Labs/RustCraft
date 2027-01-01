//! Every material, including transient machine states, must survive a world
//! round trip. Separately exercise every Creative building stack as a player.
use rustcraft_survival::{
    Stack, creative,
    life::{Aim, Body, Command, Explorer, Life, Station},
    placement,
    progress::Mode,
};
use rustcraft_voxel::{Block, Generator, World};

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
        assert_eq!(world.block_state([x, y, z]), block);
        assert_eq!(world.get(x, y, z), block.effective());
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
        if block.is_piston_head() {
            // No extension is registered in this world to supply a sticky base.
            assert_eq!(picked, Some(Stack::one(33)), "{block:?}");
        } else if matches!(
            block.launch_id(),
            0 | 8..=11 | 36 | 51 | 90 | 119 | 4229 | 4233 | 4382 | 4386 | 4389..=4400
        ) {
            assert!(picked.is_none(), "{block:?}");
        } else {
            assert!(picked.is_some_and(Stack::valid), "{block:?} -> {picked:?}");
        }
        assert_eq!(world.block_state([x, y, z]), block);
    }
    println!(
        "Checked {} saved block states and their pick behavior",
        Block::ALL.len()
    );
}

#[test]
fn every_building_stack_handles_obstruction_and_placement_in_both_modes() {
    let mut world = World::new(64);
    let mut checked = 0;
    for (index, stack, name) in creative::search("") {
        assert!(stack.valid(), "{name}");
        let Some(expected) = placement::block(stack) else {
            assert!(stack.id > 127, "Unmapped building stack {name}");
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
        match expected {
            Block::ChorusFlower | Block::ChorusPlant => {
                world.set(0, 109, 0, Block::EndStone);
            }
            Block::Wheat0
            | Block::Beetroots
            | Block::PitcherCrop
            | Block::TorchflowerCrop
            | Block::Carrots
            | Block::Potatoes
            | Block::MelonStem
            | Block::PumpkinStem => {
                world.set(0, 109, 0, Block::Farmland);
            }
            Block::SmallDripleaf => {
                world.set(0, 109, 0, Block::Clay);
            }
            Block::NetherWart => {
                world.set(0, 109, 0, Block::SoulSand);
            }
            Block::Cactus => {
                world.set(0, 109, 0, Block::Sand);
            }
            Block::SugarCane => {
                world.set(1, 109, 0, Block::Water);
            }
            Block::LilyPad | Block::Frogspawn => {
                world.set(0, 109, 0, Block::Water);
            }
            Block::BrownMushroom | Block::RedMushroom => {
                world.set(0, 109, 0, Block::Mycelium);
            }
            _ => {}
        }
        let ceiling = match expected {
            Block::WeepingVines => Some(Block::NetherWartBlock),
            Block::PaleHangingMoss
            | Block::HangingRoots
            | Block::SporeBlossom
            | Block::CaveVines => Some(Block::Stone),
            _ => None,
        };
        let support = if let Some(top) = ceiling {
            world.set(0, 111, 0, top);
            [0, 111, 0]
        } else if expected == Block::Cocoa {
            world.set(0, 110, -1, Block::JungleLog);
            [0, 110, -1]
        } else if matches!(expected.launch_id(), 65 | 96 | 106 | 247 | 4304) {
            world.set(0, 110, -1, Block::Stone);
            [0, 110, -1]
        } else {
            [0, 109, 0]
        };
        let place = aim(support, p);
        // Check the rejected action in Survival before Creative's free
        // placement can mask an accidental decrement.
        actor.mode = Mode::Survival;
        let one = Stack { count: 1, ..stack };
        actor.pack.items.belt[0] = Some(one);
        if let Some(top) = ceiling {
            // A solid floor alone cannot support a hanging plant.
            world.set(0, 111, 0, Block::Air);
            let out = life.act(
                &mut world,
                &mut actor,
                aim([0, 109, 0], p),
                false,
                Some(Command::Use),
            );
            assert_eq!(out.changed, None);
            assert_eq!(world.get(0, 110, 0), Block::Air);
            assert_eq!(actor.pack.items.belt[0], Some(one));
            world.set(0, 111, 0, top);
        }
        for (block, can_place) in [(Block::Stone, true), (Block::Air, false)] {
            world.set(0, 110, 0, block);
            let out = life.act(
                &mut world,
                &mut actor,
                Aim { can_place, ..place },
                false,
                Some(Command::Use),
            );
            assert_eq!(out.changed, None, "Blocked {name}");
            assert_eq!(world.get(0, 110, 0), block, "Blocked {name}");
            assert_eq!(actor.pack.items.belt[0], Some(one), "Lost {name}");
        }
        if expected.requires_water() {
            world.set(0, 110, 0, Block::Water);
        }
        actor.mode = Mode::Creative;
        for cmd in [
            Command::Inventory,
            Command::CreativeSlot(index),
            Command::Close,
        ] {
            life.act(&mut world, &mut actor, place, false, Some(cmd));
        }
        let out = life.act(&mut world, &mut actor, place, false, Some(Command::Use));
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
        let empty = if expected.requires_water() {
            Block::Water
        } else {
            Block::Air
        };
        assert_eq!(world.get(0, 110, 0), empty, "Break {name}");
        actor.mode = Mode::Survival;
        actor.pack.items.belt[0] = Some(one);
        let out = life.act(&mut world, &mut actor, place, false, Some(Command::Use));
        assert_eq!(out.changed, Some(p), "Survival use {name}");
        assert_eq!(world.get(0, 110, 0), placed, "Survival placement {name}");
        assert_eq!(actor.pack.items.belt[0], None, "Survival cost {name}");
        checked += 1;
    }
    assert!(checked > 100);
    println!(
        "Checked {checked} building stacks out of {} Creative entries",
        creative::PALETTE.len()
    );
}

#[test]
fn special_placement_items_use_the_selected_material_and_return_the_right_container() {
    for (id, support, expected) in [
        (323, Block::Stone, Block::StandingSign),
        (295, Block::Farmland, Block::Wheat0),
        (585, Block::Farmland, Block::Carrots),
        (181, Block::Stone, Block::SlimeBlock),
        (361, Block::Farmland, Block::PumpkinStem0),
        (362, Block::Farmland, Block::MelonStem0),
        (372, Block::SoulSand, Block::NetherWart),
        (326, Block::Stone, Block::Water),
        (327, Block::Stone, Block::Lava),
    ] {
        for mode in [Mode::Survival, Mode::Creative] {
            let mut world = World::with_generator(
                64,
                if id == 372 {
                    Generator::Nether
                } else {
                    Generator::Launch
                },
            );
            world.set(0, 109, 0, support);
            world.set(0, 110, 0, Block::Air);
            let mut life = Life::default();
            let mut actor = Explorer::default();
            actor.mode = mode;
            actor.pack.items.belt[0] = Some(Stack::one(id));
            let out = life.act(
                &mut world,
                &mut actor,
                aim([0, 109, 0], [0, 110, 0]),
                false,
                Some(Command::Use),
            );
            assert_eq!(out.changed, Some([0, 110, 0]), "Use {id}");
            assert_eq!(world.get(0, 110, 0), expected, "Item {id}");
            let remaining = match (mode, id) {
                (Mode::Creative, _) => Some(Stack::one(id)),
                (_, 326 | 327) => Some(Stack::one(325)),
                _ => None,
            };
            assert_eq!(actor.pack.items.belt[0], remaining, "Inventory after {id}");
        }
    }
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

#[test]
fn infested_masonry_places_and_picks_one_item_per_host_regardless_of_axis() {
    use Block::*;
    let mut world = World::new(64);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    let at = [0, 110, 0];
    for &expected in Block::ALL.iter().filter(|b| b.infested_host().is_some()) {
        let item = Stack::one(expected.launch_id());
        let support = match expected {
            InfestedDeepslateX => [-1, 110, 0],
            InfestedDeepslateZ => [0, 110, -1],
            _ => [0, 109, 0],
        };
        let [x, y, z] = support;
        world.set(x, y, z, Stone);
        let place = aim(support, at);
        actor.mode = Mode::Survival;
        actor.pack.items.belt[0] = Some(item);
        world.set(0, 110, 0, Stone);
        assert_eq!(
            life.act(&mut world, &mut actor, place, false, Some(Command::Use))
                .changed,
            None
        );
        assert_eq!(actor.pack.items.belt[0], Some(item));
        world.set(0, 110, 0, Air);
        assert_eq!(
            life.act(&mut world, &mut actor, place, false, Some(Command::Use))
                .changed,
            Some(at)
        );
        assert_eq!(actor.pack.items.belt[0], None);
        world = round_trip(&world);
        assert_eq!(world.get(0, 110, 0), expected);
        actor.mode = Mode::Creative;
        life.act(
            &mut world,
            &mut actor,
            aim(at, [0, 110, 1]),
            false,
            Some(Command::PickBlock),
        );
        assert_eq!(actor.pack.items.belt[0], Some(item));
        world.set(0, 110, 0, Air);
        assert_eq!(
            life.act(&mut world, &mut actor, place, false, Some(Command::Use))
                .changed,
            Some(at)
        );
        assert_eq!(world.get(0, 110, 0), expected);
        assert_eq!(actor.pack.items.belt[0], Some(item));
    }
}
