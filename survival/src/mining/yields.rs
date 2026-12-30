//! One reproducible roll per block edit, shared by players and natural harvests.
use crate::{Stack, enchant::Enchantments, environment::mix, life::Cell};
use rustcraft_voxel::Block;

#[derive(Clone, Copy)]
pub(crate) struct HarvestRoll {
    ordinary: u64,
    plant: u64,
}

impl HarvestRoll {
    pub(crate) fn new(seed: u64, time: u64, [x, y, z]: Cell) -> Self {
        let position = seed ^ (x as u64).rotate_left(21) ^ (y as u64).rotate_left(42) ^ z as u64;
        // A player can cut one plant per tick along a row. Raw time XOR z
        // cancels when both advance together, repeating the entire payout.
        // Separate the clock for instant harvests and preserve other rolls.
        Self {
            ordinary: mix(position ^ time),
            plant: mix(position ^ time.wrapping_mul(0x9e3779b97f4a7c15)),
        }
    }

    /// A successful pick break of a spawner destroys the cage even with
    /// Silk Touch. Ores give XP only when converted to their products.
    pub(crate) fn experience(self, material: Block, silk: bool) -> u32 {
        let roll = mix(self.ordinary ^ 0x7870);
        match material.launch_id() {
            52 => 15 + (roll % 15 + mix(roll) % 15) as u32,
            4307 if matches!(material.heart(), Some((_, _, true))) => 20 + (roll % 5) as u32,
            _ if silk => 0,
            4330 => 1,
            4329 | 4331..=4333 => 5,
            16 | 4104 => (roll % 3) as u32,
            21 | 4108 => 2 + (roll % 4) as u32,
            _ if material == Block::NetherQuartzOre => 2 + (roll % 4) as u32,
            56 | 142 | 143 | 4105 => 3 + (roll % 5) as u32,
            4110 => (roll % 2) as u32,
            73 | 74 | 4109 => 1 + (roll % 5) as u32,
            _ => 0,
        }
    }

    pub(crate) fn poisonous_potato(self) -> bool {
        mix(self.plant ^ u64::from(crate::orchard::POISONOUS_POTATO)).is_multiple_of(50)
    }

    pub(crate) fn berries(self, age: u8, fortune: u8) -> Stack {
        debug_assert!((2..=3).contains(&age));
        Stack {
            count: age - 1
                + (self.plant % 2) as u8
                + (mix(self.plant) % (1 + u64::from(fortune))) as u8,
            ..Stack::one(crate::orchard::SWEET_BERRIES)
        }
    }

    fn successes(mut roll: u64, attempts: u8, numerator: u8, denominator: u64) -> u8 {
        let mut count = 0;
        for _ in 0..attempts {
            count += u8::from(roll % denominator < u64::from(numerator));
            roll = mix(roll);
        }
        count
    }

    pub(crate) fn product(
        self,
        material: Block,
        age: u8,
        spells: Enchantments,
        base: Option<Stack>,
    ) -> Option<Stack> {
        let block = material.launch_id();
        if matches!(material.hanging_propagule(), Some(0..=3)) {
            return None;
        }
        if material.is_aquatic_plant() {
            return base;
        }
        let silk = spells.level(33) > 0;
        if material == Block::ChorusPlant {
            // Neither Fortune nor Silk Touch can change the fruit roll.
            return if self.plant & 1 == 0 { base } else { None };
        }
        if material.turtle_eggs().is_some() {
            return silk.then(|| Stack::one(block));
        }
        if silk && material.stem_pores().is_some() {
            return Some(Stack::one(4303));
        }
        if silk && matches!(block, 4327 | 4328) && !material.pot_cracked() {
            return crate::placement::pick(material);
        }
        // The mining rate already requires a pick for dead growth and cubes.
        if material.coral().is_some() {
            // A normal cube's portable form is already dead. Do not let
            // the generic same-ID rule restore the original living metadata.
            return if silk {
                crate::placement::pick(material)
            } else {
                base
            };
        }
        if silk && material.amethyst_facing().is_some() {
            return crate::placement::pick(material);
        }
        if silk && (matches!(block, 240 | 4307) || material.is_campfire()) && base.is_some() {
            return crate::placement::pick(material);
        }
        if silk && let Some(level) = material.honey() {
            return Some(Stack {
                meta: u64::from(level),
                ..Stack::one(block)
            });
        }
        if material.nether_vine() != 0 {
            let chance = [33, 55, 77, 100][usize::from(spells.level(35).min(3))];
            return if base.is_some() || silk || self.plant % 100 < chance {
                crate::placement::pick(material)
            } else {
                None
            };
        }
        if silk
            && (material.dry_grass()
                || material == Block::Podzol
                || material
                    .garden()
                    .is_some_and(|m| m.drop == rustcraft_voxel::GardenDrop::ClipOrSilk))
        {
            return crate::placement::pick(material);
        }
        if material.nylium() && silk && base.is_some() {
            return crate::placement::pick(material);
        }
        if silk
            && (matches!(block, 14 | 15 | 4103..=4110) || material.copper().is_some_and(|c| c.ore))
        {
            // Silk Touch cannot bypass the minimum pick tier.
            base?;
            return crate::placement::pick(material);
        }
        if silk {
            if let Some(count) = material.snow_layers() {
                // Silk Touch still requires a shovel. An entire drift
                // compacts into the separate snow block on harvest.
                base?;
                return Some(if count == 8 {
                    Stack::one(80)
                } else {
                    Stack {
                        count,
                        ..Stack::one(78)
                    }
                });
            }
            if let Some(host) = material.infested_host() {
                return crate::placement::pick(host);
            }
            if material == Block::NetherQuartzOre
                || material
                    .stone_pillar()
                    .is_some_and(|(base, _)| base == Block::Deepslate)
            {
                return crate::placement::pick(material);
            }
            match block {
                1
                | 2
                | 16
                | 18
                | 20
                | 21
                | 47
                | 56
                | 142
                | 143
                | 73
                | 74
                | 79
                | 80
                | 82
                | 89
                | 99
                | 100
                | 102
                | 103
                | 110
                | 160
                | 253
                | 4114
                | 4171
                | 4172
                | 4385
                | 4329..=4333 => return crate::placement::pick(material),
                // Each vein face is placed separately in the same cell.
                4334 => {
                    return Some(Stack {
                        count: material.sculk_faces().count() as u8,
                        ..Stack::one(block)
                    });
                }
                _ => {}
            }
        }
        let mut stack = base?;
        if !material.is_quarry()
            && !material.is_banner()
            && (stack.id == block || matches!((block, stack.id), (43, 44) | (26, 355)))
        {
            stack.meta = u64::from(material.variant());
        }
        let rank = if silk { 0 } else { spells.level(35).min(3) };
        let fortune = u64::from(rank);
        let roll = match block {
            31
            | 32
            | 59
            | 104
            | 105
            | 115
            | 180
            | 4189
            | 4198
            | 4253..=4255
            | 4273
            | 4274
            | 4367 => self.plant,
            _ => self.ordinary,
        };
        match block {
            4307 => stack.count = 1 + (roll % (3 + fortune)) as u8,
            _ if material == Block::NetherQuartzOre => {
                stack.count = (mix(roll) % (2 + fortune)).max(1) as u8;
            }
            _ if material == Block::GildedBlackstone
                && !silk
                && roll.is_multiple_of([10, 7, 4, 1][rank as usize]) =>
            {
                return Some(Stack {
                    id: 371,
                    meta: 0,
                    count: 2 + (mix(roll) % 4) as u8,
                });
            }
            13 if !silk && roll.is_multiple_of(10 - 3 * fortune) => return Some(Stack::one(318)),
            // Only a pick gives the four-shard yield eligible for Fortune.
            4235 if stack.count == 4 => {
                stack.count *= (mix(roll) % (2 + fortune)).max(1) as u8;
            }
            218 if stack.id == 604 => {
                stack.count += (roll % 4) as u8;
                stack.count *= (mix(roll) % (2 + fortune)).max(1) as u8;
            }
            14..=16 | 21 | 56 | 142 | 143 | 4104..=4108 | 4110 => {
                match block {
                    21 | 4108 => stack.count += (roll % 6) as u8,
                    4110 => stack.count += (roll % 5) as u8,
                    _ => {}
                }
                stack.count *= (mix(roll) % (2 + fortune)).max(1) as u8;
            }
            31 | 4189 | 4198 if stack.id == 295 => {
                if !roll.is_multiple_of(8) {
                    return None;
                }
                // Only the single-block grasses get a Fortune bonus.
                if block == 31 {
                    stack.count += (mix(roll) % (1 + 2 * fortune)) as u8;
                }
            }
            32 if stack.id == 280 => stack.count = (roll % 3) as u8,
            59 if age == 7 => stack.count += Self::successes(roll, 3 + rank, 4, 7),
            4367 if age == 3 => stack.count += Self::successes(roll, 3 + rank, 4, 7),
            4253 => return Some(self.berries(material.sweet_berry_age().unwrap(), rank)),
            4254 if material.cocoa_age() == Some(2) => stack.count = 3,
            180 | 4255 if age == 7 => stack.count = 2 + Self::successes(roll, 3 + rank, 4, 7),
            73 | 74 | 4109 => stack.count += (roll % (2 + fortune)) as u8,
            4114 => {
                // The base draw and Fortune bonus are independent, then capped.
                stack.count =
                    (stack.count + (roll % 2) as u8 + (mix(roll) % (1 + fortune)) as u8).min(5);
            }
            89 => stack.count = (stack.count + (roll % (3 + fortune)) as u8).min(4),
            // The remainder selects the base yield. Use the quotient for
            // an independent Fortune draw, then cap the combined harvest.
            103 => stack.count = (3 + roll % 5 + roll / 5 % (fortune + 1)).min(9) as u8,
            99 | 100 => stack.count = (roll % 9).saturating_sub(6) as u8,
            4273 | 4274 => stack.count = Self::successes(roll, 3, 8, 15),
            104 | 105 => stack.count = Self::successes(roll, 3, age + 1, 15),
            115 if age == 7 => stack.count = (2 + roll % 3 + roll / 3 % (fortune + 1)) as u8,
            _ => {}
        }
        (stack.count > 0).then_some(stack)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{environment::harvest_leaves, harvest};

    #[test]
    fn sculk_silk_is_the_only_block_drop_and_replaces_experience() {
        use super::super::harvest_state;
        let silk = (0..20)
            .map(|i| Enchantments(1u64 << (3 * i)))
            .find(|s| s.level(33) == 1)
            .unwrap();
        let r = HarvestRoll::new(1, 0, CELL);
        let mut vein_counts = [0; 7];
        for &b in Block::ALL
            .iter()
            .filter(|b| matches!(b.launch_id(), 4329..=4334))
        {
            let ordinary = harvest_state(b, 293, false, true).unwrap();
            assert_eq!(ordinary.drop, None);
            assert!(ordinary.ticks < harvest_state(b, 0, false, true).unwrap().ticks);
            let mut expected = crate::placement::pick(b).unwrap();
            if b.launch_id() == 4334 {
                assert_eq!(expected, Stack::one(4334));
                expected.count = b.sculk_faces().count() as u8;
                vein_counts[usize::from(expected.count)] += 1;
            }
            assert_eq!(
                r.product(b, 0, silk, ordinary.drop),
                Some(expected),
                "{b:?}"
            );
            assert_eq!(r.experience(b, true), 0);
            assert_eq!(
                r.experience(b, false),
                match b.launch_id() {
                    4330 => 1,
                    4334 => 0,
                    _ => 5,
                }
            );
        }
        // Every nonempty subset of the six faces, both wet and dry.
        assert_eq!(vein_counts, [0, 12, 30, 40, 30, 12, 2]);
    }

    #[test]
    fn meadow_seed_rolls_and_dry_grass_silk() {
        use super::super::harvest_state;
        use Block::*;
        let spells = |effect, rank| {
            (0..20)
                .map(|i| Enchantments(u64::from(rank) << (3 * i)))
                .find(|s| s.level(effect) == rank)
                .unwrap()
        };
        for b in [ShortDryGrass, TallDryGrass] {
            let roll = HarvestRoll::new(0, 0, CELL);
            let ordinary = harvest_state(b, 278, false, true).unwrap().drop;
            assert_eq!(ordinary, None);
            assert_eq!(
                roll.product(b, 0, spells(33, 1), ordinary),
                crate::placement::pick(b)
            );
        }
        for b in [
            LargeFern,
            LargeFernUpper,
            DoubleTallGrass,
            DoubleTallGrassUpper,
        ] {
            let base = harvest_state(b, 0, false, true).unwrap().drop;
            for rank in 0..=3 {
                let mut hits = 0;
                for plant in 0..8192 {
                    let roll = HarvestRoll { ordinary: 1, plant };
                    let drop = roll.product(b, 0, spells(35, rank), base);
                    assert_eq!(drop.is_some(), plant % 8 == 0);
                    if let Some(s) = drop {
                        assert_eq!(s, Stack::one(295));
                        hits += 1;
                    }
                }
                assert_eq!(hits, 1024);
            }
        }
    }

    #[test]
    fn grove_drops_use_the_actual_segment_and_tool() {
        use super::super::harvest_state;
        use Block::*;
        let base = |b, id| harvest_state(b, id, false, true).unwrap().drop;
        let enchanted = |id, n| {
            (0..20)
                .map(|i| Enchantments(n << (3 * i)))
                .find(|s| s.level(id) == n as u8)
                .unwrap()
        };
        let silk = enchanted(33, 1);
        let roll = HarvestRoll::new(0, 25, CELL);
        for b in [CrimsonNylium, WarpedNylium] {
            assert!(base(b, 0).is_none());
            assert_eq!(base(b, 270), Some(Stack::one(87)));
            assert_eq!(
                roll.product(b, 0, silk, base(b, 270)),
                crate::placement::pick(b)
            );
        }
        assert!(
            roll.product(NetherSprouts, 0, silk, base(NetherSprouts, 278))
                .is_none()
        );
        assert_eq!(
            base(NetherSprouts, 359),
            crate::placement::pick(NetherSprouts)
        );
        for b in [TwistingVinesPlant, WeepingVines25] {
            let pick = crate::placement::pick(b);
            assert_eq!(base(b, 359), pick);
            assert_eq!(roll.product(b, 0, silk, None), pick);
            for (rank, percent) in [33, 55, 77, 100].into_iter().enumerate() {
                let magic = enchanted(35, rank as u64);
                let count = (0..100)
                    .filter(|&plant| {
                        HarvestRoll {
                            plant,
                            ordinary: 100,
                        }
                        .product(b, 0, magic, None)
                            == pick
                    })
                    .count();
                assert_eq!(count, percent);
            }
        }
    }

    // Sample deterministic edits. Checking just extrema misses a common
    // failure where two rolls give a bias toward the middle of the range.
    const N: u64 = 32_768;
    const CELL: Cell = [3, 37, -17];

    #[test]
    fn ore_tiers_gate_enchantments_and_fortune_uses_the_right_distribution() {
        use super::super::harvest_state;
        use Block::*;
        let spell = |effect, rank| {
            (0..20)
                .map(|i| Enchantments(u64::from(rank) << (3 * i)))
                .find(|s| s.level(effect) == rank)
                .unwrap()
        };
        for (b, weak, min, max) in [
            (AncientDebris, 257, 1, 1),
            (DeepslateCoalOre, 271, 1, 1),
            (DeepslateDiamondOre, 274, 1, 1),
            (DeepslateGoldOre, 274, 1, 1),
            (GoldOre, 274, 1, 1),
            (DeepslateIronOre, 285, 1, 1),
            (IronOre, 285, 1, 1),
            (DeepslateLapisOre, 285, 4, 9),
            (DeepslateRedstoneOre, 274, 4, 5),
            (DeepslateGlowingOre, 274, 4, 5),
            (NetherGoldOre, 271, 2, 6),
        ] {
            let draw = HarvestRoll::new(11, 55, CELL);
            let rejected = harvest_state(b, weak, false, true).unwrap().drop;
            for ench in [spell(33, 1), spell(35, 3)] {
                assert_eq!(draw.product(b, 0, ench, rejected), None, "{b:?}");
            }
            let base = harvest_state(b, 278, false, true).unwrap().drop;
            for rank in 0..=3 {
                let ench = spell(35, rank);
                let mut expected = [0u64; 37];
                match b {
                    AncientDebris => expected[1] = 1,
                    DeepslateRedstoneOre | DeepslateGlowingOre => {
                        expected[min..=max + usize::from(rank)].fill(1);
                    }
                    _ => {
                        for amount in min..=max {
                            for bonus in 0..=rank + 1 {
                                expected[amount * usize::from(bonus.max(1))] += 1;
                            }
                        }
                    }
                }
                let mut observed = [0u64; 37];
                for t in 0..N {
                    let roll = HarvestRoll::new(13, t, CELL);
                    let drop = roll.product(b, 0, ench, base).unwrap();
                    observed[usize::from(drop.count)] += 1;
                }
                let total: u64 = expected.iter().sum();
                for (actual, freq) in observed.into_iter().zip(expected) {
                    let mean = N * freq / total;
                    assert!(
                        actual.abs_diff(mean) <= mean / 8,
                        "{b:?} fortune {rank}: {actual} vs {mean}"
                    );
                }
            }
        }
    }

    #[test]
    fn copper_ores_require_stone_and_repeat_only_whole_fortune_multipliers() {
        use crate::mining::harvest_state;
        use Block::*;
        let spell = |effect, rank| {
            (0..20)
                .map(|i| Enchantments(u64::from(rank) << (3 * i)))
                .find(|s| s.level(effect) == rank)
                .unwrap()
        };
        for b in [
            CopperOre,
            DeepslateCopperOre,
            RawCopperBlock,
            CopperBlock,
            ExposedCopper,
            WeatheredCopper,
            OxidizedCopper,
            WaxedCopperBlock,
            WaxedExposedCopper,
            WaxedWeatheredCopper,
            WaxedOxidizedCopper,
        ] {
            let draw = HarvestRoll::new(21, 125, CELL);
            for tool in [0, 270, 285, 271, 276, 359, 274, 257, 278] {
                let base = harvest_state(b, tool, false, true).unwrap().drop;
                let can = matches!(tool, 274 | 257 | 278);
                let want = if can { crate::placement::pick(b) } else { None };
                assert_eq!(draw.product(b, 0, spell(33, 1), base), want);
                assert_eq!(base.is_some(), can);
                if !matches!(b, CopperOre | DeepslateCopperOre) {
                    assert_eq!(draw.product(b, 0, spell(35, 3), base), want);
                }
            }
            if !matches!(b, CopperOre | DeepslateCopperOre) {
                continue;
            }
            let base = harvest_state(b, 274, false, true).unwrap().drop;
            for rank in 0..=3 {
                let ench = spell(35, rank);
                let mut expected = [0u64; 21];
                for k in 2..=5 {
                    for m in 0..=rank + 1 {
                        expected[k * m.max(1) as usize] += 1;
                    }
                }
                let mut observed = [0u64; 21];
                for t in 0..N {
                    let draw = HarvestRoll::new(13, t, CELL);
                    let drop = draw.product(b, 0, ench, base).unwrap();
                    assert_eq!((drop.id, drop.meta), (604, 0));
                    assert_eq!(draw.experience(b, false), 0);
                    observed[usize::from(drop.count)] += 1;
                }
                for (actual, freq) in observed.into_iter().zip(expected) {
                    let mean = N * freq / (4 * (u64::from(rank) + 2));
                    assert!(
                        actual.abs_diff(mean) <= mean / 8,
                        "{b:?} fortune {rank}: {actual} vs {mean}"
                    );
                }
            }
        }
    }

    #[test]
    fn quarry_preserves_silk_and_rolls_crystals_and_gold_independently_of_experience() {
        use Block::*;
        let spells = |effect, rank| {
            (1..=45)
                .flat_map(|levels| {
                    (0..256).filter_map(move |seed| crate::enchant::roll(278, levels, seed))
                })
                .find(|s| s.level(effect) == rank)
                .unwrap()
        };
        let first = |b| {
            crate::mining::harvest_state(b, 278, false, true)
                .unwrap()
                .drop
        };
        let silk = spells(33, 1);
        for b in [
            NetherQuartzOre,
            Deepslate,
            DeepslateX,
            DeepslateZ,
            GildedBlackstone,
        ] {
            let roll = HarvestRoll::new(32, 7, CELL);
            assert_eq!(roll.experience(b, true), 0);
            assert_eq!(
                roll.product(b, 0, silk, first(b)),
                crate::placement::pick(b)
            );
        }
        for rank in 0..=3 {
            let fortune = if rank > 0 {
                spells(35, rank)
            } else {
                Enchantments::default()
            };
            let mut crystals = [0_u64; 4];
            let mut nuggets = [0_u64; 4];
            let mut xp = [0_u64; 4];
            let mut intact = 0;
            let quartz = first(NetherQuartzOre);
            let gilt = first(GildedBlackstone);
            assert_eq!(quartz, Some(Stack::one(560)));
            for t in 0..N {
                let draw = HarvestRoll::new(59, t, CELL);
                let q = draw.product(NetherQuartzOre, 0, fortune, quartz).unwrap();
                assert_eq!(q.id, 560);
                assert!((1..=1 + rank).contains(&q.count));
                crystals[usize::from(q.count - 1)] += 1;
                let experience = draw.experience(NetherQuartzOre, false);
                assert!((2..=5).contains(&experience));
                xp[experience as usize - 2] += 1;
                let gold = draw.product(GildedBlackstone, 0, fortune, gilt).unwrap();
                assert_eq!(draw.experience(GildedBlackstone, false), 0);
                if gold.id == 371 {
                    assert!((2..=5).contains(&gold.count));
                    nuggets[usize::from(gold.count - 2)] += 1;
                } else {
                    assert_eq!(Some(gold), gilt);
                    intact += 1;
                }
            }
            let probability = 1. / [10., 7., 4., 1.][rank as usize];
            let near = |n: u64, expected: f64| {
                assert!(
                    (n as f64 / N as f64 - expected).abs() < 0.012,
                    "{rank} {n}/{N} != {expected}"
                )
            };
            near(intact, 1. - probability);
            if rank == 3 {
                assert_eq!(intact, 0);
            }
            for (i, count) in crystals.iter().copied().enumerate() {
                let weight = if i == 0 {
                    2.
                } else if i <= rank as usize {
                    1.
                } else {
                    0.
                };
                near(count, weight / f64::from(2 + rank));
                near(xp[i], 0.25);
                near(nuggets[i], probability / 4.);
            }
        }
    }

    #[test]
    fn fortune_caps_follow_their_drop_distributions_and_no_empty_stack_escapes() {
        let spells = (0..4096)
            .filter_map(|seed| crate::enchant::roll(278, 40, seed))
            .find(|s| s.level(35) == 3)
            .unwrap();
        for (b, age, min, weights) in [
            (Block::Glowstone, 7, 2, &[1, 1, 4][..]),
            // 2–3 crystals plus an independent 0–3 bonus, capped at five.
            (Block::SeaLantern, 7, 2, &[1, 2, 2, 3]),
            (Block::Melon, 7, 3, &[1, 2, 3, 4, 4, 3, 3]),
            (Block::NetherWart, 6, 1, &[1]),
            (Block::NetherWart, 7, 2, &[1, 2, 3, 3, 2, 1]),
            (Block::TallGrass, 7, 0, &[49, 1, 1, 1, 1, 1, 1, 1]),
            (Block::DeadBush, 7, 0, &[1, 1, 1]),
            (Block::BrownMushroomBlock, 7, 0, &[7, 1, 1]),
            (Block::RedMushroomBlock, 7, 0, &[7, 1, 1]),
            (Block::Wheat0, 0, 1, &[1]),
        ] {
            let base = harvest(b.launch_id(), 278, false, true).unwrap().drop;
            let mut bins = vec![0; weights.len()];
            for t in 0..N {
                let stack = HarvestRoll::new(99, t, CELL).product(b, age, spells, base);
                assert!(stack.is_none_or(Stack::valid));
                let count = stack.map_or(0, |s| usize::from(s.count));
                bins[count - min] += 1;
            }
            let total = weights.iter().sum::<u64>() as f64;
            for (&weight, bin) in weights.iter().zip(bins) {
                let error = bin as f64 / N as f64 - weight as f64 / total;
                assert!(error.abs() < 0.012, "{b:?} error {error}");
            }
        }
    }

    #[test]
    fn gourds_attached_stems_always_use_the_mature_roll() {
        for (stem, seed) in [(Block::MelonStem, 362), (Block::PumpkinStem, 361)] {
            for t in 0..128 {
                let roll = HarvestRoll::new(45, t, CELL);
                let b = stem.attached_stem((t % 4) as u8);
                let base = super::super::harvest_state(b, 0, false, true).unwrap().drop;
                assert_eq!(base, Some(Stack::one(seed)));
                assert_eq!(
                    roll.product(b, 0, Default::default(), base),
                    roll.product(stem, 7, Default::default(), base)
                );
            }
        }
    }

    #[test]
    fn stems_use_each_growth_stage_and_wheat_preserves_the_planting_seed() {
        for (b, base) in [
            (Block::MelonStem, 362),
            (Block::PumpkinStem, 361),
            (Block::Wheat, 295),
        ] {
            for age in 0..=7 {
                let mut sum = 0;
                for t in 0..N {
                    let stack = HarvestRoll::new(45, t, CELL).product(
                        b,
                        age,
                        Default::default(),
                        Some(Stack::one(base)),
                    );
                    let count = stack.map_or(0, |s| s.count);
                    if b == Block::Wheat {
                        assert!((1..=if age == 7 { 4 } else { 1 }).contains(&count));
                    } else {
                        assert!(count <= 3);
                    }
                    sum += u64::from(count);
                }
                let expected = if b != Block::Wheat {
                    f64::from(age + 1) / 5.
                } else if age == 7 {
                    19. / 7.
                } else {
                    1.
                };
                assert!(
                    (sum as f64 / N as f64 - expected).abs() < 0.03,
                    "{b:?} {age}"
                );
            }
        }
    }

    #[test]
    fn fortune_improves_all_three_leaf_rolls_without_growing_apples_on_spruce() {
        for (rank, rates) in [
            (0, [20, 50, 200]),
            (1, [16, 45, 180]),
            (2, [12, 40, 160]),
            (3, [10, 30, 120]),
        ] {
            let mut counts = [0; 3];
            for t in 0..N {
                for s in harvest_leaves(12, t, CELL, Block::Leaves, rank) {
                    let kind = match s.id {
                        6 => 0,
                        280 => 1,
                        260 => 2,
                        _ => panic!("{s:?}"),
                    };
                    counts[kind] += 1;
                }
                for s in harvest_leaves(12, t, CELL, Block::PlacedSpruceLeaves, rank) {
                    assert!(s.id == 280 || (s.id == 6 && s.meta == 1));
                }
            }
            for (count, divisor) in counts.into_iter().zip(rates) {
                let p = 1. / f64::from(divisor);
                assert!((f64::from(count) / N as f64 - p).abs() < 4. * (p / N as f64).sqrt());
            }
        }
    }

    #[test]
    fn consecutive_harvests_do_not_repeat_the_same_draw_along_a_row() {
        for b in [
            Block::Wheat,
            Block::MelonStem,
            Block::PumpkinStem,
            Block::NetherWart,
        ] {
            let base = harvest(b.launch_id(), 0, false, true).unwrap().drop;
            for axis in [0, 2] {
                let mut same = 0;
                for start in 1024..1536 {
                    let row: [u8; 4] = std::array::from_fn(|i| {
                        let mut at = [0, 116, 0];
                        at[axis] = i as i32;
                        HarvestRoll::new(77, start + i as u64, at)
                            .product(b, 7, Default::default(), base)
                            .map_or(0, |s| s.count)
                    });
                    same += usize::from(row == [row[0]; 4]);
                }
                // Each distribution has under a 5% chance of four equal
                // results. Allow wide sampling variation, but never 1 in 4.
                assert!(same < 80, "{b:?}, axis {axis}: {same} identical rows");
            }
        }
    }
}
