use super::*;

const ORIGIN: Cell = [8, 180, 8];
const OBSERVER: Point = [8.5, 180., 10.5];

fn platform(material: Block) -> (Life, World) {
    let mut l = Life::default();
    l.rules.spawn_animals = false;
    l.rules.spawn_monsters = false;
    let mut w = World::new(64);
    for x in 1..=15 {
        for z in 1..=15 {
            w.set(x, 179, z, material);
        }
    }
    (l, w)
}

fn reload(l: &Life, w: &World) -> (Life, World) {
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    (
        serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap(),
        World::from_bytes(&bytes).unwrap(),
    )
}

fn drops(l: &Life) -> Vec<(Point, Stack)> {
    l.entities
        .iter()
        .filter_map(|e| {
            if let Body::Drop(stack) = e.body {
                assert!(stack.valid() && e.health > 0, "{e:?}");
                Some((e.at, stack))
            } else {
                None
            }
        })
        .collect()
}

#[test]
fn tnt_and_both_creepers_leave_collectible_terrain_after_reload() {
    for (material, id) in [(Block::Dirt, 3), (Block::Stone, 4)] {
        for (power, airborne) in [(3, false), (4, false), (6, false), (3, true), (6, true)] {
            let (mut life, mut w) = platform(material);
            if power == 4 {
                w.set(8, 180, 8, Block::Tnt);
                assert!(life.machines.prime(&mut w, ORIGIN, life.time));
            } else {
                life.entity([8.5, 180., 8.5], Body::Creature(Creature::Creeper), 20);
                if power == 6 {
                    life.creepers.entry(life.next_id).or_default().powered = true;
                }
                assert!(life.light_creeper(0));
            }
            for _ in 0..15 {
                life.tick(&mut w, &[OBSERVER]);
            }
            assert!(drops(&life).is_empty());
            let (mut life, mut w) = reload(&life, &w);
            for _ in 0..70 {
                // Keep coverage of larger midair craters alongside the much
                // smaller ones made with the fuse at the surface.
                if airborne && life.creepers.values().any(|charge| charge.fuse_ticks == 29) {
                    life.entities[0].at[1] += 0.5;
                }
                life.tick(&mut w, &[OBSERVER]);
                if !life.blasts.is_empty() {
                    break;
                }
            }
            let [blast] = life.blasts.as_slice() else {
                panic!("missing power {power}");
            };
            assert_eq!(blast.power, power as f32);
            let broken = blast.broken.len();
            let ground_stone = material == Block::Stone && !airborne && power != 4;
            if ground_stone {
                assert_eq!(broken, if power == 3 { 1 } else { 9 });
            } else {
                assert!(broken > 10);
            }
            let items = drops(&life);
            let mut total = 0;
            for &(at, stack) in &items {
                assert_eq!((stack.id, stack.meta), (id, 0));
                assert_eq!(blast.broken.get(&cell(at)), Some(&material));
                assert!((1..=16).contains(&stack.count));
                total += usize::from(stack.count);
            }
            assert!(total <= broken);
            if !ground_stone {
                assert!(
                    total > 0,
                    "{material:?} power {power} removed {broken} blocks without drops"
                );
                assert_eq!(total == broken, power == 4);
            }
            // Checkpoint in the crater, then visit every pile twice.
            let (mut life, mut w) = reload(&life, &w);
            assert_eq!(drops(&life), items);
            let mut a = Explorer::default();
            for _ in 0..12 {
                life.tick(&mut w, &[OBSERVER]);
            }
            for (at, _) in drops(&life) {
                life.collect_drops(&mut a, at);
                life.collect_drops(&mut a, at);
            }
            assert!(drops(&life).is_empty());
            let inventory = &a.pack.items;
            assert_eq!(
                inventory
                    .belt
                    .iter()
                    .chain(&inventory.bag)
                    .flatten()
                    .filter(|s| s.id == id)
                    .map(|s| usize::from(s.count))
                    .sum::<usize>(),
                total
            );
        }
    }
}

#[test]
fn decay_is_per_unit_and_selected_by_source_not_power() {
    let mut totals = [0; 4];
    let mut split = 0;
    let (mut l, mut w) = (Life::default(), World::new(3905553));
    for t in 0..256 {
        w.set(8, 180, 8, Block::Clay);
        let blast = l.machines.detonate(&mut w, ORIGIN, 4, t);
        assert_eq!(blast.broken.get(&ORIGIN), Some(&Block::Clay));
        for (i, source) in [
            BlastSource::Tnt,
            BlastSource::BlockOrMob,
            BlastSource::Charged(7),
            BlastSource::Wither {
                direct: None,
                shooter: None,
            },
        ]
        .into_iter()
        .enumerate()
        {
            let mut l = Life {
                time: t,
                ..Default::default()
            };
            l.apply_blast_from(&mut w, blast.clone(), source);
            for (_, s) in drops(&l) {
                assert_eq!(s.id, 337);
                totals[i] += usize::from(s.count);
                split += usize::from(s.count < 4);
            }
        }
    }
    assert_eq!(totals[0], 1024);
    for &n in &totals[1..] {
        assert!((196..=316).contains(&n), "{totals:?}");
    }
    assert!(split > 300);
}

#[test]
fn every_ordinary_blast_product_is_a_valid_stack() {
    let (l, mut w) = (Life::default(), World::new(64));
    let blast = rustcraft_voxel::machines::Machines::default().detonate(&mut w, ORIGIN, 4, 1);
    let mut invalid = Vec::new();
    for &b in Block::ALL {
        let mut loot = debris::Debris::new(64, 1, &blast, &BlastSource::Tnt);
        let mut loose = Life::default();
        loot.collect(&l, 64, ORIGIN, b);
        loot.spill(&mut loose);
        for e in loose.entities {
            if let Body::Drop(stack) = e.body
                && !stack.valid()
            {
                invalid.push((b, stack));
            }
        }
    }
    assert!(
        invalid.is_empty(),
        "{} bad products: {:?}",
        invalid.len(),
        &invalid[..invalid.len().min(15)]
    );
}

#[test]
fn a_blast_does_not_harvest_its_own_chain_or_duplicate_the_chest() {
    let (mut l, mut w) = (Life::default(), World::new(64));
    let chest = [7, 180, 8];
    w.set(7, 180, 8, Block::Chest);
    l.environment
        .chests
        .insert(chest, [Some(Stack::one(267)); 27]);
    w.set(9, 180, 8, Block::Tnt);
    w.set(8, 181, 8, Block::Glass);
    w.set(8, 179, 8, Block::DiamondOre);
    let blast = l.machines.detonate(&mut w, ORIGIN, 4, l.time);
    assert_eq!(blast.broken.len(), 4);
    l.apply_blast(&mut w, blast);
    l.reconcile_cell(&mut w, chest);
    assert_eq!(l.machines.primed(l.time).count(), 1);
    let mut result: Vec<_> = drops(&l).into_iter().map(|(_, s)| s.id).collect();
    result.sort_unstable();
    let mut expected = vec![54, 264];
    expected.extend([267; 27]);
    assert_eq!(result, expected);
}

#[test]
fn repeated_surface_blasts_distinguish_normal_tnt_and_charged_yields() {
    for (material, id) in [(Block::Dirt, 3), (Block::Stone, 4)] {
        for power in [3, 4, 6] {
            let (mut life, mut world) = platform(material);
            let (mut lost, mut returned) = (0usize, 0usize);
            for tick in 1..=64 {
                let blast = life.machines.detonate(&mut world, ORIGIN, power, tick);
                lost += blast.broken.len();
                let source = match power {
                    3 => BlastSource::BlockOrMob,
                    4 => BlastSource::Tnt,
                    _ => BlastSource::Charged(7),
                };
                let mut trial = Life {
                    time: tick,
                    ..Default::default()
                };
                trial.apply_blast_from(&mut world, blast, source);
                for (_, s) in drops(&trial) {
                    assert_eq!(s.id, id);
                    assert!(s.count <= 16);
                    returned += usize::from(s.count);
                }
                for &[x, y, z] in trial.blasts[0].broken.keys() {
                    world.set(x, y, z, material);
                }
            }
            eprintln!("{material:?} power {power}: {returned}/{lost} over 64 trials");
            assert!(lost > 1000);
            if power == 4 {
                assert_eq!(returned, lost);
            } else {
                let fraction = returned as f32 / lost as f32;
                assert!(
                    (fraction - 1. / f32::from(power)).abs() < if power == 3 { 0.06 } else { 0.03 },
                    "{returned}/{lost}"
                );
            }
        }
    }
}

#[test]
fn grazing_a_two_part_fixture_breaks_exactly_one_matching_pair() {
    // These edge hits used to leave the supported half behind or remove
    // the item-bearing half through a later, silent support check.
    for (base, burst, id, meta) in [
        (Block::OrangeBedFootNorth, [8, 181, 12], 355, 1),
        (Block::OrangeBedFootNorth, [8, 181, 3], 355, 1),
        (Block::SpruceDoorNorth, [8, 181, 3], 324, 1),
        (Block::WoodDoor, [8, 181, 3], 324, 0),
        (Block::CopperDoor, [8, 182, 4], 228, 0),
        (Block::SpruceDoorNorth, [8, 180, 9], 324, 1),
    ] {
        let (mut l, mut w) = platform(Block::Bedrock);
        let (p, partner) = base
            .door_partner(ORIGIN)
            .or_else(|| base.bed_partner(ORIGIN))
            .unwrap();
        w.set(8, 180, 8, base);
        w.set(p[0], p[1], p[2], partner);
        l.time = 80;
        let blast = l.machines.detonate(&mut w, burst, 4, l.time);
        assert_eq!(blast.broken.get(&ORIGIN), Some(&base), "{base:?}");
        assert_eq!(blast.broken.get(&p), Some(&partner), "{base:?}");
        l.apply_blast(&mut w, blast);
        for _ in 0..24 {
            l.tick(&mut w, &[OBSERVER]);
        }
        assert_eq!(w.block_state(ORIGIN), Block::Air);
        assert_eq!(w.block_state(p), Block::Air);
        let items = drops(&l);
        assert_eq!(items.len(), 1, "{base:?}");
        assert_eq!(items[0].1, Stack { id, meta, count: 1 });
    }
    // A replacement under an orphaned upper door is not its partner.
    let (mut l, mut w) = platform(Block::Bedrock);
    w.set(8, 180, 8, Block::Obsidian);
    w.set(8, 181, 8, Block::UpperWoodDoor);
    let blast = l.machines.detonate(&mut w, [8, 181, 9], 4, 80);
    assert_eq!(blast.broken.len(), 1);
    l.apply_blast(&mut w, blast);
    assert_eq!(w.block_state(ORIGIN), Block::Obsidian);
    assert!(drops(&l).is_empty());
}

#[test]
fn destroyed_drops_preserve_blast_terrain_generation_at_a_cold_seam() {
    use rustcraft_voxel::{ChunkPos, Column, machines::Blast};
    for (resident, restricted, shielded) in [
        (false, false, false),
        (false, true, false),
        (false, false, true),
        (true, false, false),
    ] {
        let mut world = World::new(64);
        let mut life = Life::default();
        let beyond = ChunkPos::at(17, 4);
        let blast = Blast {
            at: [14, 180, 4],
            center: [14.5, 180.5, 4.5],
            power: 4.,
            loaded_only: restricted,
            ..Default::default()
        };
        if resident {
            for x in 0..=1 {
                for z in -1..=0 {
                    world.install(ChunkPos { x, z }, Column::empty());
                }
            }
        } else {
            world.install(ChunkPos::at(14, 4), Column::empty());
        }
        if shielded {
            for y in 180..=181 {
                world.set(15, y, 4, Block::Obsidian);
            }
        }
        assert_eq!(
            blast.body_rays_may_generate(&world),
            !resident && !restricted
        );
        life.drop_stack([17.5, 180., 4.5], Stack::one(3));
        life.entities[0].health = 0;
        life.drop_stack([13.5, 180., 4.5], Stack::one(3));
        life.drop_stack([13.5, 180., 4.5], Stack::one(689));
        life.drop_stack([4.5, 180., 4.5], Stack::one(3));
        life.apply_blast(&mut world, blast);
        assert_eq!(
            world.loaded(beyond).is_some(),
            resident || (!restricted && !shielded)
        );
        assert_eq!(
            life.entities.iter().map(|e| e.health).collect::<Vec<_>>(),
            [0, 0, 1, 1]
        );
    }
}
