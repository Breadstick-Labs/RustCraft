use super::*;
use crate::life::form::DisplayPose;

mod fire;

const SUMMON: &str = "/logic summon mannequin";

#[test]
fn mannequin_is_an_inert_operator_display_with_a_persistent_pose_and_heading() {
    let (mut l, mut w) = arena();
    let (mut a, mut p) = player(3, 0);
    p.yaw = 0.;
    p.pitch = -0.68;
    assert!(l.owner_logic(&mut w, &mut a, &p, SUMMON).is_err());
    a.mode = Mode::Creative;
    for bad in ["young", "waving 1", "flight", "standing crouching"] {
        assert!(
            l.owner_logic(&mut w, &mut a, &p, &format!("{SUMMON} {bad}"))
                .is_err()
        );
    }
    let command = logic::Edit::parse("summon mannequin").unwrap();
    assert!(
        l.edit_logic(&mut w, &a, &p, &[point(0, -2)], command)
            .is_err()
    );
    w.set(0, Y, -1, Block::Stone);
    w.set(0, Y + 1, -1, Block::Stone);
    assert!(l.owner_logic(&mut w, &mut a, &p, SUMMON).is_err());
    w.set(0, Y, -1, Block::Air);
    w.set(0, Y + 1, -1, Block::Air);
    assert_eq!(l.next_id, 0);
    l.owner_logic(&mut w, &mut a, &p, SUMMON).unwrap();
    assert!(l.owner_logic(&mut w, &mut a, &p, SUMMON).is_err());
    p.pitch = -0.24;
    let aim = Aim {
        feet: p.feet,
        direction: p.forward().to_array(),
        ..aim(0.)
    };
    let mut l = reload(&l);
    for pose in DisplayPose::ALL {
        let v = &l.visible(p.feet)[0];
        assert_eq!(v.form, Form::Display { pose, yaw: 128 });
        assert!(v.valid_for_play());
        assert_eq!(v.aim_yaw(), Some(std::f32::consts::PI));
        assert!(l.pick_egg(0).is_none());
        assert!(!v.body.can_ride_cart());
        assert_eq!(v.at, point(0, -2));
        assert_eq!(l.recovery.base_reward(&l.entities[0], l.time), 0);
        if pose == DisplayPose::Crouching {
            w.set(0, Y + 1, -2, Block::Stone);
            l.act(&mut w, &mut a, aim, false, Some(Command::Use));
            assert_eq!(l.entities[0].form.display_pose(), pose);
            w.set(0, Y + 1, -2, Block::Air);
        }
        l.act(&mut w, &mut a, aim, false, Some(Command::Use));
        l = reload(&l);
        ticks(&mut l, &mut w, p.feet, 20);
        assert!(!l.brains.contains_key(&1));
    }
    assert_eq!(l.entities[0].form.display_pose(), DisplayPose::Standing);
    a.mode = Mode::Survival;
    l.act(&mut w, &mut a, aim, false, Some(Command::Attack));
    assert!(l.entities[0].health < Mannequin.max_hp());
    assert_eq!(l.entities[0].at, point(0, -2));
    assert!(!l.brains.contains_key(&1));
    let mut wrong = serde_json::to_value(&l).unwrap();
    wrong["entities"][0]["body"] = json!({"Creature":"Cow"});
    assert!(serde_json::from_value::<Life>(wrong).is_err());
}

fn stand_aim(p: &Player, pitch: f32) -> Aim {
    Aim {
        feet: p.feet,
        direction: [0., pitch.sin(), -pitch.cos()],
        ..aim(0.)
    }
}

fn stand_site(p: &Player) -> Aim {
    Aim {
        hit: Some(([0, Y - 1, -2], [0, Y, -2])),
        can_place: true,
        ..stand_aim(p, -0.68)
    }
}

fn with_stand() -> (Life, World, Explorer, Player) {
    let (mut life, mut w) = arena();
    let (mut a, mut p) = player(1, 0);
    p.yaw = 0.;
    a.pack.items.belt[0] = Some(Stack::one(816));
    life.act(&mut w, &mut a, stand_site(&p), false, Some(Command::Use));
    assert_eq!(a.pack.items.belt[0], None);
    assert_eq!(life.entities[0].at, point(0, -2));
    (life, w, a, p)
}

#[test]
fn stand_recipe_requires_six_sticks_and_the_smooth_stone_slab_then_places_once() {
    let (mut life, mut w) = arena();
    let (mut a, p) = player(1, 0);
    for i in [0, 1, 2, 4, 6, 8] {
        a.pack.grid.slots[i] = Some(Stack::one(280));
    }
    a.pack.grid.slots[7] = Some(Stack::one(137));
    assert_ne!(a.pack.grid.result(true), Some(Stack::one(816)));
    a.pack.grid.slots[7] = Some(Stack {
        meta: 6,
        ..Stack::one(137)
    });
    assert_eq!(a.pack.grid.result(false), None);
    assert_eq!(a.pack.take_result(true, None), Some(Stack::one(816)));
    assert!(a.pack.grid.slots.iter().all(Option::is_none));
    a.pack.items.belt[0] = a.pack.cursor.take();
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(816)));
    assert_eq!(Stack::one(816).stack_limit(), Some(16));
    let site = stand_site(&p);
    for bad in [
        Aim {
            can_place: false,
            ..site
        },
        Aim {
            feet: point(10, 0),
            ..site
        },
        Aim {
            hit: Some(([0, Y - 1, -2], [1, Y, -2])),
            ..site
        },
        Aim {
            feet: point(0, -2),
            ..site
        },
    ] {
        life.act(&mut w, &mut a, bad, false, Some(Command::Use));
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(816)));
        assert!(life.entities.is_empty());
    }
    w.set(0, Y + 1, -2, Block::Stone);
    life.act(&mut w, &mut a, site, false, Some(Command::Use));
    assert!(life.entities.is_empty());
    w.set(0, Y + 1, -2, Block::Air);
    life.act(&mut w, &mut a, site, false, Some(Command::Use));
    assert!(a.pack.items.belt[0].is_none());
    assert_eq!(life.pick_egg(0), Some(Stack::one(816)));
    assert!(matches!(life.entities[0].body, Body::Creature(ArmorStand)));
}

#[test]
fn arrows_split_a_stand_on_contact_and_only_noncreative_shots_recover_the_frame() {
    for creative in [false, true] {
        let (mut l, mut w, _, _) = with_stand();
        assert_eq!(l.entities[0].health, 20);
        let stand = l.entities[0].id;
        let start = above(point(-1, -2), 1.);
        let arrow = l.launch_projectile(start, [1.3, 0., 0.], 262, Some(99));
        // Both a Creative shot and an Infinity shot have no recoverable shaft.
        l.drawn_arrows.insert(arrow, (false, false));
        l.arrow_flights.entry(arrow).or_default().creative_shot = creative;
        let mut l = reload(&l);
        ticks(&mut l, &mut w, point(6, 0), 2);
        assert!(!l.entities.iter().any(|e| e.id == stand));
        assert_eq!(
            l.entities
                .iter()
                .filter(|e| matches!(e.body, Body::Drop(s) if s.id == 816))
                .count(),
            usize::from(!creative)
        );
        assert!(l.ranged_kills.is_empty());
    }
}

#[test]
fn even_a_weak_explosion_breaks_a_stand_without_returning_the_frame() {
    let (mut l, mut w, _, _) = with_stand();
    let stand = l.entities[0].id;
    let blast = l.machines.detonate(&mut w, [1, Y, -2], 1, l.time);
    let amount = blast.damage(&mut w, l.entities[0].at);
    assert!((1..20).contains(&amount));
    l.apply_blast(&mut w, blast);
    assert_eq!(mob(&l, stand).health, 0);
    ticks(&mut l, &mut w, point(6, 0), 1);
    assert!(
        !l.entities
            .iter()
            .any(|e| matches!(e.body, Body::Drop(s) if s.id == 816))
    );
}

#[test]
fn a_stand_holds_six_real_pieces_and_only_projects_public_art() {
    let (mut life, mut w, mut a, mut p) = with_stand();
    let aim = stand_aim(&p, -0.20);
    let mut smith = Explorer {
        station: Station::Workshop([0; 3], crate::workshop::Kind::Smithing),
        ..Default::default()
    };
    smith.pack.grid.slots[..3].copy_from_slice(&[729, 311, 266].map(|i| Some(Stack::one(i))));
    let chest = smith.workshop().unwrap().result;
    let armor = [Stack::one(310), chest, Stack::one(312), Stack::one(313)];
    let variant = Stack {
        meta: 4,
        ..Stack::one(35)
    };
    for item in armor.into_iter().chain([variant]) {
        a.pack.items.belt[0] = Some(item);
        life.act(&mut w, &mut a, aim, false, Some(Command::Use));
        assert!(a.pack.items.belt[0].is_none());
        life = reload(&life);
    }
    let pile = Stack {
        count: 3,
        ..Stack::one(280)
    };
    a.pack.items.belt[0] = Some(pile);
    life.act(&mut w, &mut a, aim, false, Some(Command::Use));
    assert_eq!(a.pack.items.belt[0], Some(pile));
    p.sneaking = true;
    life.act_from(&mut w, &mut a, aim, false, Some(Command::Use), Some(&p));
    assert_eq!(a.pack.items.belt[0].unwrap().count, 2);
    let mut life = reload(&life);
    for observer in [p.feet, point(4, 0)] {
        let actor = &life.visible(observer)[0];
        assert!(actor.valid_for_play());
        let gear = actor.display_gear().unwrap();
        assert_eq!(gear.armor, armor.map(Stack::worn_appearance));
        assert_eq!(gear.hand(0), Some(variant));
        assert_eq!(gear.hand(1), Some(Stack::one(280)));
        let mut wrong = actor.clone();
        wrong.body = Body::Creature(Cow);
        wrong.form = Form::Natural;
        assert!(!wrong.valid_for_play());
    }
    assert_eq!(life.physical_stacks().count(), 6);
    a.pack.items.belt[0] = None;
    life.act_from(&mut w, &mut a, aim, false, Some(Command::Use), Some(&p));
    assert_eq!(life.entities[0].form.display_pose(), DisplayPose::Crouching);
    assert_eq!(life.physical_stacks().count(), 6);
    for _ in 0..3 {
        life.act_from(&mut w, &mut a, aim, false, Some(Command::Use), Some(&p));
    }
    p.sneaking = false;
    for (pitch, item) in [
        (0.08, armor[0]),
        (-0.20, chest),
        (-0.50, armor[2]),
        (-0.69, armor[3]),
        (-0.34, variant),
        (-0.34, Stack::one(280)),
    ] {
        life.act(
            &mut w,
            &mut a,
            stand_aim(&p, pitch),
            false,
            Some(Command::Use),
        );
        assert_eq!(a.pack.items.belt[0].take(), Some(item), "pitch {pitch}");
    }
    assert!(life.displays.is_empty());
    assert!(life.visible(p.feet)[0].display_gear().is_none());
}

#[test]
fn command_eggs_in_both_display_hands_remain_valid_for_peers_and_retrieval() {
    for kind in [ArmorStand, Mannequin] {
        let (mut life, mut w) = arena();
        let (mut a, mut p) = player(1, 0);
        p.yaw = 0.;
        let aim = stand_aim(&p, -0.2);
        assert!(life.place_display(
            &mut w,
            [0, Y, -2],
            kind,
            DisplayPose::Standing,
            p.yaw,
            std::iter::empty()
        ));
        for code in [
            crate::eggs::WITHER.meta,
            crate::eggs::DRAGON,
            LanternMoth.egg().unwrap().meta,
        ] {
            let egg = Stack {
                meta: u64::from(code),
                ..Stack::one(383)
            };
            assert!(crate::eggs::command_only(egg.meta));
            for hand in 0..2 {
                p.sneaking = hand == 1;
                a.pack.items.belt[0] = Some(egg);
                life.act_from(&mut w, &mut a, aim, false, Some(Command::Use), Some(&p));
                assert_eq!(a.pack.items.belt[0], None);
                life = reload(&life);
                let actors = life.visible(point(4, 0));
                assert_eq!(actors.len(), 1);
                assert!(actors[0].valid_for_play());
                let gear = actors[0].display_gear().unwrap();
                assert_eq!(gear.hand(hand), Some(egg));
                assert_eq!(gear.hand(1 - hand), None);
                assert_eq!(life.physical_stacks().count(), 1);
                p.sneaking = false;
                life.act_from(&mut w, &mut a, aim, false, Some(Command::Use), Some(&p));
                assert_eq!(a.pack.items.belt[0].take(), Some(egg));
                assert!(life.displays.is_empty());
                assert_eq!(life.physical_stacks().count(), 0);
            }
        }
    }
}

#[test]
fn display_hands_still_reject_unknown_egg_codes() {
    for code in [0_u16, 193, u16::MAX] {
        let gear: DisplayGear = serde_json::from_value(json!({
            "armor": [0, 0, 0, 0],
            "hands": [[383, code], null],
        }))
        .unwrap();
        assert!(!gear.valid());
    }
}

#[test]
fn a_display_preserves_a_named_sulfur_bucket_without_publishing_its_ticket() {
    use crate::travel::Dimension::Overworld;
    let (mut life, mut w, mut a, p) = with_stand();
    let aim = stand_aim(&p, -0.20);
    let bucket = life
        .library
        .seal_pond(
            &w,
            Stack::filled_sulfur_bucket(4, Some(Stack::one(46))),
            TagName::new("Cinder").unwrap(),
        )
        .unwrap();
    a.pack.items.belt[0] = Some(bucket);
    life.act(&mut w, &mut a, aim, false, Some(Command::Use));
    assert_eq!(a.pack.items.belt[0], None);
    let mut life = reload(&life);
    let actor = &life.visible(point(4, 0))[0];
    assert!(actor.valid_for_play());
    assert_eq!(actor.display_gear().unwrap().hand(0), Some(Stack::one(523)));
    assert!(Life::valid_books([(Overworld, &life)], [&a]));
    life.act(&mut w, &mut a, aim, false, Some(Command::Use));
    assert_eq!(a.pack.items.belt[0].take(), Some(bucket));
    assert_eq!(
        life.release_sulfur_cube(&mut w, [4, Y, 0], bucket),
        Some(325)
    );
    assert_eq!(life.name_for(life.next_id), Some("Cinder"));
    assert!(Life::valid_books([(Overworld, &life)], [&a]));
}

fn packed_box(life: &mut Life, w: &World) -> Stack {
    let pos = [1, Y, 0];
    life.register_shulker(w, pos, Block::from_launch_id(4337).unwrap());
    life.environment.chests.get_mut(&pos).unwrap()[0] = Some(Stack::one(264));
    life.detach_shulker(pos, Block::Air, pos);
    let Body::Drop(packed) = life.entities.pop().unwrap().body else {
        panic!()
    };
    assert!(packed.has_payload());
    packed
}

#[test]
fn a_checkpoint_after_an_anchor_blast_keeps_equipment_until_the_next_death_pass() {
    use crate::{migration::validate_world, travel::Dimension::Overworld};
    let (mut life, mut w, mut a, p) = with_stand();
    let stand = life.entities[0].id;
    let packed = packed_box(&mut life, &w);
    a.pack.items.belt[0] = Some(packed);
    life.act(
        &mut w,
        &mut a,
        stand_aim(&p, -0.2),
        false,
        Some(Command::Use),
    );
    assert!(a.pack.items.belt[0].is_none());
    a.mode = Mode::Creative;
    w.set(1, Y, -2, Block::RespawnAnchor1);
    let anchor = Aim {
        feet: point(1, 0),
        hit: Some(([1, Y, -2], [1, Y, -1])),
        ..stand_aim(&p, -0.5)
    };
    life.act(&mut w, &mut a, anchor, false, Some(Command::Use));
    assert_eq!(mob(&life, stand).health, 0);
    let check =
        |l: &Life| validate_world(Overworld, l, &Default::default(), [&a].into_iter()).unwrap();
    check(&life);
    let mut life = reload(&life);
    check(&life);
    assert_eq!(life.displays[&stand].stacks().collect::<Vec<_>>(), [packed]);
    ticks(&mut life, &mut w, anchor.feet, 1);
    assert!(!life.displays.contains_key(&stand));
    assert_eq!(
        life.entities
            .iter()
            .filter(|e| matches!(e.body, Body::Drop(s) if s == packed))
            .count(),
        1
    );
    check(&reload(&life));
}

#[test]
fn an_equipped_stand_waits_for_both_sides_of_a_chunk_boundary_before_falling() {
    use rustcraft_voxel::{ChunkPos, Column};

    let (mut life, mut w, mut a, p) = with_stand();
    let stand = life.entities[0].id;
    let packed = packed_box(&mut life, &w);
    let gear = [Stack::one(310), packed];
    let aim = stand_aim(&p, -0.2);
    for piece in gear {
        a.pack.items.belt[0] = Some(piece);
        life.act(&mut w, &mut a, aim, false, Some(Command::Use));
        assert!(a.pack.items.belt[0].is_none());
    }

    // After a ram, the center and part of the base can be in different columns.
    let at = [15.875, Y as f32, -1.5];
    life.entities[0].at = at;
    let east = ChunkPos::at(16, -2);
    w.unload(east);
    for _ in 0..3 {
        life.time += 1;
        life.prepare_mobs(&mut w, &[Observer::at(p.feet)], life.night());
        assert!(w.loaded(east).is_none());
        assert_eq!(mob(&life, stand).at, at);
    }
    let mut life = reload(&life);
    assert_eq!(life.displays[&stand].stacks().collect::<Vec<_>>(), gear);

    w.install(east, Column::empty_for(w.generator()));
    w.set(15, Y - 3, -2, Block::Stone);
    w.set(15, Y - 1, -2, Block::Air);
    ticks(&mut life, &mut w, p.feet, 2);
    assert_eq!(mob(&life, stand).at, at);
    w.set(16, Y - 1, -2, Block::Air);
    ticks(&mut life, &mut w, p.feet, 10);
    assert_eq!(mob(&life, stand).at, [at[0], (Y - 2) as f32, at[2]]);
    assert_eq!(life.displays[&stand].stacks().collect::<Vec<_>>(), gear);
}

#[test]
fn two_taps_drop_the_stand_and_private_contents_once_after_falling_and_reloading() {
    use crate::travel::Dimension::Overworld;
    let (mut life, mut w, mut a, p) = with_stand();
    let aim = stand_aim(&p, -0.20);
    let packed = packed_box(&mut life, &w);
    a.pack.items.belt[0] = Some(packed);
    a.mode = Mode::Creative;
    life.act(&mut w, &mut a, aim, false, Some(Command::Use));
    assert!(a.pack.items.belt[0].is_none());
    assert_eq!(
        life.visible(p.feet)[0].display_gear().unwrap().hand(0),
        Some(Stack::one(4337))
    );
    let check =
        |l: &Life, a: &Explorer| Life::check_custody([(Overworld, l)].into_iter(), [a].into_iter());
    check(&life, &a).unwrap();
    a.pack.items.belt[0] = Some(packed);
    assert!(check(&life, &a).is_err());
    a.pack.items.belt[0] = None;
    a.mode = Mode::Survival;
    w.set(0, Y - 5, -2, Block::Stone);
    w.set(0, Y - 1, -2, Block::Air);
    ticks(&mut life, &mut w, p.feet, 3);
    assert!(life.entities[0].at[1] < Y as f32);
    let mut life = reload(&life);
    ticks(&mut life, &mut w, p.feet, 10);
    assert_eq!(life.entities[0].at[1], (Y - 4) as f32);
    let mut aim = aim;
    aim.feet[1] -= 4.;
    life.act(&mut w, &mut a, aim, false, Some(Command::Attack));
    ticks(&mut life, &mut w, aim.feet, 6);
    life.act(&mut w, &mut a, aim, false, Some(Command::Attack));
    assert_eq!(life.entities.len(), 1);
    let mut life = reload(&life);
    life.act(&mut w, &mut a, aim, false, Some(Command::Attack));
    assert!(life.displays.is_empty());
    assert_eq!(life.entities.len(), 2);
    for stack in [packed, Stack::one(816)] {
        assert_eq!(
            life.entities
                .iter()
                .filter(|e| matches!(e.body, Body::Drop(s) if s == stack))
                .count(),
            1
        );
    }
    check(&reload(&life), &a).unwrap();
    assert_eq!(a.journal.kills, 0);
}

#[test]
fn malformed_display_gear_is_never_admitted_to_a_checkpoint() {
    use crate::travel::Dimension::Overworld;
    let (mut life, mut w, mut a, p) = with_stand();
    a.pack.items.belt[0] = Some(Stack::one(310));
    life.act(
        &mut w,
        &mut a,
        stand_aim(&p, -0.20),
        false,
        Some(Command::Use),
    );
    let saved = json!(life);
    let mut wrong = saved.clone();
    wrong["displays"][0][1]["slots"][0] = json!(Stack::one(313));
    assert!(serde_json::from_value::<Life>(wrong).is_err());
    for (velocity, falling) in [
        ([1.5, 0.4, 1.5], 0),
        ([0., -0.51, 0.], 0),
        ([0., 0.41, 0.], 0),
        ([1., 0.4, 0.], 1),
    ] {
        let mut invalid = saved.clone();
        invalid["displays"][0][1]["recoil"] = json!(velocity);
        invalid["displays"][0][1]["falling"] = json!(falling);
        assert!(serde_json::from_value::<Life>(invalid).is_err());
    }
    let mut duplicate = saved.clone();
    duplicate["displays"]
        .as_array_mut()
        .unwrap()
        .push(saved["displays"][0].clone());
    assert!(serde_json::from_value::<Life>(duplicate).is_err());
    let mut orphan = saved;
    orphan["entities"] = json!([]);
    let orphan = serde_json::from_value::<Life>(orphan).unwrap();
    assert!(Life::check_actors([(Overworld, &orphan)].into_iter()).is_err());
}

#[test]
fn a_dispenser_places_a_stand_once_and_preserves_a_blocked_item() {
    let (mut life, mut w) = arena();
    let device = [0, Y, 1];
    let lever = [0, Y + 1, 1];
    for (pos, b) in [(device, Block::Dispenser), (lever, Block::Lever)] {
        w.set(pos[0], pos[1], pos[2], b);
        life.machines.edit(&mut w, pos, [0., 0., -1.], [0, -1, 0]);
    }
    for _ in 0..2 {
        assert!(life.machines.load_dispenser(&mut w, device, 816, 0, 16));
        life.machines.interact(&mut w, lever, 0);
        ticks(&mut life, &mut w, point(0, 4), 5);
        life.machines.interact(&mut w, lever, 0);
        ticks(&mut life, &mut w, point(0, 4), 5);
    }
    assert_eq!(life.entities.len(), 2);
    assert!(matches!(life.entities[0].body, Body::Creature(ArmorStand)));
    assert!(matches!(life.entities[1].body, Body::Drop(s) if s == Stack::one(816)));
}

#[test]
fn a_stand_fits_against_a_side_and_settles_on_a_lower_slab() {
    let (mut life, mut w) = arena();
    let (mut a, mut p) = player(17, 0);
    p.yaw = 0.62;
    a.pack.items.belt[0] = Some(Stack::one(816));
    let mut aim = stand_site(&p);
    w.set(0, Y + 1, -3, Block::Stone);
    aim.hit = Some(([0, Y + 1, -3], [0, Y, -3]));
    life.act_from(&mut w, &mut a, aim, false, Some(Command::Use), Some(&p));
    assert!(life.entities.is_empty());
    w.set(0, Y, -3, Block::Stone);
    w.set(0, Y - 1, -2, Block::Slab);
    aim.hit = Some(([0, Y, -3], [0, Y, -2]));
    life.act_from(&mut w, &mut a, aim, false, Some(Command::Use), Some(&p));
    assert!(a.pack.items.belt[0].is_none());
    let mut life = reload(&life);
    ticks(&mut life, &mut w, p.feet, 5);
    assert_eq!(life.entities[0].at, [0.5, Y as f32 - 0.5, -1.5]);
    assert_eq!(
        life.entities[0].form,
        Form::Display {
            pose: DisplayPose::Standing,
            yaw: 160
        }
    );
}

#[test]
fn a_dispenser_uses_empty_armor_slots_only() {
    let (mut life, mut w) = arena();
    let device = [0, Y, 1];
    let lever = [0, Y + 1, 1];
    for (pos, b) in [(device, Block::Dispenser), (lever, Block::Lever)] {
        w.set(pos[0], pos[1], pos[2], b);
        life.machines.edit(&mut w, pos, [0., 0., -1.], [0, -1, 0]);
    }
    for id in [816, 310, 298, 311] {
        assert!(life.machines.load_dispenser(&mut w, device, id, 0, 1));
        for _ in 0..2 {
            life.machines.interact(&mut w, lever, 0);
            ticks(&mut life, &mut w, point(0, 4), 5);
        }
        life = reload(&life);
    }
    let residents = life.visible(point(0, 4));
    assert_eq!(residents[0].display_gear().unwrap().armor, [310, 311, 0, 0]);
    assert_eq!(residents.len(), 2);
    assert!(matches!(residents[1].body, Body::Drop(s) if s == Stack::one(298)));
}
