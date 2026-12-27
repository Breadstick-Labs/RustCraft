use super::*;

#[test]
fn the_jukebox_uses_the_center_and_stops_at_the_end_of_the_record() {
    let (base, mut w) = arena();
    let pos = [0, Y, 0];
    w.set(0, Y, 0, Block::Jukebox);
    for origin in [0., 0.5] {
        for sign in [-1., 1.] {
            for diagonal in [false, true] {
                for distance in [2.99, 3.01, 3.45, 3.459, 3.461] {
                    let mut l = base.clone();
                    let id = add(&mut l, Parrot, 0, 0);
                    let delta = sign * distance
                        / if diagonal {
                            std::f32::consts::SQRT_2
                        } else {
                            1.
                        };
                    let at = [
                        origin + delta,
                        Y as f32 + 0.5,
                        origin + if diagonal { delta } else { 0. },
                    ];
                    let expected = (at[0] - 0.5).hypot(at[2] - 0.5) < 3.46;
                    l.entities[0].at = at;
                    l.furnishings.records.insert(
                        pos,
                        crate::furnishings::Record {
                            disc: 2256,
                            started: 0,
                        },
                    );
                    listen(&mut l, &mut w);
                    assert_eq!(view(&l, id).parrot_dancing(), expected, "{at:?}");
                    let mut l = reload(&l);
                    l.time = 2399;
                    l.entities[0].at = at;
                    listen(&mut l, &mut w);
                    assert_eq!(view(&l, id).parrot_dancing(), expected);
                    l.entities[0].at = at;
                    listen(&mut l, &mut w);
                    assert!(!view(&l, id).parrot_dancing());
                }
            }
        }
    }
}

#[test]
fn shoulders_listen_with_the_carriers_bounds_instead_of_the_birds() {
    let (mut perched, mut w, owner, p, ids) = ready(1);
    perched.tick_players(&mut w, [(&owner, &p)]);
    assert_eq!(perched.shoulder_ids().next(), Some(ids[0]));
    let (mut resting, _) = arena();
    let id = add(&mut resting, Parrot, 0, 0);
    resting.environment.owner.insert(id, owner.owner);
    resting.environment.sitting.insert(id);
    assert_eq!(id, ids[0]);
    w.set(2, Y, 0, Block::Stone);
    for (kind, x, y, perch, land) in [
        (Zombie, 20., 0., true, true),
        (Zombie, 20.575, 0., true, false),
        (Zombie, 20.61, 0., false, false),
        (Zombie, 4., 21.7, true, false),
        (Zombie, 4., 21.81, false, false),
        (Illusioner, 4., 0., true, true),
        (Enderman, 4., 0., false, false),
    ] {
        for (on_shoulder, base, expected) in [(true, &perched, perch), (false, &resting, land)] {
            let mut l = reload(base);
            add(&mut l, kind, 4, 0);
            l.entities.last_mut().unwrap().at = [0.5 + x, Y as f32 + y, 0.5];
            outcome(&mut l, mix(id), 800, true);
            l.wildlife_step(&mut w, &[Observer::new(&owner, &p)]);
            let frame = l.visible(p.feet);
            let e = frame.iter().find(|e| e.id == id).unwrap();
            assert_eq!(e.parrot_shoulder().is_some(), on_shoulder);
            assert_eq!(
                e.parrot_imitation(),
                expected.then_some(ParrotCall::Mob(kind)),
                "{kind:?} {x} {y} {on_shoulder}"
            );
        }
    }
}

#[test]
fn a_cookie_credits_the_feeder_exactly_once_even_if_the_bird_belonged_to_someone_else() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, Parrot, 0, -2);
    let (mut guest, p) = player(8, 0);
    l.environment.owner.insert(id, 7);
    guest.pack.items.belt[0] = Some(Stack {
        count: 2,
        ..Stack::one(357)
    });
    press(&mut l, &mut w, &mut guest, Command::Use);
    assert_eq!(mob(&l, id).health, 0);
    assert_eq!(guest.journal.kills, 1);
    assert!(l.companion_use(&mut w, p.feet, &mut guest, 0, 0));
    assert_eq!(guest.journal.kills, 1);
    assert_eq!(guest.pack.items.belt[0], Some(Stack::one(357)));
    assert!(l.recent_hits.player_priority(id, l.time));
}

#[test]
fn a_cold_jukebox_cancels_without_a_new_start_on_return() {
    use rustcraft_voxel::ChunkPos;
    let (mut l, mut w) = arena();
    let id = add(&mut l, Parrot, -2, 0);
    l.environment.owner.insert(id, 7);
    l.environment.sitting.insert(id);
    let p = [0, Y, 0];
    w.set(0, Y, 0, Block::Jukebox);
    l.furnishings.records.insert(
        p,
        crate::furnishings::Record {
            disc: 2256,
            started: 0,
        },
    );
    listen(&mut l, &mut w);
    assert!(view(&l, id).parrot_dancing());
    let chunk = ChunkPos::at(0, 0);
    w.unload(chunk);
    assert_eq!(w.loaded_block(p), None);
    l.time += 10;
    l.wildlife_step(&mut w, &[Observer::at(point(-6, 0))]);
    assert!(!view(&l, id).parrot_dancing());
    assert_eq!(w.loaded_block(p), None);
    w.column(chunk);
    assert_eq!(w.loaded_block(p), Some(Block::Jukebox));
    listen(&mut l, &mut w);
    assert!(!view(&l, id).parrot_dancing());
}

#[test]
fn the_extra_shoulder_roll_respects_the_owners_crouch() {
    let (mut base, mut w, owner, p, ids) = ready(1);
    base.tick_players(&mut w, [(&owner, &p)]);
    let id = ids[0];
    while mix(base.time ^ mix(id)) % 800 != 400 {
        base.time += 1;
    }
    for (quiet, y, heard) in [(false, 21.6, true), (true, 21.6, false), (true, 21.4, true)] {
        let mut l = reload(&base);
        add(&mut l, Zombie, 4, 0);
        l.entities.last_mut().unwrap().at[1] += y;
        let mut obs = Observer::new(&owner, &p);
        obs.quiet = quiet;
        l.wildlife_step(&mut w, &[obs]);
        let frame = l.visible(p.feet);
        let bird = frame.iter().find(|e| e.id == id).unwrap();
        assert_eq!(
            bird.parrot_imitation(),
            heard.then_some(ParrotCall::Mob(Zombie))
        );
    }
}

#[test]
fn seeds_or_a_different_loss_cannot_set_cookie_particles_or_override_a_notice() {
    let (mut base, mut w) = arena();
    let bird = add(&mut base, Parrot, 0, -2);
    base.environment.owner.insert(bird, 7);
    base.pet_meals.insert(bird, base.time);
    let mut other = base.clone();
    other.entities[0].health = 0;
    assert_eq!(view(&other, bird).parrot_poison_age(), None);
    for previous in [None, Some(Feedback::Unsafe)] {
        let (mut owner, _) = player(7, 1);
        let (mut guest, _) = player(9, 0);
        let mut l = base.clone();
        owner.interaction.notice = previous.map(|n| (n, l.time));
        guest.pack.items.belt[0] = Some(Stack::one(357));
        press(&mut l, &mut w, &mut guest, Command::Use);
        assert_eq!(guest.interaction.notice, None);
        assert_eq!(view(&l, bird).parrot_poison_age(), Some(0));
        assert_eq!(view(&l, bird).pet_meal_age(), None);
        l.time += 1;
        l.notify_parrot_loss(&mut owner);
        assert_eq!(
            owner.interaction.message(l.time),
            previous.or(Some(Feedback::ParrotLost))
        );
        owner.interaction.notice = None;
        l.notify_parrot_loss(&mut owner);
        assert_eq!(owner.interaction.notice, None);
        let mut l = reload(&l);
        assert_eq!(view(&l, bird).parrot_poison_age(), None);
        assert!(l.recent_hits.player_priority(bird, l.time));
        l.tick_players(&mut w, []);
        assert!(!l.recent_hits.player_priority(bird, l.time));
        assert_eq!(l.encounter.view(point(0, 0)).rewards.len(), 1);
    }
}
