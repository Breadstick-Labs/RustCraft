use rustcraft_survival::{
    CraftGrid, Inventory, ItemSet, Stack, creative,
    life::{Aim, Body, Command, Explorer, Life},
    placement,
    progress::Mode,
};
use rustcraft_voxel::{Block, Block::*, World, lighting, shape};

const CELL: [i32; 3] = [15, 116, 0];
const AIM: Aim = Aim {
    feet: [15.5, 116., 3.5],
    direction: [0., -0.43, -0.9],
    slot: 3,
    hit: Some((CELL, [15, 116, 1])),
    can_place: true,
};

fn drops(life: &Life) -> Vec<Stack> {
    let mut items: Vec<_> = life
        .entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) => Some(s),
            _ => None,
        })
        .collect();
    items.sort_by_key(|s| s.id);
    items
}

fn reload(world: &mut World, life: &mut Life) {
    let mut bytes = Vec::new();
    world.snapshot().write_to(&mut bytes).unwrap();
    *world = World::from_bytes(&bytes).unwrap();
    *life = serde_json::from_slice(&serde_json::to_vec(life).unwrap()).unwrap();
}

#[test]
fn three_bricks_make_one_empty_pot_at_the_table() {
    let mut grid = CraftGrid::default();
    for i in [0, 2, 4] {
        grid.slots[i] = Some(Stack::one(336));
    }
    let mut pack = Inventory::default();
    assert_eq!(grid.result(false), None);
    assert_eq!(grid.collect(true, &mut pack), Some(Stack::one(249)));
    assert_eq!(grid.slots, [None; 9]);
    assert_eq!(pack.belt[0], Some(Stack::one(249)));
    assert_eq!(creative::key(1297), Some("flower_pot"));
    for i in [3, 5, 7] {
        grid.slots[i] = Some(Stack::one(336));
    }
    assert_eq!(grid.result(true), Some(Stack::one(249)));
    grid.slots[7] = Some(Stack::one(45));
    assert_ne!(grid.result(true), Some(Stack::one(249)));
}

#[test]
fn only_empty_pots_are_portable_and_every_pose_has_a_low_solid_body() {
    let pot = Stack::one(249);
    let palette = creative::search("")
        .filter(|(_, s, _)| s.id == 249)
        .collect::<Vec<_>>();
    assert_eq!(
        palette,
        [(1297, Stack { count: 64, ..pot }, "Flower Pot".to_owned())]
    );
    assert_eq!(placement::block(pot), Some(FlowerPot));
    assert_eq!(placement::pick(FlowerPot), Some(pot));
    assert!(ItemSet::Copper.palette(1297).is_none());
    for meta in [0, 1, 16, u64::MAX] {
        let stack = Stack { meta, ..pot };
        let value = serde_json::to_value(stack).unwrap();
        assert_eq!(stack.valid(), meta == 0);
        assert_eq!(placement::block(stack).is_some(), meta == 0);
        assert_eq!(serde_json::from_value::<Stack>(value).is_ok(), meta == 0);
    }
    let mut seen = 0;
    for &b in Block::ALL.iter().filter(|b| b.is_flower_pot()) {
        seen += 1;
        assert_eq!(b.variant(), 0);
        assert!(!b.ticks_as_plant() && !b.can_waterlog());
        assert_eq!((lighting::opacity(b), b.emission()), (0, 0));
        for collision in [false, true] {
            let bounds = shape::at(b, [Air; 4], collision).bounds().unwrap();
            assert_eq!((bounds.min, bounds.max), ([5, 0, 5], [11, 6, 11]));
        }
    }
    assert_eq!(seen, 40);
}

#[test]
fn placement_over_air_survives_support_loss_in_both_modes() {
    for mode in [Mode::Survival, Mode::Creative] {
        for support in [[16, 116, 0], [15, 115, 0]] {
            let mut world = World::new(43);
            let mut life = Life::default();
            let mut actor = Explorer::default();
            actor.mode = mode;
            actor.pack.items.belt[3] = Some(Stack::one(249));
            let place = Aim {
                hit: Some((support, CELL)),
                ..AIM
            };
            life.change(&mut world, support, Stone);
            life.change(&mut world, CELL, Bricks);
            assert_eq!(
                life.act(&mut world, &mut actor, place, false, Some(Command::Use))
                    .changed,
                None
            );
            assert_eq!(actor.pack.items.belt[3], Some(Stack::one(249)));
            life.change(&mut world, CELL, Air);
            assert_eq!(
                life.act(&mut world, &mut actor, place, false, Some(Command::Use))
                    .changed,
                Some(CELL)
            );
            assert_eq!(
                actor.pack.items.belt[3],
                (mode == Mode::Creative).then_some(Stack::one(249))
            );
            life.change(&mut world, support, Air);
            life.tick(&mut world, &[AIM.feet]);
            reload(&mut world, &mut life);
            assert_eq!(world.get(15, 116, 0), FlowerPot);
            life.act(&mut world, &mut actor, AIM, true, None);
            assert_eq!(world.get(15, 116, 0), Air);
            assert!(
                drops(&life)
                    .into_iter()
                    .eq((mode == Mode::Survival).then_some(Stack::one(249)))
            );
        }
    }
}

fn lifecycle(id: u16, meta: u64, filled: Block) {
    let plant = Stack { id, meta, count: 1 };
    assert!(creative::search("").any(|(_, s, _)| (s.id, s.meta) == (id, meta)));
    assert_eq!(filled.potted_plant(), placement::block(plant));
    assert_eq!(placement::pick(filled), Some(plant));
    for mode in [Mode::Survival, Mode::Creative] {
        let mut world = World::new(43);
        let mut life = Life::default();
        let mut actor = Explorer::default();
        actor.mode = mode;
        life.change(&mut world, CELL, FlowerPot);
        actor.pack.items.belt[3] = Some(plant);
        let click = |life: &mut Life, world: &mut World, a: &mut Explorer| {
            life.act(world, a, AIM, false, Some(Command::Use)).changed
        };
        assert_eq!(click(&mut life, &mut world, &mut actor), Some(CELL));
        assert_eq!(
            actor.pack.items.belt[3],
            (mode == Mode::Creative).then_some(plant)
        );
        assert_eq!(world.get(15, 116, 0), filled);
        assert_eq!(actor.journal.used.get(&id), Some(&1));
        let repeat = life.act(&mut world, &mut actor, AIM, false, Some(Command::RepeatUse));
        assert_eq!(repeat.changed, None);
        assert_eq!(world.get(15, 116, 0), filled);
        let mut visitor = Explorer::default();
        let other = Stack::one(if id == 37 { 39 } else { 37 });
        visitor.pack.items.belt[3] = Some(other);
        assert_eq!(click(&mut life, &mut world, &mut visitor), None);
        assert_eq!(visitor.pack.items.belt[3], Some(other));
        assert!(visitor.journal.used.is_empty());
        assert_eq!(world.get(15, 116, 1), Air);
        reload(&mut world, &mut life);
        assert_eq!(world.get(15, 116, 0), filled);
        if mode == Mode::Creative {
            actor.pack.items.belt[3] = None;
            life.act(&mut world, &mut actor, AIM, false, Some(Command::PickBlock));
            assert_eq!(actor.pack.items.belt[3], Some(plant));
            actor.pack.items.belt[3] = None;
        }
        assert_eq!(click(&mut life, &mut world, &mut actor), Some(CELL));
        assert_eq!(actor.pack.items.belt[3], Some(plant));
        assert_eq!(world.get(15, 116, 0), FlowerPot);
        assert!(drops(&life).is_empty());
        assert_eq!(actor.journal.used.get(&id), Some(&1));
        assert_eq!(click(&mut life, &mut world, &mut actor), Some(CELL));
        assert_eq!(actor.journal.used.get(&id), Some(&2));
        reload(&mut world, &mut life);
        life.act(&mut world, &mut actor, AIM, true, None);
        assert_eq!(world.get(15, 116, 0), Air);
        assert_eq!(
            actor.pack.items.belt[3],
            (mode == Mode::Creative).then_some(plant)
        );
        if mode == Mode::Creative {
            assert!(drops(&life).is_empty());
        } else {
            let mut expected = [plant, Stack::one(249)];
            expected.sort_by_key(|s| s.id);
            assert_eq!(drops(&life), expected);
        }
    }
}

macro_rules! cases {
    ($($name:ident: $id:literal, $meta:literal => $filled:ident,)+) => {
        $(#[test] fn $name() { lifecycle($id, $meta, $filled); })+
    };
}
cases! {
    potted_torchflower: 4370, 0 => PottedTorchflower,
    potted_closed_eyeblossom: 4305, 0 => PottedClosedEyeblossom,
    potted_open_eyeblossom: 4306, 0 => PottedOpenEyeblossom,
    potted_dandelion: 37, 0 => PottedDandelion,
    potted_acacia_sapling: 6, 4 => PottedAcaciaSapling,
    potted_azalea_bush: 191, 0 => PottedAzaleaBush,
    potted_bamboo: 203, 0 => PottedBamboo,
    potted_birch_sapling: 6, 2 => PottedBirchSapling,
    potted_cactus: 81, 0 => PottedCactus,
    potted_cherry_sapling: 6, 7 => PottedCherrySapling,
    potted_dark_oak_sapling: 6, 5 => PottedDarkOakSapling,
    potted_dead_bush: 32, 0 => PottedDeadBush,
    potted_fern: 31, 2 => PottedFern,
    potted_flowering_azalea_bush: 192, 0 => PottedFloweringAzaleaBush,
    potted_jungle_sapling: 6, 3 => PottedJungleSapling,
    potted_mangrove_propagule: 6, 6 => PottedMangrovePropagule,
    potted_oak_sapling: 6, 0 => PottedOakSapling,
    potted_pale_oak_sapling: 6, 8 => PottedPaleOakSapling,
    potted_poplar_sapling: 6, 9 => PottedPoplarSapling,
    potted_spruce_sapling: 6, 1 => PottedSpruceSapling,
    potted_brown_mushroom: 39, 0 => PottedBrownMushroom,
    potted_crimson_fungus: 158, 0 => PottedCrimsonFungus,
    potted_crimson_roots: 158, 2 => PottedCrimsonRoots,
    potted_red_mushroom: 40, 0 => PottedRedMushroom,
    potted_warped_fungus: 158, 1 => PottedWarpedFungus,
    potted_warped_roots: 158, 3 => PottedWarpedRoots,
    potted_allium: 250, 0 => PottedAllium,
    potted_azure_bluet: 250, 1 => PottedAzureBluet,
    potted_blue_orchid: 250, 2 => PottedBlueOrchid,
    potted_cornflower: 250, 3 => PottedCornflower,
    potted_golden_dandelion: 250, 4 => PottedGoldenDandelion,
    potted_lily_of_the_valley: 250, 5 => PottedLilyOfTheValley,
    potted_orange_tulip: 250, 6 => PottedOrangeTulip,
    potted_oxeye_daisy: 250, 7 => PottedOxeyeDaisy,
    potted_pink_tulip: 250, 8 => PottedPinkTulip,
    potted_poppy: 250, 9 => PottedPoppy,
    potted_red_tulip: 250, 10 => PottedRedTulip,
    potted_white_tulip: 250, 11 => PottedWhiteTulip,
    potted_wither_rose: 250, 12 => PottedWitherRose,
}

#[test]
fn non_plant_removal_gives_one_item_even_when_the_inventory_is_full() {
    for (mode, full) in [
        (Mode::Survival, false),
        (Mode::Survival, true),
        (Mode::Creative, false),
        (Mode::Creative, true),
    ] {
        let mut world = World::new(43);
        let mut life = Life::default();
        let mut actor = Explorer::default();
        actor.mode = mode;
        let stone = Some(Stack {
            count: 64,
            ..Stack::one(1)
        });
        actor.pack.items.belt.fill(stone);
        if full {
            actor.pack.items.bag.fill(stone);
        }
        life.change(&mut world, CELL, PottedDandelion);
        assert_eq!(
            life.act(&mut world, &mut actor, AIM, false, Some(Command::Use))
                .changed,
            Some(CELL)
        );
        assert_eq!(world.get(15, 116, 0), FlowerPot);
        assert_eq!(world.get(15, 116, 1), Air);
        assert_eq!(actor.pack.items.belt, [stone; 9]);
        assert!(actor.journal.used.is_empty());
        assert_eq!(
            actor.pack.items.bag[0],
            if full { stone } else { Some(Stack::one(37)) }
        );
        let mut second = Explorer::default();
        life.act(&mut world, &mut second, AIM, false, Some(Command::Use));
        assert_eq!(second.pack.items, Inventory::default());
        reload(&mut world, &mut life);
        assert!(drops(&life).into_iter().eq(full.then_some(Stack::one(37))));
    }
}

#[test]
fn a_grass_tuft_or_sprouts_cannot_stand_in_for_fern_or_roots() {
    let mut world = World::new(43);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    life.change(&mut world, CELL, FlowerPot);
    for (id, meta) in [(31, 1), (158, 4), (37, 1), (31, 18)] {
        let stack = Stack { id, meta, count: 2 };
        actor.pack.items.belt[3] = Some(stack);
        life.act(&mut world, &mut actor, AIM, false, Some(Command::Use));
        assert_eq!(world.get(15, 116, 0), FlowerPot);
        assert_eq!(actor.pack.items.belt[3], Some(stack));
    }
}

#[test]
fn water_washes_out_both_items_lava_destroys_them_and_falling_sand_breaks() {
    for source in [Water, Lava, Sand] {
        let mut world = World::new(43);
        let mut life = Life::default();
        life.rules.spawn_animals = false;
        life.rules.spawn_monsters = false;
        life.change(&mut world, [15, 115, 0], Stone);
        life.change(&mut world, CELL, PottedCherrySapling);
        life.change(
            &mut world,
            [15, if source == Sand { 119 } else { 117 }, 0],
            source,
        );
        for _ in 0..35 {
            life.tick(&mut world, &[AIM.feet]);
        }
        let b = world.get(15, 116, 0);
        match source {
            Water => {
                assert!(b.is_water());
                assert_eq!(
                    drops(&life),
                    [
                        Stack {
                            meta: 7,
                            ..Stack::one(6)
                        },
                        Stack::one(249)
                    ]
                );
            }
            Lava => {
                assert_eq!(b, FlowingLava);
                assert!(drops(&life).is_empty());
            }
            _ => {
                assert_eq!(b, PottedCherrySapling);
                assert_eq!(drops(&life), [Stack::one(12)]);
            }
        }
    }
}

#[test]
fn a_piston_breaks_the_pot_and_returns_its_exact_contents() {
    let mut world = World::new(43);
    let mut life = Life::default();
    let lever = [13, 116, 0];
    world.set(13, 115, 0, Stone);
    for (p, b) in [([14, 116, 0], Piston), (lever, Lever)] {
        world.set(p[0], p[1], p[2], b);
        life.machines.edit(&mut world, p, [1., 0., 0.], [0, -1, 0]);
    }
    life.change(&mut world, CELL, PottedWarpedRoots);
    assert!(life.machines.interact(&mut world, lever, 0));
    life.tick(&mut world, &[AIM.feet]);
    assert!(world.get(15, 116, 0).is_piston_head());
    assert_eq!(world.get(16, 116, 0), Air);
    assert_eq!(
        drops(&life),
        [
            Stack {
                meta: 3,
                ..Stack::one(158)
            },
            Stack::one(249)
        ]
    );
}

#[test]
fn a_repeated_use_cannot_spend_the_second_plant_or_reach_a_distant_pot() {
    let mut world = World::new(43);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    life.change(&mut world, CELL, FlowerPot);
    let plants = Stack {
        count: 2,
        ..Stack::one(37)
    };
    actor.pack.items.belt[3] = Some(plants);
    let distant = Aim {
        feet: [15., 116., 9.],
        ..AIM
    };
    for (aim, target, count) in [(distant, None, 2), (AIM, Some(CELL), 1), (AIM, None, 1)] {
        assert_eq!(
            life.act(&mut world, &mut actor, aim, false, Some(Command::Use))
                .changed,
            target
        );
        assert_eq!(actor.pack.items.belt[3], Some(Stack { count, ..plants }));
        assert_eq!(
            world.get(15, 116, 0),
            if count == 2 {
                FlowerPot
            } else {
                PottedDandelion
            }
        );
        assert_eq!(world.get(15, 116, 1), Air);
        assert!(drops(&life).is_empty());
    }
}

#[test]
fn visitors_without_pots_cannot_take_contents_or_edit_a_proxy() {
    for (mode, command, pose, held) in [
        (Mode::Survival, Command::Use, PottedAzaleaBush, None),
        (
            Mode::Survival,
            Command::Use,
            FlowerPot,
            Some(Stack::one(37)),
        ),
        (
            Mode::Creative,
            Command::PickBlock,
            FlowerPot,
            Some(Stack::one(1)),
        ),
        (Mode::Creative, Command::PickBlock, PottedDandelion, None),
    ] {
        let mut world = World::new(43);
        let mut life = Life::default();
        let mut actor = Explorer::default();
        actor.mode = mode;
        actor.item_set = ItemSet::Original;
        actor.pack.items.belt[3] = held;
        life.change(&mut world, CELL, pose);
        let before = actor.pack.items.clone();
        let out = life.act(&mut world, &mut actor, AIM, false, Some(command));
        assert_eq!(actor.pack.items, before);
        assert_eq!(out.changed, None);
        assert_eq!(world.get(15, 116, 0), pose);
        assert_eq!(
            life.act(&mut world, &mut actor, AIM, true, None).changed,
            None
        );
        assert_eq!(world.get(15, 116, 0), pose);
        assert!(actor.journal.mined.is_empty());
        assert!(actor.journal.used.is_empty());
        assert!(drops(&life).is_empty());
    }
}

#[test]
fn sneaking_prioritizes_held_blocks_but_empty_hands_still_remove_the_plant() {
    let mut world = World::new(43);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    let mut player = rustcraft_voxel::player::Player::new(43);
    player.feet = AIM.feet;
    player.sneaking = true;
    let adjacent = [15, 116, 1];
    life.change(&mut world, CELL, PottedDandelion);
    // The rim is too low to support a torch on the block above it.
    let above = Aim {
        hit: Some((CELL, [15, 117, 0])),
        ..AIM
    };
    actor.pack.items.belt[3] = Some(Stack::one(50));
    let out = life.act_from(
        &mut world,
        &mut actor,
        above,
        false,
        Some(Command::Use),
        Some(&player),
    );
    assert_eq!(out.changed, None);
    assert_eq!(world.get(15, 117, 0), Air);
    assert_eq!(actor.pack.items.belt[3], Some(Stack::one(50)));
    assert!(actor.journal.used.is_empty());
    actor.pack.items.belt[3] = Some(Stack::one(1));
    let mut click = |world: &mut World, actor: &mut Explorer| {
        life.act_from(world, actor, AIM, false, Some(Command::Use), Some(&player))
            .changed
    };
    assert_eq!(click(&mut world, &mut actor), Some(adjacent));
    assert_eq!(world.get(15, 116, 1), Stone);
    assert_eq!(world.get(15, 116, 0), PottedDandelion);
    assert_eq!(actor.pack.items.belt[3], None);
    assert_eq!(actor.journal.used.get(&1), Some(&1));
    world.set(15, 116, 1, Air);
    assert_eq!(click(&mut world, &mut actor), Some(CELL));
    assert_eq!(actor.pack.items.belt[3], Some(Stack::one(37)));
    assert_eq!(world.get(15, 116, 0), FlowerPot);
}

#[test]
fn malformed_or_unsupported_pot_stacks_cannot_place_even_on_repeat() {
    for (item_set, count) in [
        (ItemSet::Current, 0),
        (ItemSet::Current, 65),
        (ItemSet::Copper, 1),
    ] {
        let mut world = World::new(43);
        let mut life = Life::default();
        let mut actor = Explorer::default();
        actor.item_set = item_set;
        let pot = Some(Stack {
            count,
            ..Stack::one(249)
        });
        actor.pack.items.belt[3] = pot;
        life.change(&mut world, CELL, Stone);
        for cmd in [Command::Use, Command::RepeatUse] {
            let out = life.act(&mut world, &mut actor, AIM, false, Some(cmd));
            assert_eq!(out.changed, None);
            assert_eq!(world.get(15, 116, 1), Air);
            assert_eq!(actor.pack.items.belt[3], pot);
            assert!(actor.journal.used.is_empty());
        }
    }
}

#[test]
fn every_pot_stops_a_low_ray_and_silk_drops_the_contents_only_once() {
    let mut pick = Stack::one(278);
    let silk = (0..512)
        .filter_map(|seed| rustcraft_survival::enchant::roll(278, 30, seed))
        .find(|spells| spells.level(33) == 1)
        .unwrap();
    pick.enchant(silk);
    let mut player = rustcraft_voxel::player::Player::new(43);
    player.yaw = 0.;
    for &pose in Block::ALL.iter().filter(|b| b.is_flower_pot()) {
        let mut world = World::new(43);
        let mut life = Life::default();
        let mut actor = Explorer::default();
        actor.pack.items.belt[3] = Some(pick);
        life.change(&mut world, CELL, pose);
        life.change(&mut world, [15, 116, -1], Stone);
        player.feet = [15.5, 114.6, 3.5];
        assert_eq!(player.target(&mut world).unwrap().cell.to_array(), CELL);
        player.feet[1] += 0.25;
        assert_eq!(
            player.target(&mut world).unwrap().cell.to_array(),
            [15, 116, -1]
        );
        for _ in 0..2 {
            life.act(&mut world, &mut actor, AIM, true, None);
        }
        let mut expected = vec![Stack::one(249)];
        if let Some(plant) = pose.potted_plant() {
            expected.push(placement::pick(plant).unwrap());
            expected.sort_by_key(|s| s.id);
        }
        assert_eq!(drops(&life), expected, "{pose:?}");
        assert_eq!(actor.pack.items.belt[3], Some(pick));
        assert_eq!(actor.journal.mined.get(&249), Some(&1));
        assert_eq!(actor.journal.mined.len(), 1);
    }
}
