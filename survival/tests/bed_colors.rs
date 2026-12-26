use rustcraft_survival::{
    CraftGrid, Inventory, Stack, creative, labels,
    life::{Aim, Body, Command, Explorer, Life},
    placement,
};
use rustcraft_voxel::{Block, World, player::Player};

fn one(id: u16, meta: u64) -> Stack {
    Stack { id, meta, count: 1 }
}

// Preserve the old red bed, including stacks already in player saves.
fn bed(wool: u64) -> Stack {
    one(
        355,
        match wool {
            0 => 14,
            14 => 0,
            color => color,
        },
    )
}

fn check(mut grid: CraftGrid, table: bool, expected: Option<Stack>) {
    let before = grid.slots;
    assert_eq!(grid.result(table), expected, "{before:?}");
    let mut pack = Inventory::default();
    assert_eq!(grid.collect(table, &mut pack), expected);
    assert_eq!(pack.belt[0], expected);
    assert_eq!(
        grid.slots,
        if expected.is_some() {
            [None; 9]
        } else {
            before
        }
    );
}

fn weave(colors: [u64; 3], wood: [u64; 3]) -> CraftGrid {
    let mut grid = CraftGrid::default();
    for i in 0..3 {
        grid.slots[i] = Some(one(35, colors[i]));
        grid.slots[3 + i] = Some(one(5, wood[i]));
    }
    grid
}

#[test]
fn preview_and_craft_every_quilt_from_matching_wool_over_any_boards() {
    for color in 0..16 {
        for planks in 0..27 {
            let wood = [planks % 3, planks / 3 % 3, planks / 9];
            let grid = weave([color; 3], wood);
            assert_eq!(grid.result(false), None);
            check(grid, true, Some(bed(color)));
        }
    }
}

#[test]
fn mixed_wool_cannot_preview_or_consume_a_bed() {
    for colors in 0..4096 {
        let [a, b, c] = [colors % 16, colors / 16 % 16, colors / 256];
        if a != b || b != c {
            check(weave([a, b, c], [0, 1, 2]), true, None);
        }
    }
}

#[test]
fn exactly_one_dye_can_change_any_other_bed_in_either_grid() {
    for from in 0..16 {
        for to in 0..16 {
            for (a, b) in [(0, 4), (4, 0), (8, 3), (3, 8)] {
                let mut grid = CraftGrid::default();
                grid.slots[a] = Some(bed(from));
                grid.slots[b] = Stack::dye(15 - to as u8);
                let expected = (from != to).then(|| bed(to));
                check(grid.clone(), true, expected);
                if a < 5 && b < 5 {
                    check(grid.clone(), false, expected);
                }
                grid.slots[1] = Stack::dye(to as u8);
                check(grid, true, None);
            }
        }
    }
}

#[test]
fn invalid_inputs_leave_the_grid_untouched() {
    for wrong in [one(35, 16), one(351, 15), one(1, 0)] {
        let mut grid = weave([0; 3], [0; 3]);
        grid.slots[0] = Some(wrong);
        check(grid, true, None);
    }
    for (base, dye) in [
        (one(355, 16), Stack::dye(15).unwrap()),
        (bed(0), one(351, 16)),
        (bed(0), one(352, 0)),
        (bed(0), bed(14)),
    ] {
        let mut grid = CraftGrid::default();
        grid.slots[0] = Some(base);
        grid.slots[1] = Some(dye);
        check(grid, false, None);
    }
}

#[test]
fn each_portable_bed_has_one_creative_entry_and_the_matching_wool_label() {
    for color in 0..16 {
        let stack = bed(color);
        let key = (stack.id, stack.meta as u16);
        assert_eq!(creative::PALETTE.iter().filter(|&&s| s == key).count(), 1);
        let wool = labels::name(Some(one(35, color)));
        let name = wool.replace("Wool", "Bed");
        assert_eq!(labels::name(Some(stack)), name);
        assert!(creative::search(&name).any(|(_, s, label)| s == stack && label == name));
    }
}

#[test]
fn placed_bed_selectors_pick_the_portable_color_in_every_direction() {
    use rustcraft_voxel::shape;
    let air = [Block::Air; 4];
    let collision = shape::at(Block::Bed, air, true);
    assert_eq!(collision.parts().len(), 1);
    assert_eq!(collision.parts()[0].max, [16, 9, 16]);
    assert_eq!(shape::at(Block::Bed, air, false).parts(), collision.parts());
    assert!(!creative::PALETTE.iter().any(|&(id, _)| id == 26));
    let mut seen = std::collections::HashSet::new();
    for meta in 0..16 {
        let portable = one(355, meta);
        let placed = placement::block(one(26, meta)).unwrap();
        assert_eq!(Some(placed), placement::block(portable));
        for [x, z] in [[0, -1], [1, 0], [0, 1], [-1, 0]] {
            let foot = placed.facing([x as f32, 0., z as f32]);
            let (at, head) = foot.bed_partner([0; 3]).unwrap();
            assert_eq!(at, [x, 0, z]);
            assert_eq!(head.bed_partner(at), Some(([0; 3], foot)));
            for half in [foot, head] {
                assert!(seen.insert(half.state_id()));
                assert_eq!(Block::from_state_id(half.state_id()), Some(half));
                assert_eq!(placement::pick(half), Some(portable));
                assert_eq!(shape::at(half, air, true).parts(), collision.parts());
                let visible = shape::at(half, air, false);
                assert_eq!(visible.parts().len(), if half == foot { 3 } else { 4 });
                if half == head {
                    let pillow = visible.parts().iter().find(|b| b.min[1] == 9).unwrap();
                    let axis = if x == 0 { 2 } else { 0 };
                    let edge = if x + z < 0 {
                        pillow.min[axis]
                    } else {
                        16 - pillow.max[axis]
                    };
                    assert_eq!(edge, 1);
                    assert_eq!(pillow.max[2 - axis] - pillow.min[2 - axis], 14);
                }
            }
        }
    }
    assert_eq!(seen.len(), 128);
}

#[test]
fn placement_preview_and_support_loss_keep_the_right_pair_and_one_drop() {
    let mut seen = std::collections::HashSet::new();
    for color in 0..16 {
        let item = bed(color);
        for (turn, [x, z]) in [[0, -1], [1, 0], [0, 1], [-1, 0]].into_iter().enumerate() {
            let foot = [x * 2, 116, z * 2];
            let head = [x * 3, 116, z * 3];
            let mut player = Player::new(64);
            player.relocate([0.5, 116., 0.5]);
            player.yaw = turn as f32 * std::f32::consts::FRAC_PI_2;
            player.pitch = -0.78;
            let base = placement::block(item)
                .unwrap()
                .facing(player.forward().into());
            let (other, pillow) = base.bed_partner(foot).unwrap();
            assert_eq!(other, head);
            assert!(seen.insert(base) && seen.insert(pillow));
            for remove in [foot, head] {
                let mut w = World::new(64);
                let mut life = Life::default();
                for [x, y, z] in [foot, head] {
                    w.set(x, y - 1, z, Block::Stone);
                }
                let preview = placement::target(&mut w, &player, Some(item)).unwrap();
                assert_eq!(preview.destination, foot);
                assert!(preview.clear_of(&player));
                let mut bystander = player;
                bystander.relocate([head[0] as f32 + 0.5, 116., head[2] as f32 + 0.5]);
                assert!(!preview.clear_of(&bystander));
                w.set(foot[0], 116, foot[2], base);
                w.set(head[0], 116, head[2], pillow);
                life.change(&mut w, [remove[0], 115, remove[2]], Block::Air);
                for _ in 0..4 {
                    life.tick(&mut w, &[player.feet]);
                }
                for [x, y, z] in [foot, head] {
                    assert_eq!(w.get(x, y, z), Block::Air);
                }
                let drops: Vec<_> = life
                    .entities
                    .iter()
                    .filter_map(|e| match e.body {
                        Body::Drop(s) => Some(s),
                        _ => None,
                    })
                    .collect();
                assert_eq!(drops, [item]);
            }
        }
    }
    assert_eq!(seen.len(), 16 * 8);
    assert_eq!(Block::Bed.state_id(), 26);
    assert_eq!(Block::BedFootNorth.state_id(), 221);
    assert_eq!(Block::BedHeadWest.state_id(), 228);
    assert_eq!(placement::pick(Block::Bed), Some(bed(14)));
    assert_eq!(Block::Bed.bed_partner([0; 3]), None);
}

#[test]
fn mismatched_halves_are_not_a_valid_bed_or_removed_as_a_pair() {
    let mut world = World::new(33);
    let mut life = Life::default();
    life.set_world_time(15_000);
    let mut actor = Explorer::default();
    let foot = [0, 116, -1];
    let aim = Aim {
        slot: 0,
        feet: [0.5, 116., 0.5],
        direction: [0., 0., -1.],
        hit: Some((foot, [0, 117, -1])),
        can_place: true,
    };
    world.set(0, 116, -1, Block::BedFootNorth);
    world.set(0, 116, -2, Block::BlueBedHeadNorth);
    life.act(&mut world, &mut actor, aim, false, Some(Command::Use));
    assert!(!actor.interaction.resting());
    life.change(&mut world, foot, Block::Air);
    assert_eq!(world.get(0, 116, -2), Block::BlueBedHeadNorth);
}
