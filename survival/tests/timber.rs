use rustcraft_survival::{
    CraftGrid, Furnace, Stack, creative, labels,
    life::{Aim, Command, Explorer, Life},
    placement,
    progress::Mode,
};
use rustcraft_voxel::{Block, World};

fn material(id: u16, meta: u64) -> Stack {
    Stack { id, meta, count: 1 }
}

const WOODS: [&str; 12] = [
    "Oak", "Spruce", "Birch", "Jungle", "Acacia", "Dark Oak", "Mangrove", "Cherry", "Pale Oak",
    "Poplar", "Crimson", "Warped",
];

#[test]
fn end_grain_follows_the_clicked_face_and_picking_preserves_species() {
    for id in [17, 151, 152, 153] {
        for m in 0..12 {
            let held = material(id, m);
            let base = placement::block(held).expect("registered timber");
            let mut forms = Vec::new();
            for side in [[1, 0, 0], [0, 1, 0], [0, 0, 1]] {
                let state = base.attached(side).unwrap();
                assert_eq!(state, base.attached(side.map(|x| -x)).unwrap());
                assert_eq!(placement::pick(state), Some(held));
                assert_eq!(Block::from_state_id(state.state_id()), Some(state));
                assert_eq!(state.facing([-1., 0., 1.]), state);
                assert!(!forms.contains(&state), "{held:?} ignored face {side:?}");
                forms.push(state);
            }
            assert_eq!(forms[1], base);
        }
    }
}

#[test]
fn the_bench_and_player_grid_keep_the_wood_and_remove_only_one_log() {
    for (n, wood) in WOODS.iter().enumerate() {
        let m = n as u64;
        for id in [17, 151, 152, 153] {
            let input = material(id, m);
            let label = labels::name(Some(input));
            assert!(label.contains(wood), "{label} isn't {wood}");
            assert_eq!(
                creative::search(&label)
                    .filter(|(_, s, _)| (s.id, s.meta) == (id, m))
                    .count(),
                1
            );
            for table in [false, true] {
                let mut grid = CraftGrid::default();
                let pos = if table { 8 } else { 4 };
                grid.slots[pos] = Some(Stack { count: 2, ..input });
                let planks = Stack {
                    count: 4,
                    ..material(5, m)
                };
                assert_eq!(grid.result(table), Some(planks), "{label}");
                assert_eq!(grid.collect(table, &mut Default::default()), Some(planks));
                assert_eq!(grid.slots[pos], Some(input));
                if id < 152 {
                    for slot in [0, 1, 3, 4] {
                        grid.slots[slot] = Some(input);
                    }
                    if table {
                        grid.slots[8] = None;
                    }
                    let bark = Stack {
                        count: 3,
                        ..material(if id == 17 { 152 } else { 153 }, m)
                    };
                    assert_eq!(grid.result(table), Some(bark), "{label}");
                    grid.slots[0] = Some(material(id, (m + 1) % 12));
                    assert_eq!(grid.result(table), None);
                }
            }
        }
    }
}

#[test]
fn stems_and_hyphae_are_neither_furnace_fuel_nor_charcoal() {
    for id in [5, 17, 151, 152, 153] {
        for m in 0..12 {
            let stack = material(id, m);
            let burns = m < 10;
            assert_eq!(stack.fuel_ticks(), if burns { 300 } else { 0 }, "{stack:?}");
            assert_eq!(
                Furnace::result_for(stack),
                (burns && id != 5).then_some(material(263, 1)),
                "{stack:?}"
            );
        }
        for m in [16, u64::MAX] {
            let bad = material(id, m);
            assert!(!bad.valid());
            assert_eq!(Furnace::result_for(bad), None);
            assert_eq!(bad.fuel_ticks(), 0);
            assert!(placement::block(bad).is_none());
        }
    }
}

#[test]
fn stripping_changes_only_bark_once_preserving_grain_and_axe() {
    let mut world = World::new(468);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    let hit = [0, 110, 0];
    let aim = Aim {
        feet: [0.5, 110., 2.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some((hit, [0, 110, 1])),
        can_place: false,
    };
    for (before, after) in [(17, 151), (152, 153)] {
        for m in 0..12 {
            for side in [[1, 0, 0], [0, 1, 0], [0, 0, 1]] {
                let state = |id| {
                    placement::block(material(id, m))
                        .unwrap()
                        .attached(side)
                        .unwrap()
                };
                for axe in [271, 275, 258, 279, 286] {
                    for mode in [Mode::Survival, Mode::Creative] {
                        world.set(0, 110, 0, state(before));
                        actor.mode = mode;
                        actor.pack.items.belt[0] = Some(Stack::one(axe));
                        let change =
                            life.act(&mut world, &mut actor, aim, false, Some(Command::Use));
                        assert_eq!(change.changed, Some(hit));
                        assert_eq!(
                            change.field_action,
                            Some(rustcraft_survival::life::FieldAction::Strip)
                        );
                        assert_eq!(world.get(0, 110, 0), state(after));
                        let used = actor.pack.items.belt[0].unwrap();
                        assert_eq!(used.damage(), u16::from(mode == Mode::Survival));
                        let again =
                            life.act(&mut world, &mut actor, aim, false, Some(Command::Use));
                        assert_eq!(again.changed, None);
                        assert_eq!(again.field_action, None);
                        assert_eq!(actor.pack.items.belt[0], Some(used));
                    }
                }
            }
        }
    }
}

#[test]
fn water_works_on_top_and_sides_of_dirt_and_returns_the_bottle() {
    for meta in [0, 16384, 8193] {
        for face in [-1, 0, 1] {
            let mut w = World::new(389);
            let mut life = Life::default();
            let mut a = Explorer::default();
            let aim = Aim {
                feet: [0.5, 110., 2.5],
                direction: [0., 0., -1.],
                slot: 0,
                hit: Some(([0, 110, 0], [0, 110 + face, i32::from(face == 0)])),
                can_place: false,
            };
            w.set(0, 110, 0, Block::Dirt);
            a.pack.items.belt[0] = Some(material(373, meta));
            let out = life.act(&mut w, &mut a, aim, false, Some(Command::Use));
            if matches!(meta, 0 | 16384) && face >= 0 {
                assert_eq!(out.changed, Some([0, 110, 0]));
                assert_eq!(w.get(0, 110, 0), Block::Mud);
                assert_eq!(a.pack.items.belt[0], Some(Stack::one(374)));
            } else {
                assert_eq!(w.get(0, 110, 0), Block::Dirt);
            }
        }
    }
}

#[test]
fn roots_hold_water_and_muddy_roots_keep_the_clicked_axis() {
    let mut work = CraftGrid::default();
    for (i, id) in [154, 156].into_iter().enumerate() {
        work.slots[i] = Some(Stack::one(id));
    }
    assert_eq!(work.result(false), Some(Stack::one(155)));
    assert_eq!(Stack::one(154).fuel_ticks(), 300);
    assert_eq!(Stack::one(155).fuel_ticks(), 0);
    for (i, d) in [[1, 0, 0], [0, 1, 0], [0, 0, -1]].into_iter().enumerate() {
        let b = Block::MuddyMangroveRoots.attached(d).unwrap();
        assert_eq!(b.root_axis(), Some(i));
        assert_eq!(b.stripped(), None);
        assert_eq!(placement::pick(b), Some(Stack::one(155)));
    }
    for dry in [
        Block::MangroveRoots,
        Block::MangrovePropagule,
        Block::sprout(3, false),
    ] {
        assert!(dry.can_waterlog());
        let wet = dry.with_waterlogged(true);
        assert!(wet.is_waterlogged());
        assert_eq!(wet.water_material(), Block::Water);
        assert_eq!(wet.with_waterlogged(false), dry);
        assert_eq!(wet.variant(), dry.variant());
        assert_eq!(placement::pick(wet), placement::pick(dry));
    }
}

#[test]
fn wet_mangroves_sink_roots_through_mud_into_the_bank() {
    use rustcraft_voxel::Generator;
    let mut w = World::with_generator(451, Generator::End);
    let mut life = Life::default();
    let mut a = Explorer::default();
    let aim = Aim {
        feet: [15.5, 110., 5.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some(([15, 110, 0], [15, 110, 1])),
        can_place: false,
    };
    w.set(15, 109, 0, Block::Mud);
    w.set(15, 110, 0, Block::WetMangrovePropagule);
    w.set(16, 110, 0, Block::Water);
    w.set(16, 109, 0, Block::Mud);
    w.set(16, 108, 0, Block::Dirt);
    a.pack.items.belt[0] = Some(material(351, 15));
    let out = life.act(&mut w, &mut a, aim, false, Some(Command::Use));
    assert!(out.changed.is_some());
    assert_eq!(w.get(15, 110, 0), Block::MangroveLog);
    assert_eq!(w.get(15, 109, 0), Block::Mud);
    assert_eq!(w.get(16, 110, 0), Block::WetMangroveRoots);
    assert_eq!(w.get(16, 109, 0), Block::MuddyMangroveRoots);
    assert_eq!(w.get(16, 108, 0), Block::Dirt);
    assert!(a.pack.items.belt[0].is_none());
}

#[test]
fn nozzle_spends_one_meal_on_growth_and_keeps_it_on_a_blocked_plant() {
    use Block::*;
    let p = [0, 109, 1];
    let switch = [0, 110, 1];
    for (target, below, top, spent) in [
        (Netherrack, Stone, Air, true),
        (CrimsonNylium, Stone, Air, true),
        (WarpedNylium, Stone, Stone, false),
        (TwistingVines, Stone, Air, true),
        (WeepingVines, Air, Stone, true),
        (WarpedFungus, Stone, Air, false),
        (Stone, Stone, Air, false),
    ] {
        let mut w = World::new(14);
        let mut life = Life::default();
        life.rules.spawn_monsters = false;
        life.rules.spawn_animals = false;
        for (pos, b) in [(p, Dispenser), (switch, Lever)] {
            w.set(pos[0], pos[1], pos[2], b);
            life.machines.edit(&mut w, pos, [0., 0., -1.], [0, -1, 0]);
        }
        w.set(1, 109, 0, CrimsonNylium);
        w.set(0, 108, 0, below);
        w.set(0, 109, 0, target);
        w.set(0, 110, 0, top);
        assert!(life.machines.load_dispenser(&mut w, p, 351, 15, 64));
        assert!(life.machines.interact(&mut w, switch, 0));
        for _ in 0..5 {
            life.tick(&mut w, &[[0.5, 109., 4.5]]);
        }
        assert_eq!(
            life.machines.stored_stacks().next(),
            if spent { None } else { Some((351, 15, 1)) },
            "{target:?}"
        );
        match target {
            Netherrack => assert_eq!(w.get(0, 109, 0), CrimsonNylium),
            WeepingVines => assert_eq!(w.get(0, 108, 0).nether_vine(), -1),
            TwistingVines => assert_eq!(w.get(0, 110, 0).nether_vine(), 1),
            _ => {}
        }
    }
}

#[test]
fn new_species_are_guarded_in_text_saves_and_legacy_woods_stay_numeric() {
    use rustcraft_survival::ItemSet;
    for (_, stack, _) in creative::search("") {
        if !matches!(stack.id, 5 | 6 | 17 | 18 | 138 | 141 | 151..=158) {
            continue;
        }
        assert!(stack.valid());
        let value = serde_json::to_value(stack).unwrap();
        if stack.timber_item() {
            assert_eq!(value["meta"]["material"], stack.meta, "{stack:?}");
        } else {
            assert_eq!(value["meta"], stack.meta, "{stack:?}");
        }
        assert_eq!(serde_json::from_value::<Stack>(value).unwrap(), stack);
        assert_eq!(ItemSet::Fish.allows(stack), !stack.timber_item());
        assert!(ItemSet::Current.allows(stack));
    }
    for (id, meta) in [(17, 12), (18, 16), (6, 10), (151, 12), (157, 5), (158, 7)] {
        let text = serde_json::json!({"id":id, "meta":{"material":meta}, "count":1});
        assert!(serde_json::from_value::<Stack>(text).is_err());
    }
}
