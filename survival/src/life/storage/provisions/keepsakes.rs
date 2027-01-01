//! Additional rolls share the same seeds and ticket numbers as their
//! respective supply pools. Fill free slots only on first discovery.
use super::*;
use crate::furnishings::Record;
use rustcraft_voxel::Block;

pub(super) fn city(slots: &mut Chest, roll: u64) {
    draw(slots, roll, (5, 10), 87, |ticket| match ticket {
        1 => Some((Record::OTHERSIDE, 1, 1)),
        14..=15 => Some((2256, 1, 1)),
        16..=17 => Some((2257, 1, 1)),
        35..=37 => Some((841, 1, 3)),
        47..=50 => Some((818, 1, 3)),
        51..=54 => Some((817, 1, 3)),
        _ => None,
    });
}

pub(super) fn camp(slots: &mut Chest, roll: u64, block: Block) {
    if block.is_barrel() {
        draw(slots, mix(roll ^ 346), (1, 1), 3, |t| {
            (t == 0).then_some((780, 1, 1))
        });
    } else if block.launch_id() == 54 {
        draw(slots, mix(roll ^ 325), (2, 2), 10, |t| {
            (t == 8).then_some((840, 1, 1))
        });
        draw(slots, roll, (4, 6), 16, |t| {
            (t == 12).then_some((780, 1, 1))
        });
        draw(slots, mix(roll ^ 820), (1, 1), 1, |_| Some((820, 1, 1)));
    } else if block.launch_id() == 241 {
        // The hidden copper cache has one of seven expedition charts.
        let routes = [821, 824, 822, 825, 827, 834, 835];
        draw(slots, mix(roll ^ 821), (1, 1), routes.len() as u64, |t| {
            Some((routes[t as usize], 1, 1))
        });
    }
}

pub(super) fn house(slots: &mut Chest, roll: u64) {
    draw(slots, mix(roll ^ 780), (1, 1), 3, |t| {
        (t == 0).then_some((780, 1, 1))
    });
}

pub(in crate::life::storage) fn add(
    generator: Generator,
    site: u64,
    source: ChestSource,
    slots: &mut Chest,
) {
    use ChestSource::*;
    use Kind::{BastionRemnant, Igloo};
    if generator.is_nether()
        && generator.has_furnished_landmarks()
        && source == Landmark(BastionRemnant)
    {
        draw(
            slots,
            mix(site ^ u64::from(Record::PIGSTEP)),
            (1, 1),
            89,
            |t| match t {
                44..=52 => Some((crate::stations::SNOUT, 1, 1)),
                53..=57 => Some((Record::PIGSTEP, 1, 1)),
                _ => None,
            },
        );
        return;
    }
    if generator != Generator::Fields {
        return;
    }
    match source {
        Landmark(Kind::PillagerOutpost) => draw(slots, mix(site ^ 287), (2, 3), 22, |t| {
            (t < 7).then_some((841, 1, 1))
        }),
        Mine => draw(
            slots,
            mix(site ^ u64::from(Record::BOUNCE)),
            (3, 3),
            60,
            |t| (t >= 50).then_some((Record::BOUNCE, 1, 1)),
        ),
        Dungeon => draw(slots, mix(site ^ 421), (1, 3), 144, |t| match t {
            37..=38 => Some((Record::OTHERSIDE, 1, 1)),
            54..=68 => Some((2257, 1, 1)),
            _ => None,
        }),
        Stronghold => draw(
            slots,
            mix(site ^ u64::from(Record::OTHERSIDE)),
            (2, 3),
            101,
            |t| (t == 99).then_some((Record::OTHERSIDE, 1, 1)),
        ),
        Landmark(Igloo) => draw(slots, site, (1, 1), 1, |_| Some((Record::FLURRY, 1, 1))),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CraftGrid, life::Life};

    #[test]
    fn ancient_city_supplies_both_recipes() {
        let mut found = std::collections::BTreeSet::new();
        for seed in 0..512 {
            let mut slots = [None; 27];
            city(&mut slots, mix(seed));
            for item in slots.into_iter().flatten() {
                assert!(item.valid());
                assert!((1..=if item.id >= 2256 { 1 } else { 3 }).contains(&item.count));
                found.insert(item.id);
            }
        }
        assert!(
            found
                .into_iter()
                .eq([817, 818, 841, 2256, 2257, Record::OTHERSIDE])
        );
        for (material, output) in [(817, Record::FIVE), (818, 819)] {
            let mut grid = CraftGrid {
                slots: [Some(Stack::one(material)); 9],
            };
            if material == 818 {
                grid.slots[4] = Some(Stack::one(345));
            }
            assert_eq!(grid.result(true), Some(Stack::one(output)));
            grid.slots[7] = None;
            assert_eq!(grid.result(true), None);
        }
    }

    #[test]
    fn the_bastion_stencil_and_record_share_one_ticket() {
        let mut seen = [false; 89];
        for site in 0..4096 {
            let mut slots = [None; 27];
            let roll = mix(site ^ u64::from(Record::PIGSTEP));
            let t = mix(roll.wrapping_add(1)) % 89;
            seen[t as usize] = true;
            add(
                Generator::Fields.nether(),
                site,
                ChestSource::Landmark(Kind::BastionRemnant),
                &mut slots,
            );
            let expected = match t {
                44..=52 => Some(Stack::one(crate::stations::SNOUT)),
                53..=57 => Some(Stack::one(Record::PIGSTEP)),
                _ => None,
            };
            assert_eq!(slots[0], expected);
            assert!(slots[1..].iter().all(Option::is_none));
        }
        assert!(seen.into_iter().all(|s| s));
    }

    #[test]
    fn first_visit_only_and_no_replacement_or_legacy_rolls() {
        use ChestSource::*;
        use Kind::{BastionRemnant, Igloo};
        for (generator, source, prize) in [
            (Generator::Fields, Mine, Record::BOUNCE),
            (Generator::Fields, Landmark(Igloo), Record::FLURRY),
            (Generator::Fields, Stronghold, Record::OTHERSIDE),
            (Generator::Fields, Dungeon, Record::OTHERSIDE),
            (
                Generator::Fields.nether(),
                Landmark(BastionRemnant),
                Record::PIGSTEP,
            ),
            (
                Generator::Fields.nether(),
                Landmark(BastionRemnant),
                crate::stations::SNOUT,
            ),
        ] {
            let full = [Some(Stack::one(4)); 27];
            let mut chest = full;
            let first = (0..1024)
                .find(|&site| {
                    let mut loot = [None; 27];
                    add(generator, site, source, &mut loot);
                    loot.contains(&Some(Stack::one(prize)))
                })
                .unwrap();
            add(generator, first, source, &mut chest);
            assert_eq!(chest, full);
            let mut chest = [None; 27];
            add(Generator::Launch, first, source, &mut chest);
            assert_eq!(chest, [None; 27]);
        }
        let mut life = Life::default();
        let pos = [1, 46, -8];
        let open =
            |l: &mut Life| l.prepare_chest(137, Generator::Fields, pos, Some(Landmark(Igloo)));
        open(&mut life);
        assert!(life.environment.chests[&pos].contains(&Some(Stack::one(Record::FLURRY))));
        life.environment.chests.get_mut(&pos).unwrap().fill(None);
        let mut reload = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        open(&mut reload);
        assert_eq!(reload.environment.chests[&pos], [None; 27]);
    }
}
