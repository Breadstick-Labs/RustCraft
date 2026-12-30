use rustcraft_survival::{
    Stack, creative,
    life::{Aim, Command, Explorer, Life},
    progress::{Goal, Mode},
};
use rustcraft_voxel::{Block, World};

fn aim() -> Aim {
    Aim {
        feet: [0.5, 91., 0.5],
        direction: [0., 0., 1.],
        slot: 0,
        hit: Some(([0, 91, 2], [0, 91, 1])),
        can_place: true,
    }
}
#[test]
fn only_creative_can_choose_unlimited_stacks_or_fly() {
    let mut world = World::new(9);
    let mut life = Life::default();
    let mut explorer = Explorer::default();
    life.act(
        &mut world,
        &mut explorer,
        aim(),
        false,
        Some(Command::Inventory),
    );
    let index = creative::PALETTE.iter().position(|v| *v == (1, 0)).unwrap() as u16;
    life.act(
        &mut world,
        &mut explorer,
        aim(),
        false,
        Some(Command::CreativeSlot(index)),
    );
    assert_eq!(explorer.pack.items.belt[0], None);
    explorer.mode = Mode::Creative;
    life.act(
        &mut world,
        &mut explorer,
        aim(),
        false,
        Some(Command::CreativeSlot(index)),
    );
    assert_eq!(explorer.pack.items.belt[0].unwrap().count, 64);
    life.act(
        &mut world,
        &mut explorer,
        aim(),
        false,
        Some(Command::Close),
    );
    world.set(0, 91, 2, Block::Stone);
    world.set(0, 91, 1, Block::Air);
    life.act(&mut world, &mut explorer, aim(), false, Some(Command::Use));
    assert_eq!(world.get(0, 91, 1), Block::Stone);
    assert_eq!(explorer.pack.items.belt[0].unwrap().count, 64);
    life.act(&mut world, &mut explorer, aim(), true, None);
    assert_eq!(world.get(0, 91, 2), Block::Air);
    assert!(life.entities.is_empty());
    life.act(
        &mut world,
        &mut explorer,
        aim(),
        false,
        Some(Command::ToggleFlight),
    );
    assert!(explorer.flying);
    explorer.vitals.health = 4;
    world.set(0, 91, 0, Block::Lava);
    life.tick_actor(&mut world, &mut explorer, aim().feet, false);
    assert_eq!(explorer.vitals.health, 20);
}

#[test]
fn invalid_creative_slots_preserve_inventory_and_cursor() {
    let mut world = World::new(9);
    let mut life = Life::default();
    let mut explorer = Explorer::default();
    explorer.mode = Mode::Creative;
    life.act(
        &mut world,
        &mut explorer,
        aim(),
        false,
        Some(Command::Inventory),
    );
    explorer.pack.items.belt[0] = Some(Stack::one(1));
    explorer.pack.cursor = Some(Stack::one(4));
    let before = explorer.pack.clone();
    for index in [u16::try_from(creative::PALETTE.len()).unwrap(), u16::MAX] {
        for command in [
            Command::CreativeSlot(index),
            Command::CreativeAssign(index, 0),
            Command::CreativePick(index, false),
            Command::CreativePick(index, true),
            Command::CatalogSlot {
                slot: rustcraft_survival::Slot::Belt(0),
                expected: before.items.belt[0],
                index: Some(index),
            },
        ] {
            life.act(&mut world, &mut explorer, aim(), false, Some(command));
            assert_eq!(explorer.pack.items, before.items);
            assert_eq!(explorer.pack.cursor, before.cursor);
        }
    }
    for slot in [before.items.belt.len(), usize::MAX] {
        life.act(
            &mut world,
            &mut explorer,
            Aim { slot, ..aim() },
            false,
            Some(Command::CreativeSlot(0)),
        );
        assert_eq!(explorer.pack.items, before.items);
        assert_eq!(explorer.pack.cursor, before.cursor);
    }
    life.act(
        &mut world,
        &mut explorer,
        aim(),
        false,
        Some(Command::CreativeSlot(0)),
    );
    assert_eq!(
        explorer.pack.items.belt[0],
        Some(Stack {
            count: 64,
            ..Stack::one(4)
        })
    );
    assert_eq!(explorer.pack.cursor, before.cursor);
}

#[test]
fn creative_palette_keeps_material_ids_and_variant_order() {
    assert!(creative::stack(creative::PALETTE.len()).is_none());
    let chests = [(239, 0), (240, 0)]
        .into_iter()
        .chain((0..8).map(|age| (241, age)))
        .chain([(95, 0)])
        .chain((621..=643).map(|id| (id, 0)));
    assert!(creative::PALETTE[1258..1292].iter().copied().eq(chests));
    for index in 1258..1292 {
        let stack = creative::stack(index).unwrap();
        assert!(stack.valid());
    }
    assert_eq!(
        &creative::PALETTE[1253..1258],
        &[(236, 0), (237, 0), (383, 127), (238, 0), (620, 0)]
    );
    for i in 1253..1258 {
        let stack = creative::stack(i).unwrap();
        assert!(stack.valid() && stack.apiary_item());
    }
    for (slot, &(id, meta)) in creative::PALETTE[1134..1164].iter().enumerate() {
        assert_eq!((id, meta), (215 + slot as u16 / 10, slot as u16 % 10));
        let index = 1134 + slot;
        let stack = creative::stack(index).unwrap();
        assert!(stack.valid() && stack.is_coral());
    }
    assert_eq!(creative::PALETTE[1164], (218, 0));
    assert_eq!(creative::PALETTE[1177], (606, 0));
    assert_eq!(creative::PALETTE[1178], (221, 0));
    assert_eq!(creative::PALETTE[1185], (221, 7));
    assert_eq!(creative::PALETTE[1186], (222, 0));
    assert_eq!(creative::PALETTE[1187], (223, 0));
    assert_eq!(creative::PALETTE[1188], (603, 0));
    for meta in 0..16 {
        assert_eq!(creative::PALETTE[1189 + meta], (220, meta as u16));
    }
    for meta in 0..8 {
        assert_eq!(creative::PALETTE[1205 + meta], (224, meta as u16));
        assert_eq!(creative::PALETTE[1213 + meta], (225, meta as u16));
        assert_eq!(creative::PALETTE[1221 + meta], (226, meta as u16));
        assert_eq!(creative::PALETTE[1229 + meta], (227, meta as u16));
        assert_eq!(creative::PALETTE[1237 + meta], (228, meta as u16));
        assert_eq!(creative::PALETTE[1245 + meta], (229, meta as u16));
    }
    for i in 1164..1253 {
        let stack = creative::stack(i).unwrap();
        assert!(stack.valid() && stack.copper_item());
    }
    for id in [210, 211, 408] {
        let index = creative::PALETTE
            .iter()
            .position(|v| *v == (id, 0))
            .unwrap();
        let stack = creative::stack(index).unwrap();
        assert!(stack.valid() && stack.is_hopper_item());
    }
    assert_eq!(&creative::PALETTE[1132..1134], &[(602, 0), (383, 125)]);
    for index in 1132..1134 {
        let stack = creative::stack(index).unwrap();
        assert!(stack.valid() && stack.glow_squid_item());
    }
    assert_eq!(creative::PALETTE[790], (580, 0));
    assert_eq!(creative::PALETTE[996], (181, 0));
    for index in 790..997 {
        let stack = creative::stack(index).unwrap();
        assert!(stack.valid(), "slot {index}: {stack:?}");
    }
    assert_eq!(creative::PALETTE[997], (203, 0));
    assert_eq!(creative::PALETTE[1053], (96, 12));
    for index in 997..1054 {
        let stack = creative::stack(index).unwrap();
        assert!(
            stack.is_joinery() && stack.valid(),
            "slot {index}: {stack:?}"
        );
    }
    assert_eq!(creative::PALETTE[1054], (206, 0));
    assert_eq!(creative::PALETTE[1080], (208, 0));
    for index in 1054..1081 {
        let stack = creative::stack(index).unwrap();
        assert!(
            stack.is_switch_addition() && stack.valid(),
            "slot {index}: {stack:?}"
        );
    }
    for index in 1081..1101 {
        let stack = creative::stack(index).unwrap();
        assert_eq!((stack.id, stack.meta), (182 + (index - 1081) as u16, 0));
        assert!(
            stack.is_garden() && stack.valid(),
            "slot {index}: {stack:?}"
        );
    }
    assert_eq!(creative::PALETTE[1103], (408, 0));
    assert_eq!(creative::key(180), Some("sign"));
    assert_eq!(creative::key(208), Some("black_dye"));
    assert_eq!(creative::key(1131), Some("ink_sac"));
    assert_eq!(creative::PALETTE[1104], (452, 0));
    assert_eq!(creative::PALETTE[1105], (214, 0));
    assert_eq!(creative::PALETTE[1106], (323, 1));
    assert_eq!(creative::PALETTE[1118], (600, 0));
    assert_eq!(creative::PALETTE[1130], (600, 12));
    assert_eq!(creative::PALETTE[1131], (601, 0));
    for index in 1104..1132 {
        let stack = creative::stack(index).unwrap();
        assert!(
            stack.is_inscription_addition() && stack.valid(),
            "slot {index}: {stack:?}"
        );
    }
    assert_eq!(creative::PALETTE[679], (141, 11));
    assert_eq!(creative::PALETTE[680], (161, 0));
    assert_eq!(creative::PALETTE[789], (560, 0));
    for index in 680..790 {
        let stack = creative::stack(index).unwrap();
        assert!(
            stack.is_quarry() && stack.valid(),
            "slot {index}: {stack:?}"
        );
    }
    assert_eq!(creative::PALETTE[540], (383, 121));
    assert_eq!(creative::PALETTE[576], (521, 3));
    for i in 0..9 {
        assert_eq!(creative::PALETTE[531 + i], (150, i as u16));
    }
    assert_eq!(creative::PALETTE[530], (149, 0));
    assert_eq!(creative::PALETTE[522], (148, 15));
    assert_eq!(creative::PALETTE[523], (383, 100));
    assert_eq!(creative::PALETTE[529], (514, 0));
    assert_eq!(creative::PALETTE[444], (383, 27));
    assert_eq!(creative::PALETTE[445], (140, 0));
}

#[test]
fn plank_search_keeps_palette_slots_and_saved_state_ids() {
    for (index, meta, species, state) in [
        (41, 0, "Oak", 12),
        (270, 1, "Spruce", 315),
        (271, 2, "Birch", 316),
    ] {
        let name = format!("{species} Planks");
        let stack = Stack {
            id: 5,
            meta,
            count: 64,
        };
        let mut results = creative::search(&name);
        assert_eq!(results.next(), Some((index, stack, name.clone())));
        let more: Vec<_> = results.map(|(_, _, title)| title).collect();
        if meta == 0 {
            assert_eq!(more, ["Dark Oak Planks", "Pale Oak Planks"]);
        } else {
            assert!(more.is_empty());
        }
        assert_eq!(
            Block::from_item(stack.id, stack.meta),
            Block::from_state_id(state)
        );
    }
}

#[test]
fn obtaining_a_recipe_credits_only_the_actual_collector() {
    let mut world = World::new(123);
    let mut life = Life::default();
    let mut a = Explorer::default();
    life.act(&mut world, &mut a, aim(), false, Some(Command::Inventory));
    assert!(a.journal.has(Goal::Pack));
    a.journal.picked_up(17);
    for n in [0, 1, 3, 4] {
        a.pack.grid.slots[n] = Some(Stack::one(5));
    }
    life.act(
        &mut world,
        &mut a,
        aim(),
        false,
        Some(Command::Click(rustcraft_survival::Slot::CraftResult, false)),
    );
    assert!(a.journal.has(Goal::Bench));
    assert_eq!(a.journal.made.get(&58), Some(&1));
    life.act(
        &mut world,
        &mut a,
        aim(),
        false,
        Some(Command::Click(rustcraft_survival::Slot::CraftResult, false)),
    );
    assert_eq!(a.journal.made.get(&58), Some(&1));
}

#[test]
fn converting_existing_logs_earns_nothing_but_making_leather_is_a_new_receipt() {
    use rustcraft_survival::Slot;
    let mut w = World::new(123);
    let mut life = Life::default();
    for mode in [Mode::Survival, Mode::Hardcore] {
        // Four logs make three wood blocks. Four rabbit hides make one leather.
        for (id, result, count, variants) in [(17, 152, 3, 12), (151, 153, 3, 12), (415, 334, 1, 1)]
        {
            for meta in 0..variants {
                let mut a = Explorer::default();
                a.mode = mode;
                life.act(&mut w, &mut a, aim(), false, Some(Command::Inventory));
                for i in [0, 1, 3, 4] {
                    a.pack.grid.slots[i] = Some(Stack {
                        meta,
                        ..Stack::one(id)
                    });
                }
                let output = Stack {
                    id: result,
                    meta,
                    count,
                };
                for cmd in [Command::TakeOutput(Slot::CraftResult), Command::Close] {
                    life.act(&mut w, &mut a, aim(), false, Some(cmd));
                    assert_eq!(
                        a.pack.cursor,
                        matches!(cmd, Command::TakeOutput(_)).then_some(output)
                    );
                    assert_eq!(a.journal.made[&result], u32::from(count));
                    assert!(!a.journal.has(Goal::Wood), "{mode:?} {id}:{meta}");
                    assert_eq!(a.journal.has(Goal::Leather), id == 415);
                }
                assert!(a.pack.items.belt.contains(&Some(output)));
            }
        }
    }
}

#[test]
fn hardcore_does_not_accept_a_respawn_request() {
    let mut w = World::new(0);
    let mut l = Life::default();
    let mut a = Explorer::default();
    a.mode = Mode::Hardcore;
    a.vitals.health = 0;
    let result = l.act(&mut w, &mut a, aim(), false, Some(Command::Respawn));
    assert!(result.teleport.is_none() && result.travel.is_none());
    assert_eq!(a.vitals.health, 0);
    a.mode = Mode::Survival;
    assert!(
        l.act(&mut w, &mut a, aim(), false, Some(Command::Respawn))
            .teleport
            .is_some()
    );
}

#[test]
fn location_checks_restart_on_respawn_but_keep_the_clock_through_a_save_and_portal() {
    use rustcraft_survival::travel::Dimension;
    use rustcraft_voxel::Generator;

    let mut world = World::new(9);
    let mut nether = World::with_generator(9, Generator::CURRENT.nether());
    let feet = [0.5, 116., 0.5];
    world.set(0, 115, 0, Block::PowderSnow);
    for offset in 0..20 {
        let mut life = Life::default();
        let mut a = Explorer::default();
        a.journal.ticks = 100 + offset;
        a.vitals.health = 0;
        life.act(&mut world, &mut a, aim(), false, Some(Command::Respawn));
        assert!(a.vitals.health > 0);
        a.gear.armor[3] = Some(Stack::one(301));
        for _ in 0..19 {
            life.tick_actor(&mut world, &mut a, feet, false);
        }
        assert_eq!(a.journal.count(Goal::OverworldTour), 0, "offset {offset}");
        assert!(!a.journal.has(Goal::PowderWalk));
        let mut a: Explorer = serde_json::from_slice(&serde_json::to_vec(&a).unwrap()).unwrap();
        life.tick_actor(&mut world, &mut a, feet, false);
        assert_eq!(a.journal.count(Goal::OverworldTour), 1);
        assert!(a.journal.has(Goal::PowderWalk));
        assert_eq!(a.journal.ticks, 120 + offset);

        for _ in 0..19 {
            life.tick_actor(&mut world, &mut a, feet, false);
        }
        a.journey.teleported(Dimension::Nether);
        life.tick_actor(&mut nether, &mut a, [0.5, 75., 0.5], false);
        assert_eq!(a.journal.count(Goal::NetherTour), 1);
        assert_eq!(a.journal.ticks, 140 + offset);
    }
}
