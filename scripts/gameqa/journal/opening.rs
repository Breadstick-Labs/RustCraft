//! Start with empty hands. Only the terrain and standing positions are fixtures.
use super::*;

const TABLE: i32 = 16;
const STOVE: i32 = 17;

#[test]
fn from_empty_hands_to_a_diamond_in_either_opening_order() {
    for pack_first in [false, true] {
        let mut g = Game::new(5084);
        g.inventory(&[]);
        g.actor.recover_inventory_progress();
        g.player.pitch = -1.02;
        for x in 1..=22 {
            for z in 6..=10 {
                g.world.set(x, 115, z, Block::Stone);
                for y in 116..120 {
                    g.world.set(x, y, z, Block::Air);
                }
            }
            let block = match x {
                1..=3 => Block::Log,
                4..=14 => Block::Stone,
                15 => Block::CoalOre,
                TABLE | STOVE => continue,
                18..=20 => Block::IronOre,
                _ => Block::DiamondOre,
            };
            g.world.set(x, 116, 7, block);
        }
        play(&mut g, pack_first);
    }
}

fn play(g: &mut Game, pack_first: bool) {
    use Command::*;
    use Goal::*;
    let pick = |material| [(material, &[0, 1, 2][..]), (280, &[4, 7][..])];
    if pack_first {
        tick(g, Some(Inventory), Some(Pack));
        tick(g, Some(Close), None);
    }
    for x in 1..=3 {
        mine(g, x, None, (x == 1).then_some(Wood));
    }
    g.inventory(&[stack(17, 3)]);
    tick(g, Some(Inventory), (!pack_first).then_some(Pack));
    for _ in 0..3 {
        recipe(g, &[(17, &[0])], 5, None, None);
    }
    recipe(g, &[(5, &[0, 1, 3, 4])], 58, None, Some(Bench));
    for _ in 0..2 {
        recipe(g, &[(5, &[0, 3])], 280, None, None);
    }
    tick(g, Some(Close), None);

    place(g, TABLE, 58);
    recipe(g, &pick(5), 270, Some(Pick), None);
    tick(g, Some(Close), None);
    for x in 4..=14 {
        mine(g, x, Some(270), (x == 4).then_some(Stone));
    }
    mine(g, 15, Some(270), None);

    open(g, TABLE);
    recipe(g, &pick(4), 274, None, Some(BetterPick));
    recipe(
        g,
        &[(4, &[0, 1, 2, 3, 5, 6, 7, 8])],
        61,
        Some(Furnace),
        None,
    );
    tick(g, Some(Close), None);
    for x in 18..=20 {
        mine(g, x, Some(274), None);
    }
    mine(g, 21, Some(274), None); // Stone breaks the ore but yields no diamond.
    let items = &g.actor.pack.items;
    assert!(
        !items
            .belt
            .iter()
            .chain(&items.bag)
            .flatten()
            .any(|s| s.id == 264)
    );

    place(g, STOVE, 61);
    for id in [646, 263] {
        tick(g, Some(QuickMove(belt(g, id))), None);
    }
    tick(g, Some(Close), None);
    // Closing the menu spent the first of 600 ticks.
    wait(g, 598);
    let stove = [STOVE, 116, 7];
    assert_eq!(g.life.furnace_at(stove).unwrap().output, stack(265, 2));
    assert_eq!(g.life.furnace_at(stove).unwrap().cook_ticks, 199);
    reload(g);
    // Allow targeting to reload the stove column before we open it.
    wait(g, 1);
    open(g, STOVE);
    assert_eq!(g.life.furnace_at(stove).unwrap().output, stack(265, 3));
    tick(g, Some(TakeOutput(Slot::SmeltResult)), None);
    assert_eq!(g.actor.pack.cursor, stack(265, 3));
    reload(g);
    let dest = Slot::Belt(slot(g, None) as u8);
    tick(g, Some(Click(dest, true)), Some(Iron));
    assert_eq!(g.actor.pack.cursor, stack(265, 2));
    tick(g, Some(Click(dest, false)), None);
    tick(g, Some(Close), None);

    open(g, TABLE);
    recipe(g, &pick(265), 257, None, Some(IronPick));
    tick(g, Some(Close), None);
    mine(g, 22, Some(257), Some(Diamonds));
    assert_eq!(g.actor.pack.items.belt[slot(g, Some(264))], stack(264, 1));
    reload(g);
    wait(g, 25);
}

// Every input checks the entire batch, including ticks when no award is due.
fn tick(g: &mut Game, cmd: Option<Command>, due: Option<Goal>) -> Outcome {
    let before = g.actor.journal.completed();
    let out = g.step(cmd);
    let after = g.actor.journal.completed();
    assert_eq!(after.union(before), after);
    assert_eq!(
        after.since(before).collect::<Vec<_>>(),
        due.as_slice(),
        "tick {} at {:?}, {cmd:?}",
        g.life.time,
        g.player.feet
    );
    out
}

fn wait(g: &mut Game, ticks: usize) {
    for _ in 0..ticks {
        tick(g, None, None);
    }
}

fn reload(g: &mut Game) {
    let before = g.actor.journal.completed();
    g.reload();
    g.actor.recover_inventory_progress();
    assert_eq!(g.actor.journal.completed(), before);
}

fn slot(g: &Game, item: Option<u16>) -> usize {
    g.actor
        .pack
        .items
        .belt
        .iter()
        .position(|s| s.map(|s| s.id) == item)
        .unwrap_or_else(|| panic!("missing {item:?} in {:?}", g.actor.pack.items))
}

fn belt(g: &Game, item: u16) -> Slot {
    Slot::Belt(slot(g, Some(item)) as u8)
}

fn mine(g: &mut Game, x: i32, tool: Option<u16>, due: Option<Goal>) {
    g.player.feet = [x as f32 + 0.5, 116., 8.5];
    g.player.slot = slot(g, tool);
    let broken = (0..500).find_map(|_| tick(g, Some(Command::Attack), None).changed);
    assert_eq!(broken, Some([x, 116, 7]));
    g.player.feet[2] = 7.5;
    wait(g, 9);
    if due.is_some() {
        reload(g);
    }
    tick(g, None, due);
    wait(g, 2);
}

fn open(g: &mut Game, x: i32) {
    g.player.feet = [x as f32 + 0.5, 116., 8.5];
    g.player.slot = slot(g, None);
    tick(g, Some(Command::Use), None);
    let pos = [x, 116, 7];
    let station = if x == TABLE {
        Station::Table(pos)
    } else {
        Station::Furnace(pos)
    };
    assert_eq!(g.actor.station, station);
}

fn place(g: &mut Game, x: i32, item: u16) {
    g.player.feet = [x as f32 + 0.5, 116., 8.5];
    g.player.slot = slot(g, Some(item));
    assert_eq!(tick(g, Some(Command::Use), None).changed, Some([x, 116, 7]));
    wait(g, 3);
    open(g, x);
}

fn recipe(
    g: &mut Game,
    layout: &[(u16, &[u8])],
    result: u16,
    crafted: Option<Goal>,
    stored: Option<Goal>,
) {
    use Command::*;
    for &(id, cells) in layout {
        let source = belt(g, id);
        tick(g, Some(Click(source, false)), None);
        for &cell in cells {
            tick(g, Some(Click(Slot::Grid(cell), true)), None);
        }
        if g.actor.pack.cursor.is_some() {
            tick(g, Some(Click(source, false)), None);
        }
    }
    tick(g, Some(TakeOutput(Slot::CraftResult)), crafted);
    assert_eq!(g.actor.pack.cursor.unwrap().id, result);
    if crafted.is_some() || stored.is_some() {
        reload(g);
    }
    let belt = &g.actor.pack.items.belt;
    let dest = belt
        .iter()
        .position(|s| s.is_some_and(|s| s.id == result))
        .unwrap_or_else(|| slot(g, None));
    tick(g, Some(Click(Slot::Belt(dest as u8), false)), stored);
    assert_eq!(g.actor.pack.cursor, None);
}
