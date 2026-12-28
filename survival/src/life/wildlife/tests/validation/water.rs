//! Test contact on either side of a pulse and on the tick a chick grows up.
use super::*;

fn count(life: &Life, item: u16) -> usize {
    life.entities
        .iter()
        .map(|e| match e.body {
            Body::Drop(s) if s.id == item => usize::from(s.count),
            _ => 0,
        })
        .sum()
}

#[test]
fn burning_birds_cross_the_surface_before_the_pulse_and_keep_their_drops_after_reload() {
    use Block::*;
    let (base, mut w) = arena();
    for young in [false, true] {
        let bird = if young { "Chick" } else { "Chicken" };
        for (site, liquid, x, lift, quenched) in [
            ("bank", Air, 0.5, 0., false),
            ("pool", Water, 0.5, 0., true),
            ("above", Water, 0.5, 0.9, false),
            // Java 26.4 gives an exposed fall the same 8/9 contact
            // height as a source. At 0.9 only a continuing fall quenches.
            ("fall", FallingWater, 0.5, 0.9, true),
            ("fall_lip", FallingWater, 0.5, 0.887, true),
            ("above_fall", FallingWater, 0.5, 0.9, false),
            ("stream", FlowingWater, 0.5, 0., true),
            ("trickle", WaterFlow7, 0.5, 0., true),
            ("above_trickle", WaterFlow7, 0.5, 0.125, false),
            ("edge", Water, -0.14, 0., true),
            ("wing", Water, -0.19, 0., !young),
            ("clear", Water, -0.2, 0., false),
            ("empty", Cauldron, 0.5, 0.3125, false),
            ("low", CauldronOne, 0.5, 0.3125, true),
            ("level", CauldronOne, 0.5, 0.5, false),
            ("mid", CauldronTwo, 0.5, 0.5, true),
            ("full", CauldronFull, 0.5, 0.75, true),
            ("rim", CauldronFull, 0.14, 1., false),
        ] {
            for tick in [19, 20] {
                for checkpoint in [false, true] {
                    let key = format!("{bird}/{site}/{tick}/{checkpoint}");
                    let mut life = base.clone();
                    life.time = tick - 1;
                    life.environment.weather = crate::environment::Weather::Clear;
                    w.set(0, Y, 0, liquid);
                    w.set(0, Y + 1, 0, if site == "fall" { FallingWater } else { Air });
                    let at = [x, Y as f32 + lift, 0.5];
                    life.entity(
                        at,
                        if young {
                            Body::Young(Chicken)
                        } else {
                            Body::Creature(Chicken)
                        },
                        4,
                    );
                    let id = life.next_id;
                    life.burning.insert(id, 79);
                    if checkpoint {
                        life = reload(&life);
                    }
                    life.tick(&mut w, &[point(5, 0)]);
                    let health = mob(&life, id).health;
                    let burning = life.burning.contains_key(&id);
                    let level = w.get(0, Y, 0).cauldron_level();
                    assert_eq!(burning, !quenched, "{key}");
                    assert_eq!(health, if tick == 20 && burning { 3 } else { 4 }, "{key}");
                    assert_eq!(
                        level,
                        liquid.cauldron_level().map(|n| n - u8::from(quenched)),
                        "{key}"
                    );
                    // Resolve a subsequent loss at the world boundary. No second
                    // pulse or movement should change the outcome we just saw.
                    life.entities
                        .iter_mut()
                        .find(|e| e.id == id)
                        .unwrap()
                        .health = 0;
                    life = reload(&life);
                    life.tick(&mut w, &[]);
                    let raw = count(&life, 365);
                    let cooked = count(&life, 366);
                    assert_eq!(
                        (raw, cooked),
                        (
                            usize::from(!young && quenched),
                            usize::from(!young && !quenched)
                        ),
                        "{key}"
                    );
                    assert!(!life.burning.contains_key(&id));
                    life = reload(&life);
                    life.tick(&mut w, &[]);
                    assert_eq!((count(&life, 365), count(&life, 366)), (raw, cooked));
                    record(
                        "poultry_water",
                        key,
                        json!({
                            "health":health,"burning":burning,"level":level,"raw":raw,"cooked":cooked
                        }),
                    );
                }
            }
        }
    }
}

#[test]
fn a_pulse_at_maturity_never_turns_a_lost_chick_into_an_adult_drop() {
    let (base, mut w) = arena();
    for (phase, age) in [("early", DAY - 2), ("birthday", DAY - 1), ("laying", DAY)] {
        for health in [1, 2] {
            for wet in [false, true] {
                let mut life = base.clone();
                life.time = 18;
                life.environment.weather = crate::environment::Weather::Clear;
                let id = add(&mut life, Chicken, 0, 0);
                life.tick(&mut w, &[point(5, 0)]);
                let e = life.entities.iter_mut().find(|e| e.id == id).unwrap();
                e.at = point(0, 0);
                e.health = health;
                e.age = age as u32;
                if age < DAY {
                    e.body = Body::Young(Chicken);
                }
                life.brains.get_mut(&id).unwrap().egg_wait = u16::from(age == DAY);
                life.burning.insert(id, 79);
                life = reload(&life);
                w.set(0, Y, 0, if wet { Block::Water } else { Block::Air });
                life.tick(&mut w, &[point(5, 0)]);
                let live = life.entities.iter().find(|e| e.id == id);
                let observed_age = live
                    .or_else(|| {
                        life.defeated
                            .iter()
                            .find(|(_, e, _)| e.id == id)
                            .map(|(_, e, _)| e)
                    })
                    .unwrap()
                    .age;
                assert_eq!(u64::from(observed_age), age + 1);
                let survived = wet || health > 1;
                let adult = live.is_some_and(|e| matches!(e.body, Body::Creature(Chicken)));
                let wait = life.brains.get(&id).map(|b| b.egg_wait);
                let eggs = count(&life, 344);
                let cooked = count(&life, 366);
                let hp = live.map_or(0, |e| e.health);
                assert_eq!(hp, health - u16::from(!wet));
                assert_eq!(adult, survived && age + 1 >= DAY);
                assert_eq!(eggs, usize::from(survived && age == DAY));
                assert_eq!(cooked, usize::from(!survived && age == DAY));
                assert_eq!(count(&life, 365), 0);
                if adult && age < DAY {
                    assert!((5999..=11999).contains(&wait.unwrap()));
                } else {
                    assert_eq!(wait, survived.then_some(0));
                }
                life = reload(&life);
                life.tick(&mut w, &[]);
                assert_eq!((count(&life, 344), count(&life, 366)), (eggs, cooked));
                w.set(0, Y, 0, Block::Air);
                record(
                    "poultry_age",
                    format!("{phase}/{health}/{wet}"),
                    json!({
                        "health":hp,"adult":adult,"wait":wait,"eggs":eggs,"cooked":cooked,"age":observed_age
                    }),
                );
            }
        }
    }
}

#[test]
fn a_loaded_pen_at_a_water_seam_does_not_generate_the_next_column() {
    for water in [false, true] {
        let mut w = World::new(79);
        let mut life = Life {
            time: 20,
            ..Default::default()
        };
        life.environment.weather = crate::environment::Weather::Clear;
        w.set(-1, Y - 1, -1, Block::Stone);
        if water {
            w.set(-1, Y, -1, Block::Water);
        }
        life.spawn_creature([-0.05, Y as f32, -0.05], Cow);
        let id = life.next_id;
        life.burning.insert(id, 79);
        life.wildlife_step(&mut w, &[]);
        assert_eq!(w.loaded_count(), 1);
        assert_eq!(mob(&life, id).health, Cow.max_hp() - u16::from(!water));
        assert_eq!(life.burning.contains_key(&id), !water);
    }
}

#[test]
fn two_chicks_share_a_basin_without_spending_the_same_measure_twice() {
    for measures in 0..=3 {
        for reverse in [false, true] {
            let mut w = World::new(79);
            let mut life = Life {
                time: 20,
                ..Default::default()
            };
            life.environment.weather = crate::environment::Weather::Clear;
            let p = [4, Y, 4];
            w.set(4, Y, 4, Block::cauldron(measures));
            for x in [4.31, 4.69] {
                life.entity([x, Y as f32 + 0.3125, 4.5], Body::Young(Chicken), 4);
                life.burning.insert(life.next_id, 79);
            }
            if reverse {
                life.entities.reverse();
            }
            life = reload(&life);
            life.wildlife_step(&mut w, &[]);
            let spared = usize::from(measures.min(2));
            assert_eq!(
                life.entities.iter().filter(|e| e.health == 4).count(),
                spared
            );
            assert_eq!(life.burning.len(), 2 - spared);
            let remaining = Block::cauldron(measures.saturating_sub(2));
            assert_eq!(w.get(4, Y, 4), remaining);
            let changed = life.environment.take_changes();
            assert_eq!(changed, if measures > 0 { vec![p] } else { vec![] });
            life = reload(&life);
            life.time += 1;
            life.wildlife_step(&mut w, &[]);
            assert_eq!(w.get(4, Y, 4), remaining);
            assert!(life.environment.take_changes().is_empty());
        }
    }
}

#[test]
fn currents_move_swimmers_and_magma_heats_only_vulnerable_feet() {
    use Block::*;
    let (base, mut w) = arena();
    for (kind, floor, body, expected) in [
        (Cow, MagmaBlock, Air, 9),
        (MagmaCube, MagmaBlock, Air, 10),
        (Cow, SoulSoil, SoulFire, 8),
        (Cow, SoulSand, BubbleColumn, 10),
    ] {
        let mut life = base.clone();
        life.time = 9;
        w.set(0, Y - 1, 0, floor);
        w.set(0, Y, 0, body);
        life.entity(point(0, 0), Body::Creature(kind), 10);
        let id = life.next_id;
        life.tick(&mut w, &[point(5, 0)]);
        assert_eq!(mob(&life, id).health, expected, "{kind:?} {body:?}");
        assert_eq!(life.burning.contains_key(&id), body == SoulFire);
        if body == BubbleColumn {
            assert!(mob(&life, id).at[1] > Y as f32);
        }
    }
}

fn deep_pool(w: &mut World, liquid: Block) {
    for x in -1..=17 {
        for z in -6..=6 {
            w.set(x, Y - 5, z, Block::Stone);
            let bank = matches!(x, -1 | 17) || matches!(z, -6 | 6);
            for y in Y - 4..Y {
                w.set(x, y, z, if bank { Block::Stone } else { liquid });
            }
        }
    }
}

fn zombie_pool(w: &mut World, flowing: bool) {
    deep_pool(w, Block::Water);
    if flowing {
        for x in 0..=16 {
            for z in -5..=5 {
                w.set(x, Y - 1, z, Block::water(x.min(7) as u8));
            }
        }
    }
    check_pool(w, flowing);
}

fn check_pool(w: &World, flowing: bool) {
    // Admission checks real seams. A leaking bank would keep remeshing
    // outside the pen while we compare a still and moving surface.
    assert!(!w.loaded_block([-1, Y - 4, 0]).unwrap().is_fluid());
    let current = w
        .loaded_water_contact([1.5, (Y - 1) as f32, 0.5], 0.)
        .unwrap();
    assert_eq!(current.flow[0] > 0., flowing);
}

#[test]
fn a_pursuing_zombie_steps_off_the_bank_sinks_and_follows_the_bottom() {
    for flowing in [false, true] {
        let (mut life, mut w) = arena();
        zombie_pool(&mut w, flowing);
        let id = add(&mut life, Zombie, -2, 0);
        let mut previous = mob(&life, id).at;
        let mut bottom = None;
        let mut submerged = 0;
        for _ in 0..200 {
            ticks(&mut life, &mut w, point(15, 0), 1);
            let pos = mob(&life, id).at;
            assert!(
                pos[1] <= previous[1] + 0.0001,
                "flowing={flowing} {previous:?} -> {pos:?}"
            );
            if pos[1] == (Y - 4) as f32 {
                bottom.get_or_insert(pos[0]);
            }
            previous = pos;
            if w.loaded_water_contact(pos, 0.).is_some() {
                submerged += 1;
                if submerged == 140 {
                    break;
                }
            }
        }
        check_pool(&w, flowing);
        assert_eq!(submerged, 140);
        assert!(
            previous[0] > bottom.expect("reached the bed") + 1.0,
            "flowing={flowing} {previous:?}"
        );
    }
}

#[test]
fn a_zombie_without_a_target_also_sinks_and_stays_on_the_bottom() {
    let (mut observer, camera) = player(7, 15);
    observer.mode = crate::progress::Mode::Creative;
    for flowing in [false, true] {
        let (mut life, mut w) = arena();
        zombie_pool(&mut w, flowing);
        let id = add(&mut life, Zombie, 1, 0);
        life.entities.last_mut().unwrap().at[1] -= 0.5;
        let mut previous = mob(&life, id).at[1];
        for tick in 1..=140 {
            life.tick_players(&mut w, [(&observer, &camera)]);
            let y = mob(&life, id).at[1];
            assert!(y <= previous + 0.0001, "flowing={flowing} tick={tick}");
            previous = y;
        }
        check_pool(&w, flowing);
        assert_eq!(previous, (Y - 4) as f32);
    }
}

#[test]
fn full_world_turns_keep_livestock_near_the_surface_and_allow_squid_to_dive() {
    let (mut observer, camera) = player(7, 15);
    observer.mode = crate::progress::Mode::Creative;
    for kind in [Cow, Pig, Squid] {
        let (mut life, mut w) = arena();
        deep_pool(&mut w, Block::Water);
        life.entity(
            [8.5, Y as f32 - 1.4, 0.5],
            Body::Creature(kind),
            kind.max_hp(),
        );
        let id = life.next_id;
        let mut submerged = 0;
        for tick in 1..=140 {
            life.tick_players(&mut w, [(&observer, &camera)]);
            let at = mob(&life, id).at;
            if tick > 60 {
                assert!(at[1] < Y as f32, "{kind:?} tick={tick} at={at:?}");
                if at[1] < Y as f32 - 1.2 {
                    submerged += 1;
                }
            }
        }
        assert_eq!(submerged > 0, kind == Squid, "{kind:?}: {submerged}");
    }
}

#[test]
fn idle_and_moving_mobs_keep_their_own_buoyancy() {
    for fluid in [Block::Water, Block::WaterFlow2] {
        let (mut l, mut w) = arena();
        deep_pool(&mut w, fluid);
        for (kind, goal) in [
            (Zombie, Goal::Rest),
            (Husk, Goal::Pursue),
            (Skeleton, Goal::Rest),
            (Cow, Goal::Follow),
            (Pig, Goal::Rest),
            (Squid, Goal::Swim),
        ] {
            let id = add(&mut l, kind, 4, 0);
            let e = l.entities.iter_mut().find(|e| e.id == id).unwrap();
            e.at[1] -= 1.4;
            let mut nav = navigation::Navigation::default();
            let plan = Plan::go(
                goal,
                [13., e.at[1], 0.5],
                if goal == Goal::Rest { 0. } else { 0.06 },
            );
            let mut y = e.at[1];
            for now in 1..=140 {
                let me = Mob::unowned(kind, e.at, false);
                let s = Senses {
                    lead: None,
                    trusted: None,
                    me,
                    others: &[],
                    groups: &[],
                    moved_pets: &[],
                    players: &[],
                    now,
                    night: true,
                    sunny: false,
                    sitting: false,
                    ridden: false,
                    jockey_chicken: false,
                    seats: &crate::life::wildlife::NO_SEATS,
                    work: None,
                    mate: None,
                };
                nav.advance(&mut w, e, &s, plan, 1., &mut 1);
                if now > 48 {
                    assert!(
                        (e.at[1] - y).abs() < 0.001,
                        "{fluid:?} {kind:?} at {now}: {y} -> {:?}",
                        e.at
                    );
                }
                y = e.at[1];
            }
            match kind {
                Zombie | Husk | Skeleton => assert_eq!(y, (Y - 4) as f32),
                Squid => assert!((y - (Y as f32 - 1.4)).abs() < 0.01),
                _ => assert!(y < Y as f32 && y > Y as f32 - 1.2, "{fluid:?} {kind:?} {y}"),
            }
        }
    }
}
