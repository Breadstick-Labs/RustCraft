use rustcraft_survival::{
    CraftGrid, Inventory, Stack, creative,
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

const FLOWERS: [(&str, Block, u8); 13] = [
    ("allium", Allium, 13),
    ("azure_bluet", AzureBluet, 7),
    ("blue_orchid", BlueOrchid, 12),
    ("cornflower", Cornflower, 4),
    ("golden_dandelion", GoldenDandelion, 11),
    ("lily_of_the_valley", LilyOfTheValley, 15),
    ("orange_tulip", OrangeTulip, 14),
    ("oxeye_daisy", OxeyeDaisy, 7),
    ("pink_tulip", PinkTulip, 9),
    ("poppy", Poppy, 1),
    ("red_tulip", RedTulip, 1),
    ("white_tulip", WhiteTulip, 7),
    ("wither_rose", WitherRose, 0),
];

fn flower(meta: u64) -> Stack {
    Stack {
        meta,
        ..Stack::one(250)
    }
}

#[test]
fn small_flower_stacks_are_distinct_from_legacy_rose() {
    assert_eq!(placement::block(Stack::one(38)), Some(Block::Rose));
    for (i, (key, b, dye)) in FLOWERS.into_iter().enumerate() {
        let plant = flower(i as u64);
        assert_eq!(creative::key(1298 + i), Some(key));
        assert!(
            creative::search("")
                .any(|(slot, s, _)| usize::from(slot) == 1298 + i
                    && s == Stack { count: 64, ..plant })
        );
        assert_eq!(placement::block(plant), Some(b));
        assert_eq!(placement::pick(b), Some(plant));
        assert_eq!(b.bee_plant(), b != GoldenDandelion);
        assert!(!b.in_flower_pot().unwrap().bee_plant());
        assert!(!b.is_solid() && !b.can_waterlog());
        assert_eq!((lighting::opacity(b), b.emission()), (0, 0));
        assert!(shape::at(b, [Air; 4], true).bounds().is_none());
        let bounds = shape::at(b, [Air; 4], false).bounds().unwrap();
        assert_eq!((bounds.min, bounds.max), ([5, 0, 5], [11, 10, 11]));
        let mut grid = CraftGrid::default();
        grid.slots[0] = Some(plant);
        assert_eq!(
            grid.collect(false, &mut Inventory::default()),
            Stack::dye(dye)
        );
        assert_eq!(grid.slots, [None; 9]);
        assert_eq!(b.variant() as usize, i);
    }
    for meta in [13, 15, 16, u64::MAX] {
        let invalid = flower(meta);
        assert!(!invalid.valid());
        assert!(placement::block(invalid).is_none());
        assert!(serde_json::from_value::<Stack>(serde_json::to_value(invalid).unwrap()).is_err());
    }
}

#[test]
fn golden_dandelion_requires_a_dandelion_and_eight_nuggets() {
    let mut grid = CraftGrid::default();
    grid.slots[0] = Some(Stack::one(371));
    grid.slots[4] = Some(Stack::one(37));
    assert_ne!(grid.result(true), Some(flower(4)));
    grid.slots.fill(Some(Stack::one(371)));
    grid.slots[4] = Some(Stack::one(38));
    assert_ne!(grid.result(true), Some(flower(4)));
    grid.slots[4] = Some(Stack::one(37));
    assert_eq!(grid.result(false), None);
    assert_eq!(
        grid.collect(true, &mut Inventory::default()),
        Some(flower(4))
    );
    assert_eq!(grid.slots, [None; 9]);
}

#[test]
fn ground_flowers_require_soil_and_return_the_exact_input() {
    let ground = [15, 115, 0];
    let place = Aim {
        hit: Some((ground, CELL)),
        ..AIM
    };
    for (i, (_, b, _)) in FLOWERS.into_iter().enumerate() {
        for mode in [Mode::Survival, Mode::Creative] {
            let mut world = World::new(43);
            let mut life = Life::default();
            let mut actor = Explorer::default();
            actor.mode = mode;
            let plant = flower(i as u64);
            actor.pack.items.belt[3] = Some(plant);
            for soil in [Sand, Stone, Netherrack, SoulSand] {
                if b == WitherRose && matches!(soil, Netherrack | SoulSand) {
                    continue;
                }
                life.change(&mut world, ground, soil);
                assert_eq!(
                    life.act(&mut world, &mut actor, place, false, Some(Command::Use))
                        .changed,
                    None,
                    "{b:?} on {soil:?}"
                );
                assert_eq!(actor.pack.items.belt[3], Some(plant));
            }
            let ground_block = match (b, mode) {
                (WitherRose, Mode::Survival) => Netherrack,
                (WitherRose, _) => SoulSand,
                (_, Mode::Creative) => Mud,
                _ => Grass,
            };
            life.change(&mut world, ground, ground_block);
            assert_eq!(
                life.act(&mut world, &mut actor, place, false, Some(Command::Use))
                    .changed,
                Some(CELL),
                "{b:?}"
            );
            assert_eq!(
                actor.pack.items.belt[3],
                (mode == Mode::Creative).then_some(plant)
            );
            reload(&mut world, &mut life);
            assert_eq!(world.get(15, 116, 0), b);
            if mode == Mode::Creative {
                actor.pack.items.belt[3] = None;
                life.act(&mut world, &mut actor, AIM, false, Some(Command::PickBlock));
                assert_eq!(actor.pack.items.belt[3], Some(plant));
            }
            life.act(&mut world, &mut actor, AIM, true, None);
            assert_eq!(world.get(15, 116, 0), Air);
            assert!(
                drops(&life)
                    .into_iter()
                    .eq((mode == Mode::Survival).then_some(plant))
            );
            life.change(&mut world, CELL, b);
            life.change(&mut world, ground, Air);
            life.tick(&mut world, &[AIM.feet]);
            assert_eq!(world.get(15, 116, 0), Air, "{b:?}");
            assert_eq!(
                drops(&life)
                    .iter()
                    .filter(|s| s.id == 250 && s.meta == i as u64)
                    .map(|s| s.count as usize)
                    .sum::<usize>(),
                1 + usize::from(mode == Mode::Survival),
                "{b:?}"
            );
        }
    }
}

#[test]
fn wither_rose_hurts_through_the_last_second_of_contact_only() {
    use rustcraft_survival::Difficulty;
    for (b, difficulty, mode, harmful) in [
        (WitherRose, Difficulty::Normal, Mode::Survival, true),
        (WitherRose, Difficulty::Peaceful, Mode::Survival, false),
        (WitherRose, Difficulty::Normal, Mode::Creative, false),
        (PottedWitherRose, Difficulty::Normal, Mode::Survival, false),
        (Poppy, Difficulty::Normal, Mode::Survival, false),
    ] {
        let mut world = World::new(43);
        let mut life = Life::default();
        life.rules.difficulty = difficulty;
        let mut a = Explorer::default();
        a.vitals.food = 10;
        a.mode = mode;
        life.change(&mut world, [15, 115, 0], Dirt);
        life.change(&mut world, CELL, b);
        reload(&mut world, &mut life);
        assert_eq!(world.has_wither_roses(), b == WitherRose);
        for t in 1..=50 {
            life.time = t;
            if t == 21 {
                life.change(&mut world, CELL, Air);
                assert!(!world.has_wither_roses());
                reload(&mut world, &mut life);
            }
            life.tick_actor(&mut world, &mut a, [15.5, 116., 0.5], false);
            let damage = if harmful { (t / 10).min(4) as u8 } else { 0 };
            assert_eq!(a.vitals.health, 20 - damage, "{b:?} tick {t}");
        }
    }
}

#[test]
fn grass_bone_meal_reaches_each_ordinary_flower_in_a_matching_biome() {
    use rustcraft_voxel::climate::Biome::*;
    let mut w = World::new(43);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    // Fixed soil sites one block below the target, in the current climate at tick zero.
    for (x, z, b, biome) in [
        (-674, -1596, Poppy, Ocean),
        (-1632, -255, WhiteTulip, Plains),
        (-752, 2953, RedTulip, Plains),
        (1597, -2803, OxeyeDaisy, Plains),
        (-399, -1949, PinkTulip, Plains),
        (184, 730, AzureBluet, Plains),
        (-1973, 1580, Cornflower, Plains),
        (-1406, -110, BlueOrchid, Swamp),
        (-2856, 352, OrangeTulip, DappledForest),
        (1078, -130, Allium, DappledForest),
        (-2056, -514, LilyOfTheValley, DappledForest),
    ] {
        assert_eq!(w.surface(x, z).biome, biome);
        let ground = [x, 115, z];
        life.change(&mut w, ground, Grass);
        life.change(&mut w, [x, 116, z], Air);
        let aim = Aim {
            feet: [x as f32 + 0.5, 116., z as f32 + 3.5],
            hit: Some((ground, [x, 116, z])),
            ..AIM
        };
        actor.pack.items.belt[3] = Some(Stack {
            meta: 15,
            ..Stack::one(351)
        });
        assert_eq!(
            life.act(&mut w, &mut actor, aim, false, Some(Command::Use))
                .changed,
            Some(ground),
            "{b:?}"
        );
        assert_eq!(actor.pack.items.belt[3], None);
        assert_eq!(w.get(x, 116, z), b);
    }
}

#[test]
fn empty_stacks_cannot_place_flowers_or_pots_or_fertilize_grass() {
    let ground = [15, 115, 0];
    let place = Aim {
        hit: Some((ground, CELL)),
        ..AIM
    };
    for mode in [Mode::Survival, Mode::Creative] {
        let meal = Stack {
            meta: 15,
            ..Stack::one(351)
        };
        for stack in (0..FLOWERS.len() as u64)
            .map(flower)
            .chain([Stack::one(249), meal])
        {
            let mut w = World::new(43);
            let mut life = Life::default();
            let mut actor = Explorer::default();
            actor.mode = mode;
            let empty = Stack { count: 0, ..stack };
            actor.pack.items.belt[3] = Some(empty);
            life.change(&mut w, ground, Grass);
            let out = life.act(&mut w, &mut actor, place, false, Some(Command::Use));
            assert_eq!(out.changed, None, "{empty:?} in {mode:?}");
            assert_eq!(w.get(15, 116, 0), Air);
            assert_eq!(actor.pack.items.belt[3], Some(empty));
            if empty.id == 250 {
                life.change(&mut w, CELL, FlowerPot);
                let out = life.act(&mut w, &mut actor, AIM, false, Some(Command::Use));
                assert_eq!(out.changed, None);
                assert_eq!(w.get(15, 116, 0), FlowerPot);
                assert_eq!(actor.pack.items.belt[3], Some(empty));
            }
        }
    }
}
