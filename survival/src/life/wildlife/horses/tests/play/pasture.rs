use super::*;
use crate::life::{
    CageView, Cell, SpawnSpec, cages,
    wildlife::{Mob, Observer},
};
use rustcraft_voxel::climate::Biome;

#[test]
fn an_ordinary_sunlit_plain_gets_one_complete_matching_herd() {
    let mut world = World::new(79);
    let mut state = Life::default();
    let mut located = None;
    // Donkeys on the same plain also have birth records.
    let is_horse = |e: &crate::life::Entity| {
        matches!(
            e.body,
            Body::Creature(Creature::Horse) | Body::Young(Creature::Horse)
        )
    };
    for z in -8..=8 {
        for x in -8..=8 {
            let (x, z) = (x * 56, z * 56);
            let s = world.surface(x, z);
            if s.biome != Biome::Plains {
                continue;
            }
            let feet = [x as f32 + 0.5, s.height as f32 + 1., z as f32 + 0.5];
            let q = rustcraft_voxel::ChunkPos::at(x, z);
            for dx in -3..=3 {
                for dz in -3..=3 {
                    world.column(rustcraft_voxel::ChunkPos {
                        x: q.x + dx,
                        z: q.z + dz,
                    });
                }
            }
            state.rules.spawn_monsters = false;
            for t in 1..=5 {
                state.time = t * 400;
                state.set_world_time(6000);
                state.spawn_near(&mut world, &[feet]);
                if state.entities.iter().any(is_horse) {
                    located = Some(feet);
                    break;
                }
            }
            if located.is_some() {
                break;
            }
            state = Life::default();
        }
        if located.is_some() {
            break;
        }
    }
    let feet = located.expect("natural horse herd");
    let herd: Vec<_> = state.entities.iter().filter(|e| is_horse(e)).collect();
    assert!((2..=6).contains(&herd.len()));
    let color = herd[0].form.horse().unwrap().color;
    for e in &herd {
        let [x, y, z] = crate::life::cell(e.at);
        assert_eq!(e.form.horse().unwrap().color, color);
        assert_eq!(world.get(x, y - 1, z), Block::Grass);
        assert_eq!(world.surface(x, z).biome, Biome::Plains);
        assert_eq!(e.health, state.horses[&e.id].traits.health);
        let body = Mob::unowned(Creature::Horse, e.at, false);
        assert!(herd.iter().all(|m|m.id==e.id || !body.overlaps(Mob::unowned(Creature::Horse,m.at,false))));
    }
    let count = state.horses.len();
    // Revisiting the same loaded columns does not regenerate herds.
    for roll in 1..=19 {
        state.time = roll * 20;
        state.spawn_near(&mut world, &[feet]);
    }
    assert_eq!(state.horses.len(), count);
    let mut fresh = Life::default();
    fresh.set_world_time(14_000);
    for roll in 0..30 {
        fresh.time = roll * 400;
        fresh.set_world_time(14_000);
        fresh.rules.spawn_monsters = false;
        fresh.spawn_near(&mut world, &[feet]);
    }
    assert!(fresh.horses.is_empty());
}

#[test]
fn typed_cage_survives_save_and_cannot_mistake_a_later_cow_or_removed_cage() {
    let (mut l, mut w, mut a) = yard();
    l.rules.spawn_animals = true;
    let p: Cell = [0, 109, -1];
    for x in -6..7 {
        for z in -7..6 {
            w.set(x, 108, z, Block::Grass);
        }
    }
    l.change(&mut w, p, Block::CowSpawner);
    let set = |l: &mut Life, w: &mut World, a: &mut Explorer, meta| {
        let mut target = aim(FEET, PLACE);
        target.hit = Some((p, [0, 109, 0]));
        a.pack.items.belt[0] = Some(Stack {
            meta,
            ..Stack::one(383)
        });
        l.act(w, a, target, false, Some(Command::Use)).changed
    };
    assert_eq!(set(&mut l, &mut w, &mut a, 100), Some(p));
    assert!(a.pack.items.belt[0].is_none());
    assert_eq!(
        l.cage_views(&w, FEET),
        [CageView {
            cell: p,
            occupant: SpawnSpec::Adult(Creature::Horse)
        }]
    );
    assert!(matches!(
        l.cages[&p],
        cages::Cage::Timed {
            occupant: SpawnSpec::Adult(Creature::Horse),
            ticks: 20
        }
    ));
    for _ in 0..19 {
        l.tick_spawners(&mut w, &[Observer::at(FEET); 2]);
    }
    (l, a) = checkpoint(&l, &a);
    assert!(matches!(
        l.cages[&p],
        cages::Cage::Timed {
            occupant: SpawnSpec::Adult(Creature::Horse),
            ticks: 1
        }
    ));
    assert_eq!(set(&mut l, &mut w, &mut a, 100), None);
    assert!(a.pack.items.belt[0].is_some());
    l.set_world_time(6000);
    for _ in 0..80 {
        l.time += 1;
        l.tick_spawners(&mut w, &[Observer::at(FEET)]);
        if !l.entities.is_empty() {
            break;
        }
    }
    assert!(!l.horses.is_empty());
    assert!(l.entities.iter().all(|e| l.horses.contains_key(&e.id)));
    l.entities.clear();
    l.horses.clear();
    assert_eq!(set(&mut l, &mut w, &mut a, 92), Some(p));
    assert_eq!(
        l.configured_egg(p, w.block_state(p)).unwrap().kind,
        Creature::Cow
    );
    assert_eq!(set(&mut l, &mut w, &mut a, 100), Some(p));
    assert!(l.change(&mut w, p, Block::Air));
    assert!(l.cages.is_empty());
    assert!(l.cage_views(&w, FEET).is_empty());
}

#[test]
fn a_foal_egg_does_not_clone_parents_tack_and_a_mismatched_egg_survives() {
    let (mut l, mut w, mut a) = yard();
    l.rules.spawn_animals = true;
    let id = add(&mut l, PLACE, false);
    let h = l.horses.get_mut(&id).unwrap();
    *h = tame();
    h.equip(Stack::one(329), false);
    for meta in [92, 100] {
        a.pack.items.belt[0] = Some(Stack {
            meta,
            ..Stack::one(383)
        });
        l.act(&mut w, &mut a, aim(FEET, PLACE), false, Some(Command::Use));
        assert_eq!(a.pack.items.belt[0].is_some(), meta == 92);
    }
    let child = &l.entities[1];
    assert!(matches!(child.body, Body::Young(Creature::Horse)));
    assert_eq!(l.horses[&child.id].tack, Tack::default());
    assert!(l.horses[&child.id].tamer.is_none());
    assert_eq!(l.horses[&id].tack.saddle, Some(Stack::one(329)));
}
