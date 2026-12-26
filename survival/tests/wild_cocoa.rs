//! A generated pod can start a farm. Planting a tree cannot supply the beans.
use rustcraft_survival::{
    CraftGrid, Stack,
    life::{Aim, Body, Command, Explorer, Life},
    orchard::COCOA_BEANS,
};
use rustcraft_voxel::{Block, Generator, World};

#[test]
fn sapling_growth_in_a_jungle_adds_no_pods() {
    for width in 1..=2 {
        let mut w = World::with_generator(0, Generator::Fields);
        let mut l = Life::default();
        let mut a = Explorer::default();
        let (x, y, z) = (-955, 156, -885);
        assert_eq!(w.get(x - 1, 66, z), Block::cocoa(1, 0));
        for dx in 0..width {
            for dz in 0..width {
                w.set(x + dx, y - 1, z + dz, Block::Dirt);
                w.set(x + dx, y, z + dz, Block::JungleSapling);
            }
        }
        let aim = Aim {
            feet: [x as f32 + 0.5, y as f32, z as f32 - 2.5],
            direction: [0., 0., 1.],
            slot: 0,
            hit: Some(([x, y, z], [x, y, z - 1])),
            can_place: true,
        };
        a.pack.items.belt[0] = Some(Stack {
            id: 351,
            meta: 15,
            count: 1,
        });
        let out = l.act(&mut w, &mut a, aim, false, Some(Command::Use));
        assert_eq!(out.changed, Some([x, y, z]));
        assert!(a.pack.items.belt[0].is_none());
        assert_eq!(w.get(x, y, z), Block::JungleLog);
        for u in x - 2..=x + 3 {
            for v in z - 2..=z + 3 {
                for h in y..=y + 14 {
                    assert!(w.get(u, h, v).cocoa_age().is_none());
                }
            }
        }
    }
}

#[test]
fn a_wild_mature_pod_yields_beans_for_replanting_and_cookies() {
    let mut w = World::with_generator(i64::MAX as u64, Generator::Fields);
    let mut l = Life::default();
    let mut a = Explorer::default();
    let pod = [339, 69, -718];
    let log = [339, 69, -719];
    assert_eq!(w.get(339, 69, -718), Block::cocoa(0, 2));
    assert_eq!(w.get(339, 69, -719), Block::JungleLog);
    let mut aim = Aim {
        feet: [339.5, 69., -715.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some((pod, [339, 69, -717])),
        can_place: true,
    };
    for _ in 0..32 {
        if l.act(&mut w, &mut a, aim, true, None).changed == Some(pod) {
            break;
        }
    }
    assert_eq!(w.get(339, 69, -718), Block::Air);
    let mut beans = l
        .entities
        .iter()
        .find_map(|e| match e.body {
            Body::Drop(s) if s.id == COCOA_BEANS => Some(s),
            _ => None,
        })
        .unwrap();
    assert_eq!(beans.count, 3);
    l.entities.clear();
    a.pack.items.belt[0] = Some(beans);
    aim.hit = Some((log, pod));
    assert_eq!(
        l.act(&mut w, &mut a, aim, false, Some(Command::Use))
            .changed,
        Some(pod)
    );
    assert_eq!(w.get(339, 69, -718), Block::cocoa(0, 0));
    beans.count -= 1;
    assert_eq!(a.pack.items.belt[0], Some(beans));
    let mut grid = CraftGrid::default();
    grid.slots[0] = Some(Stack::one(296));
    grid.slots[1] = Some(beans);
    grid.slots[2] = grid.slots[0];
    assert_eq!(
        grid.result(true),
        Some(Stack {
            id: 357,
            meta: 0,
            count: 8
        })
    );
}
