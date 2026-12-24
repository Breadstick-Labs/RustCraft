use rustcraft_survival::{
    Slot, Stack,
    life::{Aim, Body, Command, Explorer, Life},
    placement,
};
use rustcraft_voxel::{Block, Block::*, Generator, World, player::Player};

fn pile(block: Block, count: u8) -> Stack {
    Stack {
        count,
        ..Stack::one(block.launch_id())
    }
}

fn aim(player: &Player) -> Aim {
    Aim {
        feet: player.feet,
        direction: player.forward().into(),
        slot: player.slot,
        hit: None,
        can_place: false,
    }
}

fn drops(life: &Life) -> Vec<Stack> {
    life.entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(stack) => Some(stack),
            _ => None,
        })
        .collect()
}

#[test]
fn gallery_floors_supply_both_polished_and_brick_recipes() {
    let mut world = World::with_generator(64, Generator::Trials);
    let mut life = Life::default();
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    let mut player = Player::in_world(&world);
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = Some(Stack::one(257)); // Plain iron pickaxe.

    // Two rows of exposed gallery floor in the same column. Stand on each
    // block and let gravity take the player down one block to the drop.
    for (x, z0, raw, polished, bricks, slot) in [
        (-272, -319, Sulfur, PolishedSulfur, SulfurBricks, 1),
        (-269, -310, Cinnabar, PolishedCinnabar, CinnabarBricks, 2),
    ] {
        let index = usize::from(slot);
        for i in 0..4_u8 {
            let z = z0 + i32::from(i);
            let cell = [x, -36, z];
            assert_eq!(world.block_state(cell), raw, "{cell:?}");
            assert_eq!(world.get(x, -35, z), Air);
            assert_eq!(world.get(x, -34, z), Air);
            player.relocate([x as f32 + 0.5, -35., z as f32 + 0.5]);
            player.pitch = -1.5;
            let before = actor.pack.items.belt[index];
            for tick in 1..=18 {
                player.step(&mut world, Default::default(), false, 0.05);
                life.tick_players(&mut world, [(&actor, &player)]);
                life.tick_avatar(&mut world, &mut actor, &mut player, false);
                if tick <= 8 {
                    assert!(player.grounded());
                    let target =
                        placement::target(&mut world, &player, actor.pack.items.belt[0]).unwrap();
                    assert_eq!(target.hit.0, cell);
                    let out = life.act_from(
                        &mut world,
                        &mut actor,
                        Aim {
                            hit: Some(target.hit),
                            ..aim(&player)
                        },
                        true,
                        (tick == 1).then_some(Command::Attack),
                        Some(&player),
                    );
                    assert_eq!(out.changed, (tick == 8).then_some(cell));
                }
                if tick == 8 {
                    assert_eq!(world.block_state(cell), Air);
                    assert_eq!(drops(&life), [pile(raw, 1)]);
                }
                if tick < 18 {
                    assert_eq!(actor.pack.items.belt[index], before);
                }
            }
            assert!(player.grounded());
            assert!(drops(&life).is_empty());
            assert_eq!(actor.pack.items.belt[index], Some(pile(raw, i + 1)));
        }

        for result in [polished, bricks] {
            for command in [
                Command::Inventory,
                Command::Click(Slot::Belt(slot), false),
                Command::Click(Slot::Grid(0), true),
                Command::Click(Slot::Grid(1), true),
                Command::Click(Slot::Grid(3), true),
                Command::Click(Slot::Grid(4), true),
                Command::Click(Slot::CraftResult, false),
                Command::Close,
            ] {
                life.act(&mut world, &mut actor, aim(&player), false, Some(command));
            }
            assert_eq!(actor.pack.items.belt[index], Some(pile(result, 4)));
            assert_eq!(actor.pack.cursor, None);
            assert_eq!(actor.pack.grid.slots, [None; 9]);
        }
    }
    let items = &actor.pack.items;
    assert_eq!(items.belt[0].unwrap().damage(), 8);
    assert_eq!(items.belt[1], Some(pile(SulfurBricks, 4)));
    assert_eq!(items.belt[2], Some(pile(CinnabarBricks, 4)));
    assert!(
        items.belt[3..]
            .iter()
            .chain(&items.bag)
            .all(Option::is_none)
    );
}
