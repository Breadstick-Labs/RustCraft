use super::*;

fn aim() -> Aim {
    Aim {
        feet: [3.5, 115., 5.5],
        direction: [0., -0.53, -0.848],
        slot: 0,
        hit: None,
        can_place: false,
    }
}

fn swimmer(young: bool, health: u8) -> Life {
    let mut l = Life::default();
    l.glow_arrival(
        HERE,
        if young {
            Body::Young(GlowSquid)
        } else {
            Body::Creature(GlowSquid)
        },
        health,
        false,
    );
    l
}

fn reward(l: &Life, expected: bool) {
    let data = to_value(&l.encounter).unwrap();
    let paid = data["rewards"].as_array().unwrap();
    assert_eq!(paid.len(), usize::from(expected));
    if expected {
        assert!((1..=3).contains(&paid[0]["xp"].as_u64().unwrap()));
    }
}

#[test]
fn adult_and_young_have_different_contacts_and_tentacles_cannot_be_hit() {
    for (young, r) in [(false, 0.4), (true, 0.25)] {
        let l = swimmer(young, 10);
        for (dx, dy, hit) in [
            (0., r, true),
            (r - 0.01, r, true),
            (r + 0.01, r, false),
            (0., -0.01, false),
            (0., 0.01, true),
            (0., 2. * r - 0.01, true),
            (0., 2. * r + 0.01, false),
        ] {
            let found = l.creature_target([HERE[0] + dx, HERE[1] + dy, 5.5], [0., 0., -1.], 4.);
            assert_eq!(found.is_some(), hit, "young={young}, dx={dx}, dy={dy}");
        }
    }
}

#[test]
fn previous_visitors_cannot_use_a_disguised_squid_and_a_current_hit_scatters_only_the_target() {
    let mut w = pool();
    for young in [false, true] {
        let mut l = swimmer(young, 10);
        let mut a = Explorer {
            item_set: ItemSet::Stillroom,
            ..Explorer::default()
        };
        let old_egg = Stack { meta: 94, ..egg() };
        a.pack.items.belt[0] = Some(old_egg);
        for cmd in [
            Command::Use,
            Command::RepeatUse,
            Command::PickBlock,
            Command::Attack,
        ] {
            l.act(&mut w, &mut a, aim(), false, Some(cmd));
            assert_eq!(l.entities.len(), 1);
            assert_eq!(l.entities[0].health, 10);
            assert_eq!(l.entities[0].dark_ticks(), 0);
            assert_eq!(a.pack.items.belt[0], Some(old_egg));
        }
        a.item_set = ItemSet::Current;
        a.pack.items.belt[0] = None;
        l.spawn_creature([1.5, 115., 3.5], GlowSquid);
        l.act(&mut w, &mut a, aim(), false, Some(Command::Attack));
        let e = &l.entities[0];
        assert_eq!((e.health, e.ink_age(), e.dark_ticks()), (9, Some(0), 100));
        assert!((e.at[2] - (HERE[2] - 0.848 * 0.4 * 0.15)).abs() < 0.0001);
        let id = e.id;
        let other = l.entities[1].id;
        l.time += 1;
        l.wildlife_step(&mut w, &[Observer::at(aim().feet)]);
        assert_eq!(l.brains[&id].plan.goal, Goal::Flee);
        assert_ne!(l.brains[&other].plan.goal, Goal::Flee);
        assert_eq!(l.entities[1].dark_ticks(), 0);
        reward(&l, false);
    }
}

#[test]
fn only_a_player_or_a_tamed_wolf_gets_experience_from_an_adult() {
    let mut w = pool();
    for young in [false, true] {
        for tame in [false, true] {
            let mut l = swimmer(young, 3);
            let id = l.entities[0].id;
            let mut source = Mob::unowned(Creature::Wolf, aim().feet, false);
            source.id = 50;
            source.owner = tame.then_some(7);
            l.creature_strike(&w, id, source);
            assert_eq!(
                (l.entities[0].health, l.entities[0].ink_age()),
                (1, Some(0))
            );
            reward(&l, false);
            l.creature_strike(&w, id, source);
            assert_eq!(l.entities[0].health, 0);
            l.creature_strike(&w, id, source);
            reward(&l, tame && !young);
        }
        let mut l = swimmer(young, 1);
        l.act(
            &mut w,
            &mut Explorer::default(),
            aim(),
            false,
            Some(Command::Attack),
        );
        reward(&l, !young);
    }
}

#[test]
fn only_adults_drop_ink_with_the_full_looting_distribution() {
    const N: u64 = 65_536;
    let mut l = Life::default();
    for (level, weights) in [
        (0, [1, 1, 1, 0, 0, 0]),
        (1, [1, 2, 2, 1, 0, 0]),
        (2, [1, 3, 4, 3, 1, 0]),
        (3, [1, 3, 5, 5, 3, 1]),
    ] {
        let juvenile = swimmer(true, 0).entities.remove(0);
        l.creature_loot(&juvenile, level);
        assert!(l.entities.is_empty());
        let adult = swimmer(false, 0).entities.remove(0);
        let mut counts = [0_u64; 6];
        for t in 0..N {
            l.time = t;
            l.creature_loot(&adult, level);
            let Body::Drop(Stack {
                id: 602,
                meta: 0,
                count,
            }) = l.entities.pop().unwrap().body
            else {
                panic!()
            };
            assert!(l.entities.is_empty() && (1..=3 + level).contains(&count));
            counts[usize::from(count) - 1] += 1;
        }
        let total = weights.iter().sum::<u64>();
        for (got, weight) in counts.into_iter().zip(weights) {
            assert!(
                got.abs_diff(N * weight / total) < N / 100,
                "Looting {level}, {counts:?}"
            );
        }
        let sum: u64 = counts.into_iter().zip(1..).map(|(n, i)| n * i).sum();
        assert!(sum.abs_diff(N * (4 + u64::from(level)) / 2) < N / 40);
    }
}

fn sense<'a>(me: Mob, others: &'a [(usize, Mob)], now: u64) -> Senses<'a> {
    Senses {
        lead: None,
        me,
        others,
        groups: &[],
        moved_pets: &[],
        players: &[],
        now,
        night: false,
        sunny: false,
        sitting: false,
        ridden: false,
        work: None,
        mate: None,
    }
}

#[test]
fn a_baby_follows_only_a_glow_adult_and_keeps_the_same_parent_across_a_short_gap() {
    let mut w = pool();
    let mut child = Mob::unowned(GlowSquid, HERE, true);
    child.id = 9;
    let mut adult = Mob::unowned(GlowSquid, [10.5, 115., 3.5], false);
    adult.id = 21;
    let mut brain = Brain::new(child, 0);
    let mut choose = |b: &Brain, parent: Mob| b.glow_plan(&mut w, &sense(child, &[(1, parent)], 1));
    assert_eq!(
        choose(
            &brain,
            Mob {
                kind: Creature::Squid,
                ..adult
            }
        )
        .goal,
        Goal::Swim
    );
    assert_eq!(
        choose(
            &brain,
            Mob {
                young: true,
                ..adult
            }
        )
        .goal,
        Goal::Swim
    );
    brain.plan = choose(&brain, adult);
    assert_eq!(brain.plan.goal, Goal::Follow);
    assert!(matches!(brain.plan.focus, Some(Focus::Creature(21))));
    adult.at[0] = HERE[0] + 15.5;
    assert_eq!(choose(&brain, adult).goal, Goal::Follow);
    assert_eq!(choose(&Brain::new(child, 0), adult).goal, Goal::Swim);
    adult.at[0] = HERE[0] + 16.5;
    assert_eq!(choose(&brain, adult).goal, Goal::Swim);
    adult.at[0] = HERE[0] + 1.;
    assert_eq!(choose(&brain, adult).speed, 0.);
}

#[test]
fn search_at_a_cold_boundary_only_restores_the_occupied_column() {
    let mut w = World::new(33);
    w.set(0, 115, 0, Block::Water);
    w.set(-1, 115, 0, Block::Water);
    let me = Mob::unowned(GlowSquid, [0.5, 115., 0.5], false);
    let mut brain = Brain::new(me, 0);
    brain.plan = Plan::go(Goal::Swim, [-0.5, 115., 0.5], 0.065).until(200);
    let pick = |w: &mut World, now| brain.glow_plan(w, &sense(me, &[], now));
    assert_eq!(pick(&mut w, 1).destination, brain.plan.destination);
    for pos in w.loaded_positions().collect::<Vec<_>>() {
        w.unload(pos);
    }
    assert_eq!(w.loaded_count(), 0);
    for now in 1..=128 {
        assert_eq!(pick(&mut w, now).destination, me.at);
        assert_eq!(w.loaded_count(), 1);
        assert_eq!(w.loaded_block([0, 115, 0]), Some(Block::Water));
        assert_eq!(w.loaded_block([-1, 115, 0]), None);
    }
    assert_eq!(at(&mut w, [-1, 115, 0]), Block::Water);
    assert_eq!(pick(&mut w, 129).destination, brain.plan.destination);
}

#[test]
fn typed_squid_cage_keeps_its_timer_and_spawns_only_in_water() {
    let mut w = World::new(33);
    for x in -14..=29 {
        for z in -14..=29 {
            w.set(x, 31, z, Block::Stone);
        }
    }
    for x in 2..=12 {
        for z in 2..=12 {
            w.set(x, 29, z, Block::Stone);
            w.set(x, 30, z, Block::FlowingWater);
        }
    }
    let mut l = Life::default();
    let p = [7, 30, 7];
    let watch = [7.5, 30., 11.5];
    w.set(7, 30, 7, Block::SquidSpawner);
    l.spawner_ticks.insert(p, Countdown::set(GlowSquid, 20));
    let seen = [Observer::at(watch); 2];
    for n in 0..20 {
        if n == 12 {
            l = reload(&l);
        }
        assert!(matches!(l.spawner_ticks[&p],Countdown::Fish{fish:125,ticks} if ticks==20-n));
        assert!(l.entities.is_empty());
        let view = l.fish_view(watch, &l.entities);
        assert!(view.valid(&l.entities));
        assert_eq!(view.cage(p).unwrap().kind, GlowSquid);
        l.time += 1;
        l.tick_spawners(&mut w, &seen);
    }
    for _ in 0..32 {
        if !l.entities.is_empty() {
            break;
        }
        l.time += 1;
        l.tick_spawners(&mut w, &seen);
    }
    assert!(!l.entities.is_empty());
    for e in &l.entities {
        assert!(e.glow_squid() && terrain::water(at(&mut w, cell(e.at))));
    }
    assert!(matches!(
        l.spawner_ticks[&p],
        Countdown::Fish {
            fish: 125,
            ticks: 200..=799
        }
    ));
    let mut l = reload(&l);
    l.spawner_ticks.insert(p, Countdown::set(Creature::Cod, 20));
    assert_eq!(
        l.fish_view(watch, &l.entities).cage(p).unwrap().kind,
        Creature::Cod
    );
    assert!(from_value::<Countdown>(json!({"fish":94,"ticks":10})).is_err());
}

#[test]
fn a_wild_swimmer_keeps_persistence_after_releasing_a_lead_or_reloading() {
    let far = [Observer::at([1300., 30., 1300.])];
    for young in [false, true] {
        let mut l = Life::default();
        let mut w = pool();
        l.glow_arrival(
            HERE,
            if young {
                Body::Young(GlowSquid)
            } else {
                Body::Creature(GlowSquid)
            },
            10,
            true,
        );
        let mut control = reload(&l);
        control.retire_glow_squids(&far);
        assert!(control.glow_squids.is_empty());
        let id = l.entities[0].id;
        let mut a = Explorer::default();
        a.pack.items.belt[0] = Some(Stack::one(420));
        l.act(&mut w, &mut a, aim(), false, Some(Command::Use));
        assert!(a.pack.items.belt[0].is_none());
        assert!(!l.glow_squids[&id].wild);
        let mut l = reload(&l);
        l.act(&mut w, &mut a, aim(), false, Some(Command::Use));
        assert!(l.entities.iter().any(|e| matches!(
            e.body,
            Body::Drop(Stack {
                id: 420,
                count: 1,
                ..
            })
        )));
        let mut l = reload(&l);
        l.retire_glow_squids(&far);
        assert!(l.entities.iter().any(|e| e.id == id && e.glow_squid()));
        assert!(!l.glow_squids[&id].wild);
    }
}
