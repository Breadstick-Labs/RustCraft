use super::*;

fn crosses(e: &Entity, age: u32, side: f32, height: f32) -> bool {
    let target = ProjectileTarget::new(e, &Default::default()).unwrap();
    let mut shot = Sweep::new([side, height, 4.], [0., 0., -8.], age, None);
    target.test(&mut shot, None);
    shot.hit == Some(BodyHit::Creature(e.id))
}

#[test]
fn fast_shots_clip_each_creature_at_its_own_edges() {
    for (body, radius, height) in [
        (Body::Creature(Creature::Villager), 0.3, 1.95),
        (Body::Young(Creature::Villager), 0.245, 0.98),
        (Body::Creature(Creature::Vex), 0.2, 0.8),
        (Body::Creature(Creature::Skeleton), 0.3, 1.99),
        (Body::Creature(Creature::Breeze), 0.3, 1.77),
        (Body::Young(Creature::GlowSquid), 0.25, 0.5),
        (Body::Creature(Creature::Turtle), 0.6, 0.4),
    ] {
        let mut l = Life::default();
        l.entity([0.; 3], body, 1);
        let e = &l.entities[0];
        for (age, extra) in [
            (0, 0.),
            (1, 0.),
            (2, 0.05),
            (6, 0.25),
            (7, 0.30),
            (120, 0.30),
        ] {
            let side = radius + extra;
            let top = height + extra;
            assert!(
                crosses(e, age, side - 0.001, top - 0.001),
                "{body:?} age {age}"
            );
            assert!(crosses(e, age, -side + 0.001, -extra + 0.001));
            assert!(!crosses(e, age, side + 0.001, height * 0.5));
            assert!(!crosses(e, age, -side - 0.001, height * 0.5));
            assert!(!crosses(e, age, 0., top + 0.001));
            assert!(!crosses(e, age, 0., -extra - 0.001));
        }
    }
}

#[test]
fn changing_cube_sizes_move_the_arrow_contact_surface() {
    let mut l = Life::default();
    l.entity([0.; 3], Body::Creature(Creature::Slime), 4);
    let e = &mut l.entities[0];
    for size in [4, 1, 3, 2] {
        assert!(e.set_cube_size(size));
        let span = 0.52 * f32::from(size);
        assert!(crosses(e, 0, span * 0.5 - 0.001, span - 0.001));
        assert!(!crosses(e, 0, span * 0.5 + 0.001, 0.1));
        assert!(!crosses(e, 0, 0., span + 0.001));
    }
}

#[test]
fn a_short_throw_cannot_step_over_a_villager() {
    for offset in [0., 1.1] {
        let mut l = Life::default();
        let mut w = World::with_generator(1, rustcraft_voxel::Generator::FurnishedEnd);
        l.spawn_creature([0.33, 116., offset], Creature::Villager);
        let egg = l.throw_item([0., 116.7, 0.], [1., 0., 0.], 344, Some(99));
        l.tick(&mut w, &[[3., 116., 0.]]);
        assert_eq!(
            l.entities.iter().any(|e| e.id == egg && e.health > 0),
            offset > 0.
        );
    }
}

#[test]
fn a_returned_pearl_uses_loaded_room_on_the_incoming_side_only() {
    let mut w = World::with_generator(57, rustcraft_voxel::Generator::Void);
    let hit = [15.9999, 116., 8.5];
    let start = [15.9, 116., 8.5];
    w.set(15, 115, 8, Block::Stone);
    let near = pearl_arrival(&w, start, hit, true).unwrap();
    assert!((15.5..=15.7).contains(&near[0]));
    assert_eq!(pearl_arrival(&w, hit, hit, true), None);
    assert_eq!(pearl_arrival(&w, [16.1, 116., 8.5], hit, true), None);
    assert_eq!(w.loaded_count(), 1);
    w.set(16, 115, 8, Block::Stone);
    assert_eq!(pearl_arrival(&w, start, hit, true), Some(hit));
    w.set(16, 116, 8, Block::Stone);
    assert_eq!(pearl_arrival(&w, start, hit, true), Some(near));
    w.set(15, 117, 8, Block::Stone);
    assert_eq!(pearl_arrival(&w, start, hit, true), None);
}
