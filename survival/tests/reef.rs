//! Every reef item keeps its species and life state when picked
//! from either mount or removed from water. A wall has no extra stack.
use rustcraft_survival::{Stack, creative, item, placement};
use rustcraft_voxel::Block;

#[test]
fn each_species_uses_the_same_fan_item_on_the_floor_and_every_wall() {
    let species = ["tube", "brain", "bubble", "fire", "horn"];
    let mut keys = std::collections::BTreeSet::new();
    for (material, suffix, count) in [(215, "", 2), (216, "_block", 1), (217, "_fan", 10)] {
        assert!(
            item(material).is_some(),
            "missing coral material {material}"
        );
        for meta in 0..10 {
            let prefix = if meta < 5 { "" } else { "dead_" };
            let kind = species[meta as usize % 5];
            let expected = format!("{prefix}{kind}_coral{suffix}");
            let stack = Stack {
                id: material,
                meta,
                count: 1,
            };
            for count in [0, 1, 63, 64, 65] {
                assert_eq!(
                    Stack { count, ..stack }.valid(),
                    (1..=64).contains(&count),
                    "{expected}"
                );
            }
            let mut pack = rustcraft_survival::Pack {
                cursor: Some(stack),
                ..Default::default()
            };
            pack.items.belt[4] = Some(Stack { count: 63, ..stack });
            assert_eq!(
                pack.items
                    .insert_for(rustcraft_survival::ItemSet::GlowSquid, stack),
                Some(stack)
            );
            assert!(pack.items.insert(stack).is_none());
            let reloaded: rustcraft_survival::Pack =
                serde_json::from_slice(&serde_json::to_vec(&pack).unwrap()).unwrap();
            assert_eq!(reloaded.cursor, Some(stack));
            assert_eq!(reloaded.items.belt[4], Some(Stack { count: 64, ..stack }));
            let slots = creative::PALETTE
                .iter()
                .enumerate()
                .filter_map(|(i, pair)| {
                    (pair.0 == material && u64::from(pair.1) == meta).then_some(i)
                })
                .collect::<Vec<_>>();
            assert_eq!(slots.len(), 1, "{expected}");
            assert_eq!(creative::key(slots[0]), Some(expected.as_str()));
            assert!(keys.insert(expected));
            assert_eq!(placement::block(stack), Block::from_item(material, meta));
            let variants = Block::ALL
                .iter()
                .copied()
                .filter(|b| b.launch_id() == material && u64::from(b.variant()) == meta)
                .collect::<Vec<_>>();
            assert_eq!(variants.len(), count);
            assert_eq!(
                variants.iter().filter(|b| b.is_waterlogged()).count(),
                count / 2
            );
            for block in variants {
                assert_eq!(placement::pick(block), Some(stack), "{block:?}");
            }
        }
        for meta in [10, 15, 255, u64::MAX] {
            let invalid = Stack {
                id: material,
                meta,
                count: 1,
            };
            assert!(!invalid.valid());
            assert_eq!(Block::from_item(material, meta), None);
            assert!(placement::block(invalid).is_none());
        }
    }
    assert_eq!(keys.len(), 30);
}

#[test]
fn reef_survival_can_collect_each_live_stack_and_its_dead_counterpart() {
    use rustcraft_survival::{
        enchant,
        life::{Aim, Body, Explorer, Life},
        progress::Mode,
    };
    use rustcraft_voxel::{Generator, World};
    let mut pick = Stack::one(278);
    let silk = (0..512)
        .filter_map(|seed| enchant::roll(278, 30, seed))
        .find(|spells| spells.level(33) == 1)
        .unwrap();
    pick.enchant(silk);
    assert!(pick.valid());
    for generator in [Generator::Reefs, Generator::ReefsWilderness] {
        let mut seen = std::collections::BTreeSet::new();
        for (id, sites) in [
            (
                215,
                [
                    [191, 54, 7],
                    [170, 56, 15],
                    [226, 58, -43],
                    [192, 54, -27],
                    [172, 56, 4],
                ],
            ),
            (
                216,
                [
                    [181, 52, 15],
                    [170, 54, 15],
                    [213, 56, -38],
                    [179, 54, 7],
                    [171, 55, 4],
                ],
            ),
            (
                217,
                [
                    [181, 54, 15],
                    [172, 56, 13],
                    [222, 52, 5],
                    [181, 55, 7],
                    [267, 53, -3],
                ],
            ),
        ] {
            for (variant, source) in sites.into_iter().enumerate() {
                let mut world = World::with_generator(79, generator);
                let mut actor = Explorer::default();
                assert_eq!(actor.mode, Mode::Survival);
                let mut life = Life::default();
                life.rules.spawn_animals = false;
                life.rules.spawn_monsters = false;
                actor.pack.items.belt[0] = Some(pick);
                let garden = [0, 111, 0];
                let floor = [0, 110, 0];
                for (n, p) in [source, garden].into_iter().enumerate() {
                    let [x, y, z] = p;
                    let expected = Stack {
                        id,
                        meta: (variant + n * 5) as u64,
                        count: 1,
                    };
                    assert_eq!(placement::pick(world.get(x, y, z)), Some(expected), "{p:?}");
                    let aim = Aim {
                        feet: [x as f32 + 0.5, y as f32, z as f32 + 1.5],
                        direction: [0., -0.5, -0.866],
                        slot: 0,
                        hit: Some((p, [x, y + 1, z])),
                        can_place: true,
                    };
                    let mut broken = false;
                    // A submerged diamond pick takes at most 29 grounded ticks.
                    for _ in 0..29 {
                        life.time += 1;
                        if life.act(&mut world, &mut actor, aim, true, None).changed == Some(p) {
                            broken = true;
                            break;
                        }
                    }
                    assert!(broken, "{p:?}");
                    assert!(
                        life.entities
                            .iter()
                            .any(|e| matches!(e.body,Body::Drop(s) if s==expected)),
                        "{p:?}"
                    );
                    // A loose block mined from an arm can sink away from the
                    // swimmer before pickup unlocks. Descend with the actual drop.
                    let mut feet = [x as f32 + 0.5, y as f32, z as f32 + 0.5];
                    for elapsed in 1..=20 {
                        life.tick(&mut world, &[feet]);
                        let at = life
                            .entities
                            .iter()
                            .find_map(|e| match e.body {
                                Body::Drop(s) if s == expected => Some(e.at),
                                _ => None,
                            })
                            .expect("reef loot persists until contact");
                        assert_eq!([at[0], at[2]], [feet[0], feet[2]]);
                        feet[1] = feet[1].min(at[1]).max(feet[1] - 0.1);
                        life.tick_actor(&mut world, &mut actor, feet, false);
                        if actor.pack.items.belt.contains(&Some(expected)) {
                            assert!(elapsed >= 10);
                            break;
                        }
                    }
                    let slot = actor
                        .pack
                        .items
                        .belt
                        .iter()
                        .position(|s| *s == Some(expected))
                        .unwrap_or_else(|| panic!("{generator:?} {p:?} {expected:?}"));
                    seen.insert((id, expected.meta));
                    if n == 0 {
                        world.set(0, 110, 0, Block::Stone);
                        let home = [0.5, 111., 2.5];
                        let place = Aim {
                            feet: home,
                            slot,
                            hit: Some((floor, garden)),
                            ..aim
                        };
                        let action = life.act(
                            &mut world,
                            &mut actor,
                            place,
                            false,
                            Some(rustcraft_survival::life::Command::Use),
                        );
                        assert_eq!(action.changed, Some(garden));
                        assert_eq!(placement::pick(world.get(0, 111, 0)), Some(expected));
                        for _ in 0..100 {
                            life.tick(&mut world, &[home]);
                        }
                    }
                }
            }
        }
        assert_eq!(seen.len(), 30);
    }
}

// Drive the world loop across a column boundary. The save path must work
// before a client drains the machine changes that normally wake neighbors.
mod strokes {
    use super::Block;
    use rustcraft_survival::life::{Body, Life};
    use rustcraft_voxel::World;
    type Cell = [i32; 3];
    const HERE: Cell = [15, 111, 15];
    const PLAYER: [f32; 3] = [12.5, 111., 12.5];
    fn shift(p: Cell, d: Cell, n: i32) -> Cell {
        std::array::from_fn(|a| p[a] + d[a] * n)
    }
    fn get(w: &mut World, [x, y, z]: Cell) -> Block {
        w.get(x, y, z)
    }
    fn put(w: &mut World, [x, y, z]: Cell, b: Block) {
        w.set(x, y, z, b);
    }
    fn stroke(b: Block, sticky: bool, save: bool, move_support: bool, backed: bool) {
        let mut w = World::new(23);
        let mut life = Life::default();
        life.rules.spawn_monsters = false;
        life.rules.spawn_animals = false;
        let offset = b.support();
        let travel = if offset.is_some_and(|d| d[0] != 0) {
            [0, 0, 1]
        } else {
            [1, 0, 0]
        };
        let start = if move_support {
            shift(HERE, offset.unwrap(), 1)
        } else {
            HERE
        };
        let end = shift(start, travel, 1);
        // Compare a head filling the old gap with another stone filling it.
        let refill = move_support && backed;
        let tip = if refill {
            shift(start, travel, -1)
        } else {
            start
        };
        if refill {
            put(&mut w, tip, Block::Stone);
        }
        let piston = shift(tip, travel, -1);
        let lever = shift(tip, travel, -2);
        put(&mut w, shift(lever, [0, -1, 0], 1), Block::Stone);
        let motor = if sticky {
            Block::StickyPiston
        } else {
            Block::Piston
        };
        for (p, block) in [(piston, motor), (lever, Block::Lever)] {
            put(&mut w, p, block);
            life.machines
                .edit(&mut w, p, travel.map(|v| v as f32), [0, -1, 0]);
        }
        if let Some(d) = offset {
            put(&mut w, shift(HERE, d, 1), Block::Stone);
            if !move_support && backed {
                put(&mut w, shift(end, d, 1), Block::Stone);
            }
        }
        put(&mut w, HERE, b);
        assert!(life.machines.interact(&mut w, lever, 0));
        life.tick(&mut w, &[PLAYER]);
        if save {
            let mut bytes = Vec::new();
            w.snapshot().write_to(&mut bytes).unwrap();
            life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
            w = World::from_bytes(&bytes).unwrap();
            assert_eq!(w.loaded_count(), 0);
        } else {
            let _ = life.take_changes();
        }
        let scenario = (b, sticky, save, move_support, backed);
        assert_eq!(get(&mut w, tip).launch_id(), 34, "stroke {scenario:?}");
        if refill {
            assert_eq!(get(&mut w, start), Block::Stone, "refill {scenario:?}");
        }
        let moved = if move_support {
            Block::Stone
        } else if b.launch_id() != 216 && b.variant() < 5 {
            Block::Air
        } else {
            b.with_waterlogged(false)
        };
        assert_eq!(get(&mut w, end), moved, "motion {scenario:?}");
        life.tick(&mut w, &[PLAYER]);
        assert!(
            !life
                .entities
                .iter()
                .any(|e| matches!(e.body, Body::Drop(_))),
            "unearned drop {scenario:?}"
        );
        if move_support {
            assert_eq!(get(&mut w, end), Block::Stone, "stone {scenario:?}");
            let expected = if refill {
                b
            } else if b.is_waterlogged() {
                Block::Water
            } else {
                Block::Air
            };
            assert_eq!(get(&mut w, HERE), expected, "abandoned mount {scenario:?}");
        } else {
            assert_eq!(
                get(&mut w, end),
                if backed { moved } else { Block::Air },
                "support {scenario:?}"
            );
        }
    }
    #[test]
    fn reef_a_same_stroke_refill_gets_its_own_dry_clock() {
        let old = [16, 111, 15];
        let end = [17, 111, 15];
        let fan = [16, 112, 15];
        let piston = [14, 111, 15];
        let lever = [13, 111, 15];
        for replacement in [Block::TubeCoralBlock, Block::BrainCoralBlock] {
            let mut w = World::new(23);
            let mut life = Life::default();
            life.rules.spawn_monsters = false;
            life.rules.spawn_animals = false;
            put(&mut w, [13, 110, 15], Block::Stone);
            for (p, b) in [(piston, Block::Piston), (lever, Block::Lever)] {
                put(&mut w, p, b);
                life.machines.edit(&mut w, p, [1., 0., 0.], [0, -1, 0]);
            }
            assert!(life.change(&mut w, old, Block::TubeCoralBlock));
            while life.time < 88 {
                if life.time == 30 {
                    assert!(life.change(&mut w, fan, Block::FireCoralFan));
                }
                life.tick(&mut w, &[PLAYER]);
                life.take_changes();
            }
            assert_eq!(get(&mut w, old), Block::TubeCoralBlock);
            assert!(life.change(&mut w, HERE, replacement));
            assert!(life.machines.interact(&mut w, lever, life.time));
            life.tick(&mut w, &[PLAYER]);
            assert_eq!(get(&mut w, HERE).launch_id(), 34);
            assert_eq!(get(&mut w, end), Block::TubeCoralBlock);
            // The previous owner is due on tick 90. Save before draining changes.
            life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
            while life.time < 148 {
                life.tick(&mut w, &[PLAYER]);
                assert_eq!(get(&mut w, old), replacement);
                assert_eq!(get(&mut w, end), Block::TubeCoralBlock);
            }
            // The supported fan stayed in place and kept its earlier deadline.
            assert_eq!(get(&mut w, fan), Block::DeadFireCoralFan);
            while life.time < 188 {
                life.tick(&mut w, &[PLAYER]);
            }
            assert_eq!(get(&mut w, old), replacement.coral().unwrap().dead());
            assert_eq!(get(&mut w, end), Block::DeadTubeCoralBlock);
        }
    }

    #[test]
    fn reef_strokes_check_the_new_mount_before_and_after_an_immediate_save() {
        for b in Block::ALL.iter().copied().filter(|b| b.coral().is_some()) {
            for sticky in [false, true] {
                for save in [false, true] {
                    stroke(b, sticky, save, false, true);
                    if b.support().is_some() {
                        stroke(b, sticky, save, false, false);
                    }
                }
            }
        }
    }
    #[test]
    fn reef_strokes_also_recheck_the_growth_left_by_a_moving_anchor() {
        for b in Block::ALL
            .iter()
            .copied()
            .filter(|b| b.coral().is_some() && b.support().is_some())
        {
            for sticky in [false, true] {
                for save in [false, true] {
                    stroke(b, sticky, save, true, false);
                    stroke(b, sticky, save, true, true);
                }
            }
        }
    }
}
