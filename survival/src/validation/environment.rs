use super::record;
use crate::life::{Body, Cell, Life};
use rustcraft_voxel::{Block, Generator, World};
use serde_json::json;
mod wash;

const NEAR: [f32; 3] = [12.5, 113., 12.5];
const SIDES: [(&str, Cell); 4] = [
    ("east", [1, 0, 0]),
    ("west", [-1, 0, 0]),
    ("north", [0, 0, -1]),
    ("south", [0, 0, 1]),
];

fn fresh(generator: Generator) -> (World, Life) {
    let mut life = Life::default();
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    (World::with_generator(45, generator), life)
}

fn step(world: &mut World, life: &mut Life) {
    life.tick(world, &[NEAR]);
    life.take_changes();
}

fn restore(world: &mut World, life: &mut Life) {
    let mut bytes = Vec::new();
    world.snapshot().write_to(&mut bytes).unwrap();
    *world = World::from_bytes(&bytes).unwrap();
    *life = serde_json::from_slice(&serde_json::to_vec(life).unwrap()).unwrap();
}

fn put(world: &mut World, [x, y, z]: Cell, b: Block) {
    world.set(x, y, z, b);
}

fn read(world: &mut World, [x, y, z]: Cell) -> Block {
    world.get(x, y, z)
}

fn around(world: &mut World, [x, y, z]: Cell) {
    for dy in -1..=1 {
        for dx in -1..=1 {
            for dz in -1..=1 {
                world.set(x + dx, y + dy, z + dz, Block::Stone);
            }
        }
    }
}

#[test]
fn flat_streams_cross_each_chunk_edge_on_schedule_then_drain() {
    use Block::*;
    use Generator::*;
    for (generator, source, period, reach) in [
        (Uplands, Water, 5, 7),
        (Uplands, Lava, 30, 3),
        (Nether, Lava, 10, 7),
        (End, Water, 5, 7),
        (End, Lava, 30, 3),
    ] {
        for (direction, [dx, _, dz]) in SIDES {
            // The first wave must cross the seam even for negative coordinates.
            let x = if dx == 1 { 15 } else { 0 };
            let z = if dz == 1 { 15 } else { 0 };
            let cell = |n: i32| [x + dx * n, 110, z + dz * n];
            let (mut w, mut life) = fresh(generator);
            for n in 0..=8 {
                around(&mut w, cell(n));
            }
            for n in 0..=8 {
                put(&mut w, cell(n), Air);
            }
            assert!(life.change(&mut w, cell(0), source));
            let key = format!("{generator:?}/{source:?}/{direction}");
            let mut arrivals = Vec::new();
            for tick in 1..=period * (reach + 2) {
                if tick == period {
                    restore(&mut w, &mut life);
                }
                step(&mut w, &mut life);
                assert_eq!(read(&mut w, cell(0)), source);
                for n in 1..=8 {
                    let actual = read(&mut w, cell(n));
                    let expected = if n > reach || tick < period * n {
                        Air
                    } else if source == Water {
                        Block::water(n as u8)
                    } else {
                        Block::lava(n as u8 * if generator.is_nether() { 1 } else { 2 })
                    };
                    assert_eq!(actual, expected, "{key} tick {tick} step {n}");
                    if actual.is_fluid() && arrivals.len() < n as usize {
                        arrivals.push(tick);
                    }
                }
            }
            assert!(life.change(&mut w, cell(0), Air));
            for _ in 0..period * 12 {
                step(&mut w, &mut life);
            }
            let drained = (0..=8).all(|n| read(&mut w, cell(n)) == Air);
            assert!(drained, "{key} left orphan fluid");
            record(
                "flow",
                key,
                json!({"material":source.launch_id(),"ticks":arrivals[0],
                "arrivals":arrivals,"reach":arrivals.len(),"drained":drained}),
            );
        }
    }
}

#[test]
fn contact_hardens_the_correct_cell_even_across_a_save() {
    use Block::*;
    for (direction, [dx, dy, dz]) in SIDES
        .into_iter()
        .chain([("above", [0, 1, 0]), ("below", [0, -1, 0])])
    {
        for lava in [Lava, FlowingLava] {
            let (mut w, mut life) = fresh(Generator::CURRENT);
            let hot = [15, 110, 15];
            let wet = [15 + dx, 110 + dy, 15 + dz];
            around(&mut w, hot);
            around(&mut w, wet);
            put(&mut w, hot, Air);
            if lava == FlowingLava && dy == 0 {
                // Supply the flowing lava until it solidifies.
                put(&mut w, [15, 111, 15], Lava);
            }
            put(&mut w, wet, Water);
            assert!(life.change(&mut w, hot, lava));
            for tick in 1..=35 {
                if tick == 4 {
                    restore(&mut w, &mut life);
                }
                step(&mut w, &mut life);
            }
            let key = format!("{lava:?}/{direction}");
            let solid = if dy < 0 {
                Stone
            } else if lava == Lava {
                Obsidian
            } else {
                Cobblestone
            };
            let cell = if dy < 0 { wet } else { hot };
            let actual = read(&mut w, cell);
            assert_eq!(actual, solid, "{key}");
            if dy >= 0 {
                assert_eq!(read(&mut w, wet), Water, "{key}");
            }
            if dy < 0 && lava == Lava {
                assert_eq!(read(&mut w, hot), Lava);
            }
            record(
                "cooling",
                key,
                json!({"material":lava.launch_id(),"solid":actual.launch_id(),
                "at":if dy<0 {"water"} else {"lava"}}),
            );
        }
    }
}

#[test]
fn water_replenishes_only_with_enough_neighbors_and_a_suitable_floor() {
    use Block::*;
    let center = [15, 110, 15];
    for source in [Water, Lava] {
        for floor in [Stone, Water, Air] {
            if floor == Water && source == Lava {
                continue;
            }
            for mask in 1u8..16 {
                let (mut w, mut life) = fresh(Generator::CURRENT);
                let neighbors = SIDES.map(|(_, [dx, _, dz])| [15 + dx, 110, 15 + dz]);
                for p in neighbors {
                    around(&mut w, p);
                }
                put(&mut w, [15, 109, 15], floor);
                put(&mut w, [15, 108, 15], Stone);
                for (i, p) in neighbors.into_iter().enumerate() {
                    if mask & (1 << i) != 0 {
                        put(&mut w, p, source);
                    }
                }
                assert!(life.change(&mut w, center, Air));
                let delay = if source == Water { 5 } else { 30 };
                for _ in 0..=delay {
                    step(&mut w, &mut life);
                }
                let key = format!("{source:?}/{floor:?}/{mask}");
                let result = read(&mut w, center);
                assert!(result.is_fluid(), "{key}");
                assert_eq!(
                    result == source,
                    source == Water && mask.count_ones() >= 2 && floor != Air,
                    "{key}"
                );
                record(
                    "spring",
                    key,
                    json!({"material":source.launch_id(),"neighbors":mask.count_ones(),
                    "floor":floor.launch_id(),"renewed":result==source}),
                );
            }
        }
    }
}

#[test]
fn flood_disconnects_the_powered_device_and_preserves_one_pickup() {
    use Block::*;
    let part = [16, 110, 15];
    let source = [16, 110, 16];
    let outlet = [17, 110, 15];
    let back = [15, 110, 15];
    for (b, id) in [
        (RedstoneWire, 331),
        (RedstoneTorch, 76),
        (Lever, 69),
        (StoneButton, 77),
        (Repeater, 356),
    ] {
        let (mut w, mut life) = fresh(Generator::CURRENT);
        for p in [part, source, back, outlet] {
            around(&mut w, p);
        }
        let mut device = |p, block| {
            put(&mut w, p, block);
            life.machines.edit(&mut w, p, [1., 0., 0.], [0, -1, 0]);
        };
        device(part, b);
        device(outlet, NoteBlock);
        if matches!(b, RedstoneWire | Repeater) {
            device(back, Lever);
            assert!(life.machines.interact(&mut w, back, 0));
        } else if matches!(b, Lever | StoneButton) {
            assert!(life.machines.interact(&mut w, part, 0));
        }
        for _ in 0..4 {
            step(&mut w, &mut life);
        }
        let before = life.machines.adjacent(&mut w, outlet);
        assert_eq!(life.machines.signal(outlet), before);
        assert_eq!(before, 15, "{b:?}");
        assert!(life.change(&mut w, source, Water));
        for _ in 0..4 {
            step(&mut w, &mut life);
        }
        assert!(!read(&mut w, part).is_water());
        restore(&mut w, &mut life);
        step(&mut w, &mut life);
        assert!(read(&mut w, part).is_water(), "{b:?} survived flood");
        let drops: Vec<_> = life
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(stack) => Some(stack),
                _ => None,
            })
            .collect();
        assert_eq!(drops, [crate::Stack::one(id)], "{b:?}");
        assert!(life.change(&mut w, source, Air));
        for _ in 0..24 {
            step(&mut w, &mut life);
        }
        let after = life.machines.adjacent(&mut w, outlet);
        assert_eq!(life.machines.signal(outlet), after);
        assert_eq!(after, 0, "{b:?} still active");
        assert_eq!(read(&mut w, part), Air);
        assert_eq!(life.machines.signal(part), 0);
        record(
            "flood",
            format!("{b:?}"),
            json!({"material":b.launch_id(),"before":before,"after":after,"drops":drops}),
        );
    }
}
