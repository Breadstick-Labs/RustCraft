use super::*;
use crate::travel::Dimension;

const Y: i32 = 116;

fn carrier() -> Life {
    let mut life = Life::default();
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    life.entity(
        [-0.5, Y as f32, 0.5],
        Body::Creature(Creature::CopperGolem),
        12,
    );
    life
}

fn reload(life: &Life) -> Life {
    serde_json::from_slice(&serde_json::to_vec(life).unwrap()).unwrap()
}

fn admits_save(life: &Life) -> bool {
    Life::check_custody(
        [(Dimension::Overworld, life)].into_iter(),
        std::iter::empty(),
    )
    .is_ok()
}

#[test]
fn copper_cargo_admission_requires_one_issued_golem_per_parcel() {
    let mut valid = carrier();
    let item = Stack::one(265);
    assert!(admits_save(&reload(&valid)));
    valid.copper_cargo.insert(1, item);
    let valid = reload(&valid);
    assert!(admits_save(&valid));
    assert_eq!(valid.copper_golem_cargo(1), Some(item));

    let mut invalid = Vec::new();
    for (label, id) in [("zero id", 0), ("unissued id", valid.next_id + 1)] {
        let mut life = valid.clone();
        life.entities[0].id = id;
        life.copper_cargo = [(id, item)].into();
        invalid.push((label, life));
    }

    let mut orphan = valid.clone();
    orphan.next_id += 1;
    orphan.copper_cargo.insert(2, item);
    invalid.push(("orphan", orphan.clone()));
    let mut duplicate = orphan.entities[0].clone();
    duplicate.at[0] += 1.;
    orphan.entities.push(duplicate);
    invalid.push(("duplicate masking an orphan", orphan));

    let mut cross_type = valid.clone();
    cross_type.drop_stack([1., Y as f32, 0.], item);
    cross_type.entities[1].id = 1;
    invalid.push(("duplicate id on a drop", cross_type));

    let mut lodged = valid.clone();
    let mut arrow = lodged.entities[0].clone();
    arrow.body = Body::Missile {
        velocity: [1., 0., 0.],
        arrow: true,
    };
    let contact = crate::life::arrows::Contact {
        at: [1., Y as f32, 0.],
        support: [1, Y, 0],
        fraction: 1.,
    };
    lodged.lodged_arrows.push(contact.lodge(&arrow, true));
    invalid.push(("duplicate id on a lodged arrow", lodged));

    let mut young = valid.clone();
    young.entities[0].body = Body::Young(Creature::CopperGolem);
    invalid.push(("immature owner", young));

    let mut oversized = valid;
    oversized.copper_cargo.get_mut(&1).unwrap().count = PARCEL_LIMIT + 1;
    invalid.push(("oversized parcel", oversized));

    let accepted: Vec<_> = invalid
        .into_iter()
        .filter_map(|(label, life)| admits_save(&reload(&life)).then_some(label))
        .collect();
    assert!(accepted.is_empty(), "accepted invalid saves: {accepted:?}");
}

#[test]
fn copper_route_uses_item_type_for_eligibility_and_exact_metadata_for_merges() {
    let mut cases = vec![
        (704, 1, 704, 0, true),
        (
            crate::fish::REEF_BUCKET,
            2,
            crate::fish::REEF_BUCKET,
            0,
            true,
        ),
        (
            crate::fish::SALMON_BUCKET,
            1,
            crate::fish::SALMON_BUCKET,
            0,
            true,
        ),
        (373, 16, 373, 0, true),
        (373, 8195, 373, 0, true),
        (373, 16388, 373, 0, false),
        (263, 1, 263, 0, false),
        (35, 14, 35, 11, false),
        (4309, 1, 4310, 1, false),
        (4309, 1, 4313, 1, false),
        (
            crate::fish::REEF_BUCKET,
            2,
            crate::fish::SALMON_BUCKET,
            1,
            false,
        ),
    ];
    cases.extend((4309..=4316).map(|id| (id, 1, id, 0, true)));

    let mut wrong = Vec::new();
    for (id, meta, stored_id, stored_meta, eligible) in cases {
        let p = [0, Y, 0];
        let mut world = World::new(7);
        for x in -2..=1 {
            world.set(x, Y - 1, 0, Block::Stone);
        }
        world.set(0, Y, 0, Block::Chest);
        let mut life = carrier();
        let parcel = Stack { id, meta, count: 1 };
        let stored = Stack {
            id: stored_id,
            meta: stored_meta,
            count: 1,
        };
        assert!(parcel.valid() && stored.valid(), "{parcel:?}, {stored:?}");
        let mut slots = [None; 27];
        slots[0] = Some(stored);
        life.environment.chests.insert(p, slots);
        life.copper_cargo.insert(1, parcel);
        life = reload(&life);
        assert!(admits_save(&life));
        for _ in 0..=INSPECT_TICKS {
            life.tick(&mut world, &[]);
        }
        assert_eq!(life.environment.chests[&p][0], Some(stored));
        let deposited = life.environment.chests[&p][1];
        let held = life.copper_golem_cargo(1);
        if (deposited, held) != (eligible.then_some(parcel), (!eligible).then_some(parcel)) {
            wrong.push((parcel, stored, eligible, deposited, held));
        }
    }
    assert!(wrong.is_empty(), "incorrect sort or merge: {wrong:?}");
}

fn install_floor(w: &mut World, pos: ChunkPos) {
    w.install(pos, rustcraft_voxel::Column::empty_for(w.generator()));
    for x in pos.x * 16..(pos.x + 1) * 16 {
        for z in pos.z * 16..(pos.z + 1) * 16 {
            w.set(x, Y - 1, z, Block::Stone);
        }
    }
}

fn stock_chest(life: &mut Life, w: &mut World, p: Cell, block: Block, stack: Stack) {
    w.set(p[0], p[1], p[2], block);
    let mut slots = [None; 27];
    slots[0] = Some(stack);
    life.environment.chests.insert(p, slots);
}

#[test]
fn copper_boundaries_keep_the_loaded_columns_exactly_as_installed() {
    let cases = [
        ([0.5, 0.5], None, false),
        ([15.5, 0.5], None, false),
        ([0.5, 15.5], None, false),
        ([15.5, 15.5], None, false),
        ([8.5, 8.5], Some([15, Y, 8]), false),
        ([8.5, 8.5], Some([14, Y, 8]), true),
        ([15.94, 8.5], Some([14, Y, 8]), false),
        ([14.5, 8.5], Some([32, Y, 8]), false),
        ([15.5, 15.5], Some([16, Y, 16]), false),
    ];
    let mut leaks = Vec::new();
    for ([x, z], chest, fence) in cases {
        for actor in [Some(Creature::CopperGolem), Some(Creature::Cow), None] {
            let mut w = World::with_generator(7, rustcraft_voxel::Generator::CURRENT);
            let mut life = carrier();
            if let Some(kind) = actor {
                life.entities[0].body = Body::Creature(kind);
                life.entities[0].at = [x, Y as f32, z];
            } else {
                life.entities.clear();
            }
            install_floor(&mut w, ChunkPos::at(0, 0));
            if fence {
                w.set(15, Y, 8, Block::Fence);
            }
            if let Some(p @ [cx, _, cz]) = chest {
                let pos = ChunkPos::at(cx, cz);
                if w.loaded(pos).is_none() {
                    install_floor(&mut w, pos);
                }
                stock_chest(&mut life, &mut w, p, Block::CopperChest, Stack::one(265));
            }
            let before: BTreeSet<_> = w.loaded_positions().collect();
            for tick in 1..=120 {
                life.tick(&mut w, &[]);
                let after: BTreeSet<_> = w.loaded_positions().collect();
                if before != after {
                    leaks.push((
                        actor,
                        [x, z],
                        chest,
                        fence,
                        tick,
                        after.difference(&before).copied().collect::<Vec<_>>(),
                    ));
                    break;
                }
            }
        }
    }
    assert!(
        leaks.is_empty(),
        "resident admitted extra columns: {leaks:?}"
    );
}

#[test]
fn copper_parcel_waits_at_a_seam_and_resumes_once_the_path_loads() {
    let mut w = World::with_generator(7, rustcraft_voxel::Generator::CURRENT);
    let mut life = carrier();
    let home = ChunkPos::at(0, 0);
    let gap = ChunkPos::at(16, 0);
    let far = ChunkPos::at(32, 0);
    install_floor(&mut w, home);
    install_floor(&mut w, far);
    let origin = [15.94, Y as f32, 8.5];
    life.entities[0].at = origin;
    let target = [32, Y, 8];
    let parcel = Stack {
        count: 5,
        ..Stack::one(265)
    };
    stock_chest(&mut life, &mut w, target, Block::Chest, parcel);
    life.copper_cargo.insert(1, parcel);
    for _ in 0..90 {
        life.tick(&mut w, &[]);
    }
    assert_eq!(life.entities[0].at, origin);
    assert_eq!(life.copper_golem_cargo(1), Some(parcel));
    assert_eq!(life.environment.chests[&target][0], Some(parcel));
    assert_eq!(w.loaded_count(), 2);

    // Reload while the golem stands across the seam with a saved parcel.
    life = reload(&life);
    install_floor(&mut w, gap);
    for _ in 0..700 {
        life.tick(&mut w, &[]);
        if life.copper_golem_cargo(1).is_none() {
            break;
        }
    }
    assert_eq!(life.copper_golem_cargo(1), None);
    assert_eq!(life.environment.chests[&target][0].unwrap().count, 10);
    assert_eq!(w.loaded_count(), 3);
}

mod patina;
