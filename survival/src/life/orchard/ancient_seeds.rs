use super::*;
use crate::{alchemy::Effect, creative};
use rustcraft_voxel::{Block::*, Generator, lighting, shape};

const TOP: Cell = [0, 113, -1];

fn aim(p: Cell) -> Aim {
    Aim {
        hit: Some((p, [0, p[1] + 1, -1])),
        ..AIM
    }
}

fn reload(w: &mut World, l: &mut Life) {
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    *w = World::from_bytes(&bytes).unwrap();
    *l = serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap();
}

#[test]
fn portable_inputs_are_distinct_from_saved_stages() {
    for (key, id, block) in [
        ("beetroot_seeds", BEETROOT_SEEDS, Some(Beetroots)),
        ("beetroot", BEETROOT, None),
        ("beetroot_soup", BEETROOT_SOUP, None),
        ("pitcher_pod", PITCHER_POD, Some(PitcherCrop)),
        (
            "torchflower_seeds",
            TORCHFLOWER_SEEDS,
            Some(TorchflowerCrop),
        ),
        ("pitcher_plant", 4369, Some(PitcherPlant)),
        ("torchflower", 4370, Some(Torchflower)),
    ] {
        let entries: Vec<_> = creative::search(key)
            .filter(|(i, _, _)| creative::key(*i as usize) == Some(key))
            .collect();
        assert_eq!(entries.len(), 1, "{key}");
        let s = entries[0].1;
        assert_eq!(s.id, id);
        assert!(s.valid());
        assert!(!Stack { meta: 1, ..s }.valid());
        assert_eq!(placement::block(s), block);
        let Some(base) = block else { continue };
        for &pose in Block::ALL
            .iter()
            .filter(|p| p.launch_id() == base.launch_id())
        {
            assert_eq!(placement::pick(pose), Some(Stack::one(id)));
            assert_eq!(pose.variant(), 0);
            assert_eq!((lighting::opacity(pose), pose.emission()), (0, 0));
            assert!(shape::at(pose, [Air; 4], false).bounds().is_some());
            assert!(shape::at(pose, [Air; 4], true).bounds().is_none());
        }
    }
    for id in [4367, 4368, 4371] {
        assert!(!Stack::one(id).valid());
        assert_eq!(placement::block(Stack::one(id)), None);
    }
    assert_eq!(PitcherPlant.in_flower_pot(), None);
    assert_eq!(TorchflowerCrop.in_flower_pot(), None);
    assert_eq!(Torchflower.in_flower_pot(), Some(PottedTorchflower));
}

#[test]
fn a_creative_planting_needs_a_real_crop_but_never_spends_the_seed() {
    use crate::progress::{Goal, Mode};
    let mut w = arena();
    let mut l = Life::default();
    let mut a = Explorer {
        mode: Mode::Creative,
        ..Default::default()
    };
    a.pack.items.belt[0] = Some(Stack::one(TORCHFLOWER_SEEDS));
    for ground in [Stone, Farmland] {
        w.set(0, 111, -1, ground);
        l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
        assert_eq!(a.journal.has(Goal::Sow), ground == Farmland);
        assert_eq!(a.journal.has(Goal::AncientSeeds), ground == Farmland);
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(TORCHFLOWER_SEEDS)));
    }
}

#[test]
fn from_seed_through_reload_and_harvest() {
    use crate::progress::Goal;
    for (seed, stages, harvest) in [
        (
            BEETROOT_SEEDS,
            &[Beetroots, Beetroots1, Beetroots2, Beetroots3][..],
            BEETROOT,
        ),
        (
            PITCHER_POD,
            &[
                PitcherCrop,
                PitcherCrop1,
                PitcherCrop2,
                PitcherCrop3,
                PitcherCrop4,
            ],
            4369,
        ),
        (
            TORCHFLOWER_SEEDS,
            &[TorchflowerCrop, TorchflowerCrop1, Torchflower],
            4370,
        ),
    ] {
        let mut w = arena();
        let mut l = Life::default();
        let mut a = Explorer::default();
        a.pack.items.belt[0] = Some(Stack::one(seed));
        assert_eq!(
            l.act(&mut w, &mut a, AIM, false, Some(Command::Use))
                .changed,
            None
        );
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(seed)));
        assert!(!a.journal.has(Goal::Sow));
        assert!(!a.journal.has(Goal::AncientSeeds));
        w.set(0, 111, -1, Farmland);
        assert_eq!(
            l.act(&mut w, &mut a, AIM, false, Some(Command::Use))
                .changed,
            Some(P)
        );
        assert_eq!(a.pack.items.belt[0], None);
        assert!(a.journal.has(Goal::Sow));
        assert_eq!(a.journal.has(Goal::AncientSeeds), seed != BEETROOT_SEEDS);
        for (i, &stage) in stages.iter().enumerate() {
            if i > 0 {
                let target = if stage == PitcherCrop4 { TOP } else { P };
                for _ in 0..20 {
                    l.time += 1;
                    a.pack.items.belt[0] = Some(BONE_MEAL);
                    l.act(&mut w, &mut a, aim(target), false, Some(Command::Use));
                    assert_eq!(a.pack.items.belt[0], None);
                    if at(&mut w, P) == stage {
                        break;
                    }
                    assert_eq!(seed, BEETROOT_SEEDS);
                }
            }
            reload(&mut w, &mut l);
            assert_eq!(at(&mut w, P), stage);
            assert_eq!(
                at(&mut w, TOP),
                stage.meadow_partner(P).map_or(Air, |(_, b)| b)
            );
            let ripe = i + 1 == stages.len();
            assert_eq!(stage.ticks_as_plant(), !ripe);
            if !ripe {
                continue;
            }
            assert!(!l.environment.fertilize(&mut w, P));
            l.act(&mut w, &mut a, aim(P), true, None);
            assert_eq!(drops(&l, harvest), 1);
            assert_eq!(at(&mut w, TOP), Air);
            let seeds = drops(&l, seed);
            if seed == BEETROOT_SEEDS {
                assert!((1..=4).contains(&seeds));
            } else {
                assert_eq!(seeds, 0);
            }
        }
    }
}

#[test]
fn paired_growth_never_overwrites_a_neighbor_or_duplicates_the_drop() {
    let mut w = arena();
    let mut l = Life::default();
    w.set(0, 111, -1, Farmland);
    w.set(0, 112, -1, PitcherCrop2);
    w.set(0, 113, -1, Stone);
    let mut a = Explorer::default();
    a.pack.items.belt[0] = Some(BONE_MEAL);
    l.act(&mut w, &mut a, aim(P), false, Some(Command::Use));
    assert_eq!(a.pack.items.belt[0], Some(BONE_MEAL));
    assert_eq!(at(&mut w, P), PitcherCrop2);
    assert_eq!(at(&mut w, TOP), Stone);
    w.set(0, 113, -1, Air);
    assert!(!l.environment.pollinate(&mut w, 1, P));
    assert!(l.environment.fertilize(&mut w, P));
    assert_eq!(at(&mut w, TOP), PitcherCrop3Upper);
    assert!(l.environment.fertilize(&mut w, TOP));
    assert_eq!(
        (at(&mut w, P), at(&mut w, TOP)),
        (PitcherCrop4, PitcherCrop4Upper)
    );
    for (low, top, id) in [
        (PitcherCrop3, PitcherCrop3Upper, PITCHER_POD),
        (PitcherCrop4, PitcherCrop4Upper, 4369),
        (PitcherPlant, PitcherPlantUpper, 4369),
    ] {
        for target in [P, TOP, SOIL] {
            let mut l = Life::default();
            let mut a = Explorer::default();
            w.set(0, 111, -1, Farmland);
            w.set(0, 112, -1, low);
            w.set(0, 113, -1, top);
            if target == SOIL {
                l.change(&mut w, SOIL, Stone);
                l.environment.tick(&mut w, 1, &[AIM.feet]);
                l.release_detached(&mut w);
            } else {
                a.pack.items.belt[0] = Some(Stack::one(359));
                l.act(&mut w, &mut a, aim(target), true, None);
                assert_eq!(a.pack.items.belt[0].unwrap().damage(), 1);
            }
            assert_eq!(
                (at(&mut w, P), at(&mut w, TOP)),
                (Air, Air),
                "{target:?} {low:?}"
            );
            assert_eq!(drops(&l, id), 1, "{target:?} {low:?}");
        }
    }
}

#[test]
fn harvested_flowers_replant_without_seed_growth_or_duplication() {
    for (id, plant, top) in [
        (4369, PitcherPlant, PitcherPlantUpper),
        (4370, Torchflower, Air),
    ] {
        let mut w = arena();
        let mut l = Life::default();
        let mut a = Explorer::default();
        a.pack.items.belt[0] = Some(Stack::one(id));
        if top != Air {
            w.set(0, 113, -1, Stone);
            assert_eq!(
                l.act(&mut w, &mut a, AIM, false, Some(Command::Use))
                    .changed,
                None
            );
            assert_eq!(at(&mut w, P), Air);
            w.set(0, 113, -1, Air);
        }
        assert_eq!(
            l.act(&mut w, &mut a, AIM, false, Some(Command::Use))
                .changed,
            Some(P)
        );
        assert_eq!(a.pack.items.belt[0], None);
        reload(&mut w, &mut l);
        assert_eq!((at(&mut w, P), at(&mut w, TOP)), (plant, top));
        assert!(!a.journal.has(crate::progress::Goal::AncientSeeds));
        assert!(!l.environment.fertilize(&mut w, P));
        assert!(!l.environment.fertilize(&mut w, TOP));
        assert!(plant.bee_plant());
    }
}

#[test]
fn field_ticks_require_light_and_stop_at_each_species_limit() {
    for (base, last) in [
        (Beetroots, Beetroots3),
        (PitcherCrop, PitcherCrop4),
        (TorchflowerCrop, Torchflower),
    ] {
        let mut w = World::with_generator(64, Generator::End);
        let mut env = crate::environment::Environment::default();
        w.set(0, 111, -1, Farmland);
        assert!(!env.plant(&mut w, 0, P, base));
        w.set(6, 112, -1, Torch);
        assert!(env.plant(&mut w, 0, P, base));
        for t in 0..200 {
            env.plant_tick(&mut w, t, 18000, P);
        }
        assert_eq!(at(&mut w, P), base);
        w.set(5, 112, -1, Torch);
        for t in 200..550 {
            env.plant_tick(&mut w, t, 18000, P);
        }
        assert_eq!(at(&mut w, P), last);
    }
}

#[test]
fn beetroot_meals_can_miss_and_pitchers_respect_the_build_ceiling() {
    let mut w = arena();
    let mut env = crate::environment::Environment::default();
    w.set(0, 111, -1, Farmland);
    let mut hits = 0;
    for t in 0..1024 {
        w.set(0, 112, -1, Beetroots);
        assert!(env.fertilize_at(&mut w, t, P));
        match at(&mut w, P) {
            Beetroots1 => hits += 1,
            Beetroots => (),
            b => panic!("unexpected stage {b:?}"),
        }
    }
    assert!((700..=830).contains(&hits));
    let y = w.max_y() - 1;
    w.set(0, y - 1, -1, Farmland);
    w.set(0, y, -1, PitcherCrop2);
    assert!(!env.fertilize(&mut w, [0, y, -1]));
    assert_eq!(w.get(0, y, -1), PitcherCrop2);
}

#[test]
fn meals_and_dyes_use_the_actual_harvest() {
    let mut grid = CraftGrid::default();
    for (id, meta, count) in [(BEETROOT, 1, 1), (4369, 6, 2), (4370, 14, 1)] {
        grid.slots[0] = Some(Stack::one(id));
        assert_eq!(
            grid.result(false),
            Some(Stack {
                id: 351,
                meta,
                count
            })
        );
    }
    grid.slots[0..6].fill(Some(Stack::one(BEETROOT)));
    assert_eq!(grid.result(true), None);
    grid.slots[7] = Some(Stack::one(281));
    assert_eq!(grid.result(true), Some(Stack::one(BEETROOT_SOUP)));
    assert_eq!(grid.result(false), None);
    let stew = Stack {
        meta: 5,
        ..Stack::one(682)
    };
    for first in [39, 40, 4304] {
        for second in [39, 40, 4304] {
            let mut grid = CraftGrid::default();
            for (slot, id) in [first, second, 4370, 281].into_iter().enumerate() {
                grid.slots[slot] = Some(Stack::one(id));
            }
            assert_eq!(grid.result(true), Some(stew));
        }
    }
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = Some(stew);
    actor.consume_meal(0, 682, 0);
    assert_eq!(actor.pack.items.belt[0], Some(Stack::one(281)));
    assert!(
        actor
            .gear
            .effects
            .iter()
            .any(|e| e.effect == Effect::NightVision && e.ticks == 100)
    );
}

#[test]
fn village_beetroot_grows_from_the_first_harvest_into_soup() {
    use rustcraft_voxel::structures::{Kind, preview};
    let farm = preview(Kind::DesertVillage);
    let [a, b, c] = farm.origin;
    let ([dx, dy, dz], _) = farm
        .blocks
        .into_iter()
        .find(|(_, block)| *block == Beetroots)
        .unwrap();
    let p @ [x, y, z] = [a + dx, b + dy, c + dz];
    let soil = [x, y - 1, z];
    let mut w = World::with_generator(farm.seed, Kind::DesertVillage.generator());
    assert_eq!(at(&mut w, p), Beetroots);
    assert_eq!(at(&mut w, soil), Farmland);
    let mut l = Life::default();
    let mut actor = Explorer::default();
    let attack = Aim {
        feet: [x as f32 + 0.5, y as f32, z as f32 + 1.5],
        hit: Some((p, [x, y + 1, z])),
        ..AIM
    };
    // Start with no seeds. Even an immature village crop drops one.
    for harvest in 0..=6 {
        l.act(&mut w, &mut actor, attack, true, None);
        assert_eq!(at(&mut w, p), Air);
        assert_eq!(drops(&l, BEETROOT), u8::from(harvest > 0));
        assert!((1..=4).contains(&drops(&l, BEETROOT_SEEDS)));
        for drop in &mut l.entities {
            drop.age = 20;
        }
        l.collect_drops(&mut actor, attack.feet);
        assert_eq!(drops(&l, BEETROOT_SEEDS), 0);
        if harvest == 6 {
            break;
        }
        let slot = actor
            .pack
            .items
            .belt
            .iter()
            .position(|s| s.is_some_and(|s| s.id == BEETROOT_SEEDS))
            .unwrap();
        let plant = Aim {
            slot,
            hit: Some((soil, p)),
            ..attack
        };
        l.act(&mut w, &mut actor, plant, false, Some(Command::Use));
        assert_eq!(at(&mut w, p), Beetroots);
        if harvest == 0 {
            reload(&mut w, &mut l);
        }
        for _ in 0..300 {
            l.time += 1;
            l.environment.plant_tick(&mut w, l.time, 6000, p);
            if at(&mut w, p) == Beetroots3 {
                break;
            }
        }
        assert_eq!(at(&mut w, p), Beetroots3);
    }
    let pack = &mut actor.pack;
    let roots = pack
        .items
        .belt
        .iter_mut()
        .find(|s| s.is_some_and(|s| s.id == BEETROOT))
        .unwrap();
    for slot in &mut pack.grid.slots[..6] {
        *slot = crate::inventory::take_one(roots);
    }
    assert!(roots.is_none());
    pack.grid.slots[6] = Some(Stack::one(281));
    assert_eq!(
        pack.take_result(true, Some(Slot::Belt(8))),
        Some(Stack::one(BEETROOT_SOUP))
    );
    assert!(pack.grid.slots.iter().all(Option::is_none));
    actor.vitals.food = 10;
    actor.vitals.saturation = 0.;
    actor.consume_meal(8, BEETROOT_SOUP, farm.seed);
    assert_eq!(actor.vitals.food, 16);
    assert!((actor.vitals.saturation - 7.2).abs() < 0.001);
    assert_eq!(actor.pack.items.belt[8], Some(Stack::one(281)));
}
