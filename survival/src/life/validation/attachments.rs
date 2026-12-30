use super::*;
use crate::{CraftGrid, Inventory, creative, placement};
use rustcraft_voxel::{Block::*, lighting, shape};

const P: Cell = [0, 116, -2];
const BELOW: Cell = [0, 115, -2];
const ABOVE: Cell = [0, 117, -2];

fn place(
    life: &mut Life,
    world: &mut World,
    actor: &mut Explorer,
    hit: Cell,
    next: Cell,
) -> Option<Cell> {
    let aim = Aim {
        hit: Some((hit, next)),
        can_place: true,
        ..AIM
    };
    life.act(world, actor, aim, false, Some(Command::Use))
        .changed
}

#[test]
fn spreading_soil_keeps_a_wall_sign_unloaded_until_its_support_is_removed() {
    let soil = [15, 260, 5];
    let sign = [16, 260, 5];
    let mut w = World::new(25);
    let mut life = Life::default();
    w.set(15, 260, 5, Grass);
    w.set(15, 261, 5, Stone);
    w.set(16, 260, 5, OakWallSignE);
    life.furnishings.signs.insert(sign, Default::default());
    life.furnishings.attachments.insert(sign, soil);
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    w = World::from_bytes(&bytes).unwrap();
    life = reload(&life);
    assert_eq!(at(&mut w, soil), Grass);
    assert_eq!(w.loaded_block(sign), None);

    life.environment.plant_tick(&mut w, 2, 6000, soil);
    assert_eq!(at(&mut w, soil), Dirt);
    life.release_detached(&mut w);
    assert_eq!(w.loaded_block(sign), None);
    assert!(life.take_changes().contains(&soil));
    life.environment
        .tick_phase(&mut w, 3, 6000, &[[14.5, 260., 5.5]]);
    life.release_detached(&mut w);
    assert_eq!(w.loaded_block(sign), None);
    assert_eq!(w.edited_block(sign), Some(OakWallSignE));
    assert!(life.change(&mut w, soil, Air));
    assert_eq!(w.loaded_block(sign), Some(Air));
    assert_eq!(drops(&life), [323]);
}

#[test]
fn spreading_soil_notifies_unloaded_controls_without_loading_their_column() {
    let soil = [15, 260, 5];
    let part = [16, 260, 5];
    for switch in [LeverWallEast, StoneButtonWallEast] {
        let mut w = World::new(25);
        let mut life = Life::default();
        w.set(15, 260, 5, Mycelium);
        w.set(15, 261, 5, Stone);
        w.set(16, 260, 5, switch);
        life.machines.edit(&mut w, part, [1., 0., 0.], [-1, 0, 0]);
        assert!(life.machines.interact(&mut w, part, 0));
        life.machines.tick(&mut w, 0);
        let mut bytes = Vec::new();
        w.snapshot().write_to(&mut bytes).unwrap();
        w = World::from_bytes(&bytes).unwrap();
        life = reload(&life);
        assert_eq!(at(&mut w, soil), Mycelium);
        assert_eq!(w.loaded_block(part), None);

        life.environment.plant_tick(&mut w, 2, 6000, soil);
        life.release_detached(&mut w);
        assert_eq!(at(&mut w, soil), Dirt);
        assert_eq!(w.loaded_block(part), None);
        // Publication queues the neighboring switch for another sample.
        assert!(life.take_changes().contains(&soil));
        life.environment
            .tick_phase(&mut w, 3, 6000, &[[14.5, 260., 5.5]]);
        life.release_detached(&mut w);
        life.machines.tick(&mut w, 3);
        assert_eq!(w.loaded_block(part), None);
        assert!(w.edited_block(part).unwrap().control_powered());
        assert_eq!(life.machines.signal(part), 15);
        if switch == StoneButtonWallEast {
            life.machines.tick(&mut w, 19);
            assert_eq!(w.loaded_block(part), None);
            life.machines.tick(&mut w, 20);
            assert_eq!(w.edited_block(part), Some(switch));
            assert_eq!(life.machines.signal(part), 0);
        }
        assert!(life.change(&mut w, soil, Air));
        assert_eq!(w.loaded_block(part), Some(Air));
        assert_eq!(life.machines.signal(part), 0);
        assert_eq!(drops(&life), [switch.launch_id()]);
    }
}

#[test]
fn creative_block_variants_keep_existing_stacks_and_picks() {
    for (key, id, block) in [
        ("snow", 78, SnowLayer),
        ("infested_stone", 97, InfestedStone),
        ("end_portal_frame", 120, EndPortalFrame),
        ("dragon_egg", 122, DragonEgg),
    ] {
        let one = Stack::one(id);
        let mut choices =
            creative::search(key).filter(|(slot, _, _)| creative::key(*slot as usize) == Some(key));
        let (slot, full, _) = choices.next().unwrap();
        assert!(choices.next().is_none());
        assert_eq!(creative::stack(slot.into()), Some(full));
        assert!(one.can_merge(full));
        assert_eq!(one.variant_key().unwrap().as_str(), key);
        assert_eq!(placement::block(one), Some(block));
        assert_eq!(placement::pick(block), Some(one));
        assert_eq!(reload(&one), one);
        assert!(one.grantable());
        assert!(placement::block(Stack { meta: 1, ..one }).is_none());
        let mut life = Life::default();
        let mut actor = Explorer::default();
        let mut world = World::new(42);
        world.set(0, 115, -2, Stone);
        actor.pack.items.belt[0] = Some(one);
        assert_eq!(place(&mut life, &mut world, &mut actor, BELOW, P), Some(P));
        assert_eq!(placement::pick(at(&mut world, P)), Some(one));
        assert_eq!(actor.pack.items.belt[0], None);
    }
}

#[test]
fn jack_o_lantern_keeps_its_face_and_light_through_placement_and_reload() {
    assert_eq!(JackOLantern.plant_turn(), Some(2));
    let (mut w, mut life, mut actor) = (World::new(57), Life::default(), Explorer::default());
    let stack = Stack::one(91);
    for (turn, direction) in [[0., 0., 1.], [-1., 0., 0.], [0., 0., -1.], [1., 0., 0.]]
        .into_iter()
        .enumerate()
    {
        let x = turn as i32;
        let at = [x, 116, -2];
        w.set(x, 115, -2, Stone);
        actor.pack.items.belt[0] = Some(stack);
        let aim = Aim {
            direction,
            hit: Some(([x, 115, -2], at)),
            can_place: true,
            ..AIM
        };
        assert_eq!(
            life.act(&mut w, &mut actor, aim, false, Some(Command::Use))
                .changed,
            Some(at)
        );
        assert_eq!(w.get(x, 116, -2), Block::jack_o_lantern(turn as u8));
        assert!(actor.pack.items.belt[0].is_none());
    }
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    let mut restored = World::from_bytes(&bytes).unwrap();
    for turn in 0..4 {
        let b = restored.get(i32::from(turn), 116, -2);
        assert_eq!(b.plant_turn(), Some(turn));
        assert_eq!(b.emission(), 15);
        assert_eq!(placement::pick(b), Some(stack));
        assert_eq!(
            crate::mining::harvest_state(b, 0, false, true)
                .unwrap()
                .drop,
            Some(stack)
        );
    }
}

#[test]
fn snow_recipe_needs_a_full_row_and_consumes_three_snow_blocks() {
    let mut grid = CraftGrid::default();
    grid.slots[3..6].fill(Some(Stack::one(80)));
    assert!(grid.result(false).is_none());
    grid.slots[4] = Some(Stack::one(78));
    assert!(grid.result(true).is_none());
    grid.slots[4] = Some(Stack::one(80));
    assert_eq!(
        grid.collect(true, &mut Inventory::default()),
        Some(Stack {
            count: 6,
            ..Stack::one(78)
        })
    );
    assert!(grid.slots.iter().all(Option::is_none));
}

#[test]
fn snow_stack_uses_the_selected_top_or_adjacent_cell_and_preserves_every_depth() {
    let mut life = Life::default();
    let mut actor = Explorer::default();
    let mut w = World::new(31);
    w.set(0, 115, -2, Stone);
    actor.pack.items.belt[0] = Some(Stack {
        count: 10,
        ..Stack::one(78)
    });
    assert_eq!(Block::snow_layer(0), None);
    assert_eq!(Block::snow_layer(9), None);
    assert_eq!(Snow.snow_layers(), None);
    for n in 1..=8 {
        let (hit, next) = if n == 1 { (BELOW, P) } else { (P, ABOVE) };
        assert_eq!(place(&mut life, &mut w, &mut actor, hit, next), Some(P));
        assert_eq!(actor.pack.items.belt[0].unwrap().count, 10 - n);
        let b = at(&mut w, P);
        assert_eq!(b.snow_layers(), Some(n));
        assert_eq!(placement::pick(b), Some(Stack::one(78)));
        assert_eq!(placement::replaceable(b), n == 1);
        assert_eq!(
            shape::at(b, [Air; 4], false).bounds().unwrap().max,
            [16, 2 * n, 16]
        );
        let physical = shape::at(b, [Air; 4], true).bounds();
        assert_eq!(physical.map_or(0, |bounds| bounds.max[1]), 2 * (n - 1));
        assert_eq!(lighting::opacity(b), if n == 8 { 15 } else { 0 });
        assert!(b.ticks_randomly());
        w.set(15 + i32::from(n), 116, -16, b);
    }
    assert_eq!(place(&mut life, &mut w, &mut actor, P, ABOVE), Some(ABOVE));
    assert_eq!(at(&mut w, ABOVE), SnowLayer);
    assert_eq!(at(&mut w, P), SnowLayer8);
    let other = [1, 116, -2];
    w.set(1, 115, -2, Stone);
    w.set(1, 116, -2, SnowLayer3);
    assert_eq!(place(&mut life, &mut w, &mut actor, P, other), Some(other));
    assert_eq!(at(&mut w, other), SnowLayer4);
    assert_eq!(actor.pack.items.belt[0], None);
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    let mut restored = World::from_bytes(&bytes).unwrap();
    for n in 1..=8 {
        assert_eq!(
            restored.get(15 + i32::from(n), 116, -16).snow_layers(),
            Some(n)
        );
    }
}

#[test]
fn snow_preview_and_authority_reject_blocked_growth_without_spending_a_layer() {
    let mut life = Life::default();
    let mut actor = Explorer::default();
    let mut w = World::new(31);
    let hand = Some(Stack::one(78));
    actor.pack.items.belt[0] = hand;
    for floor in [Air, Ice, Slab, Chest, Barrier, PowderSnow, SnowLayer7] {
        w.set(0, 115, -2, floor);
        assert_eq!(
            place(&mut life, &mut w, &mut actor, BELOW, P),
            None,
            "{floor:?}"
        );
        assert_eq!(actor.pack.items.belt[0], hand);
        assert_eq!(at(&mut w, P), Air);
    }
    w.set(0, 115, -2, Stone);
    w.set(0, 116, -2, SnowLayer2);
    let mut player = Player::new(31);
    player.feet = AIM.feet;
    player.yaw = 0.;
    player.pitch = (-1.37_f32).atan2(2.);
    let target = placement::target(&mut w, &player, hand).unwrap();
    assert_eq!(target.hit, (P, ABOVE));
    assert_eq!(target.destination, P);
    assert!(target.clear_of(&player));
    let aim = Aim {
        direction: player.forward().into(),
        hit: Some(target.hit),
        can_place: true,
        ..AIM
    };
    let mut visitor = player;
    visitor.feet = [0.5, 116.125, -1.5];
    assert!(!target.clear_of(&visitor));
    life.growth_players.push(visitor.feet);
    for expected in [None, Some(P)] {
        let out = life.act_from(
            &mut w,
            &mut actor,
            aim,
            false,
            Some(Command::Use),
            Some(&player),
        );
        assert_eq!(out.changed, expected);
        assert_eq!(
            actor.pack.items.belt[0],
            if expected.is_none() { hand } else { None }
        );
        life.growth_players.clear();
    }
    assert_eq!(at(&mut w, P), SnowLayer3);
}

#[test]
fn crouching_aims_past_the_selected_patch_instead_of_adding_to_it() {
    for old in [PinkPetals, Wildflowers, LeafLitter] {
        let mut w = World::with_generator(42, Generator::Void);
        let (mut life, mut a) = (Life::default(), Explorer::default());
        w.set(0, 115, -2, Dirt);
        w.set(0, 116, -2, old);
        let hand = Some(Stack::one(old.launch_id()));
        a.pack.items.belt[0] = hand;
        let mut player = Player::new(w.seed());
        player.feet = AIM.feet;
        player.yaw = 0.;
        for sneak in [true, false] {
            player.sneaking = sneak;
            player.pitch = (116. - player.eye().y).atan2(2.);
            let ray = placement::target(&mut w, &player, hand).unwrap();
            assert_eq!(ray.hit, (P, if sneak { ABOVE } else { P }));
            let aim = Aim {
                direction: player.forward().into(),
                hit: Some(ray.hit),
                can_place: ray.clear_of(&player),
                ..AIM
            };
            let out = life.act_from(
                &mut w,
                &mut a,
                aim,
                false,
                Some(Command::Use),
                Some(&player),
            );
            let patch = at(&mut w, P);
            assert_eq!(out.changed, (!sneak).then_some(P));
            assert_eq!(patch.plant_turn(), old.plant_turn());
            assert_eq!(
                patch.flower_count().or(patch.litter_count()),
                Some(if sneak { 1 } else { 2 })
            );
            assert_eq!(a.pack.items.belt[0], if sneak { hand } else { None });
        }
    }
}

#[test]
fn vines_choose_an_available_backing_and_never_spend_on_duplicate_faces() {
    let mut life = Life::default();
    let mut actor = Explorer::default();
    let mut w = World::with_generator(1, Generator::Void);
    actor.pack.items.belt[0] = Some(Stack {
        count: 5,
        ..Stack::one(106)
    });
    w.set(0, 115, -2, Stone);
    assert_eq!(place(&mut life, &mut w, &mut actor, BELOW, P), None);
    let east = [1, 116, -2];
    let north = [0, 116, -3];
    w.set(1, 116, -2, Slab);
    assert_eq!(place(&mut life, &mut w, &mut actor, east, P), None);
    w.set(1, 116, -2, Stone);
    w.set(0, 116, -3, Stone);
    w.set(0, 117, -2, Stone);
    for (hit, mask) in [(east, 2), (P, 2 | 16), (ABOVE, 2 | 16 | 8)] {
        assert_eq!(place(&mut life, &mut w, &mut actor, hit, P), Some(P));
        assert_eq!(at(&mut w, P).vine_faces(), mask);
    }
    for hit in [north, P, east] {
        assert_eq!(place(&mut life, &mut w, &mut actor, hit, P), None);
        assert_eq!(actor.pack.items.belt[0].unwrap().count, 2);
    }
    w.set(0, 115, -2, Air);
    assert_eq!(place(&mut life, &mut w, &mut actor, P, BELOW), Some(BELOW));
    assert_eq!(at(&mut w, BELOW).vine_faces(), 16);
    assert_eq!(actor.pack.items.belt[0], Some(Stack::one(106)));
}

#[test]
fn a_vine_with_all_five_panels_keeps_its_cell() {
    let mut life = Life::default();
    let mut actor = Explorer::default();
    let mut w = World::with_generator(1, Generator::Void);
    for [x, y, z] in [
        [1, 116, -2],
        [-1, 116, -2],
        [0, 116, -3],
        [0, 116, -1],
        ABOVE,
    ] {
        w.set(x, y, z, Stone);
    }
    w.set(0, 116, -2, Block::vine(1 | 2 | 16 | 32).unwrap());
    actor.pack.items.belt[0] = Some(Stack::one(106));
    assert_eq!(place(&mut life, &mut w, &mut actor, ABOVE, P), Some(P));
    let full = at(&mut w, P);
    assert_eq!(full.vine_faces().count_ones(), 5);
    assert_eq!(actor.pack.items.belt[0], None);

    actor.pack.items.belt[0] = Some(Stack::one(4));
    assert_eq!(place(&mut life, &mut w, &mut actor, P, P), None);
    assert_eq!(actor.pack.items.belt[0], Some(Stack::one(4)));
    assert_eq!(place(&mut life, &mut w, &mut actor, P, BELOW), Some(BELOW));
    assert_eq!(at(&mut w, P), full);
    assert_eq!(at(&mut w, BELOW), Cobblestone);
    assert_eq!(actor.pack.items.belt[0], None);
}
