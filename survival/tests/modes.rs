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
    // Invalid palette indices cannot create arbitrary item IDs.
    assert!(creative::stack(creative::PALETTE.len()).is_none());
    let chests = [(239, 0), (240, 0)]
        .into_iter()
        .chain((0..8).map(|age| (241, age)))
        .chain([(95, 0)])
        .chain((621..=643).map(|id| (id, 0)));
    assert!(creative::PALETTE[1258..].iter().copied().eq(chests));
    for index in 1258..creative::PALETTE.len() {
        let stack = creative::stack(index).unwrap();
        assert!(stack.valid());
        assert_eq!(
            rustcraft_survival::ItemSet::Current.palette(index),
            Some(stack)
        );
        assert_eq!(rustcraft_survival::ItemSet::Copper.palette(index), None);
    }
    assert_eq!(
        &creative::PALETTE[1253..1258],
        &[(236, 0), (237, 0), (383, 127), (238, 0), (620, 0)]
    );
    for i in 1253..1258 {
        let stack = creative::stack(i).unwrap();
        assert!(stack.valid() && stack.apiary_item());
        assert_eq!(rustcraft_survival::ItemSet::Current.palette(i), Some(stack));
        assert_eq!(rustcraft_survival::ItemSet::Copper.palette(i), None);
    }
    for (slot, &(id, meta)) in creative::PALETTE[1134..1164].iter().enumerate() {
        assert_eq!((id, meta), (215 + slot as u16 / 10, slot as u16 % 10));
        let index = 1134 + slot;
        let stack = creative::stack(index).unwrap();
        assert!(stack.valid() && stack.is_coral());
        assert_eq!(
            rustcraft_survival::ItemSet::Current.palette(index),
            Some(stack)
        );
        assert_eq!(rustcraft_survival::ItemSet::GlowSquid.palette(index), None);
        assert_eq!(
            rustcraft_survival::ItemSet::Coral.palette(index),
            Some(stack)
        );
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
        assert_eq!(rustcraft_survival::ItemSet::Coral.palette(i), None);
    }
    for id in [210, 211, 408] {
        let index = creative::PALETTE
            .iter()
            .position(|v| *v == (id, 0))
            .unwrap();
        let stack = creative::stack(index).unwrap();
        assert!(stack.valid() && stack.is_hopper_item());
        assert_eq!(
            rustcraft_survival::ItemSet::Current.palette(index),
            Some(stack)
        );
        assert_eq!(rustcraft_survival::ItemSet::Garden.palette(index), None);
    }
    assert_eq!(&creative::PALETTE[1132..1134], &[(602, 0), (383, 125)]);
    for index in 1132..1134 {
        let stack = creative::stack(index).unwrap();
        assert!(stack.valid() && stack.glow_squid_item());
        assert!(
            rustcraft_survival::ItemSet::Inscriptions
                .palette(index)
                .is_none()
        );
    }
    assert_eq!(creative::PALETTE[790], (580, 0));
    assert_eq!(creative::PALETTE[996], (181, 0));
    for index in 790..997 {
        let stack = creative::stack(index).unwrap();
        assert!(stack.valid(), "slot {index}: {stack:?}");
        assert_eq!(
            rustcraft_survival::ItemSet::Quarry.allows(stack),
            !stack.elixir_item()
        );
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
        assert_eq!(rustcraft_survival::ItemSet::Joinery.palette(index), None);
    }
    for index in 1081..1101 {
        let stack = creative::stack(index).unwrap();
        assert_eq!((stack.id, stack.meta), (182 + (index - 1081) as u16, 0));
        assert!(
            stack.is_garden() && stack.valid(),
            "slot {index}: {stack:?}"
        );
        assert_eq!(rustcraft_survival::ItemSet::Switches.palette(index), None);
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
        assert_eq!(rustcraft_survival::ItemSet::Hoppers.palette(index), None);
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
fn plank_search_keeps_the_legacy_palette_and_saved_state_ids() {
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
