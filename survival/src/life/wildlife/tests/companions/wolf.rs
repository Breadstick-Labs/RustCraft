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
    life.entities[0].form = Form::breed(Creature::Wolf, 8, 6);
    life.environment.owner.insert(id, 91);
    let raw = mob(&life, id).kit;
    for dye in 0..16 {
        life.families.collars.insert(id, dye);
        for elapsed in 0..=40 {
            let mut copy = view(&life, id).with_wolf_pose(false, Some(elapsed), true, true);
            copy.kit = MobKit::try_from(u32::from(copy.kit)).unwrap();
            assert_eq!(copy.collar_dye(), Some(dye));
            assert!(copy.bonded());
            assert_eq!(copy.form, Form::breed(Creature::Wolf, 8, 6));
            assert_eq!(copy.form, mob(&life, id).form);
            assert_eq!(copy.wolf_shake(), Some(elapsed));
            assert!(copy.wolf_wet() && copy.wolf_angry() && copy.wolf_begging());
        }
    }
    assert_eq!(mob(&reload(&life), id).kit, raw);
    let other = view(&life, cat).with_wolf_pose(true, Some(1), true, true);
    assert!(!other.wolf_wet() && !other.wolf_begging() && !other.wolf_angry());
    assert_eq!(other.kit, mob(&life, cat).kit);
}

#[test]
fn owner_defense_wins_over_assistance_and_active_targets_block_regroup() {
    let (base, mut w) = arena();
    let (owner, mut p) = player(99, -4);
    let (peer, q) = player(100, -3);
    for young in [false, true] {
        let mut l = base.clone();
        let id = add(&mut l, Wolf, 0, 0);
        if young {
            l.entities[0].body = Body::Young(Wolf);
        }
        l.environment.owner.insert(id, owner.owner);
        let enemy = add(&mut l, Zombie, 3, 0);
        let sheep = add(&mut l, Sheep, 2, 0);
        p.feet = point(-4, 0);
        l.tick_players(&mut w, [(&peer, &q), (&owner, &p)]);
        assert_ne!(l.brains[&id].plan.goal, Goal::Pursue);
        l.protect_owner(peer.owner, enemy, q.feet);
        l.tick_players(&mut w, [(&owner, &p)]);
        assert_ne!(l.brains[&id].plan.goal, Goal::Pursue);
        l.protect_owner(owner.owner, enemy, p.feet);
        l.alert_wolves(owner.owner, sheep, p.feet);
        p.feet = point(-20, 0);
        let mut l = reload(&l);
        l.tick_players(&mut w, [(&owner, &p)]);
        assert_eq!(
            l.brains[&id].plan.focus,
            Some(brain::Focus::Creature(enemy))
        );
        assert!(view(&l, id).wolf_angry());
        assert!(mob(&l, id).at[0] > 0.);
        l.entities.retain(|e| e.id != enemy);
        l.tick_players(&mut w, [(&owner, &p)]);
        assert_eq!(
            l.brains[&id].plan.focus,
            Some(brain::Focus::Creature(sheep))
        );
        l.entities.retain(|e| e.id != sheep);
        l.tick_players(&mut w, [(&owner, &p)]);
        assert!(dist(mob(&l, id).at, p.feet) < 9.);
        assert!(!view(&l, id).wolf_angry());
    }
}

#[test]
fn a_real_hit_to_the_owner_recruits_a_standing_pet_only() {
    let (mut l, mut w) = arena();
    let (mut owner, p) = player(98, 0);
    let id = add(&mut l, Wolf, -3, 0);
    let seated = add(&mut l, Wolf, -3, 1);
    for pet in [id, seated] {
        l.environment.owner.insert(pet, owner.owner);
    }
    l.environment.sitting.insert(seated);
    let attacker = add(&mut l, Zombie, 1, 0);
    l.tick_players(&mut w, [(&owner, &p)]);
    assert!(!view(&l, id).wolf_angry());
    // Start with an engaged attacker. A player strike here would alert
    // the wolves before their owner ever takes damage.
    let brain = l.brains.get_mut(&attacker).unwrap();
    brain.alarm = Some(brain::Alarm {
        owner: owner.owner,
        origin: p.feet,
        until: l.time + 60,
    });
    brain.next_attack = l.time + 1;
    l.tick_players(&mut w, [(&owner, &p)]);
    assert!(!view(&l, id).wolf_angry());
    l.tick_actor(&mut w, &mut owner, p.feet, false);
    assert!(owner.vitals.health < 20);
    let mut l = reload(&l);
    l.tick_players(&mut w, [(&owner, &p)]);
    assert!(view(&l, id).wolf_angry());
    assert_eq!(
        l.brains[&id].plan.focus,
        Some(brain::Focus::Creature(attacker))
    );
    assert!(!view(&l, seated).wolf_angry());
    assert!(view(&l, seated).seated());
}

#[test]
fn skeleton_family_is_hunted_but_named_exclusions_are_not_help_targets() {
    let (base, mut w) = arena();
    let (owner, p) = player(85, -4);
    for kind in [Skeleton, Stray, WitherSkeleton, Bogged, Parched] {
        for tamed in [false, true] {
            let mut l = base.clone();
            let id = add(&mut l, Wolf, 0, 0);
            if tamed {
                l.environment.owner.insert(id, owner.owner);
            }
            let enemy = add(&mut l, kind, 16, 0);
            l.tick_players(&mut w, [(&owner, &p)]);
            assert_eq!(
                l.brains[&id].plan.focus,
                Some(brain::Focus::Creature(enemy)),
                "{kind:?}"
            );
            assert_eq!(view(&l, id).mob_signal(), MobSignal::Follow);
            l.entities[1].at = point(18, 0);
            l.tick_players(&mut w, [(&owner, &p)]);
            assert_ne!(
                l.brains[&id].plan.focus,
                Some(brain::Focus::Creature(enemy))
            );
        }
    }
    for kind in [Creeper, Ghast, Wolf, Cat, Parrot] {
        let mut l = base.clone();
        let id = add(&mut l, Wolf, 0, 0);
        l.environment.owner.insert(id, owner.owner);
        let enemy = add(&mut l, kind, 5, 0);
        if kind.companion() {
            l.environment.owner.insert(enemy, owner.owner);
        }
        l.alert_wolves(owner.owner, enemy, p.feet);
        l.tick_players(&mut w, [(&owner, &p)]);
        assert!(!view(&l, id).wolf_angry(), "{kind:?}");
    }
}

#[test]
fn bite_respects_size_height_cover_and_twenty_tick_recovery() {
    let (base, mut w) = arena();
    let (owner, p) = player(85, -4);
    for (young, gap, hit) in [
        (false, 1.425, true),
        (false, 1.45, false),
        (true, 1.2, true),
        (true, 1.3, false),
    ] {
        let mut l = base.clone();
        let id = add(&mut l, Wolf, 0, 0);
        if young {
            l.entities[0].body = Body::Young(Wolf);
        }
        let target = add(&mut l, Skeleton, 1, 0);
        l.entities[1].at[0] = 0.5 + gap;
        l.tick_players(&mut w, [(&owner, &p)]);
        assert_eq!(
            mob(&l, target).health,
            if hit { 16 } else { 20 },
            "{gap:?} young={young}"
        );
        if hit {
            let mut l = reload(&l);
            assert_eq!(view(&l, id).mob_signal(), MobSignal::Strike(0));
            for tick in 1..=20 {
                l.entities[0].at = point(0, 0);
                l.entities[1].at = point(1, 0);
                l.tick_players(&mut w, [(&owner, &p)]);
                if tick < 8 {
                    assert_eq!(view(&l, id).mob_signal(), MobSignal::Strike(tick));
                }
                assert_eq!(mob(&l, target).health, if tick == 20 { 12 } else { 16 });
            }
        }
    }
    for high in [false, true] {
        let mut l = base.clone();
        let id = add(&mut l, Wolf, 0, 0);
        let target = add(&mut l, Skeleton, if high { 1 } else { 4 }, 0);
        if high {
            l.entities[1].at[1] += 1.;
        } else {
            w.set(1, Y, 0, Block::Stone);
            w.set(1, Y + 1, 0, Block::Stone);
        }
        l.tick_players(&mut w, [(&owner, &p)]);
        assert_eq!(mob(&l, target).health, 20);
        assert_ne!(view(&l, id).mob_signal(), MobSignal::Strike(0));
        w.set(1, Y, 0, Block::Air);
        w.set(1, Y + 1, 0, Block::Air);
    }
}

#[test]
fn wild_pack_hunts_on_sight_without_entering_tame_hunting() {
    let (base, mut w) = arena();
    let (owner, p) = player(105, 0);
    for (kind, baby, wet, prey) in [
        (Rabbit, false, false, true),
        (Fox, true, false, true),
        (Sheep, false, false, true),
        (Turtle, true, false, true),
        (Turtle, true, true, false),
        (Turtle, false, false, false),
        (Bat, false, false, false),
        (Zombie, false, false, false),
        (Chicken, false, false, false),
        (Cow, false, false, false),
    ] {
        for tamed in [false, true] {
            let mut l = base.clone();
            let id = add(&mut l, Wolf, -2, 0);
            let other = add(&mut l, kind, 3, 0);
            if baby {
                l.entities[1].body = Body::Young(kind);
            }
            if tamed {
                l.environment.owner.insert(id, owner.owner);
            }
            w.set(3, Y, 0, if wet { Block::Water } else { Block::Air });
            let seen = (0..80).any(|_| {
                l.entities[0].at = point(-2, 0);
                l.entities[1].at = point(3, 0);
                l.tick_players(&mut w, [(&owner, &p)]);
                l.brains[&id].plan.focus == Some(brain::Focus::Creature(other))
            });
            assert_eq!(
                seen,
                prey && !tamed,
                "{kind:?}, baby={baby} tamed={tamed} wet={wet}"
            );
        }
    }
}

#[test]
fn alarm_recruits_only_its_pack_and_spares_innocent_players() {
    let (base, mut w) = arena();
    for (difficulty, hit) in [(Difficulty::Normal, true), (Difficulty::Peaceful, false)] {
        let mut l = base.clone();
        l.rules.difficulty = difficulty;
        let (mut a, p) = player(9, -1);
        let (mut b, q) = player(10, 1);
        let struck = add(&mut l, Wolf, 0, 0);
        let pack = add(&mut l, Wolf, 12, 0);
        let outsider = add(&mut l, Wolf, -17, 0);
        let tamed = add(&mut l, Wolf, 3, 0);
        l.environment.owner.insert(tamed, b.owner);
        l.alarm(struck, a.owner, p.feet);
        let mut l = reload(&l);
        assert!(l.brains[&pack].alarm.is_some());
        for ignored in [outsider, tamed] {
            assert!(!view(&l, ignored).wolf_angry());
        }
        l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
        l.tick_actor(&mut w, &mut b, q.feet, false);
        assert_eq!(b.vitals.health, 20);
        l.tick_actor(&mut w, &mut a, p.feet, false);
        assert_eq!(a.vitals.health, if hit { 16 } else { 20 });
        let stop = l.brains[&struck].alarm.unwrap().until;
        assert!((400..=780).contains(&stop));
        l.time = stop;
        l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
        assert!(!view(&l, struck).wolf_angry());
        l.alarm(tamed, b.owner, q.feet);
        assert!(l.brains[&tamed].alarm.is_none());
    }
}

#[test]
fn wild_wolf_flees_llamas_and_tame_wolf_uses_owner_thresholds() {
    let (base, mut w) = arena();
    let (owner, mut p) = player(85, -1);
    for kind in [Llama, TraderLlama] {
        let mut l = base.clone();
        let id = add(&mut l, Wolf, 0, 0);
        add(&mut l, kind, 7, 0);
        assert!((0..64).any(|_| {
            l.tick_players(&mut w, [(&owner, &p)]);
            l.brains[&id].plan.goal == Goal::Flee
        }));
        assert!(l.brains[&id].plan.destination[0] < 0.);
    }
    for (d, goal, jumps) in [
        (9.99, Goal::Rest, false),
        (10., Goal::Follow, false),
        (11.99, Goal::Follow, false),
        (12., Goal::Follow, true),
    ] {
        let mut l = base.clone();
        let id = add(&mut l, Wolf, 0, 0);
        l.environment.owner.insert(id, owner.owner);
        add(&mut l, TraderLlama, -5, 0);
        p.feet[0] = 0.5 + d;
        l.tick_players(&mut w, [(&owner, &p)]);
        assert_eq!(l.brains[&id].plan.goal, goal);
        assert_eq!(dist(mob(&l, id).at, p.feet) < 9., jumps);
    }
}

#[test]
fn a_clear_charge_can_leap_but_never_through_a_low_roof() {
    let (base, mut w) = arena();
    let (owner, p) = player(75, -3);
    for roof in [false, true] {
        if roof {
            for x in -1..=7 {
                w.set(x, Y + 1, 0, Block::Stone);
            }
        }
        let mut best = 0_f32;
        for offset in 0..12 {
            let mut l = base.clone();
            l.time = offset;
            let id = add(&mut l, Wolf, 0, 0);
            l.environment.owner.insert(id, owner.owner);
            let prey = add(&mut l, Sheep, 9, 0);
            l.alert_wolves(owner.owner, prey, p.feet);
            let first = (1..=70).find(|_| {
                l.entities[1].at = point(9, 0);
                l.tick_players(&mut w, [(&owner, &p)]);
                best = best.max(mob(&l, id).at[1] - Y as f32);
                mob(&l, prey).health < 20
            });
            if !roof {
                assert!(matches!(first, Some(42..=50)), "{first:?}");
            }
        }
        if roof {
            assert_eq!(best, 0.)
        } else {
            assert!((1.10..1.20).contains(&best), "{best}");
        }
    }
}

#[test]
fn fire_takes_precedence_over_an_order_until_safe_and_quenched() {
    let (mut l, mut w) = arena();
    let (owner, p) = player(35, 7);
    let id = add(&mut l, Wolf, 0, 0);
    l.environment.owner.insert(id, owner.owner);
    l.environment.sitting.insert(id);
    l.burning.insert(id, 160);
    w.set(3, Y, 0, Block::Water);
    l.tick_players(&mut w, [(&owner, &p)]);
    assert_eq!(view(&l, id).mob_signal(), MobSignal::Flee);
    assert_eq!(l.brains[&id].plan.destination, point(3, 0));
    let mut l = reload(&l);
    for _ in 0..30 {
        l.tick_players(&mut w, [(&owner, &p)]);
    }
    assert!(l.environment.sitting.contains(&id));
    assert!(!l.burning.contains_key(&id));
    assert!(view(&l, id).wolf_wet());
    assert!(view(&l, id).seated());
}

#[test]
fn idle_wolves_float_in_place_but_do_not_clip_through_ice() {
    let (base, mut w) = arena();
    let (owner, p) = player(55, -2);
    for roof in [false, true] {
        for y in Y..Y + 3 {
            w.set(0, y, 0, Block::Water);
        }
        if roof {
            w.set(0, Y + 3, 0, Block::PackedIce);
        }
        let mut l = base.clone();
        let id = add(&mut l, Wolf, 0, 0);
        l.environment.owner.insert(id, owner.owner);
        l.environment.sitting.insert(id);
        for _ in 0..50 {
            l.tick_players(&mut w, [(&owner, &p)]);
            let [x, y, z] = mob(&l, id).at;
            assert_eq!([x, z], [0.5, 0.5]);
            if roof {
                assert!(y < Y as f32 + 2.2);
            }
        }
        assert!(mob(&l, id).at[1] > Y as f32 + if roof { 1.4 } else { 2.6 });
    }
}

#[test]
fn a_cold_pet_panics_only_on_frost_damage() {
    let (mut l, mut w) = arena();
    let (owner, p) = player(35, 7);
    let id = add(&mut l, Wolf, 0, 0);
    l.environment.owner.insert(id, owner.owner);
    l.environment.sitting.insert(id);
    w.set(0, Y, 0, Block::PowderSnow);
    for _ in 0..159 {
        l.tick_players(&mut w, [(&owner, &p)]);
        assert_eq!(mob(&l, id).health, 20);
        assert!(view(&l, id).seated());
    }
    let mut l = reload(&l);
    l.tick_players(&mut w, [(&owner, &p)]);
    assert_eq!(mob(&l, id).health, 19);
    assert_eq!(view(&l, id).mob_signal(), MobSignal::Flee);
}

#[test]
fn pack_bites_respect_each_recovery_and_the_players_guard_and_hurt_window() {
    let (base, mut w) = arena();
    for count in [1, 4] {
        for (guard, facing) in [(false, true), (true, true), (true, false)] {
            let mut life = base.clone();
            life.rules.difficulty = Difficulty::Normal;
            let (mut a, mut p) = player(45, 0);
            a.vitals.food = 15; // Keep natural regeneration out of the damage tally.
            let mut pack = Vec::new();
            for x in [0, 1, -1, 2].into_iter().take(count) {
                pack.push(add(&mut life, Wolf, x, -2));
            }
            press(&mut life, &mut w, &mut a, Command::Attack);
            assert!(mob(&life, pack[0]).health < 20);
            if guard {
                a.pack.items.belt[0] = Some(Stack::one(combat::SHIELD));
                press(&mut life, &mut w, &mut a, Command::Use);
            }
            p.yaw = if facing { 0. } else { std::f32::consts::PI };
            let mut hits = vec![Vec::new(); count];
            // Hold the distance constant. Let the shield come up before contact.
            for tick in 1..=48 {
                p.feet = point(0, 0); // Re-enter reach after knockback.
                for (j, &id) in pack.iter().enumerate() {
                    let e = life.entities.iter_mut().find(|e| e.id == id).unwrap();
                    e.at = point(0, if tick < 7 { -5 } else { -1 });
                    e.at[0] += (j as f32 - 1.5) * 0.36;
                }
                life.tick_players(&mut w, [(&a, &p)]);
                life.tick_avatar(&mut w, &mut a, &mut p, false);
                if tick == 7 {
                    assert_eq!(p.feet == point(0, 0), guard && facing);
                }
                for (j, &id) in pack.iter().enumerate() {
                    if view(&life, id).mob_signal() == MobSignal::Strike(0) {
                        hits[j].push(tick);
                    }
                }
                if tick == 8 {
                    life = reload(&life);
                }
            }
            for strikes in &hits {
                assert_eq!(strikes, &[7, 27, 47], "{count} {guard} {facing} {hits:?}");
            }
            let blocked = guard && facing;
            assert_eq!(
                a.vitals.health,
                if blocked { 20 } else { 8 },
                "{count} {guard} {facing}"
            );
            if guard {
                let wear = a.pack.items.belt[0].unwrap().meta;
                assert_eq!(wear, if blocked { 15 * count as u64 } else { 0 });
            }
        }
    }
}
