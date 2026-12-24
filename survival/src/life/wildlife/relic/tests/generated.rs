//! Real collision, targeting and drops at the same start shown in Studio.
use super::*;
use rustcraft_voxel::{
    player::{Player, standing_on},
    structures::{Kind, preview},
};

fn walk(w: &mut World, p: &mut Player, x: f32, z: f32) {
    for _ in 0..56 {
        let dx = x - p.feet[0];
        let dz = z - p.feet[2];
        let distance = dx.hypot(dz);
        if distance < 0.025 {
            return;
        }
        p.yaw = dx.atan2(-dz);
        p.step(w, [0., (4. * distance).min(1.)].into(), false, 0.05);
    }
    panic!("stopped at {:?} on the way to {x} {z}", p.feet);
}

fn use_on(
    l: &mut Life,
    w: &mut World,
    a: &mut Explorer,
    p: &mut Player,
    cell: Cell,
) -> Option<Cell> {
    let [x, y, z] = middle(cell);
    let eye = p.eye();
    let (dx, dz) = (x - eye.x, z - eye.z);
    p.yaw = dx.atan2(-dz);
    p.pitch = (y - eye.y).atan2(dx.hypot(dz));
    let t = crate::placement::target(w, p, a.pack.items.belt[0]).expect("target");
    assert_eq!(t.hit.0, cell, "from {:?}", p.feet);
    let aim = Aim {
        feet: p.feet,
        direction: p.forward().into(),
        slot: 0,
        hit: Some(t.hit),
        can_place: t.clear_of(p),
    };
    l.act_from(w, a, aim, false, Some(Command::Use), Some(p))
        .changed
}

fn climb(l: &mut Life, w: &mut World, a: &mut Explorer, p: &mut Player) {
    a.pack.items.belt[0] = Some(Stack {
        count: 7,
        ..Stack::one(4379)
    });
    for y in -20..=-14 {
        let hit = [784, if y == -20 { -21 } else { -20 }, -1377];
        assert_eq!(use_on(l, w, a, p, hit), Some([784, y, -1377]));
    }
    assert_eq!(a.pack.items.belt[0], None);
    walk(w, p, 784.5, -1376.5);
    for _ in 0..72 {
        p.step(w, [0., 0.].into(), true, 0.05);
        if p.feet[1] >= -13.0 {
            break;
        }
    }
    assert!(p.feet[1] >= -13.0, "{:?}", p.feet);
    walk(w, p, 784.5, -1377.5);
}

#[test]
fn generated_trial_vaults_open_from_the_floor_and_a_scaffold() {
    let site = preview(Kind::TrialChambers);
    assert_eq!(site.origin, [792, -22, -1368]);
    for (cell, ominous) in [([782, -19, -1376], false), ([784, -13, -1379], true)] {
        let mut w = World::new(site.seed);
        let idle = at(&mut w, cell);
        let relative = std::array::from_fn(|i| cell[i] - site.origin[i]);
        assert!(site.blocks.contains(&(relative, idle)));
        assert_eq!(
            idle.vault_state(),
            Some((if ominous { 2 } else { 1 }, ominous, 0))
        );
        let mut l = Life::default();
        l.rules.spawn_monsters = false;
        let mut a = player(1);
        let mut p = Player::new(site.seed);
        p.feet = standing_on(&mut w, [787, -21, -1367]).unwrap();
        walk(&mut w, &mut p, 788.5, -1366.5);
        walk(&mut w, &mut p, 788.5, -1374.5);
        walk(&mut w, &mut p, 784.5, -1374.5);
        if ominous {
            climb(&mut l, &mut w, &mut a, &mut p);
        }
        // This tick selects a winning draw for owner 1 at the upper pedestal.
        // relic_reward_provenance_and_equipment covers the full roll distribution.
        l.time = 50;
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(at(&mut w, cell).vault_state().unwrap().2, 1);
        let key = Stack::one(if ominous { 676 } else { 675 });
        let wrong = Stack::one(if ominous { 675 } else { 676 });
        a.pack.items.belt[0] = Some(wrong);
        assert_eq!(use_on(&mut l, &mut w, &mut a, &mut p, cell), None);
        assert_eq!(a.pack.items.belt[0], Some(wrong));
        a.pack.items.belt[0] = Some(key);
        assert_eq!(use_on(&mut l, &mut w, &mut a, &mut p, cell), Some(cell));
        assert_eq!(a.pack.items.belt[0], None);
        assert_eq!(at(&mut w, cell).vault_state().unwrap().2, 2);
        l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        let mut bytes = Vec::new();
        w.snapshot().write_to(&mut bytes).unwrap();
        w = World::from_bytes(&bytes).unwrap();
        assert_eq!(at(&mut w, cell).vault_state().unwrap().2, 2);
        for _ in 0..140 {
            l.tick_players(&mut w, [(&a, &p)]);
        }
        assert_eq!(at(&mut w, cell), idle);
        assert!(!drops(&l).is_empty());
        assert_eq!(drops(&l).contains(&Stack::one(4317)), ominous);
        a.pack.items.belt[0] = Some(key);
        assert_eq!(use_on(&mut l, &mut w, &mut a, &mut p, cell), None);
        assert_eq!(a.pack.items.belt[0], Some(key));
        if ominous {
            l.tick_actor(&mut w, &mut a, p.feet, false);
            assert!(a.pack.items.belt.contains(&Some(Stack::one(4317))));
            assert!(!drops(&l).contains(&Stack::one(4317)));
        }
    }
}
