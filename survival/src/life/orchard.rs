use super::*;
use crate::{
    CraftGrid, Furnace,
    mining::{self, HarvestRoll},
    orchard::*,
    placement,
};

const P: Cell = [0, 112, -1];
const SOIL: Cell = [0, 111, -1];
const AIM: Aim = Aim {
    feet: [0.5, 112., 0.5],
    direction: [0., -1., 0.],
    slot: 0,
    hit: Some((SOIL, P)),
    can_place: true,
};

fn arena() -> World {
    let mut w = World::new(1438);
    for x in -2..=2 {
        for z in -2..=2 {
            w.set(x, 111, z, Block::Dirt);
            for y in 112..116 {
                w.set(x, y, z, Block::Air);
            }
        }
    }
    w
}

fn drops(l: &Life, id: u16) -> u8 {
    l.entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) if s.id == id => Some(s.count),
            _ => None,
        })
        .sum()
}

#[test]
fn portable_produce_and_recipes_distinguish_beans_from_dye() {
    for id in SWEET_BERRIES..=POISONOUS_POTATO {
        let s = Stack::one(id);
        assert!(s.valid());
        assert!(!Stack { meta: 1, ..s }.valid());
        assert_eq!(
            serde_json::from_str::<Stack>(&serde_json::to_string(&s).unwrap()).unwrap(),
            s
        );
    }
    for b in (0..4)
        .map(Block::sweet_berry_bush)
        .chain((0..12).map(|i| Block::cocoa(i % 4, i / 4)))
        .chain((0..8).map(Block::potatoes))
    {
        let id = match b.launch_id() {
            4253 => SWEET_BERRIES,
            4254 => COCOA_BEANS,
            4255 => POTATO,
            _ => unreachable!(),
        };
        assert_eq!(placement::pick(b), Some(Stack::one(id)));
        assert!(!Stack::one(b.launch_id()).valid());
        assert!(!placement::is_block_id(b.launch_id()));
    }
    let mut grid = CraftGrid::default();
    let beans = Some(Stack::one(COCOA_BEANS));
    grid.slots[1] = beans;
    let dye = Some(Stack {
        meta: 3,
        ..Stack::one(351)
    });
    assert_eq!(grid.result(true), dye);
    grid.slots[0] = Some(Stack::one(296));
    grid.slots[2] = grid.slots[0];
    assert_eq!(
        grid.result(true),
        Some(Stack {
            count: 8,
            ..Stack::one(357)
        })
    );
    grid.slots[1] = dye;
    assert_eq!(grid.result(true), None);
    assert_eq!(
        Furnace::result_for(Stack::one(POTATO)),
        Some(Stack::one(BAKED_POTATO))
    );
    assert_eq!(Furnace::result_for(Stack::one(POISONOUS_POTATO)), None);
    assert!(Creature::Pig.accepts_food(POTATO));
    assert!(!Creature::Pig.accepts_food(POISONOUS_POTATO));
}

#[test]
fn planting_meals_and_berry_picking_share_the_use_action() {
    let mut w = arena();
    let mut l = Life::default();
    let mut a = Explorer::default();
    a.pack.items.belt[0] = Some(Stack::one(SWEET_BERRIES));
    assert_eq!(
        l.act(&mut w, &mut a, AIM, false, Some(Command::Use))
            .changed,
        Some(P)
    );
    assert_eq!(at(&mut w, P), Block::SweetBerryBush);
    assert_eq!(a.pack.items.belt[0], None);
    let direct = Aim {
        hit: Some((P, [0, 113, -1])),
        ..AIM
    };
    for age in 1..=3 {
        a.pack.items.belt[0] = Some(Stack {
            meta: 15,
            ..Stack::one(351)
        });
        l.time += 1;
        l.act(&mut w, &mut a, direct, false, Some(Command::Use));
        assert_eq!(at(&mut w, P), Block::sweet_berry_bush(age));
        assert_eq!(a.pack.items.belt[0], None);
    }
    for age in [3, 2] {
        w.set(0, 112, -1, Block::sweet_berry_bush(age));
        l.time += 1;
        let before = drops(&l, SWEET_BERRIES);
        l.act(&mut w, &mut a, direct, false, Some(Command::Use));
        assert_eq!(at(&mut w, P), Block::SweetBerryBush1);
        assert!((age - 1..=age).contains(&(drops(&l, SWEET_BERRIES) - before)));
    }
    w.set(0, 112, -1, Block::Air);
    w.set(0, 111, -1, Block::Farmland);
    a.pack.items.belt[0] = Some(Stack::one(POTATO));
    l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
    assert_eq!(at(&mut w, P), Block::Potatoes);
    assert!(l.environment.fertilize(&mut w, P));
    assert!(matches!(at(&mut w, P).potato_age(), Some(2..=5)));
}

#[test]
fn cocoa_faces_only_horizontal_jungle_wood_and_retains_orientation() {
    for (turn, log) in [
        Block::JungleLog,
        Block::JungleWoodX,
        Block::StrippedJungleLogZ,
        Block::StrippedJungleWood,
    ]
    .into_iter()
    .enumerate()
    {
        let mut w = arena();
        let mut l = Life::default();
        let mut a = Explorer::default();
        let [x, _, z] = Block::cocoa(turn as u8, 0).support().unwrap();
        let support = [x, 112, z - 1];
        let aim = Aim {
            hit: Some((support, P)),
            feet: [2.5, 112., 1.5],
            ..AIM
        };
        a.pack.items.belt[0] = Some(Stack::one(COCOA_BEANS));
        w.set(0, 111, -1, log);
        assert!(
            l.act(&mut w, &mut a, AIM, false, Some(Command::Use))
                .changed
                .is_none()
        );
        w.set(x, 112, z - 1, Block::Log);
        assert!(
            l.act(&mut w, &mut a, aim, false, Some(Command::Use))
                .changed
                .is_none()
        );
        w.set(x, 112, z - 1, log);
        assert_eq!(
            l.act(&mut w, &mut a, aim, false, Some(Command::Use))
                .changed,
            Some(P),
            "{log:?}"
        );
        assert_eq!(a.pack.items.belt[0], None);
        let occupied = farming::FarmOccupants {
            user: Some([0.5, 112., -0.5]),
            ..Default::default()
        };
        assert!(!l.environment.feed_near(&mut w, 0, P, occupied));
        for age in 0..3 {
            assert_eq!(at(&mut w, P), Block::cocoa(turn as u8, age));
            assert_eq!(l.environment.fertilize(&mut w, P), age < 2);
        }
        l.change(&mut w, support, Block::Air);
        l.environment.tick(&mut w, 1, &[aim.feet]);
        l.release_detached(&mut w);
        assert_eq!(at(&mut w, P), Block::Air);
        assert_eq!(drops(&l, COCOA_BEANS), 3);
    }
}

#[test]
fn potatoes_need_eight_to_plant_and_nine_to_grow() {
    let mut w = World::with_generator(64, rustcraft_voxel::Generator::End);
    let mut env = crate::environment::Environment::default();
    w.set(0, 111, -1, Block::Farmland);
    assert!(!env.plant(&mut w, 0, P, Block::Potatoes));
    w.set(6, 112, -1, Block::Torch);
    assert_eq!(w.light_at(P, 0), 8);
    assert!(env.plant(&mut w, 0, P, Block::Potatoes));
    for t in 1..200 {
        env.plant_tick(&mut w, t, 18000, P);
    }
    assert_eq!(at(&mut w, P), Block::Potatoes);
    w.set(5, 112, -1, Block::Torch);
    assert_eq!(w.light_at(P, 0), 9);
    for t in 200..1200 {
        env.plant_tick(&mut w, t, 18000, P);
        if at(&mut w, P) == Block::Potatoes7 {
            break;
        }
    }
    assert_eq!(at(&mut w, P), Block::Potatoes7);
}

#[test]
fn darkness_halts_field_crops_but_pods_ripen_underground() {
    let mut w = World::with_generator(64, rustcraft_voxel::Generator::End);
    let mut env = crate::environment::Environment::default();
    for (start, end, ground) in [
        (Block::Cocoa, Block::Cocoa2North, Block::Dirt),
        (Block::Potatoes, Block::Potatoes7, Block::Farmland),
        (Block::SweetBerryBush, Block::SweetBerryBush3, Block::Dirt),
    ] {
        w.set(0, 112, -2, Block::JungleLog);
        w.set(0, 111, -1, ground);
        w.set(0, 112, -1, start);
        w.set(1, 112, -1, Block::Air);
        for t in 1..200 {
            env.plant_tick(&mut w, t, 18000, P);
        }
        assert_eq!(
            at(&mut w, P),
            if start == Block::Cocoa { end } else { start }
        );
        w.set(1, 112, -1, Block::Torch);
        for t in 200..1200 {
            env.plant_tick(&mut w, t, 18000, P);
            if at(&mut w, P) == end {
                break;
            }
        }
        assert_eq!(at(&mut w, P), end);
    }
}

#[test]
fn floods_pistons_shears_and_support_loss_use_the_mature_harvest() {
    for (b, id, range) in [
        (Block::SweetBerryBush1, SWEET_BERRIES, 0..=0),
        (Block::SweetBerryBush3, SWEET_BERRIES, 2..=3),
        (Block::Cocoa2North, COCOA_BEANS, 3..=3),
        (Block::Wheat6, 295, 1..=1),
        (Block::Wheat, 296, 1..=1),
        (Block::Carrots6, crate::alchemy::CARROT, 1..=1),
        (Block::Carrots7, crate::alchemy::CARROT, 2..=5),
        (Block::Potatoes6, POTATO, 1..=1),
        (Block::Potatoes7, POTATO, 2..=5),
        (Block::Beetroots3, BEETROOT, 1..=1),
        (Block::Beetroots2, BEETROOT_SEEDS, 1..=1),
        (Block::PitcherCrop2, PITCHER_POD, 1..=1),
        (Block::TorchflowerCrop1, TORCHFLOWER_SEEDS, 1..=1),
        (Block::Torchflower, 4370, 1..=1),
    ] {
        for method in ["water", "piston", "support", "shears", "tnt"] {
            let mut w = arena();
            let mut l = Life::default();
            w.set(0, 111, -1, Block::Farmland);
            if b.cocoa_age().is_some() && method != "support" {
                w.set(0, 112, -2, Block::JungleLog);
            }
            w.set(0, 112, -1, b);
            match method {
                "water" => assert_eq!(l.use_bucket(&mut w, P, 326), Some(325)),
                "tnt" => {
                    let blast = l.machines.detonate(&mut w, P, 4, l.time);
                    assert_eq!(blast.broken.get(&P), Some(&b));
                    l.apply_blast(&mut w, blast);
                }
                "shears" => {
                    let mut a = Explorer::default();
                    a.pack.items.belt[0] = Some(Stack::one(359));
                    let aim = Aim {
                        hit: Some((P, [0, 113, -1])),
                        ..AIM
                    };
                    for _ in 0..40 {
                        l.time += 1;
                        l.act(&mut w, &mut a, aim, true, None);
                        if at(&mut w, P) == Block::Air {
                            break;
                        }
                    }
                    assert_eq!(at(&mut w, P), Block::Air);
                }
                "piston" => {
                    for (x, block) in [(-2, Block::Lever), (-1, Block::Piston)] {
                        w.set(x, 112, -1, block);
                        l.machines
                            .edit(&mut w, [x, 112, -1], [1., 0., 0.], [-1, 0, 0]);
                    }
                    assert!(l.machines.interact(&mut w, [-2, 112, -1], 0));
                    l.tick(&mut w, &[]);
                    assert_eq!(at(&mut w, P), Block::PistonHeadEast);
                }
                _ => {
                    l.change(&mut w, SOIL, Block::Air);
                    l.environment.tick(&mut w, 1, &[AIM.feet]);
                    assert_eq!(at(&mut w, P), Block::Air);
                }
            }
            l.release_detached(&mut w);
            l.release_detached(&mut w);
            match b {
                Block::Wheat => assert!((1..=4).contains(&drops(&l, 295))),
                Block::Wheat6 => assert_eq!(drops(&l, 296), 0),
                Block::Beetroots3 => assert!((1..=4).contains(&drops(&l, BEETROOT_SEEDS))),
                Block::Beetroots2 => assert_eq!(drops(&l, BEETROOT), 0),
                Block::Potatoes6 => assert_eq!(drops(&l, POISONOUS_POTATO), 0),
                _ => {}
            }
            assert!(
                range.contains(&drops(&l, id)),
                "{b:?} {method} {:?}",
                l.entities
            );
        }
    }
}

#[test]
fn a_full_pack_leaves_the_harvest_until_one_root_can_be_replanted() {
    let id = crate::alchemy::CARROT;
    let mut w = arena();
    let mut l = Life::default();
    let mut a = Explorer::default();
    w.set(0, 111, -1, Block::Farmland);
    w.set(0, 112, -1, Block::Carrots7);
    l.environment.uproot(&mut w, 0, P, Block::Carrots7);
    l.release_detached(&mut w);
    let total = drops(&l, id);
    assert!((2..=5).contains(&total));
    let full = Some(Stack {
        count: 64,
        ..Stack::one(3)
    });
    a.pack.items.belt.fill(full);
    a.pack.items.bag.fill(full);
    for _ in 0..12 {
        l.tick(&mut w, &[AIM.feet]);
    }
    l.collect_drops(&mut a, AIM.feet);
    assert_eq!(drops(&l, id), total);
    a.pack.items.belt[0] = Some(Stack {
        count: 63,
        ..Stack::one(id)
    });
    l.collect_drops(&mut a, AIM.feet);
    assert_eq!(drops(&l, id), total - 1);
    assert_eq!(a.pack.items.belt[0].unwrap().count, 64);
    let out = l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
    assert_eq!(out.changed, Some(P));
    assert_eq!(at(&mut w, P), Block::Carrots);
    assert_eq!(a.pack.items.belt[0].unwrap().count, 63);
    a.pack.items.belt[1] = None;
    l.collect_drops(&mut a, AIM.feet);
    l.collect_drops(&mut a, AIM.feet);
    assert_eq!(drops(&l, id), 0);
    let count: u8 = a
        .pack
        .items
        .belt
        .iter()
        .flatten()
        .filter(|s| s.id == id)
        .map(|s| s.count)
        .sum();
    assert_eq!(count, 63 + total - 1);
}

#[test]
fn fortune_increases_produce_without_multiplying_pods_or_poison() {
    for level in 0..=3 {
        let magic = (0..20)
            .map(|i| crate::enchant::Enchantments((level as u64) << (3 * i)))
            .find(|e| e.level(35) == level)
            .unwrap();
        let mut total = 0;
        let mut poison = 0;
        for t in 0..12000 {
            let roll = HarvestRoll::new(200, t, P);
            let product = |b: Block| {
                let base = mining::harvest_state(b, 0, false, true).unwrap().drop;
                roll.product(b, b.crop_age().unwrap_or(0), magic, base)
            };
            assert_eq!(product(Block::Cocoa), Some(Stack::one(COCOA_BEANS)));
            assert_eq!(
                product(Block::Cocoa2West),
                Some(Stack {
                    count: 3,
                    ..Stack::one(COCOA_BEANS)
                })
            );
            assert_eq!(product(Block::SweetBerryBush1), None);
            for age in 2..=3 {
                let s = product(Block::sweet_berry_bush(age)).unwrap();
                assert_eq!(s.id, SWEET_BERRIES);
                assert!((age - 1..=age + level).contains(&s.count));
            }
            let seeds = product(Block::Beetroots3).unwrap();
            assert_eq!(seeds.id, BEETROOT_SEEDS);
            assert!((1..=4 + level).contains(&seeds.count));
            assert_eq!(
                mining::extra_drop(Block::Beetroots3, 3, roll),
                Some(Stack::one(BEETROOT))
            );
            assert_eq!(product(Block::Potatoes6), Some(Stack::one(POTATO)));
            assert_eq!(
                product(Block::Carrots6),
                Some(Stack::one(crate::alchemy::CARROT))
            );
            assert_eq!(product(Block::Wheat6), Some(Stack::one(295)));
            assert_eq!(product(Block::Beetroots2), Some(Stack::one(BEETROOT_SEEDS)));
            assert_eq!(mining::extra_drop(Block::Potatoes6, 6, roll), None);
            let s = product(Block::Potatoes7).unwrap();
            assert_eq!(s.id, POTATO);
            assert!((2..=5 + level).contains(&s.count));
            assert!((2..=5 + level).contains(&product(Block::Carrots7).unwrap().count));
            assert!((1..=4 + level).contains(&product(Block::Wheat).unwrap().count));
            total += u32::from(s.count);
            if let Some(s) = mining::extra_drop(Block::Potatoes7, 7, roll) {
                assert_eq!(s, Stack::one(POISONOUS_POTATO));
                poison += 1;
            }
        }
        assert!((180..=300).contains(&poison));
        assert!((f64::from(total) / 12000. - (2. + f64::from(3 + level) * 4. / 7.)).abs() < 0.06);
    }
}

#[test]
fn silk_touch_preserves_the_ordinary_field_harvest() {
    let silk = (0..20)
        .map(|i| crate::enchant::Enchantments(1u64 << (3 * i)))
        .find(|s| s.level(33) == 1)
        .unwrap();
    for b in [
        Block::Wheat,
        Block::Carrots7,
        Block::Potatoes7,
        Block::Beetroots3,
    ] {
        let age = b.crop_age().unwrap();
        let base = mining::harvest_state(b, 293, false, true).unwrap().drop;
        for t in 0..64 {
            let roll = HarvestRoll::new(200, t, P);
            assert_eq!(
                roll.product(b, age, silk, base),
                roll.product(b, age, Default::default(), base)
            );
        }
    }
}

#[test]
fn poisonous_meals_and_burning_zombies_keep_independent_rolls() {
    let mut poisoned = 0;
    for seed in 0..1000 {
        let mut a = Explorer::default();
        a.vitals.food = 10;
        a.vitals.saturation = 0.;
        a.pack.items.belt[0] = Some(Stack::one(POISONOUS_POTATO));
        a.consume_meal(0, POISONOUS_POTATO, seed);
        assert_eq!(a.vitals.food, 12);
        assert_eq!(a.vitals.saturation, 1.2);
        if let Some(dose) = a.gear.effects.first() {
            assert_eq!(dose.effect, crate::alchemy::Effect::Poison);
            assert_eq!(dose.ticks, 100);
            poisoned += 1;
        }
    }
    assert!((540..=660).contains(&poisoned));
    assert_eq!(smelting::value(Stack::one(BAKED_POTATO), 1), 7);
    assert_eq!(food::nutrition(POTATO), Some((1, 0.3)));
    assert_eq!(food::nutrition(BAKED_POTATO), Some((5, 0.6)));
    assert_eq!(food::nutrition(SWEET_BERRIES), Some((2, 0.1)));
    let mut l = Life::default();
    l.spawn_creature(AIM.feet, Creature::Zombie);
    let e = &l.entities[0];
    let mut count = 0;
    for t in 0..12000 {
        if let Some((_, s)) = loot::vegetable_loot(e, t, 0, &l.burning)
            && s.id == POTATO
        {
            count += 1;
            let husk = Entity {
                body: Body::Creature(Creature::Husk),
                ..*e
            };
            assert_eq!(
                loot::vegetable_loot(&husk, t, 0, &l.burning),
                Some((e.at, Stack::one(POTATO)))
            );
            assert_eq!(
                loot::vegetable_loot(e, t, 0, &std::collections::BTreeMap::from([(e.id, t + 1)])),
                Some((e.at, Stack::one(BAKED_POTATO)))
            );
        }
    }
    assert!((65..=135).contains(&count));
}

#[test]
fn only_horizontal_movement_through_established_bushes_hurts() {
    let mut w = arena();
    for age in 0..4 {
        let mut l = Life::default();
        let mut a = Explorer::default();
        w.set(0, 112, 0, Block::sweet_berry_bush(age));
        let contact = rustcraft_voxel::player::contact(&mut w, AIM.feet);
        assert_eq!(contact.sweet_berry_age, Some(age));
        assert!(contact.breaks_fall());
        a.last_height = Some(124.);
        a.last_position = Some([0.5, 113., 0.5]);
        l.tick_actor(&mut w, &mut a, AIM.feet, false);
        assert_eq!(a.vitals.health, 20);
        l.tick_actor(&mut w, &mut a, [0.6, 112., 0.5], true);
        assert_eq!(a.vitals.health, if age == 0 { 20 } else { 19 });
    }
}

mod ancient_seeds;

#[test]
fn diet_and_planting_use_separate_receipts() {
    use crate::progress::Goal;
    for id in [
        59, 104, 105, 115, 295, 361, 362, 372, 684, 687, 688, 585, POTATO,
    ] {
        let mut w = arena();
        let mut life = Life::default();
        let mut actor = Explorer::default();
        actor.pack.items.belt[0] = Some(Stack::one(id));
        let place = |w: &mut World, life: &mut Life, actor: &mut Explorer| {
            life.act(w, actor, AIM, false, Some(Command::Use)).changed
        };
        assert_eq!(place(&mut w, &mut life, &mut actor), None);
        assert!(!actor.journal.has(Goal::Sow));
        w.set(
            0,
            111,
            -1,
            if matches!(id, 115 | 372) {
                Block::SoulSand
            } else {
                Block::Farmland
            },
        );
        assert_eq!(place(&mut w, &mut life, &mut actor), Some(P), "{id}");
        assert_eq!(
            actor.journal.has(Goal::Sow),
            !matches!(id, 585 | POTATO),
            "{id}"
        );
        assert_eq!(actor.journal.diet_count(), (0, 40));
        assert!(!actor.journal.has(Goal::Eat));
    }
}
