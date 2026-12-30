//! Luck adjusts the fishing pools. The authoritative world tracks casts
//! that lost open-water access separately from the shared bobber record.
use super::*;
use crate::{environment::mix, furnishings::FishingLine};

impl Alchemy {
    pub(in crate::life) fn observe_line(&mut self, w: &mut World, owner: u64, line: FishingLine) {
        if !line.hooked()
            && self.closed_water.get(&owner) != Some(&line.cast)
            && !open_water(w, line.float)
        {
            self.closed_water.insert(owner, line.cast);
        }
    }
    pub(in crate::life) fn retrieve(
        &mut self,
        w: &mut World,
        a: &Explorer,
        line: FishingLine,
        roll: u64,
    ) -> Stack {
        use rustcraft_voxel::climate::Habitat::{BambooJungle, Jungle, SparseJungle};

        let open =
            self.closed_water.remove(&a.owner) != Some(line.cast) && open_water(w, line.float);
        let [x, y, z] = cell(line.float);
        let jungle = matches!(w.habitat(x, y, z), Jungle | SparseJungle | BambooJungle);
        let level = a.gear.active(Effect::Luck).map_or(0, |amp| 1 + amp.min(2));
        let rod = self.rods.get(&a.owner).filter(|rod| rod.time == line.cast);
        draw(roll, level + rod.map_or(0, |r| r.luck), open, jungle)
    }
}

fn open_water(w: &mut World, point: Point) -> bool {
    let [x, y, z] = cell(point);
    let mut surface = false;
    for j in y - 1..=y + 2 {
        let mut air = None;
        for i in x - 2..=x + 2 {
            for k in z - 2..=z + 2 {
                let b = w.get(i, j, k);
                let above = match b {
                    Block::Air | Block::LilyPad => true,
                    _ if b.water_material().is_water_source() && FishingLine::can_float(b) => false,
                    _ => return false,
                };
                if (j <= y && above) || (surface && !above) || air.is_some_and(|a| a != above) {
                    return false;
                }
                air = Some(above);
            }
        }
        surface |= air == Some(true);
    }
    true
}

fn draw(roll: u64, level: u8, open: bool, jungle: bool) -> Stack {
    let luck = u64::from(level);
    let fish = 85 - luck;
    let junk = 10u64.saturating_sub(2 * luck);
    let treasure = if open { 5 + 2 * luck } else { 0 };
    // Keep the original species roll for ordinary rods and the original
    // pool roll for catches with Luck. Never reuse a pool roll for species.
    let (pool, detail) = if level == 0 {
        (mix(roll), roll)
    } else {
        (roll, mix(roll))
    };
    let slot = pool % (fish + junk + treasure);
    if slot < fish {
        return crate::fish::catch(detail);
    }
    if slot >= fish + junk {
        return match detail % 6 {
            0 => Stack::one(329),
            1 => Stack::one(691),
            2 => {
                let mut book = Stack::one(403);
                book.enchant(crate::enchant::fishing_book(mix(detail)));
                book
            }
            3 => {
                let mut item = worn(261, detail, 0.25);
                let mut spells = crate::enchant::Enchantments::default();
                spells.add(34, 3);
                item.enchant(spells);
                item
            }
            4 => {
                let mut rod = worn(346, detail, 0.25);
                rod.enchant(crate::enchant::roll(346, 30, mix(detail)).expect("level 30 rod"));
                rod
            }
            _ => Stack::one(421),
        };
    }
    draw_junk(detail, jungle)
}

fn draw_junk(detail: u64, jungle: bool) -> Stack {
    // Jungle habitats add ten bamboo slots without replacing other items.
    match detail % if jungle { 110 } else { 100 } {
        0..=16 => Stack::one(111),
        17..=21 => Stack::one(280),
        22..=26 => Stack::one(287),
        27..=36 => Stack::one(281),
        37..=46 => Stack::one(334),
        47..=48 => worn(346, detail, 0.9),
        49 => Stack {
            count: 10,
            ..Stack::one(601)
        },
        50..=59 => Stack::one(642),
        60..=69 => Stack::one(352),
        70..=79 => worn(301, detail, 0.9),
        80..=89 => Stack::one(367),
        90..=99 => Stack::one(373),
        _ => Stack::one(203),
    }
}

fn worn(id: u16, detail: u64, max_remaining: f32) -> Stack {
    let wear = crate::item(id).unwrap().wear;
    let remaining = (detail >> 40) as f32 / (1 << 24) as f32 * max_remaining;
    // A stack at maximum damage is invalid. Keep at least one use.
    let damage = (f32::from(wear) * (1. - remaining)) as u16;
    Stack {
        meta: u64::from(damage.min(wear - 1)),
        ..Stack::one(id)
    }
}

#[cfg(test)]
mod validation {
    use super::*;
    use crate::{
        alchemy::{Delivery, Formula, Grade, Kind},
        validation::record,
    };
    use serde_json::json;
    const FLOAT: Point = [0.5, 110.8, 0.5];

    fn pool() -> World {
        let mut w = World::new(73);
        for x in -2..=2 {
            for z in -2..=2 {
                for y in 109..=112 {
                    w.set(x, y, z, if y > 110 { Block::Air } else { Block::Water });
                }
            }
        }
        w
    }
    #[test]
    fn ordinary_casts_can_catch_junk_and_roll_treasure_only_once() {
        let mut w = pool();
        let mut alchemy = Alchemy::default();
        let actor = Explorer::default();
        let line = FishingLine {
            hand: [0.5, 111., 0.5],
            float: FLOAT,
            cast: 31,
            nibble: 443,
        };
        for open in [true, false] {
            if !open {
                w.set(2, 109, -2, Block::FlowingWater);
            }
            let mut totals = [0; 3];
            for roll in 0..10_000 {
                let s = alchemy.retrieve(&mut w, &actor, line, mix(roll));
                assert!(s.valid());
                totals[category(s)] += 1;
            }
            record(
                "fishing_pool",
                if open { "open" } else { "closed" },
                json!({"totals": totals}),
            );
            let expected = if open {
                [8500, 1000, 500]
            } else {
                [8947, 1053, 0]
            };
            for (n, target) in totals.into_iter().zip(expected) {
                assert!(i32::abs_diff(n, target) < 150, "open={open}: {totals:?}");
            }
            if !open {
                assert_eq!(totals[2], 0);
            }
        }
    }

    #[test]
    fn fishing_bubble_columns_keep_treasure_eligible_but_streams_and_slabs_do_not() {
        let mut w = pool();
        let a = Explorer::default();
        let line = FishingLine {
            hand: [0.5, 111., 0.5],
            float: FLOAT,
            cast: 31,
            nibble: 443,
        };
        let roll = (0..2000)
            .find(|&n| treasure(draw(n, 0, true, false)))
            .unwrap();
        for (block, eligible) in [
            (Block::BubbleColumn, true),
            (Block::BubbleColumnDown, true),
            (Block::Seagrass, true),
            (Block::FlowingWater, false),
            (Block::Slab.with_waterlogged(true), false),
        ] {
            let mut alchemy = Alchemy::default();
            w.set(2, 109, -2, block);
            alchemy.observe_line(&mut w, a.owner, line);
            // Removing a genuine obstruction cannot restore a lost prize.
            w.set(2, 109, -2, Block::Water);
            let prize = alchemy.retrieve(&mut w, &a, line, roll);
            assert_eq!(treasure(prize), eligible, "{block:?}");
        }
    }

    #[test]
    fn every_treasure_requires_an_uninterrupted_open_water_cast() {
        let mut seen = std::collections::BTreeSet::new();
        let mut w = pool();
        let a = Explorer::default();
        let line = FishingLine {
            hand: [0.5, 111., 0.5],
            float: FLOAT,
            cast: 39,
            nibble: 452,
        };
        for roll in 0..2000 {
            let mut alchemy = Alchemy::default();
            let reward = alchemy.retrieve(&mut w, &a, line, roll);
            if !treasure(reward) || !seen.insert(reward.id) {
                continue;
            }
            assert!(reward.valid());
            let saved = serde_json::to_vec(&reward).unwrap();
            assert_eq!(serde_json::from_slice::<Stack>(&saved).unwrap(), reward);
            if matches!(reward.id, 261 | 346) {
                assert_ne!(reward.spells().0, 0);
                if reward.id == 261 {
                    assert_eq!(reward.spells().level(34), 3);
                }
                let wear = crate::item(reward.id).unwrap().wear;
                assert!(reward.damage() >= wear * 3 / 4);
            }
            w.set(-2, 109, 2, Block::Stone);
            alchemy.observe_line(&mut w, a.owner, line);
            w.set(-2, 109, 2, Block::Water);
            let mut restored: Alchemy =
                serde_json::from_slice(&serde_json::to_vec(&alchemy).unwrap()).unwrap();
            assert!(!treasure(restored.retrieve(&mut w, &a, line, roll)));
        }
        assert_eq!(
            seen.into_iter().collect::<Vec<_>>(),
            [261, 329, 346, 403, 421, 691]
        );
    }

    fn treasure(s: Stack) -> bool {
        matches!(s.id, 261 | 329 | 403 | 421 | 691) || s.id == 346 && s.spells().0 != 0
    }

    fn category(s: Stack) -> usize {
        match s.id {
            349 | crate::fish::RAW_SALMON | crate::fish::REEF | crate::fish::PUFFER => 0,
            _ if treasure(s) => 2,
            _ => 1,
        }
    }

    #[test]
    fn jungle_bamboo_preserves_the_weights_of_other_junk() {
        for jungle in [false, true] {
            let mut counts = std::collections::BTreeMap::new();
            for detail in 0..if jungle { 110 } else { 100 } {
                let item = draw_junk(detail, jungle);
                assert!(item.valid());
                *counts.entry(item.id).or_insert(0) += 1;
            }
            assert_eq!(counts.remove(&203), jungle.then_some(10));
            assert_eq!(
                counts.into_iter().collect::<Vec<_>>(),
                [
                    (111, 17),
                    (280, 5),
                    (281, 10),
                    (287, 5),
                    (301, 10),
                    (334, 10),
                    (346, 2),
                    (352, 10),
                    (367, 10),
                    (373, 10),
                    (601, 1),
                    (642, 10)
                ]
            );
        }
    }

    #[test]
    fn luck_changes_weights_and_limits_treasure_to_open_water() {
        let mut junk = std::collections::BTreeSet::new();
        let mut treasures = std::collections::BTreeSet::new();
        let mut totals = [0; 3];
        for (level, fish, trash, prizes) in [
            (1, 84u8, 8, 7),
            (2, 83, 6, 9),
            (3, 82, 4, 11),
            (4, 81, 2, 13),
            (5, 80, 0, 15),
            (6, 79, 0, 17),
        ] {
            for prizes in [0, prizes] {
                let open = prizes != 0;
                let mut counts = [0; 3];
                for roll in 0..u64::from(fish + trash + prizes) {
                    let s = draw(roll, level, open, false);
                    assert!(s.valid());
                    counts[category(s)] += 1;
                }
                assert_eq!(counts, [fish, trash, prizes]);
                if level == 1 && open {
                    totals = counts;
                }
            }
        }
        for n in 0..1024 {
            let s = draw(84 + 99 * n, 1, true, false);
            assert!(s.valid());
            if s.id == 601 {
                assert_eq!(s.count, 10);
            }
            if matches!(s.id, 301 | 346) {
                let wear = crate::item(s.id).unwrap().wear;
                assert!(s.damage() >= wear / 10);
                assert_eq!(s.spells().level(34), 0);
            }
            junk.insert(s.id);
            treasures.insert(draw(92 + 99 * n, 1, true, false).id);
        }
        assert_eq!(
            junk.iter().copied().collect::<Vec<_>>(),
            [111, 280, 281, 287, 301, 334, 346, 352, 367, 373, 601, 642]
        );
        assert!((0..1024).any(|n| draw(84 + 99 * n, 1, true, true).id == 203));
        assert_eq!(
            treasures.iter().copied().collect::<Vec<_>>(),
            [261, 329, 346, 403, 421, 691]
        );
        record(
            "elixir_behavior",
            "Luck/weights",
            json!({"pools":totals,"supported_junk":junk.len(),"supported_treasure":treasures}),
        );
    }
    #[test]
    fn luck_can_catch_ten_ink_sacs_in_open_or_closed_water() {
        // This roll selects ten ink sacs in both pools, or puffer without Luck.
        let roll = 10_397_392_594_134_697_396;
        let ink = Stack {
            count: 10,
            ..Stack::one(601)
        };
        let line = FishingLine {
            hand: [0.5, 111., 0.5],
            float: FLOAT,
            cast: 31,
            nibble: 443,
        };
        let mut a = Explorer {
            owner: 77,
            ..Default::default()
        };
        let mut alchemy = Alchemy::default();
        let mut w = pool();
        assert_eq!(
            alchemy.retrieve(&mut w, &a, line, roll),
            Stack::one(crate::fish::PUFFER)
        );
        for d in Formula::find(Kind::Luck, Grade::Base)
            .unwrap()
            .doses(Delivery::Drink)
        {
            a.apply(d);
        }
        assert_eq!(a.gear.active(Effect::Luck), Some(0));
        assert!(open_water(&mut w, FLOAT));
        assert_eq!(alchemy.retrieve(&mut w, &a, line, roll), ink);
        w.set(2, 109, -2, Block::FlowingWater);
        assert!(!open_water(&mut w, FLOAT));
        assert_eq!(alchemy.retrieve(&mut w, &a, line, roll), ink);
    }
    #[test]
    fn enchanted_books_require_unbroken_open_water() {
        use crate::enchant::{FROST_WALKER, LUCK_OF_THE_SEA, LURE};
        let mut w = pool();
        let aim = Aim {
            feet: [0.5, 111., 2.5],
            direction: [0., -1., 0.],
            slot: 0,
            hit: None,
            can_place: false,
        };
        for (id, rank) in [
            (FROST_WALKER, 2),
            (LUCK_OF_THE_SEA, 2),
            (LUCK_OF_THE_SEA, 3),
            (LURE, 2),
            (LURE, 3),
        ] {
            let (owner, seed, nibble, book) = (0u64..128)
                .find_map(|owner| {
                    let seed = w.seed() ^ 31u64.rotate_left(19) ^ owner.rotate_left(37);
                    (151..=711).find_map(|t| {
                        let reward = draw(mix(seed ^ t), 0, true, false);
                        (reward.id == 403 && reward.spells().level(id) == rank)
                            .then_some((owner, seed, t, reward))
                    })
                })
                .unwrap();
            assert!(book.valid());
            for interrupted in [false, true] {
                let mut a = Explorer {
                    owner,
                    ..Default::default()
                };
                a.pack.items.belt[0] = Some(Stack::one(346));
                let mut life = Life {
                    time: 31,
                    ..Default::default()
                };
                life.furnishings.lines.insert(
                    a.owner,
                    FishingLine {
                        hand: aim.feet,
                        float: FLOAT,
                        cast: 31,
                        nibble,
                    },
                );
                if interrupted {
                    w.set(2, 109, -2, Block::FlowingWater);
                }
                life.tick_actor(&mut w, &mut a, aim.feet, false);
                w.set(2, 109, -2, Block::Water);
                life.time = nibble;
                life.act(&mut w, &mut a, aim, false, Some(Command::Use));
                let expected = if !interrupted {
                    book
                } else {
                    draw(mix(seed ^ nibble), 0, false, false)
                };
                assert!(
                    life.entities
                        .iter()
                        .any(|e| matches!(e.body, Body::Drop(s) if s == expected))
                );
                assert_eq!(a.pack.items.belt[0].unwrap().damage(), 1);
            }
        }
    }
    #[test]
    fn fishing_zero_lure_wait_rerolls_on_the_next_tick() {
        use crate::enchant::{Enchantments, LURE};
        let mut w = pool();
        let aim = Aim {
            feet: [0.5, 111., 0.5],
            direction: [0., -1., 0.],
            slot: 0,
            hit: None,
            can_place: false,
        };
        // First waits are 100, 200 and 300 ticks respectively. Each
        // exactly cancels Lure, costing one tick before the next roll.
        for (rank, cast, wait, approach) in
            [(1, 598, 458, 45), (2, 1745, 138, 65), (3, 3859, 76, 69)]
        {
            let mut actor = Explorer {
                owner: 77,
                ..Default::default()
            };
            let mut rod = Stack::one(346);
            let mut spells = Enchantments::default();
            spells.add(LURE, rank);
            rod.enchant(spells);
            actor.pack.items.belt[0] = Some(rod);
            let mut life = Life {
                time: cast,
                ..Default::default()
            };
            life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
            assert_eq!(
                life.furnishings.lines[&77].nibble,
                cast + 1 + wait + approach
            );
        }
    }

    #[test]
    fn raising_a_pool_checks_the_new_surface_through_reload() {
        let aim = Aim {
            feet: [0.5, 111., 0.5],
            direction: [0., -1., 0.],
            slot: 0,
            hit: None,
            can_place: false,
        };
        for (roof, remove, expected) in [(false, false, 403), (true, false, 349), (true, true, 349)]
        {
            let mut w = pool();
            let mut actor = Explorer {
                owner: 77,
                ..Default::default()
            };
            actor.pack.items.belt[0] = Some(Stack::one(346));
            let mut life = Life {
                time: 812,
                ..Default::default()
            };
            life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
            for x in -2..=2 {
                for z in -2..=2 {
                    w.set(x, 111, z, Block::Water);
                }
            }
            if roof {
                w.set(2, 113, -2, Block::Stone);
            }
            life.time = 1073;
            life.tick(&mut w, &[]);
            life.tick_actor(&mut w, &mut actor, aim.feet, false);
            if remove {
                w.set(2, 113, -2, Block::Air);
            }
            life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
            let line = life.furnishings.lines[&77];
            assert_eq!((line.cast, line.nibble), (812, 1126));
            life.time = 1126;
            life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
            let drop = life.entities.iter().find_map(|e| match e.body {
                Body::Drop(s) => Some(s.id),
                _ => None,
            });
            assert_eq!(drop, Some(expected), "roof {roof}, removed {remove}");
            assert_eq!(line.float[1].floor(), 111.);
        }
    }

    #[test]
    fn an_absent_anglers_line_still_checks_open_water_across_reload() {
        let aim = Aim {
            feet: [0.5, 111., 0.5],
            direction: [0., -1., 0.],
            slot: 0,
            hit: None,
            can_place: false,
        };
        for (tick, catch) in [(1073, 403), (1074, 349), (1100, 349), (1126, 349)] {
            let mut w = pool();
            let mut actor = Explorer {
                owner: 77,
                ..Default::default()
            };
            actor.pack.items.belt[0] = Some(Stack::one(346));
            let mut life = Life {
                time: 812,
                ..Default::default()
            };
            life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
            assert_eq!(life.furnishings.lines[&77].nibble, 1126);
            life.close(&mut actor, aim.feet);
            life.time = tick - 1;
            w.set(2, 109, -2, Block::Stone);
            life.tick(&mut w, &[]);
            w.set(2, 109, -2, Block::Water);
            life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
            life.time = life.furnishings.lines[&77].nibble;
            life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
            let item = life
                .entities
                .iter()
                .find_map(|e| match e.body {
                    Body::Drop(s) => Some(s),
                    _ => None,
                })
                .unwrap();
            assert_eq!(item.id, catch, "absent at {tick}");
            assert!(life.furnishings.lines.is_empty() && life.alchemy.closed_water.is_empty());
        }
    }

    #[test]
    fn fishing_treasure_checks_approach_and_bite_across_reload_and_retry() {
        let aim = Aim {
            feet: [0.5, 111., 0.5],
            direction: [0., -1., 0.],
            slot: 0,
            hit: None,
            can_place: false,
        };
        // Seed 73 and this owner roll a book then a name tag on the
        // same cast. Clear conditions give waits of 261 and 179 ticks.
        for (miss, obstruction, prize) in [
            (false, 812, Some(403)),
            (false, 1073, Some(403)),
            (false, 1074, None),
            (false, 1126, None),
            (true, 1342, Some(421)),
            (true, 1343, None),
            (true, 1419, None),
        ] {
            let mut w = pool();
            let mut actor = Explorer {
                owner: 77,
                ..Default::default()
            };
            actor.pack.items.belt[0] = Some(Stack::one(346));
            let mut life = Life {
                time: 812,
                ..Default::default()
            };
            if obstruction == 812 {
                w.set(2, 109, -2, Block::FlowingWater);
            }
            life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
            assert_eq!(life.furnishings.lines[&77].nibble, 1126);
            if miss {
                // Lose eligibility during the first bite, then miss it.
                life.time = 1126;
                w.set(2, 109, -2, Block::FlowingWater);
                life.tick_actor(&mut w, &mut actor, aim.feet, false);
                w.set(2, 109, -2, Block::Water);
                assert_eq!(life.alchemy.closed_water.get(&77), Some(&812));
                life.time = 1162;
                life.tick(&mut w, &[]);
                assert_eq!(life.furnishings.lines[&77].nibble, 1419);
            }
            life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
            life.time = obstruction;
            w.set(2, 109, -2, Block::FlowingWater);
            life.tick_actor(&mut w, &mut actor, aim.feet, false);
            w.set(2, 109, -2, Block::Water);
            life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
            if obstruction == 1074 {
                // An inconsistent save cannot grant a fresh idle interval
                // after this approach already failed its water check.
                life.alchemy.approaches.insert(77, 1126);
                life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
                life.tick(&mut w, &[]);
                assert_eq!(life.alchemy.closed_water.get(&77), Some(&812));
            }
            life.time = life.furnishings.lines[&77].nibble;
            life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
            let item = life
                .entities
                .iter()
                .find_map(|e| match e.body {
                    Body::Drop(s) => Some(s),
                    _ => None,
                })
                .unwrap();
            assert_eq!(
                treasure(item).then_some(item.id),
                prize,
                "tick {obstruction}"
            );
            assert!(life.furnishings.lines.is_empty() && life.alchemy.closed_water.is_empty());
        }
    }

    #[test]
    fn fishing_bonuses_survive_misses_and_reload_only_until_the_line_ends() {
        use crate::enchant::{Enchantments, LUCK_OF_THE_SEA, LURE};
        let mut w = pool();
        let aim = Aim {
            feet: [0.5, 111., 0.5],
            direction: [0., -1., 0.],
            slot: 0,
            hit: None,
            can_place: false,
        };
        for (rank, first, retry, second) in [
            (0, 408, 448, 599),
            (1, 308, 339, 571),
            (2, 208, 236, 310),
            (3, 108, 136, 258),
        ] {
            let mut actor = Explorer {
                owner: 77,
                ..Default::default()
            };
            let mut rod = Stack::one(346);
            let mut spells = Enchantments::default();
            spells.add(LURE, rank);
            spells.add(LUCK_OF_THE_SEA, rank);
            rod.enchant(spells);
            actor.pack.items.belt[0] = Some(rod);
            let mut life = Life {
                time: 49,
                ..Default::default()
            };
            life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
            let line = life.furnishings.lines[&actor.owner];
            assert_eq!(line.nibble, first);
            assert_eq!(line.nibble + line.reel_window(), retry);
            let save = serde_json::to_string(&life).unwrap();
            assert_eq!(save.contains("\"rods\""), rank != 0);
            let mut restored: Life = serde_json::from_str(&save).unwrap();
            for l in [&mut life, &mut restored] {
                l.time = retry - 1;
                l.tick(&mut w, &[]);
                assert_eq!(l.furnishings.lines[&actor.owner].nibble, second);
            }
            life.act(&mut w, &mut actor, Aim { slot: 1, ..aim }, false, None);
            assert!(life.furnishings.lines.is_empty() && life.alchemy.rods.is_empty());
            let mut expired = restored.clone();
            expired.time = line.cast + 3000;
            expired.tick(&mut w, &[]);
            assert!(expired.furnishings.lines.is_empty() && expired.alchemy.rods.is_empty());
            if rank != 3 {
                continue;
            }
            // Neither Luck I nor the rod alone wins this treasure. Swapping
            // rods after casting retains the bonus and wears the reeling rod.
            for potion in [false, true] {
                let mut a = actor.clone();
                a.pack.items.belt[0] = Some(Stack::one(346));
                if potion {
                    for d in Formula::find(Kind::Luck, Grade::Base)
                        .unwrap()
                        .doses(Delivery::Drink)
                    {
                        a.apply(d);
                    }
                }
                let mut l = restored.clone();
                l.time = second;
                l.act(&mut w, &mut a, aim, false, Some(Command::Use));
                let catch = l
                    .entities
                    .iter()
                    .find_map(|e| match e.body {
                        Body::Drop(s) => Some(s),
                        _ => None,
                    })
                    .unwrap();
                assert_eq!(catch.id == 329, potion);
                assert_eq!(a.pack.items.belt[0].unwrap().damage(), 1);
                assert!(l.furnishings.lines.is_empty() && l.alchemy.rods.is_empty());
            }
        }
    }

    #[test]
    fn treasure_requires_an_unbroken_open_water_cast_even_through_a_reload() {
        let mut w = pool();
        assert!(open_water(&mut w, FLOAT));
        w.set(-2, 111, 2, Block::LilyPad);
        assert!(open_water(&mut w, FLOAT));
        for [x, y, z] in [[0, 109, 0], [-2, 110, -2], [1, 111, 2], [2, 112, 2]] {
            let old = w.get(x, y, z);
            w.set(x, y, z, Block::Stone);
            assert!(!open_water(&mut w, FLOAT));
            w.set(x, y, z, old);
        }
        let aim = Aim {
            feet: [0.5, 111., 2.5],
            direction: [0., -1., 0.],
            slot: 0,
            hit: None,
            can_place: false,
        };
        let mut owner = Explorer {
            owner: 77,
            ..Default::default()
        };
        owner.pack.items.belt[0] = Some(Stack::one(346));
        let cast = 31;
        let nibble = (90..3000)
            .find(|&t| {
                mix(w.seed() ^ 31u64.rotate_left(19) ^ t ^ owner.owner.rotate_left(37)) % 99 >= 92
            })
            .unwrap();
        let roll = mix(w.seed() ^ 31u64.rotate_left(19) ^ nibble ^ owner.owner.rotate_left(37));
        let line = FishingLine {
            hand: aim.feet,
            float: FLOAT,
            cast,
            nibble,
        };
        let mut init = Life {
            time: cast,
            ..Default::default()
        };
        init.furnishings.lines.insert(owner.owner, line);
        for (lucky, interrupted) in [(false, false), (true, true), (true, false)] {
            let mut a = owner.clone();
            let mut l = init.clone();
            if lucky {
                for d in Formula::find(Kind::Luck, Grade::Base)
                    .unwrap()
                    .doses(Delivery::Drink)
                {
                    a.apply(d);
                }
            }
            if interrupted {
                w.set(2, 109, -2, Block::FlowingWater);
            }
            l.tick_actor(&mut w, &mut a, aim.feet, false);
            w.set(2, 109, -2, Block::Water);
            l = serde_json::from_value(serde_json::to_value(&l).unwrap()).unwrap();
            l.time = nibble;
            l.act(&mut w, &mut a, aim, false, Some(Command::Use));
            let drop = l
                .entities
                .iter()
                .find_map(|e| {
                    if let Body::Drop(s) = e.body {
                        Some(s)
                    } else {
                        None
                    }
                })
                .unwrap();
            if !lucky {
                assert_eq!(drop, crate::fish::catch(roll));
            }
            assert_eq!(drop.id == 329, lucky && !interrupted);
            assert_eq!(a.pack.items.belt[0].unwrap().damage(), 1);
            assert!(l.alchemy.closed_water.is_empty());
            record(
                "elixir_behavior",
                format!("Luck/cast/{lucky}/{interrupted}"),
                json!({"retrieved":drop,"saved":true}),
            );
        }
    }
}
