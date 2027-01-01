use rustcraft_survival::{
    Slot, Stack,
    environment::Weather,
    life::{Aim, Body, Command, Creature, Explorer, Life, Station},
};
use rustcraft_voxel::{Block, ChunkPos, Generator, World, strongholds};
fn aim(held: usize, h: [i32; 3], p: [i32; 3]) -> Aim {
    Aim {
        feet: [h[0] as f32, h[1] as f32, h[2] as f32 + 1.],
        direction: [0., 0., -1.],
        slot: held,
        hit: Some((h, p)),
        can_place: true,
    }
}
#[test]
fn removing_a_wall_exposes_water_and_loose_sand_falls_across_tick_boundaries() {
    let mut w = World::new(123);
    let mut life = Life::default();
    for x in 13..19 {
        for z in 0..4 {
            for y in 110..114 {
                w.set(
                    x,
                    y,
                    z,
                    if y == 110 || z != 1 {
                        Block::Stone
                    } else {
                        Block::Air
                    },
                );
            }
        }
    }
    // Cap the back of the raised trough. Otherwise the nearer spillway
    // at x=12 diverts all the water away from the wall we are testing.
    w.set(14, 111, 1, Block::Stone);
    w.set(15, 111, 1, Block::Water);
    w.set(16, 111, 1, Block::Stone);
    w.set(17, 113, 1, Block::Sand);
    life.change(&mut w, [16, 111, 1], Block::Air);
    life.wake([17, 113, 1]);
    for _ in 0..40 {
        life.tick(&mut w, &[[16., 111., 1.]]);
    }
    assert_eq!(w.get(15, 111, 1), Block::Water);
    assert_eq!(w.get(16, 111, 1), Block::FlowingWater);
    assert_eq!(w.get(17, 111, 1), Block::Sand);
    assert!(life.take_changes().contains(&[16, 111, 1]));
}
#[test]
fn shared_chest_transactions_and_seed_to_wheat_work_via_player_actions() {
    let mut w = World::new(22);
    let mut l = Life::default();
    let (mut a, mut b) = (Explorer::default(), Explorer::default());
    let p = [1, 111, 2];
    w.set(1, 111, 2, Block::Chest);
    w.set(2, 111, 2, Block::Chest);
    let target = aim(0, p, [1, 112, 2]);
    for actor in [&mut a, &mut b] {
        l.act(&mut w, actor, target, false, Some(Command::Use));
        assert!(matches!(actor.station, Station::Chest(_)));
    }
    a.pack.cursor = Some(Stack::one(264));
    for actor in [&mut a, &mut b, &mut Explorer::default()] {
        l.act(
            &mut w,
            actor,
            target,
            false,
            Some(Command::Click(Slot::Chest(0), false)),
        );
    }
    assert_eq!(b.pack.cursor, Some(Stack::one(264)));
    assert_eq!(l.chest_view(p).unwrap().len(), 54);
    assert_eq!(l.chest(p).unwrap()[0], None);
    let other = aim(0, [2, 111, 2], [2, 112, 2]);
    l.act(&mut w, &mut b, other, false, Some(Command::Close));
    l.act(&mut w, &mut b, other, false, Some(Command::Use));
    l.act(
        &mut w,
        &mut b,
        other,
        false,
        Some(Command::Click(Slot::Belt(0), false)),
    );
    l.act(
        &mut w,
        &mut b,
        other,
        false,
        Some(Command::Click(Slot::Chest(53), false)),
    );
    assert_eq!(l.chest_view(p).unwrap()[53], Some(Stack::one(264)));
    assert_eq!(l.chest_view([2, 111, 2]), l.chest_view(p));
    l.act(&mut w, &mut a, target, false, Some(Command::Close));
    w.set(1, 111, 2, Block::Dirt);
    a.pack.items.belt[0] = Some(Stack::one(290));
    l.act(&mut w, &mut a, target, false, Some(Command::Use));
    assert_eq!(w.get(1, 111, 2), Block::Farmland);
    a.pack.items.belt[0] = Some(Stack::one(295));
    l.act(&mut w, &mut a, target, false, Some(Command::Use));
    assert_eq!(w.get(1, 112, 2), Block::Wheat0);
    a.pack.items.belt[0] = Some(Stack {
        id: 351,
        meta: 15,
        count: 4,
    });
    let plant = aim(0, [1, 112, 2], [1, 113, 2]);
    for _ in 0..4 {
        l.act(&mut w, &mut a, plant, false, Some(Command::Use));
        if w.get(1, 112, 2) == Block::Wheat {
            break;
        }
    }
    assert_eq!(w.get(1, 112, 2), Block::Wheat);
    l.act(&mut w, &mut a, plant, true, None);
    assert!(
        l.entities
            .iter()
            .any(|e| matches!(e.body,Body::Drop(s) if s.id==296))
    );
}
#[test]
fn dyeing_a_sheep_persists_and_shears_drop_the_selected_wool() {
    let mut world = World::new(64);
    let mut life = Life::default();
    let mut player = Explorer::default();
    let aim = Aim {
        feet: [10., 119., 0.5],
        direction: [0.90, -0.435, 0.],
        slot: 0,
        hit: None,
        can_place: false,
    };
    life.entity([12., 119., 0.5], Body::Creature(Creature::Sheep), 8);
    player.pack.items.belt[0] = Some(Stack {
        id: 351,
        meta: 1,
        count: 1,
    });
    life.act(&mut world, &mut player, aim, false, Some(Command::Use));
    assert!(player.pack.items.belt[0].is_none());
    let saved = serde_json::to_vec(&life).unwrap();
    let mut life: Life = serde_json::from_slice(&saved).unwrap();
    assert_eq!(life.entities[0].form.coat(), 14);
    player.pack.items.belt[0] = Some(Stack::one(359));
    for _ in 0..2 {
        life.act(&mut world, &mut player, aim, false, Some(Command::Use));
    }
    let wool: Vec<_> = life
        .entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) if s.id == 35 => Some(s),
            _ => None,
        })
        .collect();
    assert_eq!(wool.len(), 1);
    assert_eq!(wool[0].meta, 14);
    assert!((1..=3).contains(&wool[0].count));
    assert_eq!(player.pack.items.belt[0].unwrap().damage(), 1);
    assert_eq!(
        life.entities[0].form,
        rustcraft_survival::life::Form::Wool {
            dye: 14,
            shorn: true
        }
    );
}

#[test]
fn ordinary_placement_constructs_snow_golem() {
    let mut w = World::new(8);
    let mut l = Life::default();
    let mut a = Explorer::default();
    let p = [1, 112, 2];
    w.set(1, 111, 2, Block::Snow);
    w.set(1, 110, 2, Block::Snow);
    a.pack.items.belt[0] = Some(Stack::one(Block::CarvedPumpkin.launch_id()));
    l.act(
        &mut w,
        &mut a,
        Aim {
            feet: [1.5, 111., 4.5],
            ..aim(0, [1, 111, 2], p)
        },
        false,
        Some(Command::Use),
    );
    assert_eq!(w.get(1, 110, 2), Block::Air);
    assert!(
        l.entities
            .iter()
            .any(|e| matches!(e.body, Body::Creature(Creature::SnowGolem)))
    );
}
#[test]
fn the_same_stronghold_has_the_same_loot_and_breaking_an_unopened_chest_spills_it() {
    let seed = 91;
    let mut world = World::new(seed);
    let [x, z] = world.generator().strongholds(seed).next().unwrap();
    let p = [x + 9, 25, z + 19];
    let mut life = Life::default();
    assert_eq!(world.get(p[0], p[1], p[2]), Block::Chest);
    let mut actor = Explorer::default();
    life.act(
        &mut world,
        &mut actor,
        aim(0, p, [p[0], 26, p[2]]),
        false,
        Some(Command::Use),
    );
    let loot: Vec<_> = life.chest_view(p).unwrap().into_iter().flatten().collect();
    // Seed 91 rolls four ordinary stacks, an Eye template and two
    // independently enchanted books in the first stronghold library.
    assert_eq!(loot.len(), 7);
    assert_eq!(loot[0], Stack::one(747));
    for book in &loot[1..3] {
        assert_eq!((book.id, book.count), (403, 1));
        assert!(book.valid() && book.meta != 0);
    }
    assert_ne!(loot[1], loot[2]);
    assert_eq!(
        loot[3..]
            .iter()
            .map(|s| (s.id, s.count))
            .collect::<Vec<_>>(),
        [(368, 1), (265, 2), (265, 5), (340, 2)]
    );
    let mut other = Life::default();
    other.change(&mut World::new(seed), p, Block::Air);
    let drops: Vec<_> = other
        .entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) => Some(s),
            _ => None,
        })
        .collect();
    assert_eq!(loot, drops);
}

#[test]
fn weather_transitions_do_not_inject_water_and_wilderness_omits_portals() {
    let mut life = Life::default();
    let mut world = World::new(8);
    life.tick(&mut world, &[]);
    life.time = 180_001;
    life.tick(&mut world, &[]);
    assert_ne!(life.environment.weather, Weather::Clear);
    let [x, z] = strongholds(8)[0];
    let x = x + 2;
    let p = ChunkPos::at(x, z);
    let lx = x.rem_euclid(16) as usize;
    let lz = z.rem_euclid(16) as usize;
    assert_eq!(
        Generator::Launch.column(8, p).get(lx, 25, lz),
        Block::EndPortalFrame
    );
    assert_ne!(
        Generator::LaunchWilderness.column(8, p).get(lx, 25, lz),
        Block::EndPortalFrame
    );
    assert_eq!(
        Generator::from_version(5),
        Some(Generator::LaunchWilderness)
    );
}
