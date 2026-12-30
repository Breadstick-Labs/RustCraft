use super::*;

const ORIGIN: Point = [4.5, 116., 8.5];

#[test]
fn distant_powder_must_intersect_the_body_before_conversion() {
    for edge in [262145, -262145, 1025, -1025] {
        let mut w = World::new(11241);
        w.set(edge, 117, 8, Block::PowderSnow);
        w.set(8, 117, edge, Block::PowderSnow);
        for (gap, contact) in [(0.3125, false), (0.28125, true)] {
            let outside = edge as f32 - gap;
            for at in [[outside, 116., 8.5], [8.5, 116., outside]] {
                let mob = Mob::unowned(Skeleton, at, false);
                assert_eq!(mob.touches_powder(&w), contact, "{at:?}");
            }
        }
    }
}

#[test]
fn powder_contact_checks_restored_edges_without_loading_a_neighbor() {
    let (_, mut w, _) = archer_arena(Skeleton);
    let edge = rustcraft_voxel::ChunkPos { x: 1, z: 0 };
    w.set(16, 117, 8, Block::PowderSnow);
    w.unload(edge);
    for (x, expected) in [(15.7, false), (15.71, true)] {
        let m = Mob::unowned(Skeleton, [x, 116., 8.5], false);
        assert_eq!(m.touches_powder(&w), expected);
        assert_eq!(w.loaded_positions().count(), 1);
    }
}

#[test]
fn a_stray_cannot_inherit_a_skeletons_pending_release() {
    let (mut l, mut w, id) = archer_arena(Skeleton);
    let player = [14.5, 116., 8.5];
    l.alarm(id, 0, player);
    for _ in 0..20 {
        l.entities[0].at = ORIGIN;
        l.tick(&mut w, &[player]);
    }
    let brain = &l.brains[&id];
    assert!(brain.freeze_ticks.is_none());
    assert_eq!(brain.bow.as_ref().unwrap().draw, Some(DRAW - 1));
    let old = serde_json::to_value(&l).unwrap();
    assert!(old["brains"][id.to_string()].get("freeze_ticks").is_none());
    let mut dry: Life = serde_json::from_value(old).unwrap();
    dry.tick(&mut w, &[player]);
    assert!(dry.brains[&id].release.is_some());

    l.entities[0].at = ORIGIN;
    w.set(4, 116, 8, Block::PowderSnow);
    l.brains.get_mut(&id).unwrap().freeze_ticks = Some(441);
    l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    l.tick(&mut w, &[player]);
    let brain = &l.brains[&id];
    assert_eq!(brain.kind, Stray);
    assert!(brain.freeze_ticks.is_none() && brain.alarm.is_none() && brain.release.is_none());
    assert!(
        !l.entities
            .iter()
            .any(|e| matches!(e.body, Body::Missile { arrow: true, .. }))
    );
}

fn step(l: &mut Life, w: &mut World, x: f32) {
    l.entities[0].at = [x, ORIGIN[1], ORIGIN[2]];
    l.time += 1;
    l.wildlife_step(w, &[Observer::at(WATCHER)]);
}

#[test]
fn skeletons_change_in_powder_snow_with_full_health_and_their_current_kit() {
    let armor = MobKit::default()
        .with_armor(0, ArmorMaterial::Iron)
        .with_armor(1, ArmorMaterial::Gold)
        .with_armor(2, ArmorMaterial::Chain)
        .with_armor(3, ArmorMaterial::Diamond)
        .with_left_handed(true);
    for kit in [
        MobKit::default(),
        armor.with_weapon(Weapon::Bare),
        armor.with_weapon(Weapon::Bow),
        armor.with_weapon(Weapon::IronSword),
    ] {
        let (mut l, mut w, id) = archer_arena(Skeleton);
        let count = w.loaded_positions().count();
        l.entities[0].health = 11;
        // Leather from the first tick permits the shaking phase to start.
        l.entities[0].kit = MobKit::default().with_armor(0, ArmorMaterial::Leather);
        w.set(4, 116, 8, Block::PowderSnow);
        for t in 1..=442 {
            if t == 440 {
                l.entities[0].kit = kit;
            }
            if matches!(t, 2 | 139..=141 | 439..=442) {
                l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            }
            step(&mut l, &mut w, ORIGIN[0]);
            let e = &l.entities[0];
            let kind = if t < 441 { Skeleton } else { Stray };
            assert_eq!(e.id, id);
            assert!(matches!(e.body, Body::Creature(k) if k == kind), "{t}");
            assert_eq!(l.brains[&id].kind, kind);
            assert_eq!(e.health, if t < 441 { 11 } else { Stray.max_hp() });
            assert_eq!(e.form == Form::Transforming, (140..441).contains(&t), "{t}");
            if t >= 440 {
                assert_eq!(e.kit, kit);
                assert_eq!(e.weapon(), kit.weapon(Skeleton));
            }
            assert_eq!(w.loaded_positions().count(), count);
        }
    }
}

#[test]
fn only_leaving_powder_snow_cancels_a_skeletons_final_conversion_tick() {
    let (mut l, mut w, id) = archer_arena(Skeleton);
    // Only the head overlaps. Save just before conversion.
    w.set(4, 117, 8, Block::PowderSnow);
    for _ in 0..440 {
        step(&mut l, &mut w, ORIGIN[0]);
    }
    assert_eq!(l.brains[&id].freeze_ticks, Some(441));
    assert_eq!(l.entities[0].form, Form::Transforming);
    let saved = serde_json::to_vec(&l).unwrap();
    for slot in 0..4 {
        let mut armored: Life = serde_json::from_slice(&saved).unwrap();
        armored.entities[0].kit = armored.entities[0]
            .kit
            .with_armor(slot, ArmorMaterial::Leather);
        step(&mut armored, &mut w, ORIGIN[0]);
        assert!(matches!(armored.entities[0].body, Body::Creature(Stray)));
        assert_eq!(armored.entities[0].kit.armor(slot), ArmorMaterial::Leather);
    }
    l = serde_json::from_slice(&saved).unwrap();
    w.set(4, 117, 8, Block::Air);
    step(&mut l, &mut w, ORIGIN[0]);
    assert!(matches!(l.entities[0].body, Body::Creature(Skeleton)));
    assert_ne!(l.entities[0].form, Form::Transforming);
    assert!(l.brains[&id].freeze_ticks.is_none());

    // A reset tracker starts one tick behind a fresh spawn.
    w.set(4, 117, 8, Block::PowderSnow);
    for t in 1..=442 {
        step(&mut l, &mut w, ORIGIN[0]);
        let e = &l.entities[0];
        assert_eq!(matches!(e.body, Body::Creature(Stray)), t == 442, "{t}");
        assert_eq!(e.form == Form::Transforming, (141..442).contains(&t), "{t}");
    }
}

#[test]
fn only_active_skeletons_count_body_overlap_with_powder_snow() {
    for (kind, x) in [
        (Skeleton, 4.7),
        (Skeleton, 4.71),
        (Stray, 4.71),
        (Bogged, 4.71),
        (Parched, 4.71),
        (Creature::WitherSkeleton, 4.71),
    ] {
        let (mut l, mut w, _) = archer_arena(kind);
        w.set(5, 116, 8, Block::PowderSnow);
        for _ in 0..440 {
            step(&mut l, &mut w, x);
        }
        for _ in 0..20 {
            l.time += 1;
            l.wildlife_step(&mut w, &[]);
        }
        assert!(matches!(l.entities[0].body, Body::Creature(k) if k == kind));
        step(&mut l, &mut w, x);
        let expected = if kind == Skeleton && x > 4.7 {
            Stray
        } else {
            kind
        };
        assert!(matches!(l.entities[0].body, Body::Creature(k) if k == expected));
    }
}
