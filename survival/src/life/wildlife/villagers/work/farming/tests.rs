use super::*;

const SITE: Cell = [7, 116, 8];
const PLOT: Cell = [9, 116, 8];
const GUEST: Point = [8.5, 116., 11.5];

fn farm(b: Block) -> (Life, World) {
    let mut w = World::new(65);
    let mut life = Life::default();
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    life.set_world_time(3000);
    for x in 3..=13 {
        for z in 3..=13 {
            w.set(x, 115, z, Block::Stone);
        }
    }
    w.set(7, 116, 8, Block::Composter);
    w.set(9, 115, 8, Block::Farmland);
    w.set(10, 115, 8, Block::Water);
    w.set(9, 116, 8, b);
    life.entity([8.5, 116., 8.5], Body::Creature(Creature::Villager), 20);
    (life, w)
}

#[test]
fn a_new_farmer_harvests_then_replants_from_loose_seeds() {
    let (mut l, mut w) = farm(Block::Wheat);
    l.tick(&mut w, &[GUEST]);
    assert_eq!(l.careers[&1].site, Some(SITE));
    assert_eq!(at(&mut w, PLOT), Block::Air);
    let wheat = l
        .entities
        .iter()
        .filter(|e| matches!(e.body, Body::Drop(s) if s == Stack::one(296)))
        .count();
    assert_eq!(wheat, 1);
    for _ in 0..20 {
        l.tick(&mut w, &[GUEST]);
    }
    assert_eq!(at(&mut w, PLOT), Block::Wheat0);
}

#[test]
fn a_farmer_extracts_ready_compost_once() {
    let (mut l, mut w) = farm(Block::Air);
    w.set(7, 116, 8, Block::composter(8));
    l.tick(&mut w, &[GUEST, GUEST]);
    assert_eq!(l.careers[&1].site, Some(SITE));
    assert_eq!(at(&mut w, SITE), Block::Composter);
    assert_eq!(
        l.entities
            .iter()
            .filter(|e| matches!(e.body, Body::Drop(s) if s == crate::life::BONE_MEAL))
            .count(),
        1
    );
}

fn visit(f: &mut Farm, l: &mut Life, w: &mut World) {
    let m = Mob::snapshot(&l.entities[0], &l.environment, false, l.time).unwrap();
    f.work(l, w, m, SITE, &[]);
}

fn loose(l: &Life, id: u16) -> u16 {
    l.entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) if s.id == id && e.health > 0 => Some(u16::from(s.count)),
            _ => None,
        })
        .sum()
}

#[test]
fn growing_plants_are_untouched_and_a_full_farmer_still_leaves_ripe_yields() {
    for (age_limit, produce, crop) in [
        (7, WHEAT, Block::wheat as fn(u8) -> Block),
        (7, CARROT, Block::carrots),
        (7, POTATO, Block::potatoes),
        (3, BEETROOT, Block::beetroots),
    ] {
        let (mut l, mut w) = farm(Block::Air);
        let mut f = Farm {
            slots: [Some(stack(BREAD, 64)); 8],
            ..Default::default()
        };
        for age in 0..=age_limit {
            w.set(9, 116, 8, crop(age));
            visit(&mut f, &mut l, &mut w);
            if age < age_limit {
                assert_eq!(at(&mut w, PLOT), crop(age));
                assert_eq!(l.entities.len(), 1);
            }
            l.time += SECOND;
        }
        assert_eq!(at(&mut w, PLOT), Block::Air);
        assert!(loose(&l, produce) >= 1, "{produce}");
        let total = l.entities.len();
        visit(&mut f, &mut l, &mut w);
        assert_eq!(f.count(BREAD), 512);
        assert_eq!(l.entities.len(), total);
        assert!(loose(&l, produce) >= 1);
    }
}

#[test]
fn first_plantable_slot_wins_and_is_debited_only_after_placement() {
    let (mut l, mut w) = farm(Block::Air);
    for (id, plant) in [
        (SEEDS, Block::Wheat0),
        (POTATO, Block::Potatoes),
        (CARROT, Block::Carrots),
        (BEETROOT_SEEDS, Block::Beetroots),
        (TORCHFLOWER_SEEDS, Block::TorchflowerCrop),
        (PITCHER_POD, Block::PitcherCrop),
    ] {
        let mut f = Farm::default();
        f.slots[0] = Some(Stack::one(BEETROOT));
        f.slots[2] = Some(stack(id, 2));
        f.slots[3] = Some(stack(CARROT, 2));
        w.set(9, 116, 8, Block::MelonStem);
        visit(&mut f, &mut l, &mut w);
        assert_eq!(f.slots[2], Some(stack(id, 2)));
        assert_eq!(at(&mut w, PLOT), Block::MelonStem);
        l.time += SECOND;
        w.set(9, 116, 8, Block::Wheat);
        visit(&mut f, &mut l, &mut w);
        assert_eq!(at(&mut w, PLOT), plant);
        assert_eq!(f.slots[2], Some(Stack::one(id)));
        assert_eq!(f.slots[3], Some(stack(CARROT, 2)));
        l.time += SECOND;
    }
    for id in [361, 362, crate::orchard::POISONOUS_POTATO] {
        assert!(!accepts(Stack::one(id)));
    }
    assert!(!accepts(Stack {
        meta: 1,
        ..Stack::one(SEEDS)
    }));
}

#[test]
fn pickup_respects_delay_players_partial_stacks_and_other_farmers() {
    let (mut l, mut w) = farm(Block::Air);
    let feet = l.entities[0].at;
    let mut f = Farm {
        slots: [Some(stack(POTATO, 64)); 8],
        ..Default::default()
    };
    f.slots[5] = Some(stack(POTATO, 62));
    l.drop_stack(feet, stack(POTATO, 5));
    f.collect(&mut l, &mut w, feet, &[], Profession::Farmer);
    assert_eq!(loose(&l, POTATO), 5);
    l.entities[1].age = 50;
    f.collect(
        &mut l,
        &mut w,
        feet,
        &[Observer::at(GUEST), Observer::at(feet)],
        Profession::Farmer,
    );
    assert_eq!(loose(&l, POTATO), 5);
    f.collect(&mut l, &mut w, feet, &[], Profession::Farmer);
    assert_eq!(loose(&l, POTATO), 3);
    assert_eq!(f.count(POTATO), 512);
    let mut next = Farm::default();
    next.collect(&mut l, &mut w, feet, &[], Profession::Farmer);
    next.collect(&mut l, &mut w, feet, &[], Profession::Farmer);
    assert_eq!(next.count(POTATO), 3);
    assert_eq!(loose(&l, POTATO), 0);
}

#[test]
fn baking_uses_whole_triples_across_stacks_and_drops_overflow() {
    let (mut l, _) = farm(Block::Air);
    let mut f = Farm::default();
    f.slots[0] = Some(stack(BREAD, 36));
    f.slots[1] = Some(stack(WHEAT, 2));
    f.slots[2] = Some(stack(WHEAT, 10));
    f.bake(&mut l, GUEST);
    assert_eq!((f.count(WHEAT), f.count(BREAD)), (3, 39));
    f.bake(&mut l, GUEST);
    assert_eq!((f.count(WHEAT), f.count(BREAD)), (3, 39));
    f.slots = [Some(stack(WHEAT, 64)); 8];
    f.bake(&mut l, GUEST);
    assert_eq!((f.count(WHEAT), f.count(BREAD)), (503, 0));
    assert_eq!(loose(&l, BREAD), 3);
}

#[test]
fn composting_uses_reverse_slot_order_reserves_and_attempt_budget() {
    let (mut l, mut w) = farm(Block::Air);
    let mut f = Farm::default();
    f.slots[0] = Some(stack(SEEDS, 9));
    f.slots[1] = Some(stack(BEETROOT_SEEDS, 11));
    f.slots[2] = Some(stack(SEEDS, 2));
    f.slots[3] = Some(stack(TORCHFLOWER_SEEDS, 32));
    w.set(7, 116, 8, Block::composter(7));
    let full = f.slots;
    f.compost(&mut l, &mut w, SITE);
    assert_eq!(f.slots, full);
    assert_eq!(loose(&l, BONE_MEAL.id), 0);
    w.set(7, 116, 8, Block::composter(8));
    f.compost(&mut l, &mut w, SITE);
    assert_eq!(loose(&l, BONE_MEAL.id), 1);
    assert_eq!(f.slots[2], Some(Stack::one(SEEDS)));
    assert_eq!(f.count(BEETROOT_SEEDS), 10);
    assert_eq!(f.count(TORCHFLOWER_SEEDS), 32);
    assert_eq!(l.compost_roll, 2);
    assert!(at(&mut w, SITE).compost_level().unwrap() >= 1);
    f.slots[7] = Some(stack(BEETROOT_SEEDS, 64));
    f.slots[0] = Some(stack(SEEDS, 64));
    let mut exhausted = false;
    for start in 0..64 {
        l.compost_roll = start;
        f.slots[7] = Some(stack(BEETROOT_SEEDS, 64));
        w.set(7, 116, 8, Block::Composter);
        f.compost(&mut l, &mut w, SITE);
        let spent = l.compost_roll - start;
        assert!((7..=20).contains(&spent));
        assert_eq!(f.count(SEEDS), 65);
        assert_eq!(f.count(BEETROOT_SEEDS), 74 - spent as u16);
        if spent == 20 {
            exhausted = true;
            break;
        }
    }
    assert!(exhausted);
}

#[test]
fn only_one_plot_per_second_and_finished_plants_do_not_waste_meal() {
    let (mut l, mut w) = farm(Block::Wheat0);
    let mut f = Farm::default();
    f.slots[0] = Some(Stack {
        count: 5,
        ..BONE_MEAL
    });
    for step in 0..4 {
        w.set(9, 116, 8, Block::Wheat0);
        visit(&mut f, &mut l, &mut w);
        assert!(at(&mut w, PLOT).wheat_age().unwrap() > 0);
        assert_eq!(f.count(BONE_MEAL.id), 4 - step);
        w.set(9, 116, 8, Block::Wheat0);
        l.time += SECOND;
        visit(&mut f, &mut l, &mut w);
        assert_eq!(at(&mut w, PLOT), Block::Wheat0);
        l.time += SECOND;
    }
    assert_eq!(f.next_feed, l.time + 6 * SECOND);
    l.time = f.next_feed;
    w.set(9, 116, 8, Block::Wheat);
    w.set(9, 115, 9, Block::Farmland);
    w.set(9, 116, 9, Block::Wheat);
    visit(&mut f, &mut l, &mut w);
    visit(&mut f, &mut l, &mut w);
    assert_eq!(f.count(BONE_MEAL.id), 1);
    assert_eq!(loose(&l, WHEAT), 1);
    assert_eq!(w.get(9, 116, 9), Block::Wheat);
}

#[test]
fn a_farmer_walks_before_acting_and_rechecks_the_destination() {
    let (mut l, mut w) = farm(Block::Air);
    w.set(12, 115, 8, Block::Farmland);
    w.set(12, 116, 8, Block::Wheat);
    l.tick(&mut w, &[GUEST]);
    let goal = center([12, 116, 8]);
    assert_eq!(l.careers[&1].farm.as_ref().unwrap().destination, Some(goal));
    assert_eq!(w.get(12, 116, 8), Block::Wheat);
    w.set(12, 116, 8, Block::Stone);
    for _ in 0..80 {
        l.tick(&mut w, &[GUEST]);
    }
    assert_eq!(w.get(12, 116, 8), Block::Stone);
    assert_eq!(loose(&l, WHEAT), 0);
    w.set(12, 116, 8, Block::Wheat);
    for _ in 0..120 {
        l.tick(&mut w, &[GUEST]);
    }
    assert_ne!(w.get(12, 116, 8), Block::Wheat);
}

#[test]
fn no_edits_at_night_with_a_legacy_post_or_after_removal() {
    let (mut l, mut w) = farm(Block::Wheat);
    l.set_world_time(9000);
    l.tick(&mut w, &[GUEST]);
    assert_eq!(at(&mut w, PLOT), Block::Wheat);
    assert!(l.careers[&1].farm.is_none());
    w.set(7, 116, 8, Block::CraftingTable);
    w.set(7, 115, 8, Block::Pumpkin);
    l.set_world_time(2000);
    for _ in 0..20 {
        l.tick(&mut w, &[GUEST]);
    }
    assert_eq!(
        l.entities[0].villager().unwrap().profession,
        Profession::Farmer
    );
    assert_eq!(at(&mut w, PLOT), Block::Wheat);
    w.set(7, 116, 8, Block::Composter);
    for _ in 0..20 {
        l.tick(&mut w, &[GUEST]);
    }
    assert_eq!(at(&mut w, PLOT), Block::Air);
    w.set(7, 116, 8, Block::Air);
    w.set(9, 116, 8, Block::Wheat);
    for _ in 0..20 {
        l.tick(&mut w, &[GUEST]);
    }
    assert_eq!(at(&mut w, PLOT), Block::Wheat);
    assert_eq!(
        l.entities[0].villager().unwrap().profession,
        Profession::Unemployed
    );
}

#[test]
fn a_suspended_worker_keeps_items_across_infection_reload_and_curing() {
    let (mut l, mut w) = farm(Block::Air);
    l.rules.difficulty = Difficulty::Hard;
    l.tick(&mut w, &[GUEST]);
    let f = l.careers.get_mut(&1).unwrap().farm.as_mut().unwrap();
    f.slots[2] = Some(stack(CARROT, 7));
    f.destination = Some(center(PLOT));
    let next = f.next;
    l.entities[0].health = 1;
    let zombie = Mob::unowned(Creature::Zombie, GUEST, false);
    l.creature_strike(&w, 1, zombie);
    let e = &l.entities[0];
    assert_eq!(e.zombie_villager().unwrap().profession, Profession::Farmer);
    assert_eq!(l.careers[&1].site, None);
    assert_eq!(l.careers[&1].farm.as_ref().unwrap().destination, None);
    let impact = Impact {
        projectile: 77,
        item: 373,
        at: e.at,
        owner: Some(2),
    };
    l.alchemy.bottles.insert(77, 16392);
    assert!(
        l.alchemy
            .tick(&[impact], &mut l.entities, &l.environment.owner, &l.horses)
            .is_empty()
    );
    let mut a = Explorer::default();
    a.pack.items.belt[0] = Some(Stack::one(322));
    let aim = Aim {
        feet: GUEST,
        direction: [0., 0., -1.],
        slot: 0,
        hit: None,
        can_place: false,
    };
    assert!(l.try_cure(&mut w, &mut a, aim, 0, None));
    assert_eq!(a.pack.items.belt[0], None);
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    let w = World::from_bytes(&bytes).unwrap();
    let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    let patient = Mob::snapshot(&l.entities[0], &l.environment, false, l.time).unwrap();
    for _ in 0..6000 {
        l.time += 1;
        l.tend_patients(&w, &[(0, patient)], &[]);
    }
    assert_eq!(
        l.entities[0].villager().unwrap().profession,
        Profession::Farmer
    );
    let f = l.careers[&1].farm.as_ref().unwrap();
    assert_eq!(f.count(CARROT), 7);
    assert_eq!(f.next, next);
    assert_eq!(f.destination, None);
    assert_eq!(loose(&l, CARROT), 0);
}

#[test]
fn old_saves_default_to_no_inventory_and_malformed_slots_are_rejected() {
    let old = r#"{"site":[7,116,8],"traded":true,"used":7,"last_supply":0}"#;
    let career: Career = serde_json::from_str(old).unwrap();
    assert_eq!(career.used, 7);
    assert!(career.farm.is_none());
    assert!(!serde_json::to_string(&career).unwrap().contains("farm"));
    let mut f = Farm::default();
    for s in [stack(SEEDS, 0), stack(WHEAT, 65), Stack::one(264)] {
        f.slots[0] = Some(s);
        assert!(serde_json::from_slice::<Farm>(&serde_json::to_vec(&f).unwrap()).is_err());
    }
}

#[test]
fn unloaded_farmland_is_skipped_without_loading_the_column() {
    let (l, mut w) = farm(Block::Wheat);
    let m = Mob::snapshot(&l.entities[0], &l.environment, false, l.time).unwrap();
    w.unload(rustcraft_voxel::ChunkPos::at(9, 8));
    assert_eq!(plots(&mut w, m, true, true, true).next(), None);
    assert_eq!(w.loaded_block(PLOT), None);
    assert_eq!(at(&mut w, PLOT), Block::Wheat);
}

#[test]
fn two_visitors_and_a_draining_hopper_cannot_duplicate_compost() {
    let drain = [7, 115, 8];
    for full in [true, false] {
        let (mut l, mut w) = farm(Block::Air);
        w.set(7, 116, 8, Block::composter(8));
        assert!(l.change(&mut w, drain, Block::Hopper));
        l.machines.edit(&mut w, drain, [1., 0., 0.], [0, -1, 0]);
        if full {
            for i in 0..5 {
                *l.hoppers.slot(drain, i).unwrap() = Some(stack(4, 64));
            }
        }
        l.tick(&mut w, &[GUEST, GUEST]);
        assert_eq!(at(&mut w, SITE), Block::Composter);
        let output = l.hopper(drain).unwrap();
        let drained = output
            .iter()
            .flatten()
            .filter(|s| s.matches(BONE_MEAL))
            .map(|s| u16::from(s.count))
            .sum::<u16>();
        assert_eq!(drained + loose(&l, BONE_MEAL.id), 1);
        if full {
            assert_eq!(output, &[Some(stack(4, 64)); 5]);
        }
        assert!(!l.empty_composter(&mut w, SITE));
    }
}

#[test]
fn a_wall_or_an_unloaded_drop_does_not_authorize_a_pickup() {
    let (mut l, mut w) = farm(Block::Air);
    let feet = l.entities[0].at;
    let mut f = Farm::default();
    let item = [11.5, 116., 8.5];
    l.drop_stack(item, Stack::one(WHEAT));
    l.entities[1].age = 20;
    assert_eq!(
        f.collect(&mut l, &mut w, feet, &[], Profession::Farmer),
        Some(item)
    );
    w.set(9, 116, 8, Block::Stone);
    w.set(9, 117, 8, Block::Stone);
    assert_eq!(
        f.collect(&mut l, &mut w, feet, &[], Profession::Farmer),
        None
    );
    w.unload(rustcraft_voxel::ChunkPos::at(9, 8));
    assert_eq!(
        f.collect(&mut l, &mut w, feet, &[], Profession::Farmer),
        None
    );
    assert_eq!(w.loaded_block(PLOT), None);
    assert_eq!(loose(&l, WHEAT), 1);
}

#[test]
fn mature_potatoes_keep_the_poisonous_side_drop() {
    let (mut l, mut w) = farm(Block::potatoes(7));
    let mut f = Farm::default();
    l.time = (0..10_000)
        .find(|&t| HarvestRoll::new(w.seed(), t, PLOT).poisonous_potato())
        .unwrap();
    visit(&mut f, &mut l, &mut w);
    assert!(loose(&l, POTATO) > 0);
    assert_eq!(loose(&l, crate::orchard::POISONOUS_POTATO), 1);
}

#[test]
fn a_farmer_can_pass_a_finished_or_obstructed_pitcher_to_harvest_wheat() {
    for (root, upper) in [
        (Block::PitcherCrop4, Block::PitcherCrop4Upper),
        (Block::PitcherCrop2, Block::Stone),
    ] {
        let (mut l, mut w) = farm(Block::Wheat);
        w.set(8, 115, 7, Block::Farmland);
        w.set(8, 116, 7, root);
        w.set(8, 117, 7, upper);
        let mut f = Farm::default();
        f.slots[0] = Some(BONE_MEAL);
        visit(&mut f, &mut l, &mut w);
        assert_eq!(loose(&l, WHEAT), 1, "{root:?}");
        assert_eq!(f.slots[0], Some(BONE_MEAL));
        assert_eq!(at(&mut w, [8, 116, 7]), root);
        assert_eq!(at(&mut w, [8, 117, 7]), upper);
    }
}

#[test]
fn a_farmer_skips_unlit_soil_without_losing_the_seed() {
    let (mut l, mut w) = farm(Block::Wheat);
    w.set(8, 115, 7, Block::Farmland);
    for x in -1..=17 {
        for z in -2..=16 {
            w.set(x, 120, z, Block::Stone);
        }
    }
    let mut f = Farm::default();
    f.slots[0] = Some(Stack::one(SEEDS));
    visit(&mut f, &mut l, &mut w);
    assert_eq!(at(&mut w, [8, 116, 7]), Block::Air);
    assert_eq!(f.slots[0], Some(Stack::one(SEEDS)));
    assert_eq!(loose(&l, WHEAT), 1);
}

#[test]
fn a_plot_below_the_floor_cannot_keep_a_farmer_from_walking() {
    let (mut l, mut w) = farm(Block::Air);
    for x in 9..=10 {
        w.set(x, 115, 8, Block::Stone);
    }
    w.set(8, 113, 8, Block::Farmland);
    w.set(8, 114, 8, Block::Air);
    w.set(9, 113, 8, Block::Water);
    w.set(11, 115, 8, Block::Farmland);
    w.set(11, 116, 8, Block::Wheat);
    let mut f = Farm::default();
    f.slots[0] = Some(Stack::one(SEEDS));
    visit(&mut f, &mut l, &mut w);
    assert_eq!(f.destination, Some(center([11, 116, 8])));
    assert_eq!(at(&mut w, [8, 114, 8]), Block::Air);
    assert_eq!(f.slots[0], Some(Stack::one(SEEDS)));
}

#[test]
fn mob_griefing_protects_drops_sown_plots_and_ripe_crops_without_destroying_stock() {
    for plant in [Block::Air, Block::Wheat] {
        let (mut l, mut w) = farm(plant);
        let feet = l.entities[0].at;
        let mut f = Farm::default();
        f.slots[0] = Some(Stack::one(SEEDS));
        f.slots[1] = Some(BONE_MEAL);
        l.drop_stack(feet, Stack::one(BREAD));
        l.entities[1].age = 10;
        l.rules.mob_griefing = false;
        assert_eq!(
            f.collect(&mut l, &mut w, feet, &[], Profession::Unemployed),
            None
        );
        visit(&mut f, &mut l, &mut w);
        assert_eq!(loose(&l, BREAD), 1);
        assert_eq!(at(&mut w, PLOT), plant);
        assert_eq!(f.count(SEEDS), 1);
        assert_eq!(f.count(BONE_MEAL.id), 1);
        assert_eq!(f.destination, None);
        l.rules.mob_griefing = true;
        l.time += SECOND;
        visit(&mut f, &mut l, &mut w);
        assert_eq!(at(&mut w, PLOT), Block::Wheat0);
        assert_eq!(f.count(SEEDS), 0);
        assert_eq!(f.count(BREAD), 1);
    }
    let (mut l, mut w) = farm(Block::Wheat0);
    let mut f = Farm::default();
    f.slots[0] = Some(BONE_MEAL);
    l.rules.mob_griefing = false;
    visit(&mut f, &mut l, &mut w);
    assert!(at(&mut w, PLOT).wheat_age().unwrap() > 0);
    assert_eq!(f.count(BONE_MEAL.id), 0);
}
