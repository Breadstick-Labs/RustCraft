//! An underwater use visits connected sources around the clicked face.
//! Source selection never rewrites existing growth, lava or a flowing level.
use super::{ADJ, Block, Cell, Environment, HEIGHT, SIDES, World, add, get, plants};
use crate::placement;

const FLOOR: Cell = [0, -1, 0];
// Five by five central patch. The underwater tag also allows a sparse
// fringe within five blocks horizontally and two blocks vertically.
const CORE: i32 = 2;
const REACH: i32 = 5;
const HEIGHT_REACH: i32 = 2;
const EDGE: usize = (2 * REACH + 1) as usize;
const LEVELS: usize = (2 * HEIGHT_REACH + 1) as usize;

fn soil(b: Block) -> bool {
    matches!(
        b,
        Block::Dirt
            | Block::CoarseDirt
            | Block::Sand
            | Block::RedSand
            | Block::Gravel
            | Block::Clay
    )
}
fn terrain(w: &World, p: Cell) -> bool {
    w.warm_ocean(p[0], p[2])
}
fn supports(w: &mut World, p: Cell, d: Cell) -> bool {
    let anchor = add(p, d);
    if d == FLOOR {
        soil(get(w, anchor))
    } else {
        d[1] == 0 && placement::supports(w, anchor, Block::TubeCoralFan, d)
    }
}

fn growth(w: &mut World, p: Cell, preferred: Option<Cell>, bits: u64) -> Option<Block> {
    let anchor = if let Some(d) = preferred {
        d
    } else if supports(w, p, FLOOR) {
        FLOOR
    } else {
        let turn = (bits >> 8) as usize % 4;
        (0..4)
            .map(|i| SIDES[(i + turn) % 4])
            .find(|&d| supports(w, p, d))?
    };
    let variant = (bits >> 16) % 5;
    let block = if anchor == FLOOR && (bits >> 12) & 1 == 0 {
        Block::from_item(215, variant)?
    } else {
        Block::from_item(217, variant)?.attached(anchor)?
    };
    Some(block.with_waterlogged(true))
}

impl Environment {
    /// A dispenser has no clicked face. Once it reaches suitable water
    /// the meal is spent even when there is no exposed support in reach.
    pub(crate) fn feed_water(
        &mut self,
        w: &mut World,
        t: u64,
        source: Cell,
        hit: Option<Cell>,
    ) -> bool {
        if !w.generator().is_overworld()
            || !(0..HEIGHT as i32).contains(&source[1])
            || ![source[0], source[2]]
                .into_iter()
                .all(|v| v.checked_add(REACH + 2).is_some() && v.checked_sub(REACH + 2).is_some())
        {
            return false;
        }
        let b = get(w, source);
        if !(b == Block::Water || (hit.is_none() && b == Block::FallingWater))
            || !terrain(w, source)
        {
            return false;
        }
        let preferred = if let Some(at) = hit {
            let Some(d) = ADJ.into_iter().find(|&d| add(source, d) == at) else {
                return false;
            };
            if !supports(w, source, d) {
                return false;
            }
            Some(d)
        } else {
            None
        };
        let mut seen = [[[false; EDGE]; EDGE]; LEVELS];
        let mut water = vec![[0; 3]];
        seen[HEIGHT_REACH as usize][REACH as usize][REACH as usize] = true;
        let mut i = 0;
        while i < water.len() {
            let offset = water[i];
            i += 1;
            let p = add(source, offset);
            for d in ADJ {
                let next @ [x, y, z] = add(offset, d);
                if x.abs() + z.abs() > REACH || y.abs() > HEIGHT_REACH {
                    continue;
                }
                let visited = &mut seen[(y + HEIGHT_REACH) as usize][(x + REACH) as usize]
                    [(z + REACH) as usize];
                if !*visited {
                    *visited = true;
                    if get(w, add(source, next)) == Block::Water {
                        water.push(next);
                    }
                }
            }
            let bits = plants::roll(w.seed() ^ 0x5eac, t, p);
            let center = offset == [0; 3];
            let inner = offset[0].abs().max(offset[2].abs()) <= CORE;
            let interval = if inner { 5 } else { 25 };
            if bits.is_multiple_of(interval)
                && (!center || b == Block::Water)
                && terrain(w, p)
                && let Some(block) = growth(w, p, if center { preferred } else { None }, bits)
            {
                self.set(w, t, p, block);
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ItemSet, Stack,
        life::{Aim, Command, Explorer, Life},
        progress::Mode,
    };
    use rustcraft_voxel::{Generator, climate::Biome};

    const SOURCE: Cell = [152, 109, 8];
    const BELOW: Cell = [152, 108, 8];
    fn put(w: &mut World, [x, y, z]: Cell, b: Block) {
        w.set(x, y, z, b);
    }
    fn meal() -> Stack {
        Stack {
            id: 351,
            meta: 15,
            count: 2,
        }
    }

    #[test]
    fn reef_meal_requires_suitable_ground_a_source_and_a_warm_ocean() {
        let mut w = World::new(79);
        let mut env = Environment::default();
        assert_eq!(w.surface(152, 8).biome, Biome::WarmOcean);
        let mut seen = std::collections::BTreeSet::new();
        for substrate in [
            Block::Dirt,
            Block::CoarseDirt,
            Block::Sand,
            Block::RedSand,
            Block::Gravel,
            Block::Clay,
        ] {
            put(&mut w, BELOW, substrate);
            for block in [
                Block::Air,
                Block::Lava,
                Block::FallingWater,
                Block::FlowingWater,
                Block::WetSlab,
            ] {
                put(&mut w, SOURCE, block);
                assert!(!env.feed_water(&mut w, 0, SOURCE, Some(BELOW)));
                assert_eq!(get(&mut w, SOURCE), block);
            }
            for t in 0..512 {
                put(&mut w, SOURCE, Block::Water);
                assert!(env.feed_water(&mut w, t, SOURCE, Some(BELOW)));
                let b = get(&mut w, SOURCE);
                assert_eq!(get(&mut w, BELOW), substrate);
                if b != Block::Water {
                    assert!(b.is_waterlogged() && b.variant() < 5);
                    assert_eq!(b.support(), Some(FLOOR));
                    assert!(!env.feed_water(&mut w, t + 1, SOURCE, Some(BELOW)));
                    seen.insert(b.state_id());
                }
            }
        }
        assert_eq!(seen.len(), 10);
        for b in [
            Block::Stone,
            Block::Air,
            Block::Fence,
            Block::TubeCoralBlock,
            Block::SoulSand,
        ] {
            put(&mut w, BELOW, b);
            put(&mut w, SOURCE, Block::Water);
            assert!(!env.feed_water(&mut w, 8, SOURCE, Some(BELOW)));
        }
        for d in SIDES {
            let wall = add(SOURCE, d);
            put(&mut w, wall, Block::Stone);
            for t in 0..512 {
                put(&mut w, SOURCE, Block::Water);
                assert!(env.feed_water(&mut w, t, SOURCE, Some(wall)));
                let b = get(&mut w, SOURCE);
                if b != Block::Water {
                    assert!(b.is_waterlogged() && b.variant() < 5);
                    assert_eq!(b.support(), Some(d));
                    seen.insert(b.state_id());
                }
            }
            put(&mut w, wall, Block::Air);
        }
        assert_eq!(seen.len(), 30);
        for (g, p) in [
            (Generator::LushCaves, [-16, 109, 0]),
            (Generator::Reefs, [-16, 109, 0]),
            (Generator::Nether, SOURCE),
            (Generator::End, SOURCE),
        ] {
            let mut w = World::with_generator(79, g);
            put(&mut w, p, Block::Water);
            put(&mut w, add(p, FLOOR), Block::Sand);
            for hit in [None, Some(add(p, FLOOR))] {
                assert!(!env.feed_water(&mut w, 0, p, hit));
            }
        }
    }

    #[test]
    fn reef_meal_keeps_isolated_sources_dry_neighbors_and_distant_water_untouched() {
        let mut w = World::new(79);
        let mut env = Environment::default();
        for x in -6..=6 {
            put(&mut w, add(BELOW, [x, 0, 0]), Block::Sand);
        }
        let mut far = false;
        for t in 0..256 {
            for x in -6..=6 {
                put(
                    &mut w,
                    add(SOURCE, [x, 0, 0]),
                    if x == -1 {
                        Block::FlowingWater
                    } else {
                        Block::Water
                    },
                );
            }
            assert!(env.feed_water(&mut w, t, SOURCE, Some(BELOW)));
            for x in [-6, -2, 6] {
                assert_eq!(get(&mut w, add(SOURCE, [x, 0, 0])), Block::Water);
            }
            assert_eq!(get(&mut w, add(SOURCE, [-1, 0, 0])), Block::FlowingWater);
            far |= get(&mut w, add(SOURCE, [5, 0, 0])).is_waterlogged();
        }
        assert!(far);
    }

    #[test]
    fn reef_meal_can_plant_a_loaded_old_ocean_without_regenerating_even_an_unvisited_bed() {
        for home in [Generator::LushCaves, Generator::LushCavesWilderness] {
            for (seed, x, z) in [(79, 170, 15), (17, -445, -312)] {
                let mut old = World::with_generator(seed, home);
                let marker = [x + 96, 109, z];
                put(&mut old, marker, Block::Glass);
                let mut bytes = Vec::new();
                old.snapshot().write_to(&mut bytes).unwrap();
                let mut w = World::from_bytes(&bytes).unwrap();
                assert_eq!(w.generator(), home);
                let original = w.surface(x, z);
                assert_eq!(original.biome, Biome::Ocean);
                assert!(w.warm_ocean(x, z));
                assert_eq!(w.loaded_count(), 0);
                let bottom = [x, original.height, z];
                let p = add(bottom, [0, 1, 0]);
                assert_eq!(get(&mut w, bottom), Block::Sand);
                assert_eq!(get(&mut w, p), Block::Water);
                let mut life = Life::default();
                let mut a = Explorer::default();
                // The launch recipe remains usable in the personal grid.
                for i in 1..=21 {
                    a.pack.grid.slots[0] = Some(Stack::one(352));
                    let result = a.pack.grid.collect(false, &mut a.pack.items);
                    assert_eq!(result, Some(Stack { count: 3, ..meal() }));
                    assert_eq!(
                        a.pack.items.belt[0],
                        Some(Stack {
                            count: i * 3,
                            ..meal()
                        })
                    );
                }
                let aim = Aim {
                    feet: [x as f32 + 0.5, p[1] as f32, z as f32 + 0.5],
                    direction: [0., -1., 0.],
                    slot: 0,
                    hit: Some((bottom, p)),
                    can_place: true,
                };
                for t in 1..=63 {
                    life.time = t;
                    let out = life.act(&mut w, &mut a, aim, false, Some(Command::Use));
                    assert_eq!(out.changed, Some(bottom));
                    assert_eq!(a.pack.items.belt[0].map_or(0, |s| s.count), 63 - t as u8);
                    if get(&mut w, p) != Block::Water {
                        break;
                    }
                }
                let growth = get(&mut w, p);
                assert!(
                    matches!(growth.launch_id(), 215 | 217)
                        && growth.variant() < 5
                        && growth.is_waterlogged()
                );
                assert_eq!(get(&mut w, bottom), Block::Sand);
                assert_eq!(get(&mut w, marker), Block::Glass);
                let mut saved = Vec::new();
                w.snapshot().write_to(&mut saved).unwrap();
                let mut again = World::from_bytes(&saved).unwrap();
                assert_eq!(again.generator(), home);
                assert_eq!(again.surface(x, z).biome, Biome::Ocean);
                assert_eq!(get(&mut again, p), growth);
                assert_eq!(get(&mut again, bottom), Block::Sand);
                assert_eq!(get(&mut again, marker), Block::Glass);
                let mut unchanged = World::from_bytes(&bytes).unwrap();
                assert_eq!(get(&mut unchanged, p), Block::Water);
            }
        }
    }

    #[test]
    fn reef_grow_action_charges_survival_once_and_respects_the_negotiated_tier() {
        for (mode, items, remaining) in [
            (Mode::Survival, ItemSet::Current, 1),
            (Mode::Creative, ItemSet::Current, 2),
            (Mode::Survival, ItemSet::GlowSquid, 2),
        ] {
            let mut life = Life::default();
            let mut a = Explorer::default();
            a.item_set = items;
            a.mode = mode;
            a.pack.items.belt[0] = Some(meal());
            let mut w = World::new(79);
            put(&mut w, BELOW, Block::Sand);
            put(&mut w, SOURCE, Block::Water);
            let aim = Aim {
                feet: [152.5, 109., 8.5],
                direction: [0., -1., 0.],
                slot: 0,
                hit: Some((BELOW, SOURCE)),
                can_place: true,
            };
            let out = life.act(&mut w, &mut a, aim, false, Some(Command::Use));
            assert_eq!(out.changed.is_some(), items.supports_corals());
            assert_eq!(a.pack.items.belt[0].unwrap().count, remaining);
            assert_eq!(get(&mut w, BELOW), Block::Sand);
        }
    }

    fn dispense(w: &mut World, source: Cell, time: u64) -> bool {
        let mut life = Life::default();
        life.time = time;
        life.rules.spawn_monsters = false;
        life.rules.spawn_animals = false;
        let device = add(source, [0, 0, 1]);
        let switch = add(device, [0, 1, 0]);
        for (p, b) in [(device, Block::Dispenser), (switch, Block::Lever)] {
            put(w, p, b);
            life.machines.edit(w, p, [0., 0., -1.], FLOOR);
        }
        assert!(life.machines.load_dispenser(w, device, 351, 15, 64));
        assert!(life.machines.interact(w, switch, time));
        let feet = [
            source[0] as f32 + 0.5,
            source[1] as f32,
            source[2] as f32 + 4.5,
        ];
        for _ in 0..5 {
            life.tick(w, &[feet]);
        }
        let held = life.machines.stored_stacks().collect::<Vec<_>>();
        assert!(held.is_empty() || held == [(351, 15, 1)]);
        held.is_empty()
    }

    #[test]
    fn reef_underwater_dispenser_and_player_agree_in_cold_seas_and_other_dimensions() {
        for (home, p) in [
            (Generator::LushCaves, [-16, 109, 0]),
            (Generator::Reefs, [-16, 109, 0]),
            (Generator::Nether, SOURCE),
            (Generator::NetherGroves, SOURCE),
            (Generator::NetherQuarry, SOURCE),
            (Generator::End, SOURCE),
        ] {
            let mut w = World::with_generator(79, home);
            let h = add(p, FLOOR);
            put(&mut w, h, Block::Sand);
            put(&mut w, p, Block::Water);
            let mut life = Life::default();
            let mut actor = Explorer::default();
            actor.pack.items.belt[0] = Some(meal());
            let aim = Aim {
                feet: [p[0] as f32 + 0.5, p[1] as f32, p[2] as f32 + 0.5],
                direction: [0., -1., 0.],
                slot: 0,
                hit: Some((h, p)),
                can_place: true,
            };
            let action = life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
            assert_eq!(action.changed, None, "{home:?}");
            assert_eq!(actor.pack.items.belt[0], Some(meal()));
            assert!(!dispense(&mut w, p, 0), "{home:?}");
            assert_eq!(get(&mut w, p), Block::Water);
        }
    }

    #[test]
    fn reef_underwater_dispenser_places_live_growth_with_both_terrain_rules() {
        let mut previous = None;
        for home in [
            Generator::LushCaves,
            Generator::LushCavesWilderness,
            Generator::Reefs,
            Generator::ReefsWilderness,
        ] {
            let mut w = World::with_generator(79, home);
            put(&mut w, BELOW, Block::Sand);
            put(&mut w, SOURCE, Block::Water);
            for attempt in 0..32 {
                assert!(dispense(&mut w, SOURCE, attempt * 7));
                if get(&mut w, SOURCE) != Block::Water {
                    break;
                }
            }
            let b = get(&mut w, SOURCE);
            assert!(
                matches!(b.launch_id(), 215 | 217) && b.is_waterlogged() && b.variant() < 5,
                "{home:?} {b:?}"
            );
            assert_eq!(get(&mut w, BELOW), Block::Sand);
            assert_eq!(*previous.get_or_insert(b), b);
        }
    }

    #[test]
    fn reef_dispenser_consumes_a_valid_attempt_without_a_substrate_and_refunds_invalid_sites() {
        for home in [
            Generator::Reefs,
            Generator::ReefsWilderness,
            Generator::LushCaves,
            Generator::LushCavesWilderness,
        ] {
            for (target, spent) in [
                (Block::Water, true),
                (Block::FallingWater, true),
                (Block::FlowingWater, false),
                (Block::Air, false),
                (Block::Stone, false),
            ] {
                let mut w = World::with_generator(79, home);
                put(&mut w, SOURCE, target);
                assert_eq!(dispense(&mut w, SOURCE, 0), spent, "{target:?}");
                assert_eq!(get(&mut w, SOURCE), target);
            }
        }
    }
}
