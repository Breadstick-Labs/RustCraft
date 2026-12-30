//! Real inventory commands against private grids. Fragmented room can
//! fit one whole result in the bag but not on a cursor or in one slot.
use super::record;
use crate::{
    Slot::*,
    Stack,
    life::{
        Aim, Body,
        Command::{self, *},
        Explorer, Life, Station,
    },
    progress::Mode,
};
use rustcraft_voxel::{Block, World};
use serde_json::json;

const SITE: [i32; 3] = [3, 111, 1];
const AIM: Aim = Aim {
    feet: [3.5, 111., 3.5],
    direction: [0., 0., -1.],
    slot: 0,
    hit: Some((SITE, [3, 111, 2])),
    can_place: false,
};

fn stack(id: u16, count: u8) -> Option<Stack> {
    (count > 0).then_some(Stack {
        count,
        ..Stack::one(id)
    })
}
#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Session {
    game: Life,
    player: Explorer,
}

impl Session {
    fn act(&mut self, w: &mut World, cmd: Command) {
        self.game.act(w, &mut self.player, AIM, false, Some(cmd));
    }
    fn total(&self, id: u16) -> u32 {
        let p = &self.player.pack;
        p.items
            .belt
            .iter()
            .chain(&p.items.bag)
            .chain(&p.grid.slots)
            .chain([&p.cursor])
            .flatten()
            .copied()
            .chain(self.game.entities.iter().filter_map(|e| match e.body {
                Body::Drop(s) => Some(s),
                _ => None,
            }))
            .inspect(|s| assert!(s.valid()))
            .filter(|s| s.id == id)
            .map(|s| u32::from(s.count))
            .sum()
    }
    fn close_and_reload(&mut self, w: &mut World) {
        self.act(w, Close);
        *self = serde_json::from_slice(&serde_json::to_vec(self).unwrap()).unwrap();
        self.act(w, Close);
        assert!(self.player.pack.grid.slots.iter().all(Option::is_none));
        assert_eq!(self.player.pack.cursor, None);
    }
}

#[test]
fn only_complete_results_fit_and_the_grid_and_cursor_survive_close() {
    let mut w = World::new(41);
    w.set(3, 111, 1, Block::CraftingTable);
    for screen in ["pack", "table"] {
        for (method, cmd) in [
            ("quick", QuickMove(CraftResult)),
            ("cursor", TakeOutput(CraftResult)),
            ("drag", MoveStack(CraftResult, Bag(0))),
            ("number", SwapBelt(CraftResult, 0)),
            ("click", Click(CraftResult, false)),
            ("secondary", Click(CraftResult, true)),
        ] {
            for (layout, room, extra) in [
                ("full", 0, 0),
                ("short", 3, 0),
                ("split", 2, 2),
                ("double", 8, 0),
            ] {
                let mut s = Session::default();
                s.act(&mut w, if screen == "pack" { Inventory } else { Use });
                let p = &mut s.player.pack;
                p.grid.slots[0] = stack(17, 3);
                p.items.belt.fill(stack(4, 64));
                p.items.bag.fill(stack(4, 64));
                p.items.belt[8] = stack(5, 64 - extra);
                let dest = match method {
                    "cursor" => &mut p.cursor,
                    "drag" => &mut p.items.bag[0],
                    _ => &mut p.items.belt[0],
                };
                *dest = stack(5, 64 - room);
                let planks = s.total(5);
                let whole = match method {
                    "quick" => (room + extra) / 4,
                    "click" | "secondary" => u8::from(room + extra >= 4),
                    _ => u8::from(room >= 4),
                };
                s.act(&mut w, cmd);
                let made = s.total(5) - planks;
                assert_eq!(made, u32::from(whole) * 4);
                assert_eq!(
                    s.player.journal.made.get(&5).copied().unwrap_or_default(),
                    made
                );
                assert_eq!(s.player.pack.grid.slots[0], stack(17, 3 - whole));
                s.close_and_reload(&mut w);
                assert_eq!(s.total(5), planks + made);
                assert_eq!(s.total(17), 3 - u32::from(whole));
                assert_eq!(
                    s.player.journal.made.get(&5).copied().unwrap_or_default(),
                    made
                );
                record(
                    "craft_gesture",
                    format!("{screen}/{method}/{layout}"),
                    json!({"made":made,"logs":s.total(17),"recovered":s.total(5)-planks}),
                );
            }
        }
    }
}

#[test]
fn repeated_take_stops_at_capacity_and_quick_move_stops_if_the_recipe_changes() {
    let mut w = World::new(43);
    let mut s = Session::default();
    s.act(&mut w, Inventory);
    s.player.pack.cursor = stack(5, 56);
    s.player.pack.grid.slots[0] = stack(17, 3);
    for _ in 0..4 {
        s.act(&mut w, TakeOutput(CraftResult));
    }
    assert_eq!(s.player.pack.cursor, stack(5, 64));
    assert_eq!(s.player.pack.grid.slots[0], stack(17, 1));
    assert_eq!(s.player.journal.made[&5], 8);
    s.act(&mut w, Click(Belt(0), false));
    s.act(&mut w, QuickMove(Grid(0)));
    for (i, n) in [(0, 2), (1, 1), (3, 2), (4, 1)] {
        s.player.pack.grid.slots[i] = stack(5, n);
    }
    s.act(&mut w, QuickMove(CraftResult));
    assert_eq!(s.total(58), 1);
    assert_eq!(s.total(280), 0);
    assert_eq!(s.player.pack.grid.result(false), stack(280, 4));
    s.act(&mut w, SwapBelt(CraftResult, 8));
    assert_eq!(s.player.pack.items.belt[8], stack(280, 4));
    assert_eq!(s.player.journal.made[&280], 4);
}

#[test]
fn original_crafting_goals_count_the_taken_result_before_any_related_goal() {
    use crate::progress::Goal;
    let mut w = World::new(74);
    w.set(3, 111, 1, Block::CraftingTable);
    for (id, goal) in [
        (58, Goal::Bench),
        (270, Goal::Pick),
        (61, Goal::Furnace),
        (290, Goal::Hoe),
        (297, Goal::Bread),
        (354, Goal::Cake),
        (274, Goal::BetterPick),
        (268, Goal::Sword),
        (116, Goal::Table),
        (47, Goal::Library),
    ] {
        let recipe = crate::RECIPES.iter().find(|r| r.output.id == id).unwrap();
        let width = usize::from(recipe.width);
        let mut s = Session::default();
        s.act(&mut w, Use);
        for (i, item) in recipe.inputs.iter().enumerate() {
            if item.0 != 0 {
                s.player.pack.grid.slots[3 * (i / width) + i % width] =
                    Some(recipe.example(i).stack);
            }
        }
        assert_eq!(s.player.pack.grid.result(true).unwrap().id, id);
        assert!(!s.player.journal.has(goal));
        s.player.pack.cursor = stack(4, 64);
        s.act(&mut w, TakeOutput(CraftResult));
        assert!(!s.player.journal.has(goal));
        s.player.pack.cursor = None;
        s.act(&mut w, TakeOutput(CraftResult));
        assert_eq!(s.player.pack.cursor.unwrap().id, id);
        assert_eq!(s.player.journal.made[&id], 1);
        if matches!(goal, Goal::Bench | Goal::BetterPick) {
            assert!(!s.player.journal.has(goal), "{goal:?} still on cursor");
            s.act(&mut w, Click(Belt(0), false));
            assert_eq!(s.player.pack.items.belt[0].unwrap().id, id);
        }
        assert!(s.player.journal.has(goal), "{goal:?}");
        assert!(!s.player.journal.has(goal.parent().unwrap()), "{goal:?}");
    }
}

#[test]
fn combining_two_tools_repairs_them_without_crafting_a_new_tool() {
    use crate::progress::Goal;
    let mut w = World::new(74);
    w.set(3, 111, 1, Block::CraftingTable);
    for (id, goal) in [
        (270, Goal::Pick),
        (290, Goal::Hoe),
        (268, Goal::Sword),
        (274, Goal::BetterPick),
    ] {
        for open in [Inventory, Use] {
            for take in [
                TakeOutput(CraftResult),
                Click(CraftResult, false),
                QuickMove(CraftResult),
                MoveStack(CraftResult, Bag(2)),
                SwapBelt(CraftResult, 3),
            ] {
                let mut s = Session::default();
                s.act(&mut w, open);
                let tool = Stack {
                    meta: 38,
                    ..Stack::one(id)
                };
                s.player.pack.grid.slots[0] = Some(tool);
                s.player.pack.grid.slots[4] = Some(tool);
                s.act(&mut w, take);
                assert_eq!(s.total(id), 1, "{take:?} {id}");
                assert_eq!(s.player.journal.made[&id], 1);
                if matches!(take, TakeOutput(_)) {
                    assert!(!s.player.journal.has(goal), "{goal:?} on cursor");
                    s.act(&mut w, Click(Belt(1), false));
                }
                assert_eq!(
                    s.player.journal.has(goal),
                    goal == Goal::BetterPick,
                    "{take:?} {id}"
                );
            }
        }
    }
}

#[test]
fn three_containers_and_the_cake_are_all_recoverable_when_the_bag_is_full() {
    let mut w = World::new(74);
    w.set(3, 111, 1, Block::CraftingTable);
    let mut s = Session::default();
    s.act(&mut w, Use);
    s.player.pack.grid.slots = [335, 335, 335, 353, 344, 353, 296, 296, 296].map(|id| stack(id, 1));
    s.player.pack.items.belt.fill(stack(4, 64));
    s.player.pack.items.bag.fill(stack(4, 64));
    s.act(&mut w, QuickMove(CraftResult));
    assert_eq!(s.total(335), 3);
    assert_eq!(s.total(354), 0);
    s.act(&mut w, TakeOutput(CraftResult));
    assert_eq!(s.player.pack.cursor, stack(354, 1));
    assert_eq!(s.player.pack.grid.slots[..3], [stack(325, 1); 3]);
    s.close_and_reload(&mut w);
    assert_eq!((s.total(354), s.total(325), s.total(335)), (1, 3, 0));
    assert_eq!(s.game.entities.len(), 4);
}

#[test]
fn leaving_the_table_for_the_creative_catalog_disables_the_hidden_grid() {
    let mut w = World::new(19);
    w.set(3, 111, 1, Block::CraftingTable);
    let mut s = Session::default();
    s.player.mode = Mode::Creative;
    s.act(&mut w, Use);
    s.player.pack.grid.slots[0] = stack(17, 4);
    s.act(&mut w, Close);
    s.act(&mut w, Inventory);
    assert_eq!(s.player.station, Station::Pack);
    for cmd in [
        SwapBelt(Grid(0), 0),
        MoveStack(Belt(0), Grid(0)),
        MoveStack(Belt(0), Bag(1)),
    ] {
        s.act(&mut w, cmd);
        assert_eq!(s.player.pack.items.belt[0], stack(17, 4));
    }
    s.act(&mut w, Click(Belt(0), false));
    let mut sweep = crate::life::Spread::default();
    assert!(sweep.visit(Grid(0), s.player.pack.cursor.unwrap(), None));
    for cmd in [
        Click(Grid(0), false),
        Command::Spread(sweep),
        QuickMove(CraftResult),
        TakeOutput(CraftResult),
        Click(CraftResult, false),
    ] {
        s.act(&mut w, cmd);
        assert_eq!(s.player.pack.cursor, stack(17, 4));
        assert_eq!(s.player.pack.grid.slots, [None; 9]);
        assert_eq!(s.total(5), 0);
    }
    // A mode switch can leave a valid recipe in the hidden personal grid.
    // It stays recoverable by closing, even if a result action is queued.
    s.player.pack.grid.slots[0] = s.player.pack.cursor.take();
    for cmd in [
        Click(CraftResult, false),
        QuickMove(CraftResult),
        TakeOutput(CraftResult),
        SwapBelt(CraftResult, 0),
    ] {
        s.act(&mut w, cmd);
        assert_eq!(s.player.pack.grid.slots[0], stack(17, 4));
        assert!(s.player.journal.made.is_empty());
    }
    s.close_and_reload(&mut w);
    assert_eq!(s.total(17), 4);
}

#[test]
fn four_sherds_require_a_committed_result_for_each_output_gesture() {
    use crate::progress::Goal;
    let mut w = World::new(41);
    w.set(3, 111, 1, Block::CraftingTable);
    for cmd in [
        QuickMove(CraftResult),
        TakeOutput(CraftResult),
        MoveStack(CraftResult, Bag(0)),
        SwapBelt(CraftResult, 0),
        Click(CraftResult, false),
        Click(CraftResult, true),
    ] {
        for (material, expected) in [(336, false), (699, true)] {
            let mut s = Session::default();
            s.act(&mut w, Use);
            for (slot, id) in [(1, 680), (3, 681), (5, 694), (7, material)] {
                s.player.pack.grid.slots[slot] = stack(id, 1);
            }
            assert_eq!(s.player.pack.grid.result(true).unwrap().id, 4328);
            assert!(!s.player.journal.has(Goal::SherdPot));
            s.act(&mut w, cmd);
            assert_eq!(s.total(4328), 1);
            s.close_and_reload(&mut w);
            assert_eq!(s.player.journal.has(Goal::SherdPot), expected, "{cmd:?}");
        }
    }
}
