//! Plant behavior through normal item use, support changes, and saved worlds.
use rustcraft_survival::{
    Stack,
    life::{Aim, Body, Command, Explorer, Life},
    progress::Mode,
};
use rustcraft_voxel::{Block, ChunkPos, Generator, World};

const NEAR: [f32; 3] = [14.5, 111., 2.5];
const BASE: [i32; 3] = [15, 110, 0];

fn garden() -> (World, Life, Explorer) {
    let mut w = World::with_generator(64, Generator::End);
    let mut life = Life::default();
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    for x in 13..=17 {
        for z in -2..=2 {
            w.set(x, 108, z, Block::Stone);
            w.set(x, 109, z, Block::Dirt);
        }
    }
    (w, life, Explorer::default())
}

fn aim([x, y, z]: [i32; 3]) -> Aim {
    Aim {
        feet: NEAR,
        direction: [0., -0.7, -0.714],
        slot: 0,
        can_place: true,
        hit: Some(([x, y, z], [x, y + 1, z])),
    }
}

fn use_on(w: &mut World, life: &mut Life, actor: &mut Explorer, p: [i32; 3]) -> Option<[i32; 3]> {
    life.act(w, actor, aim(p), false, Some(Command::Use))
        .changed
}

fn drops(life: &Life, id: u16) -> Vec<Stack> {
    life.entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) if s.id == id => Some(s),
            _ => None,
        })
        .collect()
}

fn reload(w: &mut World, life: &mut Life) {
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    *w = World::from_bytes(&bytes).unwrap();
    *life = serde_json::from_slice(&serde_json::to_vec(life).unwrap()).unwrap();
}

#[test]
fn cane_needs_side_water_and_collapses_once_when_the_last_supply_is_removed() {
    for mode in [Mode::Survival, Mode::Creative] {
        let (mut w, mut life, mut actor) = garden();
        actor.mode = mode;
        w.set(16, 109, 1, Block::Water);
        w.set(16, 108, 0, Block::Water);
        actor.pack.items.belt[0] = Some(Stack::one(338));
        assert_eq!(use_on(&mut w, &mut life, &mut actor, [15, 109, 0]), None);
        assert_eq!(actor.pack.items.belt[0], Some(Stack::one(338)));
        w.set(16, 108, 0, Block::Stone);
        w.set(16, 109, 1, Block::Dirt);
        w.set(16, 109, 0, Block::Water);
        w.set(14, 109, 0, Block::Water);
        for y in 110..=113 {
            actor.pack.items.belt[0] = Some(Stack::one(338));
            assert_eq!(
                use_on(&mut w, &mut life, &mut actor, [15, y - 1, 0]),
                Some([15, y, 0])
            );
            assert_eq!(actor.pack.items.belt[0].is_some(), mode == Mode::Creative);
        }
        life.change(&mut w, [14, 109, 0], Block::Dirt);
        for _ in 0..5 {
            life.tick(&mut w, &[NEAR]);
        }
        assert_eq!(w.get(15, 113, 0), Block::SugarCane);
        actor.pack.items.belt[0] = Some(Stack::one(325));
        assert_eq!(
            use_on(&mut w, &mut life, &mut actor, [16, 109, 0]),
            Some([16, 109, 0])
        );
        reload(&mut w, &mut life);
        for _ in 0..10 {
            life.tick(&mut w, &[NEAR]);
        }
        assert!((110..=113).all(|y| w.get(15, y, 0) == Block::Air));
        assert_eq!(drops(&life, 338), vec![Stack::one(338); 4]);
    }
}

#[test]
fn cactus_requires_sand_and_breaks_only_above_the_new_obstruction() {
    let (mut w, mut life, mut actor) = garden();
    actor.pack.items.belt[0] = Some(Stack::one(81));
    assert_eq!(use_on(&mut w, &mut life, &mut actor, [15, 109, 0]), None);
    w.set(15, 109, 0, Block::Sand);
    for invalid in [Block::Stone, Block::Lava, Block::Cactus] {
        w.set(16, 110, 0, invalid);
        assert_eq!(use_on(&mut w, &mut life, &mut actor, [15, 109, 0]), None);
        assert_eq!(actor.pack.items.belt[0], Some(Stack::one(81)));
    }
    w.set(16, 110, 0, Block::Air);
    w.set(16, 110, 1, Block::Stone);
    for y in 110..=112 {
        actor.pack.items.belt[0] = Some(Stack::one(81));
        assert_eq!(
            use_on(&mut w, &mut life, &mut actor, [15, y - 1, 0]),
            Some([15, y, 0])
        );
        assert_eq!(actor.pack.items.belt[0], None);
    }
    life.change(&mut w, [16, 111, 0], Block::Fence);
    for _ in 0..6 {
        life.tick(&mut w, &[NEAR]);
    }
    assert_eq!(w.get(15, 110, 0), Block::Cactus);
    assert_eq!(w.get(15, 111, 0), Block::Air);
    assert_eq!(w.get(15, 112, 0), Block::Air);
    assert_eq!(drops(&life, 81), vec![Stack::one(81); 2]);
    life.change(&mut w, [15, 109, 0], Block::Dirt);
    life.tick(&mut w, &[NEAR]);
    assert_eq!(w.get(15, 110, 0), Block::Air);
    assert_eq!(drops(&life, 81).len(), 3);
}

#[test]
fn unloaded_farms_restart_on_approach_and_bone_meal_does_not_force_stalk_growth() {
    for (id, b) in [(338, Block::SugarCane), (81, Block::Cactus)] {
        let (mut w, mut life, mut actor) = garden();
        w.set(15, 109, 0, Block::Sand);
        w.set(16, 109, 0, Block::Water);
        actor.pack.items.belt[0] = Some(Stack::one(id));
        assert_eq!(
            use_on(&mut w, &mut life, &mut actor, [15, 109, 0]),
            Some(BASE)
        );
        let meal = Stack {
            meta: 15,
            ..Stack::one(351)
        };
        actor.pack.items.belt[0] = Some(meal);
        assert_eq!(use_on(&mut w, &mut life, &mut actor, BASE), None);
        assert_eq!(actor.pack.items.belt[0], Some(meal));
        assert_eq!(w.get(15, 111, 0), Block::Air);
        // Clear the placement events, then reload with no renderer to request the chunk.
        for _ in 0..20 {
            life.tick(&mut w, &[NEAR]);
            life.take_changes();
        }
        reload(&mut w, &mut life);
        for t in 21..=4000 {
            life.environment.tick(&mut w, t, &[[400., 111., 0.]]);
        }
        assert!(w.loaded(ChunkPos::at(15, 0)).is_none());
        for t in 4001..=100_000 {
            life.environment.tick(&mut w, t, &[[-70., 111., 0.]]);
        }
        assert_eq!(w.get(15, 112, 0), b);
        assert_eq!(w.get(15, 113, 0), Block::Air);
    }
}

#[test]
fn a_sapling_needs_clear_space_and_preserves_its_tree_type_across_a_seam() {
    for meta in 0..3 {
        let (mut w, mut life, mut actor) = garden();
        actor.pack.items.belt[0] = Some(Stack {
            meta,
            ..Stack::one(6)
        });
        assert_eq!(
            use_on(&mut w, &mut life, &mut actor, [15, 109, 0]),
            Some(BASE)
        );
        let meal = Stack {
            meta: 15,
            ..Stack::one(351)
        };
        actor.pack.items.belt[0] = Some(meal);
        w.set(15, 113, 0, Block::Glass);
        assert_eq!(use_on(&mut w, &mut life, &mut actor, BASE), None);
        assert_eq!(actor.pack.items.belt[0], Some(meal));
        assert_eq!(w.get(15, 113, 0), Block::Glass);
        assert_eq!(w.get(15, 111, 0), Block::Air);
        w.set(15, 113, 0, Block::Air);
        assert_eq!(use_on(&mut w, &mut life, &mut actor, BASE), Some(BASE));
        assert_eq!(actor.pack.items.belt[0], None);
        assert_eq!(Some(w.get(15, 110, 0)), Block::from_item(17, meta));
        assert!((111..=118).any(|y| Some(w.get(16, y, 0)) == Block::from_item(18, meta)));
        assert!(life.take_changes().into_iter().any(|p| p[0] == 16));
    }
}

#[test]
fn sheared_leaves_retain_their_type_and_placed_foliage_survives_a_reload() {
    for meta in 0..3 {
        let (mut w, mut life, mut actor) = garden();
        let leaf = Block::from_item(18, meta).unwrap();
        w.set(15, 110, 0, leaf);
        actor.pack.items.belt[0] = Some(Stack::one(359));
        for _ in 0..10 {
            if life
                .act(&mut w, &mut actor, aim(BASE), true, None)
                .changed
                .is_some()
            {
                break;
            }
        }
        let stack = Stack {
            meta,
            ..Stack::one(18)
        };
        assert_eq!(drops(&life, 18), [stack]);
        assert!(drops(&life, 6).is_empty());
        actor.pack.items.belt[0] = Some(stack);
        assert_eq!(
            use_on(&mut w, &mut life, &mut actor, [15, 109, 0]),
            Some(BASE)
        );
        w.set(16, 110, 0, leaf);
        reload(&mut w, &mut life);
        for t in 1..=25_000 {
            life.environment.tick(&mut w, t, &[NEAR]);
        }
        assert_eq!(w.get(15, 110, 0), leaf.placed());
        assert_eq!(w.get(16, 110, 0), Block::Air);
    }
}

#[test]
fn chopping_a_generated_tree_sheds_its_canopy_over_time_without_losing_the_next_tree() {
    let mut w = World::new(64);
    let mut life = Life::default();
    // Resolve the trunks from actual generated terrain on the first trail.
    let mut find = |cx, cz| {
        for x in cx - 2..=cx + 2 {
            for z in cz - 1..=cz + 2 {
                let y = w.surface(x, z).height + 1;
                if w.get(x, y, z) == Block::Log {
                    return [x, y, z];
                }
            }
        }
        panic!("expected a generated tree near {cx}, {cz}");
    };
    let [x, y, z] = find(11, -9);
    let [other_x, other_y, other_z] = find(12, 10);
    let leaves = |w: &mut World, trunk: [i32; 3]| {
        let [x, y, z] = trunk;
        let mut count = 0;
        for dx in -3..=3 {
            for dz in -3..=3 {
                for dy in 1..=7 {
                    count += usize::from(w.get(x + dx, y + dy, z + dz).natural_leaves());
                }
            }
        }
        count
    };
    let start = leaves(&mut w, [x, y, z]);
    assert!(start > 50);
    let mut logs = 0;
    for h in y..y + 8 {
        if w.get(x, h, z) == Block::Log {
            life.change(&mut w, [x, h, z], Block::Air);
            logs += 1;
        }
    }
    assert!(logs >= 4);
    assert_eq!(leaves(&mut w, [x, y, z]), start);
    let player = [[x as f32 + 0.5, y as f32, z as f32 + 1.5]];
    for t in 1..=1200 {
        life.environment.tick_phase(&mut w, t, 6000, &player);
    }
    let midway = leaves(&mut w, [x, y, z]);
    assert!((1..start).contains(&midway));
    reload(&mut w, &mut life);
    for t in 1201..=24_000 {
        life.environment.tick_phase(&mut w, t, 6000, &player);
    }
    assert_eq!(leaves(&mut w, [x, y, z]), 0);
    assert!(leaves(&mut w, [other_x, other_y, other_z]) > 50);
    assert_eq!(w.get(other_x, other_y, other_z), Block::Log);
}
