use super::*;
use crate::{
    CraftGrid, creative,
    enchant::Enchantments,
    mining::{HarvestRoll, harvest_state},
    placement,
};
use rustcraft_voxel::{Block::*, ChunkPos, shape};

const SITE: Cell = [0, 112, -1];
const BELOW: Cell = [0, 111, -1];
const OBSERVER: Point = [0.5, 112., 2.5];
const AIM: Aim = Aim {
    feet: OBSERVER,
    direction: [0., 0., -1.],
    slot: 0,
    hit: Some((BELOW, SITE)),
    can_place: true,
};
const HIT: Aim = Aim {
    hit: Some((SITE, SITE)),
    ..AIM
};

fn arena() -> (World, Life) {
    let mut w = World::new(1438);
    for x in -4..=4 {
        for z in -4..=4 {
            w.set(x, 110, z, Stone);
            w.set(x, 111, z, Dirt);
            for y in 112..118 {
                w.set(x, y, z, Air);
            }
        }
    }
    let mut l = Life::default();
    l.rules.spawn_animals = false;
    l.rules.spawn_monsters = false;
    (w, l)
}

fn reload(w: &mut World, l: &mut Life) {
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    *w = World::from_bytes(&bytes).unwrap();
    *l = serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap();
    at(w, SITE);
}

fn advance(w: &mut World, l: &mut Life, n: usize) {
    l.growth_players = vec![OBSERVER, OBSERVER];
    for _ in 0..n {
        l.time += 1;
        l.advance_incubation(w);
    }
}

fn young(l: &Life, kind: Creature) -> usize {
    l.entities
        .iter()
        .filter(|e| matches!(e.body,Body::Young(k) if k == kind))
        .count()
}

fn drops(l: &Life, id: u16) -> usize {
    l.entities
        .iter()
        .filter(|e| matches!(e.body,Body::Drop(stack) if stack == Stack::one(id)))
        .count()
}

#[test]
fn every_pose_has_one_portable_identity_shape_and_harvest_policy() {
    let silk = (0..20)
        .map(|i| Enchantments(1u64 << (3 * i)))
        .find(|s| s.level(33) == 1)
        .unwrap();
    let roll = HarvestRoll::new(0, 0, SITE);
    for (key, id, base, n, height) in [
        ("dried_ghast", 4373, DriedGhast, 32, 10),
        ("frogspawn", 4374, Frogspawn, 1, 1),
        ("sniffer_egg", 4375, SnifferEgg, 3, 16),
        ("turtle_egg", 4376, TurtleEgg, 12, 7),
    ] {
        let stack = Stack::one(id);
        let entries: Vec<_> = creative::search(key)
            .filter(|(i, _, _)| creative::key(*i as usize) == Some(key))
            .collect();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].1, Stack { count: 64, ..stack });
        assert!(stack.valid());
        assert!(!Stack { meta: 1, ..stack }.valid());
        assert_eq!(placement::block(stack), Some(base));
        let poses = Block::ALL.iter().copied().filter(|p| p.launch_id() == id);
        assert_eq!(poses.clone().count(), n);
        for b in poses {
            assert_eq!(b.variant(), 0);
            assert_eq!(placement::pick(b), Some(stack));
            let pick = shape::at(b, [Air; 4], false).bounds().unwrap();
            assert_eq!(pick.max[1], height);
            assert_eq!(
                shape::at(b, [Air; 4], true).bounds(),
                (base != Frogspawn).then_some(pick)
            );
            let hand = harvest_state(b, 0, false, true).unwrap();
            assert_eq!(
                hand.drop,
                matches!(base, DriedGhast | SnifferEgg).then_some(stack)
            );
            assert_eq!(
                roll.product(b, 0, silk, hand.drop),
                (base != Frogspawn).then_some(stack)
            );
            if let Some((turn, stage, wet)) = b.dried_ghast_state() {
                assert_eq!(
                    b.with_waterlogged(!wet),
                    Block::dried_ghast(turn, stage, !wet)
                );
                assert_eq!(b.water_material().is_water_source(), wet);
            }
        }
    }
}

#[test]
fn dried_ghast_crafting_bucket_drying_rehydration_and_mining() {
    let mut grid = CraftGrid::default();
    grid.slots.fill(Some(Stack::one(370)));
    assert_eq!(grid.result(true), None);
    grid.slots[4] = Some(Stack::one(88));
    assert_eq!(grid.result(true), Some(Stack::one(4373)));
    let (mut w, mut l) = arena();
    let mut a = Explorer::default();
    a.pack.items.belt[0] = grid.result(true);
    l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
    assert_eq!(at(&mut w, SITE), DriedGhastSouth);
    assert!(l.environment.incubation.is_empty());
    a.pack.items.belt[0] = Some(Stack::one(326));
    l.act(&mut w, &mut a, HIT, false, Some(Command::Use));
    assert_eq!(at(&mut w, SITE), WetDriedGhastSouth);
    assert!(
        !a.journal.has(crate::progress::Goal::DriedGhast),
        "water bucket after placement"
    );
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(325)));
    let first = (1..50000)
        .find(|&t| crate::environment::incubation_roll(w.seed(), t, SITE) % 4096 < 3)
        .unwrap();
    advance(&mut w, &mut l, first as usize + 4999);
    assert_eq!(at(&mut w, SITE), WetDriedGhastSouth);
    reload(&mut w, &mut l);
    advance(&mut w, &mut l, 1);
    assert_eq!(at(&mut w, SITE), WetDriedGhast1South);
    l.act(&mut w, &mut a, HIT, false, Some(Command::Use));
    assert_eq!(at(&mut w, SITE), DriedGhast1South);
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(326)));
    advance(&mut w, &mut l, 50000);
    assert_eq!(at(&mut w, SITE), DriedGhastSouth);
    assert_eq!(young(&l, Creature::HappyGhast), 0);
    l.change(&mut w, SITE, WetDriedGhast3West);
    l.act(&mut w, &mut a, HIT, true, None);
    assert_eq!(at(&mut w, SITE), Water);
    assert_eq!(drops(&l, 4373), 1);
    l.change(&mut w, SITE, WetDriedGhastWest);
    advance(&mut w, &mut l, 50000);
    assert_eq!(at(&mut w, SITE), Water);
    assert_eq!(young(&l, Creature::HappyGhast), 1);
    assert!(l.environment.incubation.is_empty());
}

#[test]
fn frogspawn_needs_water_and_one_deadline_survives_reload() {
    let (mut w, mut l) = arena();
    let mut a = Explorer::default();
    a.pack.items.belt[0] = Some(Stack::one(4374));
    for floor in [Dirt, Ice, FlowingWater, Water] {
        w.set(0, 111, -1, floor);
        let out = l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
        assert_eq!(out.changed, (floor == Water).then_some(SITE));
    }
    assert_eq!(at(&mut w, SITE), Frogspawn);
    assert_eq!(a.pack.items.belt[0], None);
    advance(&mut w, &mut l, 1);
    l.change(&mut w, BELOW, Stone);
    advance(&mut w, &mut l, 1);
    assert_eq!(at(&mut w, SITE), Air);
    assert!(l.entities.is_empty());
    l.change(&mut w, BELOW, Water);
    l.change(&mut w, SITE, Frogspawn);
    advance(&mut w, &mut l, 1);
    let left = l.environment.incubation[&SITE].remaining;
    assert!((3599..11999).contains(&left));
    reload(&mut w, &mut l);
    advance(&mut w, &mut l, usize::from(left) - 1);
    assert_eq!(at(&mut w, SITE), Frogspawn);
    l.tick(&mut w, &[OBSERVER, OBSERVER]);
    assert_eq!(at(&mut w, SITE), Air);
    let n = young(&l, Creature::Frog);
    assert!((2..=5).contains(&n));
    assert!(l.entities.iter().all(|e| e.health == 6));
    reload(&mut w, &mut l);
    advance(&mut w, &mut l, 12000);
    assert_eq!(young(&l, Creature::Frog), n);
}

#[test]
fn sniffer_cracks_twice_only_loaded_ticks_and_moss_halves_the_base_delay() {
    let (mut w, mut l) = arena();
    for (i, (floor, base)) in [(Dirt, 8000), (MossBlock, 4000), (PaleMossBlock, 8000)]
        .into_iter()
        .enumerate()
    {
        w.set(0, 111, -1, floor);
        l.change(&mut w, SITE, SnifferEgg);
        let deadline = |l: &Life| {
            let n = l.environment.incubation[&SITE].remaining;
            assert!((base..base + 300).contains(&n), "{floor:?} {n}");
            usize::from(n)
        };
        let ticks = deadline(&l);
        advance(&mut w, &mut l, ticks - 1);
        l.growth_players = vec![[129., 112., 0.]];
        l.advance_incubation(&mut w);
        assert_eq!(at(&mut w, SITE), SnifferEgg);
        w.unload(ChunkPos::at(0, -1));
        advance(&mut w, &mut l, ticks);
        assert_eq!(at(&mut w, SITE), SnifferEgg);
        advance(&mut w, &mut l, 1);
        assert_eq!(at(&mut w, SITE), SnifferEgg1);
        let ticks = deadline(&l);
        reload(&mut w, &mut l);
        assert_eq!(deadline(&l), ticks);
        advance(&mut w, &mut l, ticks);
        assert_eq!(at(&mut w, SITE), SnifferEgg2);
        let ticks = deadline(&l);
        advance(&mut w, &mut l, ticks - 1);
        assert_eq!(young(&l, Creature::Sniffer), i);
        l.tick(&mut w, &[OBSERVER, OBSERVER]);
        assert_eq!(young(&l, Creature::Sniffer), i + 1);
        assert_eq!(at(&mut w, SITE), Air);
    }
}

#[test]
fn turtle_clusters_share_damage_and_each_break_requires_its_own_silk_tool() {
    let (mut w, mut l) = arena();
    let mut a = Explorer::default();
    l.change(&mut w, SITE, TurtleEgg2);
    a.pack.items.belt[0] = Some(Stack {
        count: 4,
        ..Stack::one(4376)
    });
    for count in 2..=4 {
        l.act(&mut w, &mut a, HIT, false, Some(Command::Use));
        assert_eq!(at(&mut w, SITE), Block::turtle_egg(count, 2));
    }
    l.act(&mut w, &mut a, HIT, false, Some(Command::Use));
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(4376)));
    reload(&mut w, &mut l);
    let silk = (0..4096)
        .filter_map(|seed| crate::enchant::roll(278, 40, seed))
        .find(|s| s.level(33) == 1)
        .unwrap();
    let mut pick = Stack::one(278);
    pick.enchant(silk);
    for (tool, block) in [(Some(pick), TurtleEgg2Trio), (None, TurtleEgg2Pair)] {
        a.pack.items.belt[0] = tool;
        for _ in 0..50 {
            if l.act(&mut w, &mut a, HIT, true, None).changed.is_some() {
                break;
            }
        }
        assert_eq!(at(&mut w, SITE), block);
        assert_eq!(drops(&l, 4376), 1);
    }
    let feet = [0.5, 112. + 7. / 16., -0.5];
    for (fall, wanted) in [(false, TurtleEgg2), (true, Air)] {
        for t in 0..1000 {
            l.environment.trample(&mut w, t, feet, fall, 31);
            if at(&mut w, SITE) == wanted {
                break;
            }
        }
        assert_eq!(at(&mut w, SITE), wanted);
        assert_eq!(drops(&l, 4376), 1);
    }
    assert!(l.environment.incubation.is_empty());
}

#[test]
fn turtle_eggs_wait_for_sand_random_ticks_then_hatch_the_whole_clutch_once() {
    let (mut w, mut l) = arena();
    let mut clock = Clock {
        state: TurtleEgg.state_id(),
        remaining: 0,
    };
    for floor in [Sand, RedSand, SuspiciousSand, SuspiciousSand3] {
        assert_eq!(clock.advance(TurtleEgg, floor, 21061, 4096), None);
        assert_eq!(
            clock.advance(TurtleEgg, floor, 21062, 4096),
            Some((TurtleEgg1, None))
        );
        assert_eq!(
            clock.advance(TurtleEgg, floor, 21904, 4096),
            Some((TurtleEgg1, None))
        );
        assert_eq!(clock.advance(TurtleEgg, floor, 21905, 4096), None);
        assert_eq!(clock.advance(TurtleEgg, floor, 21904, 4099), None);
        assert_eq!(
            clock.advance(TurtleEgg, floor, 0, 4096 * 500),
            Some((TurtleEgg1, None))
        );
    }
    l.change(&mut w, SITE, TurtleEggQuartet);
    advance(&mut w, &mut l, 100000);
    assert_eq!(at(&mut w, SITE), TurtleEggQuartet);
    l.change(&mut w, BELOW, RedSand);
    for block in [TurtleEgg1Quartet, TurtleEgg2Quartet, Air] {
        let t = (l.time + 1..)
            .find(|&t| crate::environment::incubation_roll(w.seed(), t, SITE) % 4096 < 3)
            .unwrap();
        l.time = t - 1;
        l.set_world_time(21500);
        reload(&mut w, &mut l);
        l.tick(&mut w, &[OBSERVER, OBSERVER]);
        assert_eq!(at(&mut w, BELOW), RedSand);
        assert_eq!(at(&mut w, SITE), block);
    }
    assert_eq!(young(&l, Creature::Turtle), 4);
    for e in &mut l.entities {
        e.age = 23999;
    }
    reload(&mut w, &mut l);
    l.tick(&mut w, &[OBSERVER]);
    l.tick(&mut w, &[OBSERVER]);
    assert_eq!(young(&l, Creature::Turtle), 0);
    assert_eq!(
        l.entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(s) if s.id == 589 => Some(s.count),
                _ => None,
            })
            .sum::<u8>(),
        4
    );
}

#[test]
fn two_feeders_share_one_saved_courtship_and_one_nest_or_item() {
    for (kind, food, floor) in [
        (Creature::Frog, 341, Water),
        (Creature::Turtle, 4282, Sand),
        (Creature::Sniffer, crate::orchard::TORCHFLOWER_SEEDS, Dirt),
    ] {
        let (mut w, mut l) = arena();
        w.set(0, 111, -1, floor);
        for (i, x) in [-0.5, 1.5].into_iter().enumerate() {
            l.entity([x, 112., 0.5], Body::Creature(kind), kind.max_hp());
            let mut a = Explorer {
                owner: 100 + i as u64,
                ..Explorer::default()
            };
            a.pack.items.belt[0] = Some(Stack::one(food));
            assert!(l.pet_use(&mut a, 0, i, food));
            assert_eq!(a.pack.items.belt[0], None);
        }
        for tick in 0..90 {
            if tick == 25 {
                reload(&mut w, &mut l);
            }
            l.tick(&mut w, &[OBSERVER, OBSERVER]);
        }
        assert_eq!(l.environment.cooldown.len(), 2, "{kind:?}");
        assert!(l.environment.love.is_empty());
        assert!(l.environment.owner.is_empty());
        assert_eq!(young(&l, kind), 0);
        if kind == Creature::Sniffer {
            assert_eq!(drops(&l, 4375), 1);
            assert!(l.environment.incubation.is_empty());
        } else {
            assert_eq!(l.environment.incubation.len(), 1);
            let b = at(&mut w, SITE);
            if kind == Creature::Frog {
                assert_eq!(b, Frogspawn);
            } else {
                assert!(matches!(b.turtle_eggs(), Some((1..=4, 0))));
            }
        }
    }
}

#[test]
fn hydrating_sources_track_wet_stage_changes_and_never_force_unloaded_columns() {
    let (mut w, mut l) = arena();
    for b in [
        DriedGhast,
        WetDriedGhast,
        WetDriedGhast2,
        WetDriedGhast3,
        DriedGhast3,
        Water,
    ] {
        l.change(&mut w, SITE, b);
        let wet = b.is_waterlogged();
        assert_eq!(
            w.hydrating_ghasts_near(OBSERVER).collect::<Vec<_>>(),
            if wet { vec![SITE] } else { vec![] }
        );
        reload(&mut w, &mut l);
        assert_eq!(w.hydrating_ghasts_near(OBSERVER).count(), usize::from(wet));
        w.unload(ChunkPos::at(0, -1));
        assert_eq!(w.hydrating_ghasts_near(OBSERVER).count(), 0);
    }
}

#[test]
fn pigman_seeks_exposed_eggs_and_ignores_covered_or_distant_clutches() {
    let (mut w, mut l) = arena();
    l.change(&mut w, SITE, TurtleEgg);
    assert!(l.environment.turtle_bait(&w, [24., 112., -0.5]).is_none());
    assert!(l.environment.turtle_bait(&w, [23., 115., -0.5]).is_some());
    w.set(0, 114, -1, Stone);
    assert!(l.environment.turtle_bait(&w, OBSERVER).is_none());
    w.set(0, 114, -1, Air);
    l.entity([3.5, 112., -0.5], Body::Creature(Creature::Pigman), 20);
    for _ in 0..500 {
        l.tick(&mut w, &[OBSERVER]);
        if at(&mut w, SITE) == Air {
            break;
        }
    }
    assert_eq!(at(&mut w, SITE), Air);
    assert_eq!(drops(&l, 4376), 0);
}

#[test]
fn a_saved_egg_route_stops_when_mob_griefing_is_disabled() {
    let approach = |allowed| {
        let (mut w, mut l) = arena();
        l.change(&mut w, SITE, TurtleEgg);
        l.entity([3.5, 112., -0.5], Body::Creature(Creature::Pigman), 20);
        for _ in 0..10 {
            l.tick(&mut w, &[OBSERVER]);
        }
        let before = l.entities[0].at;
        assert!(before[0] < 3.);
        l.rules.mob_griefing = allowed;
        reload(&mut w, &mut l);
        l.tick(&mut w, &[OBSERVER]);
        let after = l.entities[0].at;
        for _ in 0..500 {
            l.tick(&mut w, &[OBSERVER]);
        }
        (after, at(&mut w, SITE))
    };
    let (continuing, broken) = approach(true);
    let (stopped, saved) = approach(false);
    assert_ne!(continuing, stopped);
    assert_eq!((broken, saved), (Air, TurtleEgg));
}

#[test]
fn piston_moves_cracked_sniffer_but_breaks_the_other_eggs_without_drops() {
    for b in [SnifferEgg2, TurtleEgg2Quartet, Frogspawn] {
        let (mut w, mut l) = arena();
        let switch = [-2, 112, -1];
        let to = [1, 112, -1];
        if b == Frogspawn {
            w.set(0, 111, -1, Water);
        }
        l.change(&mut w, SITE, b);
        for (p, part) in [(switch, Lever), ([-1, 112, -1], StickyPiston)] {
            w.set(p[0], p[1], p[2], part);
            l.machines.edit(&mut w, p, [1., 0., 0.], [-1, 0, 0]);
        }
        assert!(l.machines.interact(&mut w, switch, 0));
        l.tick(&mut w, &[OBSERVER]);
        assert_eq!(at(&mut w, SITE), Block::piston_head([1, 0, 0]));
        assert_eq!(at(&mut w, to), if b == SnifferEgg2 { b } else { Air });
        assert_eq!(drops(&l, b.launch_id()), 0);
        for _ in 0..2 {
            l.tick(&mut w, &[OBSERVER]);
        }
        assert!(l.machines.interact(&mut w, switch, l.time));
        l.tick(&mut w, &[OBSERVER]);
        if b == SnifferEgg2 {
            assert_eq!(at(&mut w, SITE), b);
            assert_eq!(at(&mut w, to), Air);
            advance(&mut w, &mut l, 9000);
            assert_eq!(young(&l, Creature::Sniffer), 1);
        }
        assert!(l.environment.incubation.is_empty());
    }
}

#[test]
fn using_torchflower_seeds_feeds_the_targeted_sniffer() {
    let (mut w, mut l) = arena();
    l.entity([0.5, 112., 0.5], Body::Creature(Creature::Sniffer), 14);
    let mut a = Explorer::default();
    let food = Stack::one(crate::orchard::TORCHFLOWER_SEEDS);
    a.pack.items.belt[0] = Some(food);
    let aim = Aim { hit: None, ..AIM };
    l.act(&mut w, &mut a, aim, false, Some(Command::Use));
    assert_eq!(a.pack.items.belt[0], None);
    assert_eq!(l.environment.love.len(), 1);
    assert!(!a.journal.has(crate::progress::Goal::FeedSnifflet));
}

#[test]
fn young_feed_reduces_remaining_growth_and_each_adult_survives_reload() {
    for (k, food, duration, hp) in [
        (Creature::Frog, 341, 24000, 6),
        (Creature::Turtle, 4282, 24000, 30),
        (
            Creature::Sniffer,
            crate::orchard::TORCHFLOWER_SEEDS,
            48000,
            14,
        ),
        (Creature::HappyGhast, 332, 24000, 20),
    ] {
        let (mut w, mut l) = arena();
        let mut a = Explorer::default();
        if k == Creature::Frog {
            w.set(0, 112, -1, Water);
        }
        l.entity([0.5, 112., -0.5], Body::Young(k), hp);
        let id = l.entities[0].id;
        a.pack.items.belt[0] = Some(Stack::one(food));
        assert!(l.pet_use(&mut a, 0, 0, food));
        assert_eq!(a.pack.items.belt[0], None);
        assert_eq!(l.entities[0].age, duration / 10);
        assert_eq!(
            a.journal.has(crate::progress::Goal::FeedSnifflet),
            k == Creature::Sniffer
        );
        l.entities[0].age = duration - 1;
        l.tick(&mut w, &[OBSERVER]);
        reload(&mut w, &mut l);
        let adult = l.entities.iter().find(|e| e.id == id).unwrap();
        assert!(
            matches!(adult.body,Body::Creature(kind) if kind==k),
            "{k:?}"
        );
        assert_eq!(adult.health, k.max_hp());
        assert!(!l.environment.owner.contains_key(&id));
    }
}

#[test]
fn replacing_a_nearly_hatched_egg_revokes_its_deadline() {
    let (mut w, mut l) = arena();
    l.change(&mut w, SITE, SnifferEgg2);
    advance(&mut w, &mut l, 7999);
    l.change(&mut w, SITE, Air);
    l.change(&mut w, SITE, SnifferEgg2);
    reload(&mut w, &mut l);
    advance(&mut w, &mut l, 1);
    assert_eq!(at(&mut w, SITE), SnifferEgg2);
    assert_eq!(young(&l, Creature::Sniffer), 0);
    w.set(0, 112, -1, Stone);
    advance(&mut w, &mut l, 8000);
    assert_eq!(at(&mut w, SITE), Stone);
    assert!(l.environment.incubation.is_empty() && l.entities.is_empty());
}

#[test]
fn falling_blocks_drop_once_without_covering_or_trampling_turtle_eggs() {
    for (eggs, falling) in [(TurtleEgg, Sand), (TurtleEgg2Quartet, AnvilEast)] {
        let (mut w, mut l) = arena();
        l.change(&mut w, SITE, eggs);
        l.change(&mut w, [0, 117, -1], falling);
        for t in 1..=30 {
            l.environment.tick(&mut w, t, &[OBSERVER]);
            if t == 6 {
                assert_eq!(w.get(0, 117, -1), Air);
                reload(&mut w, &mut l);
            }
        }
        assert_eq!(at(&mut w, SITE), eggs);
        assert_eq!(w.get(0, 113, -1), Air);
        assert_eq!(
            l.environment.detached,
            [(SITE, Stack::one(falling.launch_id()))]
        );
        assert!(l.environment.incubation.contains_key(&SITE));
    }
}

#[test]
fn turtle_eggs_can_suspend_a_lantern_until_the_last_egg_breaks() {
    let (mut w, mut l) = arena();
    let mut a = Explorer::default();
    a.pack.items.belt[0] = Some(Stack::one(4174));
    l.change(&mut w, BELOW, Air);
    l.change(&mut w, SITE, TurtleEgg2Pair);
    let under = Aim {
        hit: Some((SITE, BELOW)),
        ..AIM
    };
    l.act(&mut w, &mut a, under, false, Some(Command::Use));
    assert_eq!(at(&mut w, BELOW), HangingLantern);
    assert_eq!(a.pack.items.belt[0], None);
    reload(&mut w, &mut l);
    for (eggs, expected) in [(TurtleEgg2, HangingLantern), (Air, Air)] {
        l.change(&mut w, SITE, eggs);
        l.tick(&mut w, &[OBSERVER]);
        l.tick(&mut w, &[OBSERVER]);
        assert_eq!(at(&mut w, BELOW), expected);
    }
    assert_eq!(drops(&l, 4174), 1);
}

#[test]
fn frogspawn_delay_is_half_open_and_preserves_existing_deadlines() {
    for (roll, remaining) in [(0, 3599), (8399, 11998), (8400, 3599)] {
        let mut clock = Clock {
            state: Frogspawn.state_id(),
            remaining: 0,
        };
        assert!(clock.advance(Frogspawn, Water, 0, roll).is_none());
        assert_eq!(clock.remaining, remaining);
    }
    let mut old = Clock {
        state: Frogspawn.state_id(),
        remaining: 12000,
    };
    assert!(old.advance(Frogspawn, Water, 0, 1).is_none());
    assert_eq!(old.remaining, 11999);
}

#[test]
fn a_committed_frog_carries_across_reload_and_walks_to_the_bank_exactly_once() {
    let (mut w, mut l) = arena();
    for x in -4..=4 {
        for z in -4..=4 {
            if x == -4 || x == 4 || z == -4 || z == 4 {
                for y in 112..=115 {
                    w.set(x, y, z, Stone);
                }
            }
        }
    }
    let mut a = Explorer::default();
    for (i, x) in [-1.5, -0.5].into_iter().enumerate() {
        l.entity([x, 112., 0.5], Body::Creature(Creature::Frog), 10);
        a.pack.items.belt[0] = Some(Stack::one(341));
        assert!(l.pet_use(&mut a, 0, i, 341));
    }
    for _ in 0..60 {
        l.tick(&mut w, &[OBSERVER]);
        if l.brains.values().any(|b| b.nest_wait.is_some()) {
            break;
        }
    }
    let parents: Vec<_> = l
        .brains
        .iter()
        .filter_map(|(&id, b)| b.nest_wait.map(|_| id))
        .collect();
    assert_eq!(parents.len(), 1);
    let id = parents[0];
    assert!(l.environment.incubation.is_empty());
    assert_eq!(l.environment.cooldown.len(), 2);
    reload(&mut w, &mut l);
    assert_eq!(l.brains[&id].nest_wait, Some(0));
    let mut old: serde_json::Value = serde_json::to_value(&l).unwrap();
    old["brains"][id.to_string()]
        .as_object_mut()
        .unwrap()
        .remove("nest_wait");
    let old: Life = serde_json::from_value(old).unwrap();
    assert!(old.brains[&id].nest_wait.is_none());
    l.environment.cooldown.remove(&id);
    let i = l.entities.iter().position(|e| e.id == id).unwrap();
    a.pack.items.belt[0] = Some(Stack::one(341));
    assert!(l.pet_use(&mut a, 0, i, 341));
    assert!(l.environment.love.is_empty());
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(341)));
    let start = l.entities[i].at;
    w.set(2, 111, 0, Water);
    for y in 112..=115 {
        for z in -3..=3 {
            w.set(0, y, z, Stone);
        }
    }
    for _ in 0..60 {
        l.tick(&mut w, &[OBSERVER]);
    }
    assert!(l.environment.incubation.is_empty());
    assert_eq!(l.brains[&id].nest_wait, Some(0));
    reload(&mut w, &mut l);
    for y in 112..=115 {
        w.set(0, y, 0, Air);
    }
    for _ in 0..220 {
        l.tick(&mut w, &[OBSERVER]);
        if l.brains[&id].nest_wait.is_none() {
            break;
        }
    }
    let end = l.entities.iter().find(|e| e.id == id).unwrap().at;
    assert_eq!(at(&mut w, [2, 112, 0]), Frogspawn, "{start:?} -> {end:?}");
    assert!(dist(start, end) > 1.);
    let [x, y, z] = cell(end);
    assert_eq!(y, 112);
    assert_eq!((x - 2).abs() + z.abs(), 1);
    assert_eq!(l.brains[&id].nest_wait, None);
    assert_eq!(l.environment.incubation.len(), 1);
    reload(&mut w, &mut l);
    for _ in 0..40 {
        l.tick(&mut w, &[OBSERVER]);
    }
    assert_eq!(l.environment.incubation.len(), 1);
}

#[test]
fn frogspawn_clocks_hatch_independently_at_both_ends_of_the_delay_range() {
    use crate::environment::incubation_roll;
    for limit in [3600, 11999] {
        let (mut w, mut l) = arena();
        let other = [2, 112, -1];
        let start = (1..1_000_000)
            .find(|&t| incubation_roll(w.seed(), t, SITE) % 8400 == limit - 3600)
            .unwrap();
        l.time = start - 1;
        let mut deadlines = [SITE, other].map(|p @ [x, y, z]| {
            l.change(&mut w, [x, y - 1, z], Water);
            l.change(&mut w, p, Frogspawn);
            (3600 + incubation_roll(w.seed(), start, p) % 8400, p)
        });
        assert_eq!(deadlines[0].0, limit);
        assert_ne!(deadlines[1].0, limit);
        deadlines.sort();
        let mut elapsed = 0;
        let mut total = 0;
        for (deadline, p) in deadlines {
            advance(&mut w, &mut l, (deadline - elapsed - 1) as usize);
            reload(&mut w, &mut l);
            assert_eq!(at(&mut w, p), Frogspawn);
            assert_eq!(young(&l, Creature::Frog), total);
            advance(&mut w, &mut l, 1);
            assert_eq!(at(&mut w, p), Air);
            let count = young(&l, Creature::Frog);
            assert!((2..=5).contains(&(count - total)));
            elapsed = deadline;
            total = count;
        }
        advance(&mut w, &mut l, (12000 - elapsed) as usize);
        assert_eq!(young(&l, Creature::Frog), total);
        assert!(l.environment.incubation.is_empty());
    }
    for n in 2..=5 {
        let mut clock = Clock {
            state: Frogspawn.state_id(),
            remaining: 1,
        };
        assert_eq!(
            clock.advance(Frogspawn, Water, 0, n - 2),
            Some((Air, Some((Creature::Frog, n as u8))))
        );
    }
}

#[test]
fn sniffer_egg_samples_support_at_each_crack_and_honors_legacy_save_clocks() {
    let (mut w, mut l) = arena();
    let mut spans = std::collections::BTreeSet::new();
    for t in 0..64 {
        l.time = t;
        l.change(&mut w, SITE, SnifferEgg);
        let first = l.environment.incubation[&SITE].remaining;
        assert!((8000..8300).contains(&first));
        spans.insert(first);
        l.change(&mut w, SITE, Air);
    }
    assert!(spans.len() > 1);
    l.change(&mut w, SITE, SnifferEgg);
    let first = l.environment.incubation[&SITE].remaining;
    l.change(&mut w, BELOW, MossBlock);
    reload(&mut w, &mut l);
    advance(&mut w, &mut l, usize::from(first) - 1);
    assert_eq!(at(&mut w, SITE), SnifferEgg);
    advance(&mut w, &mut l, 1);
    assert_eq!(at(&mut w, SITE), SnifferEgg1);
    assert!((4000..4300).contains(&l.environment.incubation[&SITE].remaining));

    // A partially elapsed old clock is authoritative, even over changed ground.
    l.environment.incubation.get_mut(&SITE).unwrap().remaining = 2;
    l.change(&mut w, BELOW, PaleMossBlock);
    reload(&mut w, &mut l);
    advance(&mut w, &mut l, 1);
    assert_eq!(at(&mut w, SITE), SnifferEgg1);
    advance(&mut w, &mut l, 1);
    assert_eq!(at(&mut w, SITE), SnifferEgg2);
    // Old saves between placement and the first tick have no deadline yet.
    l.environment.incubation.get_mut(&SITE).unwrap().remaining = 0;
    reload(&mut w, &mut l);
    advance(&mut w, &mut l, 1);
    assert!((7999..8299).contains(&l.environment.incubation[&SITE].remaining));
}

#[test]
fn dried_ghast_only_counts_when_placed_directly_into_water() {
    for wet in [false, true] {
        let (mut w, mut l) = arena();
        let mut a = Explorer::default();
        if wet {
            l.change(&mut w, SITE, Water);
        }
        a.pack.items.belt[0] = Some(Stack::one(4373));
        l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
        assert_eq!(at(&mut w, SITE).dried_ghast_state().map(|s| s.2), Some(wet));
        assert_eq!(a.journal.has(crate::progress::Goal::DriedGhast), wet);
    }
}
