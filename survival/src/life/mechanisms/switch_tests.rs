use super::*;
use rustcraft_voxel::player::Player;

const PLATE: Cell = [15, 116, -17];
const FEET: Point = [15.5, 116., -16.5];
const SUPPORT: Cell = [15, 115, -17];
fn plate(id: u16, meta: u64) -> (World, Life) {
    let mut world = World::new(7326);
    let mut life = Life::default();
    world.set(15, 115, -17, Block::Stone);
    world.set(15, 116, -17, Block::from_item(id, meta).unwrap());
    life.machines
        .edit(&mut world, PLATE, [1., 0., 0.], [0, -1, 0]);
    (world, life)
}

#[test]
fn weighted_plates_count_physical_stacks_and_active_players_only() {
    let (mut w, mut life) = plate(207, 0);
    let mut p = Player::new(7326);
    p.feet = FEET;
    let mut dead = Explorer::default();
    dead.vitals.health = 0;
    let mut reader = Explorer::default();
    reader.journey.ending = crate::encounter::Ending::Reading;
    life.drop_stack(
        FEET,
        Stack {
            id: 4,
            meta: 0,
            count: 64,
        },
    );
    life.drop_stack(FEET, Stack::one(3));
    let live = Explorer::default();
    life.tick_players(&mut w, [(&dead, &p), (&reader, &p), (&live, &p)]);
    assert_eq!(life.machines.signal(PLATE), 3);
    // No re-sampling before tick 11, even after the load is saved and removed.
    life.entities.clear();
    life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    for _ in 2..=10 {
        life.tick_players(&mut w, [(&dead, &p), (&reader, &p)]);
        assert_eq!(life.machines.signal(PLATE), 3);
    }
    life.tick_players(&mut w, [(&dead, &p), (&reader, &p)]);
    assert_eq!(life.machines.signal(PLATE), 0);
}

#[test]
fn breaking_support_clears_the_deadline_and_drops_one_unpowered_plate() {
    for (id, meta) in [(72, 3), (207, 0), (208, 0)] {
        let (mut w, mut life) = plate(id, meta);
        life.tick(&mut w, &[FEET]);
        assert!(life.machines.signal(PLATE) > 0);
        assert!(life.environment.set(&mut w, life.time, SUPPORT, Block::Air));
        for _ in 0..3 {
            life.tick(&mut w, &[FEET]);
        }
        assert_eq!(w.get(15, 116, -17), Block::Air);
        assert_eq!(life.machines.signal(PLATE), 0);
        let drop = Stack { id, meta, count: 1 };
        assert_eq!(
            life.entities
                .iter()
                .filter(|e| matches!(e.body,Body::Drop(s) if s==drop))
                .count(),
            1
        );
        life.time = 21;
        life.step_machines(&mut w, &[FEET]);
        assert_eq!(life.machines.signal(PLATE), 0);
        assert!(
            life.machines
                .audible_devices(life.time, FEET)
                .all(|e| e.at != PLATE)
        );
    }
}
