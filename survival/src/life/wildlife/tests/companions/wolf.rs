use super::*;

#[test]
fn wet_fur_waits_for_landing_and_retains_each_shake_frame_on_reload() {
    let (base, mut w) = arena();
    let (owner, p) = player(74, 4);
    for young in [false, true] {
        let mut life = base.clone();
        let id = add(&mut life, Wolf, 0, 0);
        if young {
            life.entities[0].body = Body::Young(Wolf);
        }
        life.environment.owner.insert(id, owner.owner);
        life.environment.sitting.insert(id);
        w.set(0, Y, 0, Block::Water);
        life.tick_players(&mut w, [(&owner, &p)]);
        assert!(view(&life, id).wolf_wet());
        assert_eq!(view(&life, id).wolf_shake(), None);
        life.command_pet(id);
        assert!(view(&life, id).wolf_wet());
        life.command_pet(id);
        w.set(0, Y, 0, Block::Air);
        life.entities[0].at[1] += 2.;
        life.tick_players(&mut w, [(&owner, &p)]);
        assert_eq!(view(&life, id).wolf_shake(), None);
        life.entities[0].at = point(0, 0);
        for age in 0..=41 {
            life.tick_players(&mut w, [(&owner, &p)]);
            if matches!(age, 0 | 17 | 40) {
                life = reload(&life);
            }
            let copy = view(&life, id);
            assert_eq!(copy.wolf_shake(), (age < 41).then_some(age));
            assert_eq!(copy.wolf_wet(), age < 41);
            assert!(copy.seated());
        }
        for block in [Block::Water, Block::Air, Block::Water] {
            life.entities[0].at = point(0, 0);
            w.set(0, Y, 0, block);
            life.tick_players(&mut w, [(&owner, &p)]);
            assert!(view(&life, id).wolf_wet());
            assert_eq!(
                view(&life, id).wolf_shake(),
                (block == Block::Air).then_some(0)
            );
        }
    }
}

#[test]
fn rain_wets_only_exposed_wolves() {
    let mut w = World::new(79);
    let mut life = Life::default();
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    life.tick(&mut w, &[]);
    life.environment.weather = crate::environment::Weather::Thunder;
    for x in 0..=2 {
        w.set(x, Y - 1, 0, Block::Stone);
    }
    w.set(2, Y + 3, 0, Block::Stone);
    let exposed = add(&mut life, Wolf, 0, 0);
    let covered = add(&mut life, Wolf, 2, 0);
    life.tick(&mut w, &[point(-4, 0)]);
    assert!(view(&life, exposed).wolf_wet());
    assert!(!view(&life, covered).wolf_wet());
}

#[test]
fn beg_looks_at_the_closest_visible_hand_without_steering_or_consuming() {
    let (base, mut w) = arena();
    let (mut a, mut p) = player(83, 8);
    let (guest, q) = player(84, -7);
    for food in [352, 363, 424, 296] {
        for sitting in [false, true] {
            let mut life = base.clone();
            let id = add(&mut life, Wolf, 0, 0);
            if sitting {
                life.environment.owner.insert(id, a.owner);
                life.environment.sitting.insert(id);
            }
            a.pack.items.belt[0] = Some(Stack::one(food));
            p.feet = point(8, 0);
            p.feet[0] += 0.01;
            life.tick_players(&mut w, [(&a, &p)]);
            assert!(!view(&life, id).wolf_begging());
            life.entities[0].at = point(0, 0);
            p.feet = point(8, 0);
            life.tick_players(&mut w, [(&a, &p), (&guest, &q)]);
            assert!(!view(&life, id).wolf_begging());
            life.entities[0].at = point(0, 0);
            w.set(3, Y, 0, Block::Stone);
            w.set(3, Y + 1, 0, Block::Stone);
            life.tick_players(&mut w, [(&a, &p)]);
            assert!(!view(&life, id).wolf_begging());
            w.set(3, Y, 0, Block::Air);
            w.set(3, Y + 1, 0, Block::Air);
            life.entities[0].at = point(0, 0);
            life.tick_players(&mut w, [(&a, &p)]);
            let copy = view(&reload(&life), id);
            assert_eq!(copy.wolf_begging(), food != 296);
            assert_eq!(copy.seated(), sitting);
            assert_ne!(life.brains[&id].plan.goal, Goal::Follow);
            if food != 296 {
                assert!(copy.aim_pitch().unwrap() > 0.);
            }
            assert_eq!(a.pack.items.belt[0], Some(Stack::one(food)));
            a.pack.items.belt[0] = None;
            life.tick_players(&mut w, [(&a, &p)]);
            assert!(!view(&life, id).wolf_begging());
        }
    }
}

#[test]
fn poses_do_not_alias_voice_coat_collar_gear_or_other_pets() {
    let (mut life, _) = arena();
    let id = add(&mut life, Wolf, 0, 0);
    let cat = add(&mut life, Cat, 1, 0);
    life.entities[0].fleece = (7 << 5) | 8;
    life.environment.owner.insert(id, 91);
    let raw = mob(&life, id).kit;
    for dye in 0..16 {
        life.families.collars.insert(id, dye);
        for elapsed in 0..=40 {
            let mut copy = view(&life, id).with_wolf_pose(false, Some(elapsed), true, true);
            copy.kit = MobKit::try_from(u32::from(copy.kit)).unwrap();
            assert_eq!(copy.collar_dye(), Some(dye));
            assert_eq!(copy.fleece, (7 << 5) | 16 | 8);
            assert_eq!(copy.wolf_shake(), Some(elapsed));
            assert!(copy.wolf_wet() && copy.wolf_angry() && copy.wolf_begging());
        }
    }
    assert_eq!(mob(&reload(&life), id).kit, raw);
    let other = view(&life, cat).with_wolf_pose(true, Some(1), true, true);
    assert!(!other.wolf_wet() && !other.wolf_begging() && !other.wolf_angry());
    assert_eq!(other.kit, mob(&life, cat).kit);
}
