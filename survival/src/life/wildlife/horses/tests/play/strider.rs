use super::*;
use Creature::Strider;

// Overworld encounters with these Nether species currently require a
// setup such as a Creative egg. Exercise the palette and the actual use.
fn overworld_egg(meta: u64, kind: Creature) -> (Life, World, Explorer) {
    let (mut l, mut w, mut a) = yard();
    l.rules.spawn_animals = true;
    l.rules.spawn_monsters = true;
    a.mode = Mode::Creative;
    let (slot, _, _) = crate::creative::search("383")
        .find(|(_, stack, _)| stack.meta == meta)
        .unwrap();
    let target = Aim {
        hit: Some(([0, 108, -1], [0, 109, -1])),
        can_place: true,
        ..aim(FEET, PLACE)
    };
    for cmd in [
        Command::Inventory,
        Command::CreativeSlot(slot),
        Command::Close,
        Command::Use,
    ] {
        l.act(&mut w, &mut a, target, false, Some(cmd));
    }
    assert!(matches!(l.entities[0].body, Body::Creature(k) if k == kind));
    assert_eq!(a.journal.used[&383], 1);
    (l, w, a)
}

#[test]
fn an_overworld_ghast_from_the_palette_must_die_before_the_award() {
    use crate::progress::Goal;
    let (mut l, mut w, mut a) = overworld_egg(56, Creature::Ghast);
    a.pack.items.belt[0] = Some(Stack::one(276));
    // Selecting a weapon restarts the swing clock. Let both attacks charge.
    l.act(&mut w, &mut a, aim(FEET, PLACE), false, None);
    for fatal in [false, true] {
        l.time += 20;
        l.act(
            &mut w,
            &mut a,
            aim(FEET, PLACE),
            false,
            Some(Command::Attack),
        );
        assert_eq!(a.journal.kills, u32::from(fatal));
        assert_eq!(a.journal.has(Goal::UneasyAlliance), fatal);
        assert!(!a.journal.has(Goal::ReturnFire));
    }
}

#[test]
fn a_saddled_overworld_strider_can_earn_the_long_ride_by_steering_on_lava() {
    use crate::progress::Goal;
    let (mut l, mut w, mut a) = overworld_egg(147, Strider);
    l.rules.spawn_animals = false;
    l.rules.spawn_monsters = false;
    for x in -1..=0 {
        for z in -5..=-3 {
            w.install(
                rustcraft_voxel::ChunkPos { x, z },
                rustcraft_voxel::Column::empty_for(w.generator()),
            );
        }
    }
    for z in -68..=0 {
        w.set(0, 108, z, Block::Lava);
    }
    let id = l.entities[0].id;
    for item in [329, 707] {
        a.pack.items.belt[0] = Some(Stack::one(item));
        l.act(&mut w, &mut a, aim(FEET, PLACE), false, Some(Command::Use));
    }
    assert_eq!(a.mount, Some(Ride::Horse(id)));
    let mut player = Player::new(25);
    player.yaw = 0.;
    let start = l.follow_horse(id, a.owner).unwrap();
    player.relocate(start);
    l.tick_avatar(&mut w, &mut a, &mut player, false);
    for _ in 0..260 {
        l.control_horse(&a, &player, Some(([0., -1.], true)));
        l.tick_players(&mut w, [(&a, &player)]);
        player.relocate(l.follow_horse(id, a.owner).unwrap());
        l.tick_avatar(&mut w, &mut a, &mut player, true);
        let distance = (player.feet[2] - start[2]).abs();
        assert_eq!(
            a.journal.has(Goal::StriderLava),
            distance >= 50.,
            "{distance}"
        );
        if distance >= 50. {
            return;
        }
    }
    panic!("the strider stopped short at {:?}", player.feet);
}

fn ride(l: &mut Life, w: &mut World, a: &mut Explorer) -> u64 {
    l.entity(PLACE, Body::Creature(Strider), 20);
    let id = l.entities[0].id;
    let cmd = Some(Command::Use);
    l.act(w, a, aim(FEET, PLACE), false, cmd);
    assert_eq!(a.mount, None);
    a.pack.items.belt[0] = Some(Stack::one(329));
    l.act(w, a, aim(FEET, PLACE), false, cmd);
    assert!(a.pack.items.belt[0].is_none());
    a.pack.items.belt[0] = Some(Stack::one(707));
    let seat = l.act(w, a, aim(FEET, PLACE), false, cmd).teleport;
    assert_eq!(a.mount, Some(Ride::Horse(id)));
    assert_eq!(seat, Some([0.5, 110.1, -0.5]));
    assert!(l.valid_horses());
    id
}

fn pool(w: &mut World) {
    for z in -32..2 {
        w.set(0, 108, z, Block::Lava);
    }
}

fn step(l: &mut Life, w: &mut World, a: &Explorer, id: u64) -> Point {
    let mut p = Player::new(25);
    p.feet = l.follow_horse(id, a.owner).unwrap();
    p.yaw = 0.;
    l.control_horse(a, &p, Some(([0., -1.], true)));
    l.tick_players(w, [(a, &p)]);
    l.follow_horse(id, a.owner).unwrap();
    l.entities[0].at
}

#[test]
fn both_hands_steer_on_lava_and_cool_down_on_shore_after_reload() {
    for offhand in [false, true] {
        let (mut l, mut w, mut a) = yard();
        let id = ride(&mut l, &mut w, &mut a);
        if offhand {
            a.gear.offhand = a.pack.items.belt[0].take();
        }
        let (mut l, a) = checkpoint(&l, &a);
        let p = step(&mut l, &mut w, &a, id);
        let cold = PLACE[2] - p[2];
        pool(&mut w);
        let q = step(&mut l, &mut w, &a, id);
        let warm = p[2] - q[2];
        assert!(
            (cold - 0.089).abs() < 0.003 && (warm - 0.212).abs() < 0.003,
            "{cold} {warm}"
        );
        for _ in 0..30 {
            assert_eq!(step(&mut l, &mut w, &a, id)[1], 109.);
        }
        let r = l.entities[0].at;
        w.set(0, 108, r[2].floor() as i32, Block::Stone);
        assert!((r[2] - step(&mut l, &mut w, &a, id)[2] - cold).abs() < 0.001);
        assert!(l.valid_horses());
    }
}

#[test]
fn rider_only_boost_wears_once_and_replaces_the_last_use_after_reload() {
    for (offhand, prior) in [(false, 0), (true, 0), (false, 15 << 13), (true, 15 << 13)] {
        let (mut l, mut w, mut a) = yard();
        let id = ride(&mut l, &mut w, &mut a);
        pool(&mut w);
        let steering = Stack {
            meta: prior + 98,
            ..Stack::one(707)
        };
        a.pack.items.belt[0] = (!offhand).then_some(steering);
        a.gear.offhand = offhand.then_some(steering);
        let press = |l: &mut Life, w: &mut World, a: &mut Explorer| {
            l.act(w, a, aim(FEET, [0., 109., 9.]), false, Some(Command::Use));
        };
        press(&mut l, &mut w, &mut a);
        let (mut l, mut a) = checkpoint(&l, &a);
        press(&mut l, &mut w, &mut a);
        let tool = |a: &Explorer| {
            if offhand {
                a.gear.offhand
            } else {
                a.pack.items.belt[0]
            }
        };
        assert_eq!(
            tool(&a),
            Some(Stack {
                meta: prior + 99,
                ..steering
            })
        );
        let end = l.brains[&id].boost_until;
        assert!(a.journal.has(crate::progress::Goal::BoostStrider));
        assert!((140..=700).contains(&end));
        l.time = end / 2;
        let p = step(&mut l, &mut w, &a, id);
        assert!((PLACE[2] - p[2] - 0.455).abs() < 0.01);
        l.time = end;
        press(&mut l, &mut w, &mut a);
        assert_eq!(
            tool(&a),
            Some(Stack {
                meta: prior,
                ..Stack::one(346)
            })
        );
        assert!(tool(&a).unwrap().valid_for_transfer());
    }
}

#[test]
fn occupied_seat_blocks_equipment_changes_and_unsafe_dismounts() {
    let (mut l, mut w, mut a) = yard();
    let id = ride(&mut l, &mut w, &mut a);
    let mut b = Explorer {
        owner: 99,
        ..Default::default()
    };
    for item in [0, 329, 359, 707] {
        b.pack.items.belt[0] = (item != 0).then(|| Stack::one(item));
        l.act(&mut w, &mut b, aim(FEET, PLACE), false, Some(Command::Use));
        assert!(b.mount.is_none());
        assert_eq!(l.horse_tack(id).unwrap().saddle, Some(Stack::one(329)));
    }
    let frame = l.horse_view(FEET, &l.resident_views(), &b, [&a]);
    assert_eq!(frame.animal(id).unwrap().rider, Some(1));
    assert!(frame.valid(&l.resident_views(), &b, 1));
    for x in -2..3 {
        for z in -3..2 {
            w.set(x, 108, z, Block::Lava);
        }
    }
    let leave = Some(Command::Dismount);
    l.act(&mut w, &mut a, aim(FEET, PLACE), false, leave);
    assert_eq!(a.mount, Some(Ride::Horse(id)));
    w.set(1, 108, -1, Block::Stone);
    let exit = l
        .act(&mut w, &mut a, aim(FEET, PLACE), false, leave)
        .teleport
        .unwrap();
    assert!(exit[0] > 1. && exit[1] == 109.);
    assert!(a.mount.is_none());
    a.pack.items.belt[0] = Some(Stack::one(359));
    l.act(&mut w, &mut a, aim(FEET, PLACE), false, Some(Command::Use));
    assert_eq!(drops(&l, Stack::one(329)), 1);
    assert!(l.valid_horses());
}

#[test]
fn baby_and_unsaddled_mounts_refuse_boarding_and_tack_has_no_inventory() {
    let (mut l, mut w, mut a) = yard();
    l.entity(PLACE, Body::Young(Strider), 20);
    a.pack.items.belt[0] = Some(Stack::one(329));
    let use_item = Some(Command::Use);
    l.act(&mut w, &mut a, aim(FEET, PLACE), false, use_item);
    assert!(a.mount.is_none() && l.horses.is_empty());
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(329)));
    assert!(!l.dispense_resident(&w, [0, 109, -1], Stack::one(329)));
    l.entities[0].body = Body::Creature(Strider);
    assert!(!l.dispense_resident(&w, [0, 109, -1], Stack::one(419)));
    assert!(l.dispense_resident(&w, [0, 109, -1], Stack::one(329)));
    let id = l.entities[0].id;
    assert!(!l.can_access_tack(&mut w, &a, FEET, id));
    w.set(0, 111, -1, Block::Stone);
    a.pack.items.belt[0] = None;
    l.act(&mut w, &mut a, aim(FEET, PLACE), false, use_item);
    assert!(a.mount.is_none());
    w.set(0, 111, -1, Block::Air);
    l.act(&mut w, &mut a, aim(FEET, PLACE), false, use_item);
    assert_eq!(a.mount, Some(Ride::Horse(id)));
    let mut view = l.horse_view(FEET, &l.resident_views(), &a, []);
    assert!(view.valid(&l.resident_views(), &a, 0));
    view.animals[0].tack.saddle = None;
    assert!(!view.valid(&l.resident_views(), &a, 0));
    l.horses.get_mut(&id).unwrap().tack.saddle = None;
    assert!(!l.valid_horses());
    l.horses.get_mut(&id).unwrap().tack.saddle = Some(Stack::one(329));
    l.entities[0].body = Body::Creature(Creature::Horse);
    assert!(!l.valid_horses());
}

#[test]
fn unsteered_striders_stay_on_the_surface_and_carrots_have_no_control() {
    let (mut l, mut w, mut a) = yard();
    let id = ride(&mut l, &mut w, &mut a);
    pool(&mut w);
    let (mut control, mut idle) = checkpoint(&l, &a);
    let (_, mut flat, _) = yard();
    pool(&mut flat);
    a.pack.items.belt[0] = Some(Stack::one(643));
    idle.pack.items.belt[0] = None;
    l.act(&mut w, &mut a, aim(FEET, PLACE), false, Some(Command::Use));
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(643)));
    for _ in 0..30 {
        let p = step(&mut l, &mut w, &a, id);
        assert_eq!(p[1], 109.);
        assert_eq!(p, step(&mut control, &mut flat, &idle, id));
    }
}

#[test]
fn both_bodies_clear_underpasses_and_stop_at_missing_terrain() {
    for height in [109, 111, 112] {
        let (mut l, mut w, mut a) = yard();
        let id = ride(&mut l, &mut w, &mut a);
        pool(&mut w);
        if height < 112 {
            w.set(0, height, -3, Block::Stone);
        }
        for _ in 0..180 {
            step(&mut l, &mut w, &a, id);
        }
        let [_, y, z] = l.entities[0].at;
        if height == 109 {
            assert!(z < -28., "{z}");
        } else if height == 111 {
            assert!((-1.71..-1.69).contains(&z), "{z}");
        } else {
            assert!((-31.56..-31.3).contains(&z), "{z}");
        }
        assert!(y <= 109.);
        assert!(w.loaded_block([0, 108, -33]).is_none());
    }
}

#[test]
fn main_hand_placement_precedes_an_offhand_boost() {
    for (item, block) in [(1, Block::Stone), (3, Block::Dirt)] {
        let (mut l, mut w, mut a) = yard();
        let id = ride(&mut l, &mut w, &mut a);
        a.pack.items.belt[0] = Some(Stack::one(item));
        a.gear.offhand = Some(Stack::one(707));
        let target = Aim {
            feet: [0.5, 110.1, -0.5],
            direction: [0., -0.65, -0.76],
            hit: Some(([0, 108, -4], [0, 109, -4])),
            slot: 0,
            can_place: true,
        };
        l.act(&mut w, &mut a, target, false, Some(Command::Use));
        assert_eq!(w.loaded_block([0, 109, -4]), Some(block));
        assert_eq!(a.gear.offhand, Some(Stack::one(707)));
        assert!(a.pack.items.belt[0].is_none());
        assert_eq!(a.mount, Some(Ride::Horse(id)));
    }
}

#[test]
fn the_first_hand_with_a_use_gets_the_press() {
    for item in [260, 346, 707, 1] {
        let (mut l, mut w, mut a) = yard();
        let id = ride(&mut l, &mut w, &mut a);
        a.vitals.food = 8;
        a.pack.items.belt[0] = Some(Stack::one(item));
        a.gear.offhand = Some(Stack::one(707));
        for z in -15..-2 {
            w.set(0, 108, z, Block::Water);
        }
        // No surface in range. A block passes the action on to the other hand.
        let target = aim([0.5, 110.1, -0.5], [0.5, 111., -10.5]);
        l.act(&mut w, &mut a, target, false, Some(Command::Use));
        assert_eq!(a.interaction.eating(), item == 260);
        assert_eq!(l.furnishings.lines.contains_key(&a.owner), item == 346);
        assert_eq!(a.pack.items.belt[0].unwrap().meta, u64::from(item == 707));
        assert_eq!(a.gear.offhand.unwrap().meta, u64::from(item == 1));
        assert_eq!(a.mount, Some(Ride::Horse(id)));
    }
}

#[test]
fn a_lava_ride_starts_at_the_surface_and_breaks_on_dry_land() {
    use crate::progress::Goal;
    let (mut l, mut w, mut a) = yard();
    let id = ride(&mut l, &mut w, &mut a);
    for (z, lava, done) in [
        (-1, true, false),
        (-40, false, false),
        (-51, true, false),
        (-100, true, false),
        (-101, true, true),
    ] {
        w.set(0, 108, z, if lava { Block::Lava } else { Block::Stone });
        l.entities[0].at[2] = z as f32 + 0.5;
        let feet = l.follow_horse(id, a.owner).unwrap();
        l.explore(&w, &mut a, feet, Default::default(), None);
        assert_eq!(a.journal.has(Goal::StriderLava), done);
        (l, a) = checkpoint(&l, &a);
    }
}
