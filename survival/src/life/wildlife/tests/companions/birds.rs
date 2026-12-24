use super::*;

#[test]
fn all_imitation_calls_are_typed_and_projection_preserves_real_equipment() {
    let mut life = Life::default();
    let id = add(&mut life, Parrot, 0, 0);
    let e = &mut life.entities[0];
    e.fleece = 4;
    e.kit = MobKit::default().with_left_handed(true);
    let kit = e.kit;
    assert_eq!(view(&life, id).parrot_imitation(), None);
    for call in ParrotCall::ALL {
        for side in [None, Some(true), Some(false)] {
            let mut e = view(&life, id).with_parrot_pose(true, side, Some(call));
            e.kit = MobKit::try_from(u32::from(e.kit)).unwrap();
            assert_eq!(e.parrot_imitation(), Some(call));
            assert_eq!(e.parrot_shoulder(), side);
            assert_eq!(e.parrot_dancing(), side.is_none());
            assert!(e.kit.left_handed());
            assert_eq!(e.fleece, 4);
            e.health = 0;
            assert_eq!(e.parrot_imitation(), None);
            assert_eq!(e.parrot_shoulder(), None);
            assert!(!e.parrot_dancing());
        }
    }
    assert_eq!(mob(&life, id).kit, kit);
    let invalid = view(&life, id).with_parrot_pose(false, None, Some(ParrotCall::Mob(Wolf)));
    assert_eq!(invalid.parrot_imitation(), None);
    let cow = add(&mut life, Cow, 0, 0);
    let other = view(&life, cow).with_parrot_pose(true, Some(true), Some(ParrotCall::EnderDragon));
    assert_eq!(other.kit, mob(&life, cow).kit);
    assert_eq!(other.parrot_shoulder(), None);
}

fn listen(life: &mut Life, w: &mut World) {
    life.wildlife_step(w, &[Observer::at(point(0, -5))]);
    life.time += 1;
}

#[test]
fn mimicry_is_audible_through_walls_and_uses_snapshot_bounds_and_infection() {
    let (base, mut w) = arena();
    w.set(2, Y, 0, Block::Stone);
    for (source, x, infected, expected) in [
        (Zombie, 20.5, false, Some(ParrotCall::Mob(Zombie))),
        (Zombie, 20.6, false, None),
        (Zombie, 4., true, Some(ParrotCall::ZombieVillager)),
        (Frostbite, 4., false, Some(ParrotCall::Mob(Frostbite))),
        (Enderman, 4., false, None),
        (SkeletonHorse, 4., false, None),
    ] {
        let mut life = base.clone();
        let id = add(&mut life, Parrot, 0, 0);
        add(&mut life, source, 4, 0);
        life.entities[1].at[0] = 0.5 + x;
        life.entities[1].fleece = u8::from(infected);
        outcome(&mut life, mix(id), 800, true);
        let start = life.time;
        listen(&mut life, &mut w);
        assert_eq!(
            view(&life, id).parrot_imitation(),
            expected,
            "{source:?} {x}"
        );
        let mut life = reload(&life);
        life.time = start + 7;
        assert_eq!(view(&life, id).parrot_imitation(), expected);
        life.time += 1;
        assert_eq!(view(&life, id).parrot_imitation(), None);
    }
}

#[test]
fn dragon_fight_is_a_distinct_voice_only_while_alive_and_nearby() {
    let (base, mut w) = arena();
    for (alive, x, expected) in [(true, 5, true), (true, 40, false), (false, 5, false)] {
        let mut life = base.clone();
        let bird = add(&mut life, Parrot, 0, 0);
        let mut dragon = crate::dragon::Dragon::new(7);
        dragon.position = point(x, 0);
        if !alive {
            dragon.health = 0;
        }
        life.encounter.dragon = Some(dragon);
        outcome(&mut life, mix(bird), 800, true);
        listen(&mut life, &mut w);
        assert_eq!(
            view(&life, bird).parrot_imitation(),
            expected.then_some(ParrotCall::EnderDragon)
        );
    }
}

#[test]
fn dance_follows_a_real_start_event_until_stopped_or_out_of_range() {
    let (base, mut w) = arena();
    let p = [0, Y, 0];
    for (range, age, expected) in [(3.45, 0, true), (3.46, 0, false), (2., 3, false)] {
        let mut life = base.clone();
        let id = add(&mut life, Parrot, 0, 0);
        life.time += 10;
        let at = [0.5, Y as f32 + 0.5, 0.5 + range];
        life.entities[0].at = at;
        w.set(0, Y, 0, Block::Jukebox);
        life.furnishings.records.insert(
            p,
            crate::furnishings::Record {
                disc: 2256,
                started: life.time - age,
            },
        );
        listen(&mut life, &mut w);
        assert_eq!(view(&life, id).parrot_dancing(), expected);
        let mut life = reload(&life);
        life.entities[0].at = at;
        life.time += 30;
        listen(&mut life, &mut w);
        assert_eq!(view(&life, id).parrot_dancing(), expected);
        life.entities[0].at = point(5, 0);
        listen(&mut life, &mut w);
        assert!(!view(&life, id).parrot_dancing());
        life.entities[0].at = point(2, 0);
        listen(&mut life, &mut w);
        assert!(!view(&life, id).parrot_dancing());
        life.furnishings.records.get_mut(&p).unwrap().started = life.time;
        listen(&mut life, &mut w);
        assert!(view(&life, id).parrot_dancing());
        w.set(0, Y, 0, Block::Air);
        listen(&mut life, &mut w);
        assert!(!view(&life, id).parrot_dancing());
    }
}
