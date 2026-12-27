use super::*;
use Creature::*;
use brain::Focus;

fn reload(l: &mut Life) {
    *l = serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap();
}

fn view(l: &Life, id: u64) -> ActorView {
    l.visible(point(0, 0))
        .into_iter()
        .find(|e| e.id == id)
        .unwrap()
}

fn pin(l: &mut Life, id: u64, feet: Point) {
    l.entities.iter_mut().find(|e| e.id == id).unwrap().at = feet;
}

#[test]
fn the_last_eight_visible_ticks_telegraph_each_real_shot_including_after_load() {
    for (kind, enemy, interval, young) in [
        (SnowGolem, Blaze, 20, false),
        (Llama, Wolf, 40, false),
        (Llama, Wolf, 40, true),
        (TraderLlama, Zombie, 40, false),
    ] {
        let (mut l, mut w) = arena();
        let viewer = point(23, 0);
        let id = add(&mut l, kind, 0, 0);
        if young {
            l.entities[0].body = Body::Young(kind);
        }
        let target = add(&mut l, enemy, 3, 0);
        let mut releases = Vec::new();
        for t in 1..=2 * interval + 8 {
            pin(&mut l, id, point(0, 0));
            pin(&mut l, target, point(3, 0));
            if t == interval || t == interval + 3 {
                reload(&mut l);
            }
            l.tick(&mut w, &[viewer]);
            let e = view(&l, id);
            let elapsed = (t - 1) % interval;
            let expected = if t > interval && elapsed < 8 {
                MobSignal::Strike(elapsed as u8)
            } else if elapsed >= interval - 8 {
                MobSignal::Draw(((elapsed + 8 - interval) * 19 / 7) as u8)
            } else {
                MobSignal::Follow
            };
            assert_eq!(e.mob_signal(), expected, "{kind:?} young={young} t={t}");
            assert!((e.aim_yaw().unwrap() - std::f32::consts::FRAC_PI_2).abs() < 0.02);
            if t <= interval + 8 {
                let target_eye = enemy.species().dimensions(false)[2];
                let own_eye = kind.species().dimensions(young)[2];
                let expected_pitch = (target_eye - own_eye).atan2(3.);
                let pitch = e.aim_pitch().unwrap();
                assert!(
                    (pitch - expected_pitch).abs() < 0.02,
                    "{kind:?} vs {enemy:?} young={young} t={t}: {pitch} vs {expected_pitch}"
                );
            }
            if expected == MobSignal::Strike(0) {
                releases.push(t);
                let arrivals: Vec<_> = l
                    .entities
                    .iter()
                    .filter(|e| {
                        e.age == 0
                            && l.arrow_flights
                                .get(&e.id)
                                .is_some_and(|f| f.source == Some((id, kind)))
                    })
                    .collect();
                assert_eq!(arrivals.len(), 1);
                let projectile = arrivals[0];
                let (forward, y) = match kind {
                    SnowGolem => (0., 1.6),
                    _ if young => (0.725, 0.78825),
                    _ => (0.95, 1.6765),
                };
                assert!((projectile.at[0] - 0.5 - forward).abs() < 1e-4);
                assert!((projectile.at[1] - Y as f32 - y).abs() < 1e-4);
                assert_eq!(
                    matches!(projectile.body, Body::Missile { arrow: false, .. }),
                    kind == SnowGolem
                );
                assert!(projectile.projectile_sample().unwrap().0[0] > 1.);
            }
        }
        assert_eq!(releases, [interval + 1, 2 * interval + 1]);
    }
}

#[test]
fn peaceful_and_unrelated_or_protected_targets_do_not_elicit_a_volley() {
    for (kind, prey, d, expected) in [
        (Llama, Wolf, 4., true),
        (Llama, Wolf, 4.01, false),
        (TraderLlama, Wolf, 4., true),
        (Llama, Zombie, 3., false),
        (TraderLlama, Husk, 16., true),
        (TraderLlama, Husk, 16.01, false),
        (TraderLlama, Frostbite, 6., true),
        (TraderLlama, Drowned, 6., true),
        (TraderLlama, Pillager, 6., true),
        (TraderLlama, Vindicator, 6., true),
        (TraderLlama, Evoker, 6., true),
        (TraderLlama, Illusioner, 6., true),
        (TraderLlama, Witch, 6., false),
        (TraderLlama, Ravager, 6., false),
        (SnowGolem, Blaze, 16., true),
        (SnowGolem, Skeleton, 16.01, false),
        (SnowGolem, Spider, 3., true),
        (SnowGolem, Enderman, 3., true),
        (SnowGolem, Creeper, 6., true),
        (SnowGolem, Ghast, 6., false),
        (SnowGolem, ZombieHorse, 4., false),
        (SnowGolem, Cow, 4., false),
    ] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, kind, 0, 0);
        let target = add(&mut l, prey, 3, 0);
        pin(&mut l, target, [d + 0.5, Y as f32, 0.5]);
        l.tick(&mut w, &[point(20, 5)]);
        assert_eq!(
            l.brains[&id].plan.goal == Goal::Skirmish,
            expected,
            "{kind:?} {prey:?} {d}"
        );
        if prey == Wolf {
            l.environment.owner.insert(target, 42);
            l.tick(&mut w, &[point(20, 5)]);
            assert_ne!(l.brains[&id].plan.goal, Goal::Skirmish);
            l.environment.owner.remove(&target);
        }
        l.rules.difficulty = Difficulty::Peaceful;
        l.tick(&mut w, &[point(20, 5)]);
        assert_ne!(l.brains[&id].plan.goal, Goal::Skirmish);
    }
}

#[test]
fn a_retaliatory_spit_is_single_and_never_transfers_to_a_different_explorer() {
    for (kind, disconnect, peaceful) in [
        (Llama, false, false),
        (Llama, true, false),
        (Llama, false, true),
        (TraderLlama, false, false),
    ] {
        let (mut l, mut w) = arena();
        if peaceful {
            l.rules.difficulty = Difficulty::Peaceful;
        }
        let id = add(&mut l, kind, 0, 0);
        let (a, p) = player(5, 6);
        let (b, q) = player(6, 2);
        l.alarm(id, 5, p.feet);
        let mut releases = Vec::new();
        for tick in 1..=210 {
            pin(&mut l, id, point(0, 0));
            if tick == 40 {
                reload(&mut l);
            }
            if disconnect && tick >= 40 {
                l.tick_players(&mut w, [(&b, &q)]);
            } else {
                l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
            }
            let brain = &l.brains[&id];
            assert_ne!(brain.plan.focus, Some(Focus::Player(b.owner)));
            if disconnect && tick >= 40 {
                assert_eq!(view(&l, id).aim_pitch(), None);
            }
            if view(&l, id).mob_signal() == MobSignal::Strike(0) {
                releases.push(tick);
            }
        }
        if peaceful || disconnect {
            assert!(releases.is_empty());
        } else if kind == Llama {
            assert_eq!(releases, [41]);
        } else {
            assert_eq!(releases.len(), 1);
            assert!((142..=154).contains(&releases[0]));
        }
    }
}

#[test]
fn cover_focus_change_and_skipped_release_samples_cannot_create_a_second_launch() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, SnowGolem, 0, 0);
    let first = add(&mut l, Zombie, 6, 0);
    let second = add(&mut l, Zombie, -6, 0);
    let mut shots = vec![];
    for t in 1..=53 {
        pin(&mut l, id, point(0, 0));
        pin(&mut l, first, point(6, 0));
        pin(&mut l, second, point(-6, 0));
        if t == 18 {
            for y in 0..=3 {
                w.set(2, Y + y, 0, Block::Stone);
            }
        }
        if t >= 24 {
            pin(&mut l, first, point(19, 0));
        }
        l.tick(&mut w, &[point(22, 6)]);
        if t == 44 {
            reload(&mut l);
        }
        if (18..24).contains(&t) {
            assert_eq!(view(&l, id).mob_signal(), MobSignal::Rest);
            assert_eq!(view(&l, id).aim_pitch(), None);
            assert_eq!(l.brains[&id].plan.destination, point(6, 0));
        }
        if t == 46 {
            assert_eq!(view(&l, id).mob_signal(), MobSignal::Strike(2));
        }
        if l.entities
            .iter()
            .any(|e| e.age == 0 && matches!(e.body, Body::Missile { arrow: false, .. }))
        {
            shots.push(t);
        }
    }
    assert_eq!(shots, [44]);
}

#[test]
fn first_contact_consumes_spit_and_snow_once_with_distinct_payloads() {
    for (kind, prey, expected) in [
        (Llama, Cow, 19),
        (SnowGolem, Blaze, 17),
        (SnowGolem, Cow, 20),
    ] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, kind, 0, 0);
        let near = add(&mut l, prey, 2, 0);
        let far = add(&mut l, prey, 4, 0);
        let start = above(point(0, 0), 1.1);
        let v = [5., 0., 0.];
        let action = if kind == Llama {
            Action::Shot(start, v, ShotKind::Spit, id)
        } else {
            Action::Missile(start, v, false, id)
        };
        l.resolve_actions(&mut w, vec![action]);
        reload(&mut l);
        ticks(&mut l, &mut w, point(22, 0), 2);
        assert_eq!(mob(&l, near).health, expected, "{kind:?} {prey:?}");
        assert_eq!(mob(&l, far).health, 20);
        assert_eq!(mob(&l, id).health, 20);
    }
}

#[test]
fn spit_loses_authority_in_water_behind_a_wall_or_when_its_shooter_vanishes() {
    for (block, removed) in [
        (Block::Air, false),
        (Block::Water, false),
        (Block::Stone, false),
        (Block::Air, true),
    ] {
        let (mut l, mut w) = arena();
        let source = add(&mut l, Llama, 0, 0);
        let (mut a, mut p) = player(44, 3);
        let (mut b, mut q) = player(45, 5);
        w.set(1, Y + 1, 0, block);
        l.resolve_actions(
            &mut w,
            vec![Action::Shot(
                above(point(0, 0), 1.3),
                [6., 0., 0.],
                ShotKind::Spit,
                source,
            )],
        );
        if removed {
            l.entities.retain(|e| e.id != source);
        }
        reload(&mut l);
        l.tick_players(&mut w, [(&b, &q), (&a, &p)]);
        l.tick_avatar(&mut w, &mut b, &mut q, false);
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        assert_eq!(
            a.vitals.health,
            if block == Block::Air && !removed {
                19
            } else {
                20
            }
        );
        assert_eq!(b.vitals.health, 20);
    }
}

#[test]
fn peaceful_interrupts_a_shot_in_flight_even_across_a_save() {
    for kind in [Llama, SnowGolem] {
        let (mut l, mut w) = arena();
        let source = add(&mut l, kind, 0, 0);
        let near = add(&mut l, Blaze, 2, 0);
        let start = above(point(0, 0), 1.1);
        let action = if kind == Llama {
            Action::Shot(start, [3., 0., 0.], ShotKind::Spit, source)
        } else {
            Action::Missile(start, [3., 0., 0.], false, source)
        };
        l.resolve_actions(&mut w, vec![action]);
        reload(&mut l);
        l.rules.difficulty = Difficulty::Peaceful;
        l.step_missiles(&mut w, &[]);
        assert_eq!(mob(&l, near).health, 20);
        assert!(l.arrow_flights.is_empty());
        assert_eq!(l.entities.last().unwrap().health, 0);
    }
}

#[test]
fn trajectories_apply_drag_on_opposite_sides_of_the_first_step() {
    for kind in [Llama, SnowGolem] {
        for wet in [false, true] {
            let (mut l, mut w) = arena();
            let source = add(&mut l, kind, 0, 0);
            let start = above(point(0, 0), 1.3);
            let v = [1.5, 0., 0.];
            let shot = if kind == Llama {
                Action::Shot(start, v, ShotKind::Spit, source)
            } else {
                Action::Missile(start, v, false, source)
            };
            l.resolve_actions(&mut w, vec![shot]);
            let id = l.next_id;
            if wet {
                w.set(0, Y + 1, 0, Block::Water);
            }
            l.tick(&mut w, &[point(18, 0)]);
            if wet && kind == Llama {
                assert!(!l.entities.iter().any(|e| e.id == id && e.health > 0));
                continue;
            }
            let e = mob(&l, id);
            let (velocity, age) = e.projectile_sample().unwrap();
            assert_eq!(age, 1);
            let drag = if wet { 0.8 } else { 0.99 };
            assert!((velocity[0] - 1.5 * drag).abs() < 1e-5);
            if kind == Llama {
                assert_eq!(velocity[1], -0.06);
                assert_eq!(e.at, [start[0] + 1.5, start[1], start[2]]);
            } else {
                assert!((velocity[1] + 0.03 * drag).abs() < 1e-5);
                assert!((e.at[0] - start[0] - velocity[0]).abs() < 1e-5);
            }
        }
    }
}

fn visit() -> (Life, World, u64, u64, u64) {
    let (mut l, mut w) = arena();
    l.time = 11_808_000;
    let bystander = add(&mut l, TraderLlama, 4, 0);
    let unrelated = add(&mut l, WanderingTrader, 1, 0);
    assert!(l.leads.is_empty());
    assert!(l.families.visitors.is_empty());
    l.rules.spawn_animals = true;
    l.spawn_near(&mut w, &[point(0, 0)]);
    l.rules.spawn_animals = false;
    let (trader, a, b) = (unrelated + 1, unrelated + 2, unrelated + 3);
    assert_eq!(mob(&l, trader).at, point(-1, -1));
    assert_eq!(mob(&l, a).at, point(-4, 2));
    assert_eq!(mob(&l, b).at, point(-5, -2));
    assert_eq!(l.leads.len(), 2);
    assert_eq!(l.families.visitors.len(), 3);
    assert!(!l.families.visitors.contains_key(&bystander));
    assert!(!l.families.visitors.contains_key(&unrelated));
    assert!(l.leads.iter().any(|link| link.held_by(a, trader)));
    assert!(l.leads.iter().any(|link| link.held_by(b, trader)));
    reload(&mut l);
    (l, w, trader, a, b)
}

#[test]
fn natural_escorts_link_only_their_trader_and_each_broken_lead_drops_once() {
    let (mut l, mut w, trader, a, b) = visit();
    let viewer = Explorer::default();
    let views = l.lead_views(&l.resident_views(), &viewer, point(0, 0), []);
    assert_eq!(views.len(), 2);
    assert!(
        views
            .iter()
            .all(|v| !v.knot && !v.local && v.to == above(mob(&l, trader).at, 1.05))
    );
    let without: Vec<_> = l
        .resident_views()
        .iter()
        .filter(|e| e.id != trader)
        .cloned()
        .collect();
    assert!(l.lead_views(&without, &viewer, point(0, 0), []).is_empty());
    pin(&mut l, a, point(20, 1));
    l.lead_targets(&mut w, &[]);
    assert_eq!(l.leads.len(), 1);
    assert!(l.leads[0].held_by(b, trader));
    l.entities.retain(|e| e.id != trader);
    for _ in 0..2 {
        reload(&mut l);
        l.lead_targets(&mut w, &[]);
        assert!(l.leads.is_empty());
        assert_eq!(
            l.entities
                .iter()
                .filter(|e| matches!(e.body,Body::Drop(s) if s.id==420))
                .count(),
            2
        );
    }
}

#[test]
fn a_successful_sale_pauses_the_escort_once_but_repeated_failed_uses_do_not() {
    let (mut l, mut w, trader, a, b) = visit();
    let mut visitor = Explorer::default();
    let mut action = aim(point(-1, 1)[0]);
    action.feet = point(-1, 1);
    let start = l.families.visitors.clone();
    for _ in 0..2 {
        let quote = l
            .village_view(action.feet, visitor.owner, &l.resident_views())
            .trader_offer(mob(&l, trader), 0)
            .unwrap();
        assert!(!quote.sold_out);
        visitor.pack.items.belt[0] = Some(quote.cost);
        l.act(&mut w, &mut visitor, action, false, Some(Command::Use));
    }
    reload(&mut l);
    l.tick(&mut w, &[action.feet]);
    assert_eq!(l.families.visitors, start);
    for _ in 0..4 {
        let quote = l
            .village_view(action.feet, visitor.owner, &l.resident_views())
            .trader_offer(mob(&l, trader), 0)
            .unwrap();
        assert!(quote.sold_out);
        visitor.pack.items.belt[0] = Some(quote.cost);
        l.act(&mut w, &mut visitor, action, false, Some(Command::Use));
        assert_eq!(visitor.pack.items.belt[0], Some(quote.cost));
    }
    l.tick(&mut w, &[action.feet]);
    for id in [a, b, trader] {
        assert_eq!(l.families.visitors[&id], start[&id] - 1);
    }
    l.families.visitors.insert(trader, 1);
    l.tick(&mut w, &[action.feet]);
    assert!(l.families.markets.is_empty());
}

#[test]
fn a_caravan_leaves_only_after_active_steps_without_dropping_free_leads() {
    let (mut l, mut w, trader, a, b) = visit();
    l.entities.reverse();
    l.families.visitors.insert(trader, 2);
    l.time += 3_000_000;
    l.set_world_time(u64::MAX - 1);
    let mut spectator = Observer::at(point(0, 0));
    spectator.active = false;
    l.retire_visitors(&w, &[spectator, Observer::at(point(90, 0))]);
    assert_eq!(l.families.visitors[&trader], 2);
    let fresh = World::new(7);
    l.retire_visitors(&fresh, &[Observer::at(point(0, 0))]);
    assert_eq!(l.families.visitors[&trader], 2);
    l.tick(&mut w, &[point(0, 0)]);
    assert_eq!(l.families.visitors[&trader], 1);
    assert!(!l.entities.iter().any(|e| e.id == a || e.id == b));
    reload(&mut l);
    l.tick(&mut w, &[point(0, 0)]);
    assert!(l.families.visitors.is_empty());
    assert!(l.leads.is_empty());
    assert!(
        !l.entities
            .iter()
            .any(|e| e.id == trader || matches!(e.body,Body::Drop(s) if s.id==420))
    );
    assert!(l.entities.iter().any(|e| e.id == 1));
    assert!(l.entities.iter().any(|e| e.id == 2));
}

#[test]
fn an_escort_distinguishes_its_own_holder_from_a_bystander_and_stops_at_five() {
    for (d, cut, peaceful, expected) in [
        (4, false, false, vec![41, 81]),
        (5, false, false, vec![]),
        (4, true, false, vec![]),
        (4, false, true, vec![]),
    ] {
        let (mut l, mut w, trader, id, other) = visit();
        if peaceful {
            l.rules.difficulty = Difficulty::Peaceful;
        }
        let (a, p) = player(42, d);
        let (b, q) = player(43, -2);
        l.alarm(2, 43, q.feet);
        l.alarm(trader, 42, p.feet);
        let mut launches = Vec::new();
        for t in 1..=82 {
            pin(&mut l, trader, point(0, 0));
            pin(&mut l, id, point(1, 0));
            pin(&mut l, other, point(1, -1));
            if t == 40 {
                reload(&mut l);
                if cut {
                    l.unclip_resident(trader);
                }
            }
            l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
            if view(&l, id).mob_signal() == MobSignal::Strike(0) {
                launches.push(t);
            }
            assert_ne!(l.brains[&id].plan.focus, Some(Focus::Player(43)));
            assert_ne!(l.brains[&1].plan.goal, Goal::Skirmish);
        }
        assert_eq!(launches, expected, "d={d} cut={cut} peaceful={peaceful}");
    }
}

fn escort_draw(idle: u64) -> (Life, World, u64, u64, u64) {
    let (mut l, mut w, trader, a, b) = visit();
    let (attacker, p) = player(42, 4);
    let (visitor, q) = player(43, -2);
    l.alarm(trader, attacker.owner, p.feet);
    // Age the alarm without advancing the loaded caravan's visitor clocks.
    l.time += idle;
    for _ in 0..40 {
        pin(&mut l, trader, point(0, 0));
        pin(&mut l, a, point(1, 0));
        pin(&mut l, b, point(1, -1));
        l.tick_players(&mut w, [(&attacker, &p), (&visitor, &q)]);
    }
    reload(&mut l);
    for id in [a, b] {
        assert_eq!(l.brains[&id].plan.focus, Some(Focus::Player(42)));
        assert_eq!(view(&l, id).mob_signal(), MobSignal::Draw(19));
    }
    (l, w, trader, a, b)
}

fn spit_sources(l: &Life) -> Vec<u64> {
    let mut ids = Vec::new();
    for e in &l.entities {
        if let Body::Shot {
            kind: ShotKind::Spit,
            ..
        } = e.body
        {
            let (id, kind) = l.arrow_flights[&e.id].source.unwrap();
            assert_eq!(kind, TraderLlama);
            ids.push(id);
        }
    }
    ids.sort_unstable();
    ids
}

#[test]
fn escort_defense_follows_the_attacker_on_rejoin_but_not_a_replacement() {
    for same_owner in [true, false] {
        let (mut l, mut w, trader, a, b) = escort_draw(0);
        let (attacker, p) = player(42, 4);
        let (visitor, q) = player(43, -2);
        if same_owner {
            // Recreate both players and reverse observer order at release.
            l.tick_players(&mut w, [(&visitor, &q), (&attacker, &p)]);
            assert_eq!(spit_sources(&l), [a, b]);
            for id in [a, b] {
                assert_eq!(l.brains[&id].plan.focus, Some(Focus::Player(42)));
            }
        } else {
            // Another owner occupies the attacker's exact position for one tick.
            l.tick_players(&mut w, [(&visitor, &p)]);
            assert!(spit_sources(&l).is_empty());
            reload(&mut l);
            l.tick_players(&mut w, [(&visitor, &q), (&attacker, &p)]);
            assert!(spit_sources(&l).is_empty());
            for id in [a, b] {
                assert_ne!(l.brains[&id].plan.goal, Goal::Skirmish);
                assert!(l.brains[&id].alarm.is_none());
                assert!(l.leads.iter().any(|link| link.held_by(id, trader)));
            }
        }
    }
}

#[test]
fn escort_defense_expires_before_release_or_ends_for_just_the_separated_llama() {
    let (actor, p) = player(42, 4);
    // The shot is due after 41 active ticks. Retaliation ends at 240.
    for idle in [198, 199] {
        let (mut l, mut w, _, a, b) = escort_draw(idle);
        l.tick_players(&mut w, [(&actor, &p)]);
        assert_eq!(
            spit_sources(&l),
            if idle == 198 { vec![a, b] } else { vec![] }
        );
    }

    let (mut l, mut w, trader, a, b) = escort_draw(0);
    pin(&mut l, a, point(20, 1));
    l.lead_targets(&mut w, &[]);
    assert_eq!(l.leads.len(), 1);
    assert!(l.leads[0].held_by(b, trader));
    // Bring the former escort back into range before the scheduled shot.
    pin(&mut l, a, point(1, 0));
    reload(&mut l);
    l.tick_players(&mut w, [(&actor, &p)]);
    assert_eq!(spit_sources(&l), [b]);
    assert_ne!(l.brains[&a].plan.goal, Goal::Skirmish);

    let (mut l, mut w, trader, a, b) = escort_draw(0);
    l.families.visitors.insert(trader, 2);
    reload(&mut l);
    l.tick_players(&mut w, [(&actor, &p)]);
    assert_eq!(l.families.visitors[&trader], 1);
    assert!(!l.entities.iter().any(|e| e.id == a || e.id == b));
    assert!(l.leads.is_empty());
    assert!(spit_sources(&l).is_empty());
}

#[test]
fn living_escorts_respond_to_a_creature_hitting_the_trader() {
    let (mut l, mut w, trader, id, _) = visit();
    let attacker = add(&mut l, Fox, 1, 1);
    let m = Mob::snapshot(mob(&l, attacker), &l.environment, false, l.time).unwrap();
    let before = mob(&l, trader).health;
    l.creature_strike(&w, trader, m);
    assert!(mob(&l, trader).health < before);
    reload(&mut l);
    pin(&mut l, id, point(0, 0));
    l.tick(&mut w, &[point(10, 0)]);
    assert_eq!(l.brains[&id].plan.focus, Some(Focus::Creature(attacker)));
    assert_ne!(l.brains[&1].plan.focus, Some(Focus::Creature(attacker)));
}

#[test]
fn profile_and_time_gates_do_not_attach_companions_to_egg_spawns() {
    for (generator, enabled, time) in [
        (Generator::Watersheds, false, 11_808_000),
        (Generator::Watersheds, true, 11_807_980),
        (Generator::Void, true, 11_808_000),
        (Generator::RegionalNether, true, 11_808_000),
        (Generator::RegionalEnd, true, 11_808_000),
    ] {
        let (mut l, mut w) = arena_in(generator);
        l.spawn_creature(point(2, 0), WanderingTrader);
        l.spawn_creature(point(3, 0), TraderLlama);
        l.rules.spawn_animals = enabled;
        l.time = time;
        l.spawn_near(&mut w, &[point(0, 0)]);
        assert!(l.leads.is_empty());
        assert!(l.families.visitors.is_empty());
    }
}
