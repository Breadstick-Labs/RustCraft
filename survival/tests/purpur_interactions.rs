use rustcraft_survival::{
    ItemSet, Stack,
    life::{Aim, Body, Command, Explorer, Life, Station},
    progress::Mode,
    stonecutting::{Cut, Target},
};
use rustcraft_voxel::{Block, World};

const SITE: [i32; 3] = [16, 116, 0];
const AIM: Aim = Aim {
    feet: [16.5, 115., 2.5],
    direction: [0., 0., -1.],
    hit: Some((SITE, [16, 116, 1])),
    slot: 0,
    can_place: true,
};

fn reload(world: &World) -> World {
    let mut bytes = Vec::new();
    world.snapshot().write_to(&mut bytes).unwrap();
    World::from_bytes(&bytes).unwrap()
}

#[test]
fn stonecutter_requires_current_access_exact_purpur_input_and_a_full_pair() {
    let mut world = World::new(15);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    world.set(16, 116, 0, Block::Stonecutter);
    life.act(&mut world, &mut actor, AIM, false, Some(Command::Use));
    assert_eq!(actor.station, Station::Stonecutter(SITE));

    let block = Stack::one(4148);
    let pillar = Stack::one(4149);
    let pair = Stack {
        count: 2,
        ..Stack::one(4150)
    };
    let cut = |input, result| {
        Command::Cut(Cut {
            station: SITE,
            input,
            result,
            target: Target::Cursor,
        })
    };
    for (held, cmd) in [
        (pillar, cut(block, pair)),
        (pillar, cut(pillar, pair)),
        (block, cut(block, Stack::one(4150))),
        (block, cut(block, Stack::one(4153))),
    ] {
        actor.pack.grid.slots[0] = Some(held);
        life.act(&mut world, &mut actor, AIM, false, Some(cmd));
        assert_eq!(actor.pack.grid.slots[0], Some(held));
        assert_eq!(actor.pack.cursor, None);
    }
    actor.pack.grid.slots[0] = Some(block);
    let cmd = cut(block, pair);
    actor.item_set = ItemSet::Chest;
    life.act(&mut world, &mut actor, AIM, false, Some(cmd));
    assert_eq!(actor.pack.grid.slots[0], Some(block));
    assert_eq!(actor.pack.cursor, None);
    actor.item_set = ItemSet::Current;
    for _ in 0..2 {
        life.act(&mut world, &mut actor, AIM, false, Some(cmd));
        assert_eq!(actor.pack.grid.slots[0], None);
        assert_eq!(actor.pack.cursor, Some(pair));
    }
    assert_eq!(actor.journal.made[&4150], 2);
}

#[test]
fn adjacent_wet_halves_merge_by_identity_and_drop_two_after_reload() {
    let across = Aim {
        hit: Some(([15, 116, 0], SITE)),
        ..AIM
    };
    for (id, lower, upper, double) in [
        (
            4150,
            Block::WetPurpurSlab,
            Block::WetUpperPurpurSlab,
            Block::DoublePurpurSlab,
        ),
        (
            4153,
            Block::WetPetrifiedOakSlab,
            Block::WetUpperPetrifiedOakSlab,
            Block::DoublePetrifiedOakSlab,
        ),
    ] {
        for half in [lower, upper] {
            let mut world = World::new(65);
            let mut life = Life::default();
            let mut actor = Explorer::default();
            world.set(15, 116, 0, Block::PurpurBlock);
            world.set(16, 116, 0, half);
            for wrong in [
                Stack::one(138),
                Stack {
                    meta: 2,
                    ..Stack::one(44)
                },
                Stack::one(if id == 4150 { 4153 } else { 4150 }),
            ] {
                actor.pack.items.belt[0] = Some(wrong);
                life.act(&mut world, &mut actor, across, false, Some(Command::Use));
                assert_eq!(world.get(16, 116, 0), half);
                assert_eq!(actor.pack.items.belt[0], Some(wrong));
            }
            actor.pack.items.belt[0] = Some(Stack::one(id));
            life.act(&mut world, &mut actor, across, false, Some(Command::Use));
            assert_eq!(actor.pack.items.belt[0], None);
            assert_eq!(world.get(16, 116, 0), double);
            let mut world = reload(&world);
            let mut life = Life::default();
            actor.pack.items.belt[0] = Some(Stack::one(270));
            for _ in 0..30 {
                assert_eq!(world.get(16, 116, 0), double);
                life.act(&mut world, &mut actor, AIM, true, None);
            }
            assert_eq!(world.get(16, 116, 0), Block::Air);
            let drops = life.entities.iter().filter_map(|e| match e.body {
                Body::Drop(s) => Some(s),
                _ => None,
            });
            assert!(drops.eq([Stack {
                count: 2,
                ..Stack::one(id)
            }]));
        }
    }
}

#[test]
fn a_reloaded_purpur_stair_supports_a_torch_only_on_its_full_side() {
    let mut world = World::new(65);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    world.set(16, 115, 0, Block::PurpurPillarX);
    world.set(16, 116, 0, Block::Water);
    actor.pack.items.belt[0] = Some(Stack::one(4151));
    let above = Aim {
        hit: Some(([16, 115, 0], SITE)),
        ..AIM
    };
    life.act(&mut world, &mut actor, above, false, Some(Command::Use));
    let mut world = reload(&world);
    assert_eq!(world.get(16, 115, 0), Block::PurpurPillarX);
    assert_eq!(world.get(16, 116, 0), Block::WetPurpurStairsNorth);
    actor.pack.items.belt[0] = Some(Stack::one(50));
    for z in [1, -1] {
        let side = Aim {
            hit: Some((SITE, [16, 116, z])),
            ..AIM
        };
        life.act(&mut world, &mut actor, side, false, Some(Command::Use));
        let supported = z == -1;
        assert_eq!(actor.pack.items.belt[0].is_none(), supported);
        assert_eq!(
            world.get(16, 116, z).launch_id(),
            if supported { 50 } else { 0 }
        );
    }
    life.change(&mut world, SITE, Block::Air);
    for _ in 0..3 {
        life.tick(&mut world, &[AIM.feet]);
    }
    assert_eq!(world.get(16, 116, -1), Block::Air);
    assert_eq!(
        life.entities
            .iter()
            .filter(|e| matches!(e.body, Body::Drop(s) if s == Stack::one(50)))
            .count(),
        1
    );
}

#[test]
fn projected_blocks_cannot_be_picked_or_drained_by_legacy_players() {
    let mut world = World::new(7);
    for &state in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 4148..=4153))
    {
        let mut life = Life::default();
        let mut actor = Explorer::default();
        world.set(16, 116, 0, state);
        actor.item_set = ItemSet::Chest;
        actor.pack.items.belt[0] = Some(Stack::one(325));
        if state.is_waterlogged() {
            life.act(&mut world, &mut actor, AIM, false, Some(Command::Use));
            assert_eq!(world.get(16, 116, 0), state);
            assert_eq!(actor.pack.items.belt[0], Some(Stack::one(325)));
            actor.item_set = ItemSet::Current;
            life.act(&mut world, &mut actor, AIM, false, Some(Command::Use));
            assert_eq!(world.get(16, 116, 0), state.with_waterlogged(false));
            assert_eq!(actor.pack.items.belt[0], Some(Stack::one(326)));
            life.act(&mut world, &mut actor, AIM, false, Some(Command::Use));
            assert_eq!(world.get(16, 116, 0), state);
            assert_eq!(actor.pack.items.belt[0], Some(Stack::one(325)));
            actor.item_set = ItemSet::Chest;
        }
        actor.mode = Mode::Creative;
        life.act(&mut world, &mut actor, AIM, false, Some(Command::PickBlock));
        assert_eq!(actor.pack.items.belt[0], Some(Stack::one(325)));
        actor.item_set = ItemSet::Current;
        life.act(&mut world, &mut actor, AIM, false, Some(Command::PickBlock));
        assert_eq!(
            actor.pack.items.belt[0],
            Some(Stack::one(state.launch_id()))
        );
    }
}
