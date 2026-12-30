use super::*;
use crate::life::{
    DAY,
    wildlife::{Mob, Observer},
};

const PARENTS: [Point; 2] = [[-0.25, 109., -0.5], [1.25, 109., -0.5]];

#[test]
fn newborn_landing_is_wide_enough_and_respects_occupants() {
    let (mut l, mut w, _) = yard();
    let child = Mob::unowned(Creature::Horse, PLACE, true);
    for p in PARENTS {
        add(&mut l, p, false);
    }
    // Exclude the first site with a visitor, occupy the next with
    // a cow, then put a visitor at each remaining alternative.
    let first = l.newborn_landing(&mut w, child, PARENTS).unwrap();
    assert!((first[2] - PLACE[2]).abs() >= radius(true) + radius(false));
    l.growth_players.push(first);
    let second = l.newborn_landing(&mut w, child, PARENTS).unwrap();
    assert_ne!(first, second);
    l.entity(second, Body::Creature(Creature::Cow), 10);
    while let Some(next) = l.newborn_landing(&mut w, child, PARENTS) {
        assert!(!l.growth_players.contains(&next));
        assert!(l.growth_players.len() < FOAL_SITES.len());
        l.growth_players.push(next);
    }
    assert_eq!(l.newborn_landing(&mut w, child, PARENTS), None);
    l.growth_players.retain(|&p| p != first);
    assert_eq!(l.newborn_landing(&mut w, child, PARENTS), Some(first));
    let [x, y, z] = first.map(|v| v.floor() as i32);
    for block in [
        Block::Water,
        Block::Fire,
        Block::Cactus,
        Block::Lava,
        Block::Stone,
    ] {
        w.set(x, y, z, block);
        assert_eq!(l.newborn_landing(&mut w, child, PARENTS), None, "{block:?}");
    }
    w.set(x, y, z, Block::Air);
    w.set(x, y - 1, z, Block::Air);
    assert_eq!(l.newborn_landing(&mut w, child, PARENTS), None);
}

#[test]
fn occupied_pen_retries_one_birth_after_save_without_rerolling_traits() {
    let (mut l, mut w, mut a) = yard();
    let mut parents = vec![];
    a.pack.items.belt[0] = Some(Stack {
        count: 3,
        ..Stack::one(322)
    });
    for (index, p) in PARENTS.into_iter().enumerate() {
        let id = add(&mut l, p, false);
        l.horses.get_mut(&id).unwrap().tamer = Some(index as u64 + 19);
        l.entities[index].form =
            crate::life::Form::Horse(Coat::from_code(if index == 0 { 0 } else { 34 }).unwrap());
        parents.push(id);
        // Both parents may be cared for by the same visitor despite
        // having different tamers.
        let feet = [p[0], p[1], p[2] + 3.];
        l.act(&mut w, &mut a, aim(feet, p), false, Some(Command::Use));
        assert_eq!(l.environment.love[&id], l.time + 600);
    }
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(322)));
    for _ in 0..49 {
        l.tick(&mut w, &[FEET]);
    }
    assert_eq!(l.entities.len(), 2);
    let visitors: Vec<_> = FOAL_SITES
        .into_iter()
        .map(|[x, z]| [PLACE[0] + x, PLACE[1], PLACE[2] + z])
        .collect();
    for _ in 0..4 {
        l.tick(&mut w, &visitors);
        assert_eq!(l.entities.len(), 2);
        assert!(l.environment.cooldown.is_empty());
        assert_eq!(l.environment.love.len(), 2);
        assert!(l.encounter.view(FEET).rewards.is_empty());
    }
    let (mut restored, _) = checkpoint(&l, &a);
    restored.entities.reverse();
    let mut replay = None;
    for sim in [&mut l, &mut restored] {
        sim.tick(&mut w, &[FEET]);
        assert_eq!(sim.entities.len(), 3);
        let b = sim.entities[2].clone();
        assert!(matches!(b.body, Body::Young(Creature::Horse)));
        assert_eq!(b.age, 0);
        let h = &sim.horses[&b.id];
        assert!(h.valid(true));
        assert!(h.tamer.is_none());
        assert!(h.rider().is_none());
        assert_eq!(h.temper, 0);
        assert_eq!(h.tack, Tack::default());
        assert_eq!(b.health, h.traits.health);
        assert!(b.form.horse().is_some());
        let observed = (b.id, b.at, b.form, h.traits);
        assert_eq!(*replay.get_or_insert(observed), observed);
        for &id in &parents {
            assert_eq!(sim.environment.cooldown[&id], sim.time + 6_000);
            assert!(!sim.environment.love.contains_key(&id));
            let p = entity(sim, id).at;
            assert!(
                (b.at[0] - p[0]).abs().max((b.at[2] - p[2]).abs()) >= radius(true) + radius(false)
            );
        }
        for _ in 0..5 {
            sim.tick(&mut w, &[FEET]);
        }
        assert_eq!(sim.entities.len(), 3);
        assert_eq!(sim.encounter.view(FEET).rewards.len(), 1);
    }
}

#[test]
fn feeding_a_foal_advances_age_once_and_maturation_waits_for_clearance() {
    let (mut l, mut w, mut a) = yard();
    let id = add(&mut l, PLACE, true);
    let traits = l.horses[&id].traits;
    let mark = entity(&l, id).form;
    l.entities[0].age = DAY as u32 - 4_801;
    a.pack.items.belt[0] = Some(Stack::one(322));
    l.act(&mut w, &mut a, aim(FEET, PLACE), false, Some(Command::Use));
    assert_eq!(entity(&l, id).age, DAY as u32 - 1);
    assert!(a.pack.items.belt[0].is_none());
    assert!(l.environment.love.is_empty());
    // 0.9775 wide fits. 1.3965 wide does not.
    for dx in [-1, 1] {
        w.set(dx, 109, -1, Block::Stone);
    }
    l.tick(&mut w, &[FEET]);
    assert!(matches!(entity(&l, id).body, Body::Young(Creature::Horse)));
    (l, a) = checkpoint(&l, &a);
    for dx in [-1, 1] {
        w.set(dx, 109, -1, Block::Air);
    }
    l.tick(&mut w, &[FEET]);
    assert!(matches!(
        entity(&l, id).body,
        Body::Creature(Creature::Horse)
    ));
    assert_eq!(l.horses[&id].traits, traits);
    assert_eq!(entity(&l, id).form, mark);
    assert_eq!(entity(&l, id).health, traits.health);
    assert!(a.pack.items.belt[0].is_none());
}

#[test]
fn a_final_feed_moves_a_growing_mount_just_clear_of_the_nearest_fence_face() {
    use Creature::*;
    for (kind, axis, side) in [
        (Horse, 0, 1.),
        (Donkey, 0, -1.),
        (Mule, 2, 1.),
        (Llama, 2, -1.),
        (TraderLlama, 0, 1.),
    ] {
        let (mut l, mut w, mut a) = yard();
        w.set(0, 109, -1, Block::Fence);
        let mut at = PLACE;
        let young = Mob::unowned(kind, at, true);
        let adult = Mob::unowned(kind, at, false);
        let face = PLACE[axis] + side * 0.125;
        at[axis] = face + side * (young.radius() + 0.01);
        let mut feet = at;
        feet[axis] += side * 2.5;
        l.entity(at, Body::Young(kind), kind.max_hp());
        let id = l.next_id;
        l.entities[0].age = DAY as u32 - 102;
        a.pack.items.belt[0] = Some(Stack::one(296));
        l.act(&mut w, &mut a, aim(feet, at), false, Some(Command::Use));
        assert!(a.pack.items.belt[0].is_none(), "{kind:?}");
        (l, a) = checkpoint(&l, &a);
        l.time += 1;
        let frame = l.prepare_mobs(&mut w, &[Observer::at(feet)], false);
        let grown = entity(&l, id);
        assert!(
            matches!(grown.body, Body::Creature(k) if k == kind),
            "{kind:?}"
        );
        assert_eq!(frame[0].1.at, grown.at);
        assert!(!frame[0].1.young);
        assert!(
            (grown.at[axis] - face - side * adult.radius()).abs() < 0.0001,
            "{kind:?}"
        );
        assert_eq!(grown.at[2 - axis], at[2 - axis]);
        assert_eq!(grown.at[1], at[1]);
        let (loaded, player) = checkpoint(&l, &a);
        assert_eq!(entity(&loaded, id).at, grown.at);
        assert!(player.pack.items.belt[0].is_none());
    }
}

#[test]
fn a_foal_needs_a_free_supported_step_and_cannot_grow_through_a_visitor() {
    let (mut l, mut w, _) = yard();
    let at = [1.125, 109., -0.5];
    let id = add(&mut l, at, true);
    let nearby = [Observer::at(FEET)];
    w.set(0, 109, -1, Block::Fence);
    l.entities[0].age = DAY as u32 - 2;
    assert!(l.horse_growth(&mut w, &nearby).is_empty());
    l.entities[0].age += 1;
    assert!(l.horse_growth(&mut w, &[]).is_empty());
    l.passengers.insert(id, 1);
    assert!(l.horse_growth(&mut w, &nearby).is_empty());
    l.passengers.clear();
    let clear = l.horse_growth(&mut w, &nearby)[&id];
    assert!(clear[0] > at[0]);
    assert_eq!(entity(&l, id).at, at);
    // Only the shifted adult would touch the visitor.
    l.growth_players.push([2.2, 109., -0.5]);
    assert!(l.horse_growth(&mut w, &nearby).is_empty());
    l.growth_players.clear();
    w.set(1, 108, -1, Block::Air);
    assert!(l.horse_growth(&mut w, &nearby).is_empty());
    w.set(1, 108, -1, Block::Stone);
    w.set(2, 109, -1, Block::Lava);
    assert!(l.horse_growth(&mut w, &nearby).is_empty());
    w.set(2, 109, -1, Block::Air);
    assert_eq!(l.horse_growth(&mut w, &nearby)[&id], clear);
    l.flowers.restore_lock(id);
    assert!(l.horse_growth(&mut w, &nearby).is_empty());
}

#[test]
fn a_corner_can_require_both_axes_to_clear_a_growing_horse() {
    let (mut l, mut w, _) = yard();
    w.set(-1, 109, 0, Block::Stone);
    w.set(0, 109, -1, Block::Stone);
    let id = add(&mut l, [0.56, 109., 0.56], true);
    l.entities[0].age = DAY as u32 - 1;
    let [x, y, z] = l.horse_growth(&mut w, &[Observer::at(FEET)])[&id];
    assert_eq!(y, 109.);
    assert_eq!(x, z);
    assert!((x - radius(false)).abs() < 0.0001);
}

#[test]
fn a_llama_touching_a_distant_post_can_only_step_onto_safe_ground() {
    let (mut l, mut w, _) = yard();
    let at = [1024.85, 109., -0.5];
    let nearby = [Observer::at([1028., 109., -0.5])];
    for x in 63..=64 {
        for z in -1..=0 {
            w.install(
                rustcraft_voxel::ChunkPos { x, z },
                rustcraft_voxel::Column::empty_for(w.generator()),
            );
        }
    }
    w.set(1024, 108, -1, Block::Stone);
    w.set(1024, 109, -1, Block::Fence);
    w.set(1025, 108, -1, Block::MagmaBlock);
    l.entity(at, Body::Young(Creature::Llama), 20);
    l.entities[0].age = DAY as u32 - 1;
    assert!(l.horse_growth(&mut w, &nearby).is_empty());
    w.set(1025, 108, -1, Block::Stone);
    let [x, _, z] = l.horse_growth(&mut w, &nearby)[&l.next_id];
    assert_eq!(x - 0.45, 1024.625);
    assert_eq!(z, at[2]);
}

#[test]
fn a_distant_pen_checks_fence_connections_without_opening_the_next_column() {
    let (mut l, mut w, _) = yard();
    w.set(15, 109, -1, Block::Fence);
    let id = add(&mut l, [14.875, 109., -0.5], true);
    l.entities[0].age = DAY as u32 - 1;
    let neighbor = rustcraft_voxel::ChunkPos::at(16, -1);
    assert!(w.loaded(neighbor).is_none());
    assert!(l.horse_growth(&mut w, &[]).is_empty());
    assert!(w.loaded(neighbor).is_none());
    assert!(matches!(entity(&l, id).body, Body::Young(_)));
}

#[test]
fn two_growing_foals_reserve_the_shifted_body_in_birth_order() {
    let (mut l, mut w, _) = yard();
    w.set(0, 109, -1, Block::Fence);
    let first = add(&mut l, [1.125, 109., -0.5], true);
    let second = add(&mut l, [2.6, 109., -0.5], true);
    for e in &mut l.entities {
        e.age = DAY as u32 - 1;
    }
    l.entities.reverse();
    l.time += 1;
    l.prepare_mobs(&mut w, &[Observer::at(FEET)], false);
    assert!(matches!(
        entity(&l, first).body,
        Body::Creature(Creature::Horse)
    ));
    assert!(entity(&l, first).at[0] > 1.3);
    assert!(matches!(
        entity(&l, second).body,
        Body::Young(Creature::Horse)
    ));
}

#[test]
fn a_waiting_saddled_pair_cannot_breed_while_ridden() {
    let (mut l, mut w, mut a) = yard();
    let mut ids = [0; 2];
    for (i, at) in PARENTS.into_iter().enumerate() {
        ids[i] = add(&mut l, at, false);
        let h = l.horses.get_mut(&ids[i]).unwrap();
        h.tamer = Some(27);
        assert!(h.equip(Stack::one(329), false));
        l.environment.love.insert(ids[i], 600);
    }
    let p = PARENTS[0];
    let board = l.act(
        &mut w,
        &mut a,
        aim([p[0], 109., 2.5], p),
        false,
        Some(Command::Use),
    );
    let mut player = Player::new(25);
    player.relocate(board.teleport.unwrap());
    for _ in 0..55 {
        l.control_horse(&a, &player, Some(([0., 0.], false)));
        l.tick_players(&mut w, [(&a, &player)]);
        assert_eq!(l.horses[&ids[0]].rider(), Some(a.owner));
        assert_eq!(l.entities.len(), 2);
        assert!(l.environment.cooldown.is_empty());
    }
}
