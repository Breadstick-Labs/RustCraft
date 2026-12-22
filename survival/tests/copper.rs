//! Exercise the complete inventory → world → furnace → grid route with real stacks.
use rustcraft_survival::{
    CraftGrid, Furnace, Stack, creative, item,
    life::{Aim, Body, Explorer, Life},
    placement,
};
use rustcraft_voxel::{Block, World};

fn stack(id: u16, meta: u64) -> Stack {
    Stack {
        meta,
        ..Stack::one(id)
    }
}

fn grid(input: Stack, filled: bool) -> Option<Stack> {
    let mut g = CraftGrid::default();
    if filled {
        g.slots.fill(Some(input));
    } else {
        g.slots[4] = Some(input);
    }
    g.result(true)
}

#[test]
fn all_copper_identities_survive_saves_and_keep_their_own_metadata() {
    let mut world = World::new(442);
    let mut cells = Vec::new();
    for (id, n) in [(218, 3), (219, 8), (604, 1), (605, 1), (606, 1)] {
        assert!(item(id).is_some(), "missing copper definition {id}");
        for meta in 0..n {
            let s = stack(id, meta);
            assert!(s.valid());
            assert_eq!(
                creative::PALETTE
                    .iter()
                    .filter(|&&(i, m)| (i, u64::from(m)) == (id, meta))
                    .count(),
                1
            );
            let json = serde_json::to_value(s).unwrap();
            assert_eq!(json["meta"]["material"], meta);
            assert_eq!(serde_json::from_value::<Stack>(json).unwrap(), s);
            if id < 600 {
                let b = placement::block(s).unwrap();
                assert_eq!(placement::pick(b), Some(s));
                assert_eq!(Block::from_state_id(b.state_id()), Some(b));
                assert_eq!((b.launch_id(), u64::from(b.variant())), (id, meta));
                for x in [-17, -16, -1, 0, 15, 16] {
                    let z = cells.len() as i32 / 6;
                    world.set(x, 114, z, b);
                    cells.push((x, z, b));
                }
            } else {
                assert!(placement::block(s).is_none());
            }
        }
        for bad in [n, 16, 255, u64::MAX] {
            assert!(!stack(id, bad).valid());
            assert!(placement::block(stack(id, bad)).is_none());
        }
    }
    assert_eq!(cells.len(), 66);
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("copper.rcvox");
    world.save(&file).unwrap();
    let mut loaded = World::load(&file).unwrap();
    for (x, z, b) in cells {
        assert_eq!(loaded.get(x, 114, z), b);
    }
}

#[test]
fn qualifying_pick_to_ingot_and_storage_preserves_counts() {
    for meta in [0, 1] {
        let ore = placement::block(stack(218, meta)).expect("missing copper ore");
        let mut life = Life::default();
        let mut actor = Explorer::default();
        let mut world = World::new(7);
        world.set(0, 114, -2, ore);
        actor.pack.items.belt[0] = Some(Stack::one(274));
        let aim = Aim {
            feet: [0.5, 113., 0.5],
            direction: [0., 0., -1.],
            slot: 0,
            hit: Some(([0, 114, -2], [0, 114, -1])),
            can_place: false,
        };
        for t in 1..=34 {
            let changed = life.act(&mut world, &mut actor, aim, true, None).changed;
            if changed.is_some() {
                assert_eq!(t, if meta == 0 { 23 } else { 34 });
                break;
            }
        }
        let mut raw = life.entities.iter().filter_map(|e| match e.body {
            Body::Drop(s) => Some(s),
            _ => None,
        });
        let drop = raw.next().unwrap();
        assert_eq!(raw.next(), None);
        assert_eq!((drop.id, drop.meta), (604, 0));
        assert!((2..=5).contains(&drop.count));
        let mut f = Furnace {
            input: Some(drop),
            fuel: Some(Stack::one(263)),
            ..Furnace::default()
        };
        for _ in 0..199 {
            f.tick();
        }
        assert!(f.output.is_none());
        f.tick();
        assert_eq!(
            f.input,
            Some(Stack {
                count: drop.count - 1,
                ..drop
            })
        );
        assert_eq!(f.output, Some(Stack::one(605)));
        assert_eq!(Furnace::result_for(stack(218, meta)), f.output);
        assert_eq!(grid(f.output.unwrap(), true), Some(Stack::one(219)));
    }
    for (one, packed) in [
        (604, stack(218, 2)),
        (605, Stack::one(219)),
        (606, Stack::one(605)),
    ] {
        assert_eq!(grid(Stack::one(one), true), Some(packed));
        assert_eq!(
            grid(packed, false),
            Some(Stack {
                count: 9,
                ..Stack::one(one)
            })
        );
    }
    assert_eq!(grid(stack(219, 4), false), grid(stack(219, 0), false));
    for meta in [1, 2, 3, 5, 6, 7] {
        assert!(grid(stack(219, meta), false).is_none());
    }
    assert_eq!(Furnace::result_for(Stack::one(513)), Some(Stack::one(606)));
    assert_eq!(Furnace::result_for(stack(218, 2)), None);
}

#[test]
fn axe_takes_wax_first_then_one_stage_per_use_and_stops_at_fresh() {
    use rustcraft_survival::{
        ItemSet,
        life::{Command, FieldAction},
        progress::Mode,
    };
    let mut world = World::new(864);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    for x in [-17, -16, -1, 0, 15, 16] {
        let hit = [x, 115, 0];
        let aim = Aim {
            feet: [x as f32 + 0.5, 114., 2.5],
            direction: [0., 0., -1.],
            slot: 0,
            hit: Some((hit, [x, 115, 1])),
            can_place: false,
        };
        for (id, form) in [(219, 0), (220, 0), (220, 8)] {
            let initial = placement::block(stack(id, form + 7)).unwrap();
            for axe in [271, 275, 258, 279, 286] {
                for mode in [Mode::Survival, Mode::Creative] {
                    world.set(x, 115, 0, initial);
                    actor.mode = mode;
                    actor.pack.items.belt[0] = Some(Stack::one(axe));
                    actor.item_set = ItemSet::GlowSquid;
                    let old = life.act(&mut world, &mut actor, aim, false, Some(Command::Use));
                    assert!(old.changed.is_none() && old.field_action.is_none());
                    assert_eq!(world.get(x, 115, 0), initial);
                    actor.item_set = ItemSet::Current;
                    for (i, meta) in [3, 2, 1, 0, 0].into_iter().enumerate() {
                        let result =
                            life.act(&mut world, &mut actor, aim, false, Some(Command::Use));
                        assert_eq!(result.changed, (i < 4).then_some(hit));
                        assert_eq!(
                            result.field_action,
                            match i {
                                0 => Some(FieldAction::RemoveWax),
                                4 => None,
                                _ => Some(FieldAction::Scrape),
                            }
                        );
                        assert_eq!(
                            placement::pick(world.get(x, 115, 0)),
                            Some(stack(id, form + meta))
                        );
                        assert_eq!(
                            actor.pack.items.belt[0].unwrap().damage(),
                            if mode == Mode::Creative {
                                0
                            } else {
                                (i + 1).min(4) as u16
                            }
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn copper_weathering_uses_inhabited_sections_and_resumes_across_signed_seams() {
    use rustcraft_survival::environment::{Environment, Weather};
    use rustcraft_voxel::ChunkPos;
    // Seeded examples across all three section draws, including the high draw.
    for (x, z, t) in [
        (-17, 15, 12073),
        (-16, 16, 163732),
        (-1, -16, 46244),
        (0, -17, 64530),
        (15, -1, 4502),
        (16, 0, 4397),
    ] {
        let mut w = World::new(57);
        let nearby = [x as f32 + 0.5, 114., z as f32 + 0.5];
        let pos = ChunkPos::at(x, z);
        let mut env = Environment::default();
        for (id, form) in [(219, 0), (220, 0), (220, 8)] {
            for meta in 0..8 {
                let block = placement::block(stack(id, form + meta)).unwrap();
                w.set(x, 114, z, block);
                assert_eq!(block.ticks_randomly(), meta < 3);
                env.tick(&mut w, t, &[]);
                env.tick(&mut w, t, &[[1024., 114., 1024.]]);
                assert_eq!(w.get(x, 114, z), block);
                env.weather = Weather::Rain;
                w.set(x, 115, z, Block::Stone);
                w.unload(pos);
                assert!(w.loaded(pos).is_none());
                w.column(pos);
                env.tick(&mut w, t, &[nearby, nearby]);
                let after = if meta < 3 { meta + 1 } else { meta };
                assert_eq!(
                    placement::pick(w.get(x, 114, z)),
                    Some(stack(id, form + after)),
                    "{id} {form} {x} {z} {meta}"
                );
            }
        }
    }
}

#[test]
fn surveyed_copper_matches_the_finish_in_both_wax_states() {
    use rustcraft_voxel::maps::{Atlas, ink};
    let mut world = World::new(113);
    let mut atlas = Atlas::default();
    let mut map = 0;
    let minerals = [[112, 112, 112], [100, 100, 100], [216, 127, 51]];
    let patina = [
        [216, 127, 51],
        [135, 107, 98],
        [58, 142, 140],
        [22, 126, 134],
    ];
    let mut count = 0;
    for &b in Block::ALL {
        let m = usize::from(b.variant());
        let target = match b.launch_id() {
            218 => minerals[m],
            219 | 220 | 224 | 225 | 227..=229 => patina[m % 4],
            _ => continue,
        };
        world.set(4, 118, 4, b);
        let view = atlas.survey(&world, &mut map, [4, 4]);
        assert_eq!(ink(view[view.len() / 2]), Some(target), "{b:?}");
        count += 1;
    }
    assert_eq!(count, 211 + 1024);
    assert_eq!(Block::WetBambooWallSignW.state_id(), 5705);
    assert_eq!(Block::CopperOre.state_id(), 5836);
    assert_eq!(Block::WaxedOxidizedCopper.state_id(), 5846);
    assert_eq!(
        Block::WetChargedWaxedOxidizedLightningRodWest.state_id(),
        6044
    );
    assert_eq!(Block::CutCopper.state_id(), 6045);
    assert_eq!(Block::WaxedOxidizedChiseledCopper.state_id(), 6060);
    assert_eq!(Block::CutCopperSlab.state_id(), 6061);
    assert_eq!(
        Block::WetUpperWaxedOxidizedCutCopperStairsWest.state_id(),
        6228
    );
    assert_eq!(Block::CopperBars.state_id(), 6229);
    assert_eq!(Block::CopperGrate.state_id(), 6237);
    assert_eq!(Block::WetCopperBars.state_id(), 6245);
    assert_eq!(Block::WetWaxedOxidizedCopperGrate.state_id(), 6260);
}
