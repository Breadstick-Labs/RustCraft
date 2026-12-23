use rustcraft_survival::{
    CraftGrid, Furnace, Inventory, ItemSet, Stack, creative, harvest, item, placement,
};
use rustcraft_voxel::{Block, World, lighting, machines::Instrument, maps::Atlas};

const COAL_BLOCK: u16 = 4096;
const COAL: u16 = 263;

fn pile(id: u16, count: u8) -> Stack {
    Stack { id, count, meta: 0 }
}

#[test]
fn compress_only_regular_coal_then_unpack_in_the_player_grid() {
    let mut grid = CraftGrid::default();
    let mut pack = Inventory::default();
    grid.slots.fill(Some(Stack::one(COAL)));
    assert_eq!(grid.result(false), None);
    let charcoal = Some(Stack {
        meta: 1,
        ..Stack::one(COAL)
    });
    for i in 0..9 {
        grid.slots[i] = charcoal;
        assert_eq!(grid.collect(true, &mut pack), None);
        assert_eq!(grid.slots[i], charcoal);
        grid.slots[i] = Some(Stack::one(COAL));
    }
    assert_eq!(grid.collect(true, &mut pack), Some(Stack::one(COAL_BLOCK)));
    assert_eq!(grid.slots, [None; 9]);
    grid.slots[4] = pack.belt[0].take();
    assert_eq!(grid.collect(false, &mut pack), Some(pile(COAL, 9)));
    assert_eq!(grid.slots, [None; 9]);
    assert_eq!(pack.belt[0], Some(pile(COAL, 9)));
}

#[test]
fn one_block_smelts_eighty_items_and_stops() {
    let fuel = Stack::one(COAL_BLOCK);
    assert_eq!(fuel.fuel_ticks(), 16000);
    assert_eq!(fuel.fuel_ticks(), 10 * Stack::one(COAL).fuel_ticks());
    let mut furnace = Furnace {
        fuel: Some(fuel),
        ..Default::default()
    };
    for batch in [64, 16] {
        furnace.input = Some(pile(4, batch));
        for _ in 0..200 * usize::from(batch) {
            furnace.tick();
        }
        assert_eq!(furnace.output.take(), Some(pile(1, batch)));
        assert_eq!(furnace.input, None);
        assert_eq!(furnace.fuel, None);
    }
    furnace.input = Some(Stack::one(4));
    furnace.tick();
    assert_eq!((furnace.burn_left, furnace.cook_ticks), (0, 0));
}

#[test]
fn block_id_dispatch_matches_every_registered_stack_and_no_unassigned_id() {
    for id in 0..=u16::MAX {
        let block_key = item(id).and_then(|d| d.block_key);
        assert_eq!(placement::is_block_id(id), block_key.is_some(), "{id}");
    }
    let stack = Stack::one(COAL_BLOCK);
    assert_eq!(Block::from_launch_id(COAL_BLOCK), Some(Block::CoalBlock));
    assert_eq!(placement::block(stack), Some(Block::CoalBlock));
    assert_eq!(placement::pick(Block::CoalBlock), Some(stack));
    assert_eq!(placement::block(Stack::one(642)), Some(Block::TripwireHook));
    assert_eq!(placement::block(Stack::one(247)), None);
    for id in [256, COAL, 2256, u16::MAX] {
        assert_eq!(placement::block(Stack::one(id)), None);
    }
}

#[test]
fn coal_block_saves_guard_stacks_and_legacy_clients_keep_the_old_palette() {
    let stack = pile(COAL_BLOCK, 64);
    let def = item(COAL_BLOCK).unwrap();
    assert_eq!(
        (def.block_key, def.item_key),
        (Some("coal_block"), Some("coal_block"))
    );
    for meta in (1..=16).chain([256, 1 << 32, u64::MAX]) {
        assert_eq!(Block::from_item(COAL_BLOCK, meta), None);
        let invalid = Stack { meta, ..stack };
        let mut grid = CraftGrid::default();
        grid.slots[0] = Some(invalid);
        assert_eq!(grid.result(false), None);
        assert!(!invalid.valid());
    }
    let mut rows = creative::search("coal_block");
    let (slot, result, label) = rows.next().unwrap();
    assert!(rows.next().is_none());
    assert_eq!(creative::key(slot as usize), Some("coal_block"));
    assert_eq!(result, stack);
    assert_eq!(label, "Block of Coal");
    let mut inventory = Inventory::default();
    for version in [ItemSet::Original, ItemSet::Copper, ItemSet::Chest] {
        assert!(!version.allows(stack));
        assert_eq!(version.palette(slot as usize), None);
        assert_eq!(inventory.insert_for(version, stack), Some(stack));
        assert!(version.allows(Stack::one(COAL)));
    }
    assert!(ItemSet::Chest.allows(Stack::one(642)));
    assert_eq!(ItemSet::Current.palette(slot as usize), Some(stack));
    assert_eq!(inventory.insert(stack), None);
    assert_eq!(inventory.belt[0], Some(stack));
    let data = serde_json::to_value(&inventory).unwrap();
    assert_eq!(data["belt"][0]["meta"]["material"], 0);
    assert_eq!(
        serde_json::from_value::<Inventory>(data).unwrap(),
        inventory
    );
    for bad in [
        Stack { meta: 1, ..stack },
        Stack {
            meta: u64::MAX,
            ..stack
        },
        Stack { count: 0, ..stack },
        Stack { count: 65, ..stack },
        Stack::one(8191),
        Stack::one(u16::MAX),
    ] {
        assert!(!bad.valid());
        assert!(!ItemSet::Current.allows(bad));
        assert_eq!(inventory.insert(bad), Some(bad));
        assert!(serde_json::from_value::<Stack>(serde_json::to_value(bad).unwrap()).is_err());
        assert_eq!(placement::block(bad), None);
        assert_eq!(bad.fuel_ticks(), 0);
    }
}

#[test]
fn craft_output_commands_obey_the_recipient_palette() {
    use rustcraft_survival::{
        Slot::CraftResult,
        life::{Aim, Command, Explorer, Life, Station},
    };
    let mut world = World::new(71);
    world.set(0, 110, 0, Block::CraftingTable);
    let aim = Aim {
        feet: [0.5, 110., 2.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some(([0, 110, 0], [0, 110, 1])),
        can_place: true,
    };
    let mut actor = Explorer::default();
    let mut life = Life::default();
    life.act(&mut world, &mut actor, aim, false, Some(Command::Use));
    assert!(matches!(actor.station, Station::Table(_)));
    let ingredients = [Some(Stack::one(COAL)); 9];
    actor.pack.grid.slots = ingredients;
    for version in [ItemSet::Original, ItemSet::Chest] {
        actor.item_set = version;
        for command in [
            Command::Click(CraftResult, false),
            Command::QuickMove(CraftResult),
            Command::SwapBelt(CraftResult, 0),
            Command::TakeOutput(CraftResult),
        ] {
            life.act(&mut world, &mut actor, aim, false, Some(command));
            assert_eq!(actor.pack.grid.slots, ingredients);
            assert_eq!(actor.pack.cursor, None);
            assert_eq!(actor.pack.items, Inventory::default());
        }
    }
    actor.item_set = ItemSet::Current;
    life.act(
        &mut world,
        &mut actor,
        aim,
        false,
        Some(Command::TakeOutput(CraftResult)),
    );
    assert_eq!(actor.pack.cursor, Some(Stack::one(COAL_BLOCK)));
    assert_eq!(actor.pack.grid.slots, [None; 9]);
}

#[test]
fn solid_black_coal_block_yields_one_block_only_to_pickaxes() {
    use rustcraft_survival::life::{Aim, Body, Explorer, Life};
    let block = Block::CoalBlock;
    assert!(block.is_solid());
    for collision in [false, true] {
        assert!(rustcraft_voxel::shape::at(block, [Block::Air; 4], collision).full());
    }
    assert_eq!((lighting::opacity(block), block.emission()), (15, 0));
    assert_eq!(Instrument::above(block), Instrument::Drum);
    let mut world = World::new(7);
    world.set(4, 114, 4, block);
    let mut atlas = Atlas::default();
    let survey = atlas.survey(&world, &mut 0, [4, 4]);
    assert_eq!(survey[survey.len() / 2], 143);
    let aim = Aim {
        feet: [4.5, 113., 6.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some(([4, 114, 4], [4, 114, 5])),
        can_place: false,
    };
    for (tool, ticks) in [
        (0, 500),
        (269, 500),
        (270, 75),
        (274, 38),
        (257, 25),
        (278, 19),
        (285, 13),
    ] {
        let expected = (tool != 0 && tool != 269).then_some(Stack::one(COAL_BLOCK));
        let preview = harvest(COAL_BLOCK, tool, false, true).unwrap();
        assert_eq!((preview.ticks, preview.drop), (ticks, expected), "{tool}");
        let mut life = Life::default();
        let mut actor = Explorer::default();
        actor.pack.items.belt[0] = (tool != 0).then(|| Stack::one(tool));
        world.set(4, 114, 4, block);
        for _ in 0..ticks {
            assert_eq!(world.get(4, 114, 4), block);
            life.act(&mut world, &mut actor, aim, true, None);
        }
        assert_eq!(world.get(4, 114, 4), Block::Air);
        let drops = life.entities.iter().filter_map(|e| match e.body {
            Body::Drop(stack) => Some(stack),
            _ => None,
        });
        assert!(drops.eq(expected));
    }
}

#[test]
fn world_and_catalog_picks_respect_the_same_palette() {
    use rustcraft_survival::{
        life::{Aim, Command, Explorer, Life},
        progress::Mode,
    };
    let mut world = World::new(71);
    world.set(0, 110, 0, Block::CoalBlock);
    let aim = Aim {
        feet: [0.5, 110., 2.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some(([0, 110, 0], [0, 110, 1])),
        can_place: false,
    };
    let slot = creative::search("coal_block").next().unwrap().0;
    let mut actor = Explorer::default();
    actor.mode = Mode::Creative;
    actor.item_set = ItemSet::Chest;
    let original = Some(Stack::one(COAL));
    actor.pack.items.belt[0] = original;
    let mut life = Life::default();
    for cmd in [
        Command::Inventory,
        Command::CreativeSlot(slot),
        Command::CreativeAssign(slot, 0),
        Command::CreativePick(slot, false),
        Command::Close,
        Command::PickBlock,
    ] {
        life.act(&mut world, &mut actor, aim, false, Some(cmd));
        assert_eq!(actor.pack.items.belt[0], original, "{cmd:?}");
        assert_eq!(actor.pack.cursor, None);
    }
    actor.item_set = ItemSet::Current;
    life.act(&mut world, &mut actor, aim, false, Some(Command::PickBlock));
    assert_eq!(actor.pack.items.belt[0], Some(Stack::one(COAL_BLOCK)));
}

#[test]
fn fuel_added_after_a_legacy_viewer_opens_a_furnace_cannot_be_swapped_out() {
    use rustcraft_survival::{
        Slot::{Belt, Fuel},
        life::{Aim, Command, Explorer, Life, Station},
    };
    let mut world = World::new(71);
    let pos = [0, 110, 0];
    world.set(0, 110, 0, Block::Furnace);
    let aim = Aim {
        feet: [0.5, 110., 2.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some((pos, [0, 110, 1])),
        can_place: false,
    };
    let mut life = Life::default();
    let mut viewer = Explorer::default();
    viewer.item_set = ItemSet::Chest;
    let mut owner = Explorer::default();
    for actor in [&mut viewer, &mut owner] {
        life.act(&mut world, actor, aim, false, Some(Command::Use));
        assert!(matches!(actor.station, Station::Furnace(_)));
    }
    let fuel = Some(pile(COAL_BLOCK, 3));
    owner.pack.items.belt[0] = fuel;
    life.act(
        &mut world,
        &mut owner,
        aim,
        false,
        Some(Command::QuickMove(Belt(0))),
    );
    assert_eq!(owner.pack.items.belt[0], None);
    assert_eq!(life.furnace_at(pos).unwrap().fuel, fuel);
    let previous = Some(Stack::one(COAL));
    viewer.pack.items.belt[0] = previous;
    for cmd in [
        Command::Click(Fuel, false),
        Command::QuickMove(Fuel),
        Command::SwapBelt(Fuel, 0),
    ] {
        life.act(&mut world, &mut viewer, aim, false, Some(cmd));
        assert_eq!(viewer.pack.cursor, None);
        assert_eq!(viewer.pack.items.belt[0], previous, "{cmd:?}");
        assert_eq!(life.furnace_at(pos).unwrap().fuel, fuel);
    }
    life.act(
        &mut world,
        &mut owner,
        aim,
        false,
        Some(Command::SwapBelt(Fuel, 0)),
    );
    assert_eq!(owner.pack.items.belt[0], fuel);
    assert_eq!(life.furnace_at(pos).unwrap().fuel, None);
}
