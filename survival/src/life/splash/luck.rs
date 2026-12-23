//! Luck adjusts the fishing pools. Preserve the original catch stream
//! for historical actors without Luck and save the cast that lost open-water access
//! in the authoritative world, outside the shared bobber wire record.
use super::*;
use crate::{environment::mix, furnishings::FishingLine};

impl Alchemy {
    pub(in crate::life) fn observe_line(&mut self, w: &mut World, owner: u64, line: FishingLine) {
        if self.closed_water.get(&owner) != Some(&line.cast) && !open_water(w, line.float) {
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
        if !a.item_set.supports_fish() {
            return Stack::one(349);
        }
        if a.item_set == crate::ItemSet::Current
            && mix(roll ^ 691).is_multiple_of(120)
            && self.closed_water.get(&a.owner) != Some(&line.cast)
            && open_water(w, line.float)
        {
            return Stack::one(691);
        }
        // One of the six open-water treasure entries. Keep the shell
        // roll first and the historical catch stream for older clients.
        let book = mix(roll ^ 403);
        if a.item_set == crate::ItemSet::Current
            && book.is_multiple_of(120)
            && self.closed_water.get(&a.owner) != Some(&line.cast)
            && open_water(w, line.float)
        {
            return Stack {
                meta: book >> 63,
                ..Stack::one(403)
            };
        }
        if a.item_set.supports_elixirs()
            && let Some(amp) = a.gear.active(Effect::Luck)
        {
            let open =
                self.closed_water.remove(&a.owner) != Some(line.cast) && open_water(w, line.float);
            let stack = draw(roll, 1 + amp.min(2), open);
            // Keep the legacy black dye reward for anglers who cannot receive ink sacs.
            if (stack.id, stack.meta, stack.count) == (351, 0, 10) {
                let ink = Stack { id: 601, ..stack };
                if a.item_set.allows(ink) {
                    return ink;
                }
            }
            return stack;
        }
        crate::fish::catch(roll)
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
                    Block::Water => false,
                    _ if b.is_waterlogged()
                        && rustcraft_voxel::shape::at(b, [Block::Air; 4], true)
                            .parts()
                            .is_empty() =>
                    {
                        false
                    }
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

fn draw(roll: u64, level: u8, open: bool) -> Stack {
    let luck = u64::from(level);
    let fish = 85 - luck;
    let junk = 10 - 2 * luck;
    let treasure = if open { 5 + 2 * luck } else { 0 };
    let slot = roll % (fish + junk + treasure);
    let detail = mix(roll);
    if slot < fish {
        return crate::fish::catch(detail);
    }
    if slot >= fish + junk {
        // Current actors also have an independent shell roll in open water.
        return Stack::one(329);
    }
    // Reweight supported junk entries after excluding the tripwire hook.
    let mut result = match detail % 90 {
        0..=16 => Stack::one(111),
        17..=26 => Stack::one(352),
        27..=36 => Stack::one(281),
        37..=46 => Stack::one(334),
        47..=56 => Stack::one(301),
        57..=66 => Stack::one(367),
        67..=76 => Stack::one(373),
        77..=81 => Stack::one(280),
        82..=86 => Stack::one(287),
        87..=88 => Stack::one(346),
        _ => Stack {
            count: 10,
            ..Stack::one(351)
        },
    };
    if let Some(item) = crate::item(result.id)
        && item.wear > 0
    {
        result.meta = (detail >> 32) % (u64::from(item.wear) * 9 / 10 + 1);
    }
    result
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
    fn channel_shell_needs_current_open_water() {
        let roll = (0..10000)
            .find(|&n| mix(n ^ 691).is_multiple_of(120))
            .unwrap();
        let mut w = pool();
        let mut a = Explorer::default();
        let mut alchemy = Alchemy::default();
        let line = FishingLine {
            hand: [0.5, 111., 0.5],
            float: FLOAT,
            cast: 31,
            nibble: 443,
        };
        assert_eq!(alchemy.retrieve(&mut w, &a, line, roll), Stack::one(691));
        a.item_set = crate::ItemSet::Chest;
        assert_eq!(
            alchemy.retrieve(&mut w, &a, line, roll),
            crate::fish::catch(roll)
        );
        a.item_set = crate::ItemSet::Current;
        w.set(2, 109, -2, Block::Stone);
        alchemy.observe_line(&mut w, a.owner, line);
        w.set(2, 109, -2, Block::Water);
        assert_eq!(
            alchemy.retrieve(&mut w, &a, line, roll),
            crate::fish::catch(roll)
        );
    }
    #[test]
    fn luck_changes_weights_without_replacing_launch_catches() {
        let mut totals = [0; 3];
        for roll in 0..99 {
            let s = draw(roll, 1, true);
            assert!(s.valid() && draw(roll, 1, false).id != 329);
            totals[match s.id {
                349 | crate::fish::RAW_SALMON | crate::fish::REEF | crate::fish::PUFFER => 0,
                329 => 2,
                _ => 1,
            }] += 1;
        }
        assert_eq!(totals, [84, 8, 7]);
        let mut junk = std::collections::BTreeSet::new();
        for n in 0..1024 {
            let s = draw(84 + 99 * n, 1, true);
            assert!(s.valid());
            if s.id == 351 {
                assert_eq!(s.count, 10);
            }
            if matches!(s.id, 301 | 346) {
                assert!(
                    u32::from(s.damage()) * 10 <= u32::from(crate::item(s.id).unwrap().wear) * 9
                );
            }
            junk.insert(s.id);
        }
        assert_eq!(
            junk.into_iter().collect::<Vec<_>>(),
            [111, 280, 281, 287, 301, 334, 346, 351, 352, 367, 373]
        );
        record(
            "elixir_behavior",
            "Luck/weights",
            json!({"pools":totals,"supported_junk":11,"supported_treasure":[329]}),
        );
    }
    #[test]
    fn luck_black_dye_becomes_ink_sac_only_when_allowed() {
        // The reproduced host roll reaches the ten-black-dye bucket in both
        // pool shapes (detail % 90 = 89); the plain no-Luck catch is puffer.
        let roll = 10_397_392_594_134_697_396;
        let dye = Stack {
            id: 351,
            meta: 0,
            count: 10,
        };
        let ink = Stack {
            id: 601,
            meta: 0,
            count: 10,
        };
        let plain = Stack {
            id: 518,
            meta: 0,
            count: 1,
        };
        assert_eq!(draw(roll, 1, true), dye);
        assert_eq!(draw(roll, 1, false), dye);
        assert_eq!(crate::fish::catch(roll), plain);
        let line = FishingLine {
            hand: [0.5, 111., 0.5],
            float: FLOAT,
            cast: 31,
            nibble: 443,
        };
        for (tier, expected) in [
            (crate::ItemSet::Current, ink),
            (crate::ItemSet::Inscriptions, ink),
            (crate::ItemSet::Hoppers, dye),
        ] {
            let mut a = Explorer {
                owner: 77,
                item_set: tier,
                ..Default::default()
            };
            let mut alchemy = Alchemy::default();
            let mut open = pool();
            assert_eq!(
                alchemy.retrieve(&mut open, &a, line, roll),
                plain,
                "{tier:?} without Luck"
            );
            for d in Formula::find(Kind::Luck, Grade::Base)
                .unwrap()
                .doses(Delivery::Drink)
            {
                a.apply(d);
            }
            assert_eq!(a.gear.active(Effect::Luck), Some(0));
            assert_eq!(tier.allows(ink), expected == ink);
            assert_eq!(
                alchemy.retrieve(&mut open, &a, line, roll),
                expected,
                "{tier:?}"
            );
            let mut closed = pool();
            closed.set(2, 109, -2, Block::FlowingWater);
            assert!(open_water(&mut open, FLOAT));
            assert!(!open_water(&mut closed, FLOAT));
            assert_eq!(
                alchemy.retrieve(&mut closed, &a, line, roll),
                expected,
                "{tier:?} closed"
            );
        }
    }
    #[test]
    fn frost_walker_treasure_requires_current_and_unbroken_open_water() {
        let mut w = pool();
        let aim = Aim {
            feet: [0.5, 111., 2.5],
            direction: [0., -1., 0.],
            slot: 0,
            hit: None,
            can_place: false,
        };
        for meta in 0..=1 {
            let seed = w.seed() ^ 31u64.rotate_left(19) ^ 77u64.rotate_left(37);
            let nibble = (90..3000)
                .find(|&t| {
                    let roll = mix(seed ^ t);
                    let book = mix(roll ^ 403);
                    book.is_multiple_of(120)
                        && book >> 63 == meta
                        && !mix(roll ^ 691).is_multiple_of(120)
                })
                .unwrap();
            for (item_set, interrupted) in [
                (crate::ItemSet::Current, false),
                (crate::ItemSet::Current, true),
                (crate::ItemSet::Chest, false),
            ] {
                let mut a = Explorer {
                    owner: 77,
                    item_set,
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
                let expected = if item_set == crate::ItemSet::Current && !interrupted {
                    Stack {
                        meta,
                        ..Stack::one(403)
                    }
                } else {
                    crate::fish::catch(mix(seed ^ nibble))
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
