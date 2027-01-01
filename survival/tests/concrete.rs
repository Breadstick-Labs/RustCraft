use rustcraft_survival::{CraftGrid, Inventory, Stack, creative, item, labels, placement};
use rustcraft_survival::{
    environment::Weather,
    harvest,
    life::{Aim, Body, Command, Explorer, Life},
    progress::Mode,
};
use rustcraft_voxel::{Block, World, machines::Instrument, maps};

fn stack(id: u16, meta: u64) -> Stack {
    Stack { id, meta, count: 1 }
}
const COLORS: [&str; 16] = [
    "White",
    "Orange",
    "Magenta",
    "Light Blue",
    "Yellow",
    "Lime",
    "Pink",
    "Gray",
    "Light Gray",
    "Cyan",
    "Purple",
    "Blue",
    "Brown",
    "Green",
    "Red",
    "Black",
];

#[test]
fn both_creative_families_preserve_every_color_through_item_and_state_lookups() {
    let mut seen = std::collections::HashSet::new();
    for (id, suffix) in [(251, "Concrete"), (252, "Concrete Powder")] {
        assert_eq!(item(id).unwrap().limit, 64);
        for (meta, name) in COLORS.iter().enumerate() {
            let s = stack(id, meta as u64);
            let b = placement::block(s).unwrap();
            assert_eq!(b.variant(), meta as u8);
            assert_eq!(b.launch_id(), id);
            assert!(seen.insert(b.state_id()));
            assert_eq!(Block::from_state_id(b.state_id()), Some(b));
            assert_eq!(placement::pick(b), Some(s));
            let expected = format!("{name} {suffix}");
            assert_eq!(
                labels::name(Some(s)).to_lowercase(),
                expected.to_lowercase()
            );
            assert!(
                creative::search(&expected)
                    .any(|(_, candidate, _)| candidate == Stack { count: 64, ..s })
            );
        }
    }
}

fn powder_grid(color: u64) -> CraftGrid {
    let mut grid = CraftGrid::default();
    for i in 0..4 {
        grid.slots[2 * i] = Some(Stack::one(12));
        grid.slots[2 * i + 1] = Some(Stack::one(13));
    }
    grid.slots[8] = Stack::dye(15 - color as u8);
    grid
}

#[test]
fn four_sand_four_gravel_and_one_dye_make_eight_matching_powder() {
    for color in 0..16 {
        for offset in 0..9 {
            let mut grid = powder_grid(color);
            grid.slots.rotate_right(offset);
            let mut pack = Inventory::default();
            let result = Some(Stack {
                count: 8,
                ..stack(252, color)
            });
            assert_eq!(grid.collect(false, &mut pack), None);
            assert_eq!(grid.collect(true, &mut pack), result);
            assert_eq!(pack.belt[0], result);
            assert!(grid.slots.iter().all(Option::is_none));
        }
    }
}

#[test]
fn a_substitution_or_red_sand_never_consumes_the_grid() {
    for invalid in [
        None,
        Some(stack(12, 1)),
        Some(Stack::one(13)),
        Some(Stack::one(351)),
    ] {
        let mut grid = powder_grid(3);
        grid.slots[0] = invalid;
        let original = grid.slots;
        assert!(grid.collect(true, &mut Inventory::default()).is_none());
        assert_eq!(grid.slots, original);
    }
    for id in [251, 252] {
        assert!(placement::block(stack(id, 16)).is_none());
        assert!(placement::block(stack(id, u64::MAX)).is_none());
    }
}

const FEET: [f32; 3] = [0.5, 116., 0.5];
const SITE: [i32; 3] = [0, 116, -2];
const PLACE: Aim = Aim {
    slot: 0,
    feet: FEET,
    direction: [0., -0.65, -0.76],
    hit: Some(([0, 115, -2], SITE)),
    can_place: true,
};

#[test]
fn creative_pick_survival_placement_and_actual_mined_drops_match_the_stack() {
    for id in [251, 252] {
        for meta in 0..16 {
            let s = stack(id, meta);
            let b = placement::block(s).unwrap();
            let (mut w, mut life, mut actor) =
                (World::new(33), Life::default(), Explorer::default());
            w.set(0, 115, -2, Block::Stone);
            w.set(0, 115, 0, Block::Stone);
            actor.mode = Mode::Creative;
            let index = creative::PALETTE
                .iter()
                .position(|&(key, pigment)| key == id && u64::from(pigment) == meta)
                .unwrap();
            for cmd in [
                Command::Inventory,
                Command::CreativeSlot(index as u16),
                Command::Close,
                Command::Use,
            ] {
                life.act(&mut w, &mut actor, PLACE, false, Some(cmd));
            }
            assert_eq!(w.get(0, 116, -2), b);
            assert_eq!(actor.pack.items.belt[0], Some(Stack { count: 64, ..s }));
            let hit = Aim {
                hit: Some((SITE, [0, 117, -2])),
                ..PLACE
            };
            actor.pack.items.belt[0] = None;
            life.act(&mut w, &mut actor, hit, false, Some(Command::PickBlock));
            assert_eq!(actor.pack.items.belt[0], Some(s));
            life.change(&mut w, SITE, Block::Air);
            actor.mode = Mode::Survival;
            life.act(&mut w, &mut actor, PLACE, false, Some(Command::Use));
            assert_eq!(w.get(0, 116, -2), b);
            assert_eq!(actor.pack.items.belt[0], None);
            if id == 251 {
                actor.pack.items.belt[0] = Some(Stack::one(270));
            }
            for _ in 0..200 {
                life.act(&mut w, &mut actor, hit, true, None);
                if w.get(0, 116, -2) == Block::Air {
                    break;
                }
            }
            assert_eq!(w.get(0, 116, -2), Block::Air);
            let drops: Vec<_> = life
                .entities
                .iter()
                .filter_map(|e| {
                    if let Body::Drop(s) = e.body {
                        Some(s)
                    } else {
                        None
                    }
                })
                .collect();
            assert_eq!(drops, [s]);
            assert_eq!(
                Instrument::above(b),
                if id == 251 {
                    Instrument::Drum
                } else {
                    Instrument::Snare
                }
            );
        }
    }
    for (id, tool, ticks, collect) in [
        (251, 0, 180, false),
        (251, 270, 27, true),
        (251, 274, 14, true),
        (251, 257, 9, true),
        (251, 278, 7, true),
        (252, 0, 15, true),
        (252, 269, 8, true),
        (252, 273, 4, true),
        (252, 256, 3, true),
        (252, 277, 2, true),
    ] {
        let result = harvest(id, tool, false, true).unwrap();
        assert_eq!(result.ticks, ticks);
        assert_eq!(result.drop.is_some(), collect);
    }
}

fn reload(w: &mut World, life: &mut Life) {
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    *w = World::from_bytes(&bytes).unwrap();
    *life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
}

#[test]
fn pigment_survives_flight_reload_fast_water_contact_and_dry_landings() {
    for meta in 0..16 {
        let powder = Block::from_item(252, meta).unwrap();
        let solid = Block::from_item(251, meta).unwrap();
        let (mut w, mut life) = (World::new(33), Life::default());
        // All three pass beside water. Only two actually enter it.
        for x in [0, 3, 6] {
            for y in 74..=123 {
                w.set(x, y, 2, Block::Air);
            }
            w.set(x, 73, 2, Block::Stone);
            w.set(x + 1, 107, 2, Block::Water);
            if x != 0 {
                w.set(
                    x,
                    80,
                    2,
                    if x == 3 {
                        Block::Water
                    } else {
                        Block::WaterFlow7
                    },
                );
            }
            life.change(&mut w, [x, 123, 2], powder);
        }
        for _ in 0..5 {
            life.tick(&mut w, &[FEET]);
        }
        reload(&mut w, &mut life);
        let bodies: Vec<_> = life
            .visible(FEET)
            .into_iter()
            .filter(|e| matches!(e.body, Body::FallingBlock { id: 252, .. }))
            .collect();
        assert_eq!(bodies.len(), 3);
        assert!(
            bodies
                .iter()
                .all(|e| u64::from(e.falling_variant()) == meta)
        );
        for _ in 0..60 {
            life.tick(&mut w, &[FEET]);
        }
        reload(&mut w, &mut life);
        assert_eq!(w.get(0, 74, 2), powder);
        assert_eq!(w.get(3, 80, 2), solid);
        assert_eq!(w.get(6, 80, 2), solid);
        assert!(
            life.entities
                .iter()
                .all(|e| !matches!(e.body, Body::Drop(Stack { id: 251 | 252, .. })))
        );
    }
}

#[test]
fn water_on_a_side_above_or_in_place_binds_but_water_below_catches_the_fall() {
    let (mut w, mut life) = (World::new(33), Life::default());
    w.set(0, 115, -2, Block::Stone);
    for [x, y, z] in [
        [0, 116, -2],
        [1, 116, -2],
        [-1, 116, -2],
        [0, 116, -3],
        [0, 116, -1],
        [0, 117, -2],
    ] {
        for level in 0..=8 {
            w.set(x, y, z, Block::water(level));
            assert!(life.change(&mut w, SITE, Block::CyanConcretePowder));
            assert_eq!(w.get(0, 116, -2), Block::CyanConcrete);
            w.set(0, 116, -2, Block::Air);
            w.set(x, y, z, Block::Air);
        }
    }
    w.set(0, 115, -2, Block::Water);
    life.change(&mut w, SITE, Block::CyanConcretePowder);
    assert_eq!(w.get(0, 116, -2), Block::CyanConcretePowder);
    for _ in 0..4 {
        life.tick(&mut w, &[FEET]);
    }
    assert_eq!(w.get(0, 115, -2), Block::CyanConcrete);
    assert_eq!(w.get(0, 116, -2), Block::Air);
}

#[test]
fn landing_beside_water_waits_for_an_update_and_broken_powder_stays_an_item() {
    let (mut w, mut life) = (World::new(33), Life::default());
    w.set(0, 115, -2, Block::Stone);
    w.set(1, 116, -2, Block::Water);
    w.set(3, 115, -2, Block::Stone);
    w.set(3, 116, -2, Block::Torch);
    for x in [0, 3] {
        life.change(&mut w, [x, 121, -2], Block::OrangeConcretePowder);
    }
    for _ in 0..24 {
        life.tick(&mut w, &[FEET]);
        if w.get(0, 116, -2) != Block::Air {
            break;
        }
    }
    assert_eq!(w.get(0, 116, -2), Block::OrangeConcretePowder);
    life.tick(&mut w, &[FEET]);
    assert_eq!(w.get(0, 116, -2), Block::OrangeConcrete);
    assert!(
        life.entities
            .iter()
            .any(|e| matches!(e.body,Body::Drop(s) if s==stack(252,1)))
    );
    life.drop_stack([1.5, 116.5, -1.5], stack(252, 7));
    for _ in 0..5 {
        life.tick(&mut w, &[FEET]);
    }
    assert!(
        life.entities
            .iter()
            .any(|e| matches!(e.body,Body::Drop(s) if s==stack(252,7)))
    );
}

#[test]
fn rain_and_lava_do_not_set_powder_but_a_new_water_neighbor_does() {
    let (mut w, mut life) = (World::new(33), Life::default());
    w.set(0, 115, -2, Block::Stone);
    w.set(1, 116, -2, Block::Lava);
    life.change(&mut w, SITE, Block::RedConcretePowder);
    life.tick(&mut w, &[FEET]);
    life.environment.weather = Weather::Rain;
    for _ in 0..22 {
        life.tick(&mut w, &[FEET]);
    }
    assert_eq!(w.get(0, 116, -2), Block::RedConcretePowder);
    life.change(&mut w, [-1, 116, -2], Block::Water);
    life.tick(&mut w, &[FEET]);
    assert_eq!(w.get(0, 116, -2), Block::RedConcrete);
}

#[test]
fn a_survey_records_all_sixteen_pigments_without_losing_an_older_map() {
    let mut w = World::new(33);
    let mut atlas = maps::Atlas::default();
    let mut id = 0;
    for material in [251, 252] {
        let mut seen = std::collections::HashSet::new();
        for meta in 0..16 {
            w.set(4, 120, 4, Block::from_item(material, meta).unwrap());
            let view = atlas.survey(&w, &mut id, [4, 4]);
            let rgb = maps::ink(view[view.len() / 2]).unwrap();
            assert_eq!(rgb, maps::CONCRETE[meta as usize]);
            assert!(seen.insert(rgb));
        }
        atlas = serde_json::from_slice(&serde_json::to_vec(&atlas).unwrap()).unwrap();
    }
}

#[test]
fn neither_material_accepts_a_second_dye() {
    for id in [251, 252] {
        for pigment in 0..16 {
            for dye in 0..16 {
                let mut grid = CraftGrid::default();
                grid.slots[0] = Some(stack(id, pigment));
                grid.slots[1] = Stack::dye(dye);
                for table in [true, false] {
                    assert!(grid.result(table).is_none());
                }
            }
        }
    }
}

#[test]
fn replaceable_foliage_yields_and_a_deep_pool_preserves_every_submerged_block() {
    for (plant, soil) in [
        (Block::GrassTuft, Block::Grass),
        (Block::Fern, Block::Grass),
        (Block::DeadBush, Block::Sand),
        (Block::SnowLayer, Block::Stone),
    ] {
        let (mut w, mut life) = (World::new(33), Life::default());
        w.set(0, 113, -2, Block::Stone);
        w.set(0, 114, -2, soil);
        w.set(0, 115, -2, plant);
        life.change(&mut w, SITE, Block::BlueConcretePowder);
        for _ in 0..18 {
            life.tick(&mut w, &[FEET]);
        }
        assert_eq!(w.get(0, 115, -2), Block::BlueConcretePowder, "{plant:?}");
        assert_eq!(w.get(0, 116, -2), Block::Air);
        assert_eq!(w.get(0, 114, -2), soil);
    }
    let (mut w, mut life) = (World::new(33), Life::default());
    for y in 110..115 {
        w.set(0, y, -2, Block::Water);
        for (x, z) in [(-1, -2), (1, -2), (0, -1), (0, -3)] {
            w.set(x, y, z, Block::Stone);
        }
    }
    w.set(0, 109, -2, Block::GoldBlock);
    life.change(&mut w, [0, 123, -2], Block::BlueConcretePowder);
    for _ in 0..32 {
        life.tick(&mut w, &[FEET]);
    }
    assert_eq!(w.get(0, 114, -2), Block::BlueConcrete);
    for y in 110..114 {
        assert_eq!(w.get(0, y, -2), Block::Water);
    }
    assert_eq!(w.get(0, 109, -2), Block::GoldBlock);
}
