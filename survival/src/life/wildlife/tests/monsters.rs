use super::*;
use Creature::*;
use brain::Focus;

#[test]
fn the_pigman_group_retaliates_against_its_instigator_and_leaves_other_groups_neutral() {
    let (mut life, mut w) = arena();
    let struck = add(&mut life, Pigman, 2, 0);
    let nearby = add(&mut life, Pigman, 5, 1);
    let farther = add(&mut life, Pigman, 22, 0);
    let away = add(&mut life, Pigman, 12, 0);
    life.entities.last_mut().unwrap().at[1] += 11.;
    let (mut attacker, p) = player(44, 0);
    let (mut passerby, q) = player(51, 6);
    life.act(
        &mut w,
        &mut attacker,
        Aim {
            feet: p.feet,
            direction: [0.90, -0.435, 0.],
            ..aim(0.)
        },
        false,
        Some(Command::Attack),
    );
    // Allow the struck pigman to land before closing the gap.
    for _ in 0..36 {
        life.tick_players(&mut w, [(&passerby, &q), (&attacker, &p)]);
        life.tick_actor(&mut w, &mut passerby, q.feet, false);
        life.tick_actor(&mut w, &mut attacker, p.feet, false);
    }
    assert_eq!(passerby.vitals.health, 20);
    assert!(attacker.vitals.health < 20);
    for id in [struck, nearby, farther] {
        assert!(matches!(
            life.brains[&id].plan.focus,
            Some(Focus::Player(44))
        ));
    }
    assert!(life.brains[&away].plan.focus.is_none());
    assert!(mob(&life, nearby).at[0] < 4.);
    life.time += 780;
    life.tick_players(&mut w, [(&passerby, &q), (&attacker, &p)]);
    assert!(life.brains[&nearby].plan.focus.is_none());
}

#[test]
fn endermen_need_a_clear_gaze_and_teleport_only_onto_dry_ground() {
    let (mut life, mut w) = arena();
    let id = add(&mut life, Enderman, 12, 0);
    let (actor, mut p) = player(12, 0);
    p.yaw = std::f32::consts::FRAC_PI_2;
    p.pitch = (0.88_f32 / 12.).atan();
    for y in Y..=Y + 3 {
        w.set(6, y, 0, Block::Stone);
    }
    life.tick_players(&mut w, [(&actor, &p)]);
    assert!(life.brains[&id].alarm.is_none());
    for y in Y..=Y + 3 {
        w.set(6, y, 0, Block::Air);
    }
    for _ in 0..5 {
        life.tick_players(&mut w, [(&actor, &p)]);
    }
    let before = mob(&life, id).at;
    assert!(dist(before, p.feet) > 100.);
    // Looking directly at an angry Enderman arrests its approach. Water
    // can still force an escape, and only dry destinations are suitable.
    for x in 6..=12 {
        for z in -6..=6 {
            w.set(x, Y, z, Block::Water);
        }
    }
    life.tick_players(&mut w, [(&actor, &p)]);
    let at = mob(&life, id).at;
    assert!(dist(at, before) > 16.);
    assert!(!terrain::water(w.get(cell(at)[0], Y, cell(at)[2])));
    assert_eq!(at[1], Y as f32);
    assert!(matches!(
        life.brains[&id].plan.focus,
        Some(Focus::Player(12))
    ));
}

#[test]
fn both_spiders_acquire_in_low_light_and_only_cave_spiders_poison() {
    for kind in [Spider, CaveSpider] {
        let (mut life, mut w) = arena();
        life.set_world_time(1000);
        let id = add(&mut life, kind, 1, 0);
        let (mut actor, p) = player(7, 0);
        for _ in 0..25 {
            life.tick_players(&mut w, [(&actor, &p)]);
            life.tick_actor(&mut w, &mut actor, p.feet, false);
        }
        assert!(life.brains[&id].plan.focus.is_none());
        assert_eq!(actor.vitals.health, 20);
        life.set_world_time(16_000);
        for _ in 0..40 {
            life.tick_players(&mut w, [(&actor, &p)]);
            life.tick_actor(&mut w, &mut actor, p.feet, false);
        }
        if kind == Spider {
            assert_eq!(actor.poison, 0);
        } else {
            assert!(actor.poison > 0);
        }
        assert!(actor.vitals.health < 20, "{kind:?}");
    }
}

#[test]
fn dawn_cancels_a_spiders_pending_attack_unless_provoked() {
    for provoked in [false, true] {
        let (mut life, mut w) = arena();
        let id = add(&mut life, Spider, 1, 0);
        let (mut actor, p) = player(90, 0);
        if provoked {
            life.alarm(id, actor.owner, p.feet);
        }
        life.tick_players(&mut w, [(&actor, &p)]);
        assert!(life.brains[&id].plan.focus.is_some());
        life.brains.get_mut(&id).unwrap().next_attack = life.time + 1;
        life.set_world_time(1_000);
        life.tick_players(&mut w, [(&actor, &p)]);
        life.tick_actor(&mut w, &mut actor, p.feet, false);
        assert_eq!(life.brains[&id].plan.focus.is_some(), provoked);
        assert_eq!(actor.vitals.health < 20, provoked);
    }
}

#[test]
fn nearby_silverfish_hear_an_attack_and_move_to_investigate_out_of_sight() {
    let (mut life, mut w) = arena();
    let id = add(&mut life, Silverfish, 2, 0);
    let group = add(&mut life, Silverfish, 12, 0);
    let far = add(&mut life, Silverfish, -14, 0);
    // The group at x12 is now inside normal sight range. Isolate hearing.
    for z in -2..=2 {
        for y in Y..=Y + 2 {
            w.set(6, y, z, Block::Stone);
        }
    }
    life.alarm(id, 0, point(0, 0));
    ticks(&mut life, &mut w, point(0, 0), 15);
    assert_eq!(life.brains[&group].plan.goal, Goal::Investigate);
    assert!(mob(&life, group).at[0] < 12.);
    assert!(life.brains[&far].alarm.is_none());
}

#[test]
fn cubes_hop_at_different_heights_and_their_small_offspring_keep_moving() {
    for kind in [Slime, MagmaCube] {
        for body in [Body::Creature(kind), Body::Young(kind)] {
            let peak = match body {
                Body::Young(MagmaCube) => 1.836,
                Body::Creature(MagmaCube) => 2.517,
                _ => 1.252,
            };
            let (mut life, mut w) = arena();
            life.entity(point(0, 0), body, 10);
            let mut highest = 0.;
            let mut landed = false;
            life.entities[0].age = DAY as u32;
            for _ in 0..20 {
                life.tick(&mut w, &[point(8, 0)]);
                let y = life.entities[0].at[1] - Y as f32;
                highest = f32::max(highest, y);
                landed |= highest > 0. && y == 0.;
            }
            assert!(
                landed && (peak - highest).abs() < 0.002,
                "{body:?} peak {highest}"
            );
            assert!(life.entities[0].at[0] > 1.3);
            assert_eq!(
                matches!(body, Body::Young(_)),
                matches!(life.entities[0].body, Body::Young(_))
            );
        }
    }
}

#[test]
fn ranged_creatures_reposition_and_fire_on_distinct_cadences_only_with_sight() {
    for (kind, expected) in [(Skeleton, 2), (Ghast, 1), (Blaze, 3)] {
        let (mut life, mut w) = arena();
        let id = add(&mut life, kind, 0, 0);
        let target = point(4, 0);
        let mut shots = Vec::new();
        let mut drew = false;
        for t in 0..if kind == Skeleton { 85 } else { 75 } {
            life.tick(&mut w, &[target]);
            let pose = life
                .visible(target)
                .into_iter()
                .find(|e| e.id == id)
                .unwrap()
                .mob_signal();
            drew |= matches!(pose, MobSignal::Draw(_));
            if life.entities.iter().any(|e| {
                e.age == 0
                    && matches!(
                        e.body,
                        Body::Missile { arrow: true, .. }
                            | Body::Shot {
                                kind: ShotKind::SmallFireball | ShotKind::Fireball,
                                ..
                            }
                    )
            }) {
                if kind == Skeleton || shots.is_empty() {
                    assert!(drew, "missing charge for {kind:?}");
                    assert_eq!(pose, MobSignal::Strike(0));
                    drew = false;
                }
                shots.push(t);
            }
        }
        let position = mob(&life, id).at;
        let range = (target[0] - position[0]).hypot(target[2] - position[2]);
        assert!(range > 5., "{kind:?} at {position:?}");
        if kind != Skeleton {
            assert!(position[1] > Y as f32 + 0.5, "{kind:?} at {position:?}");
        }
        assert_eq!(shots.len(), expected, "{kind:?} shots at {shots:?}");
        if kind == Skeleton {
            assert_eq!(shots, [22, 82]);
        }
        if kind == Blaze {
            assert_eq!(shots, [60, 66, 72]);
        }
        for y in Y..=Y + 9 {
            for z in -10..=10 {
                w.set(3, y, z, Block::Stone);
            }
        }
        for _ in 0..50 {
            life.tick(&mut w, &[target]);
            assert!(
                !life.entities.iter().any(|e| e.age == 0
                    && matches!(
                        e.body,
                        Body::Missile { .. } | Body::Thrown { .. } | Body::Shot { .. }
                    )),
                "{kind:?} fired through cover"
            );
        }
    }
}

#[test]
fn only_skeletons_detour_to_escape_the_sun() {
    for kind in [Zombie, Skeleton, Stray, Bogged] {
        let (mut life, mut w) = arena();
        life.set_world_time(1000);
        let id = add(&mut life, kind, 0, 0);
        for x in 2..=4 {
            for z in -2..=2 {
                w.set(x, Y + 2, z, Block::Stone);
            }
        }
        ticks(&mut life, &mut w, point(-12, 0), 30);
        assert_eq!(
            terrain::exposed(&mut w, mob(&life, id).at),
            kind == Zombie,
            "{kind:?}"
        );
    }
}

#[test]
fn creative_dead_and_absent_players_are_never_targets() {
    let (mut life, mut w) = arena();
    let (mut creative, creative_p) = player(5, 0);
    let (mut fallen, fallen_p) = player(9, 2);
    let (survivor, survivor_p) = player(11, 11);
    creative.mode = crate::progress::Mode::Creative;
    fallen.vitals.health = 0;
    let id = add(&mut life, Creeper, 1, 0);
    for _ in 0..40 {
        life.tick_players(
            &mut w,
            [
                (&creative, &creative_p),
                (&fallen, &fallen_p),
                (&survivor, &survivor_p),
            ],
        );
    }
    assert!(matches!(
        life.brains[&id].plan.focus,
        Some(Focus::Player(11))
    ));
    assert!(!life.creeper_fuses.contains_key(&id));
    for _ in 0..15 {
        life.tick_players(&mut w, [(&creative, &creative_p), (&fallen, &fallen_p)]);
    }
    assert!(life.brains[&id].plan.focus.is_none());
    assert!(!life.creeper_fuses.contains_key(&id));
}

#[test]
fn hunting_does_not_allow_contact_through_a_wall() {
    let (mut life, mut w) = arena();
    let (mut actor, mut p) = player(33, 0);
    p.feet[0] = 0.9;
    let id = add(&mut life, Zombie, 2, 0);
    life.tick_players(&mut w, [(&actor, &p)]);
    assert!(matches!(
        life.brains[&id].plan.focus,
        Some(Focus::Player(33))
    ));
    life.brains.get_mut(&id).unwrap().next_attack = 0;
    for y in Y..=Y + 2 {
        w.set(1, y, 0, Block::Stone);
    }
    life.entities[0].at[0] = 2.1;
    life.tick_actor(&mut w, &mut actor, p.feet, false);
    assert_eq!(actor.vitals.health, 20);
    w.set(1, Y, 0, Block::Air);
    life.tick_actor(&mut w, &mut actor, p.feet, false);
    assert!(actor.vitals.health < 20);
}

#[test]
fn player_projectiles_alert_the_nearby_group_as_well_as_the_individual() {
    let (mut life, mut w) = arena();
    let id = add(&mut life, Pigman, 3, 0);
    let pack = add(&mut life, Pigman, 6, 1);
    let (actor, p) = player(51, 0);
    life.launch_projectile(above(p.feet, 0.65), [2.9, 0., 0.], 262, Some(actor.owner));
    life.tick_players(&mut w, [(&actor, &p)]);
    assert!(mob(&life, id).health < 20);
    assert!(matches!(
        life.brains[&pack].plan.focus,
        Some(Focus::Player(51))
    ));
}

#[test]
fn a_fatal_arrow_does_not_alert_other_pigmen() {
    for victim in [Body::Creature(Pigman), Body::Young(Pigman)] {
        let (mut life, mut w) = arena();
        life.entity(point(3, 0), victim, 1);
        let pack = add(&mut life, Pigman, 6, 1);
        let (actor, p) = player(51, 0);
        life.launch_projectile(above(p.feet, 0.65), [2.9, 0., 0.], 262, Some(actor.owner));
        life.tick_players(&mut w, [(&actor, &p)]);
        assert!(!life.entities.iter().any(|e| e.id == 1));
        assert!(life.brains[&pack].plan.focus.is_none());
    }
}

#[test]
fn fuse_views_reverse_on_retreat_for_both_variants_without_changing_age() {
    for charged in [false, true] {
        let (mut life, mut w) = arena();
        let id = add(&mut life, Creeper, 1, 0);
        if charged {
            life.charged_creepers.insert(id);
        }
        let signal = |l: &Life| {
            let view = l
                .visible(point(0, 0))
                .into_iter()
                .find(|e| e.id == id)
                .unwrap();
            assert_eq!(matches!(view.body, Body::ChargedCreeper), charged);
            let peer: ActorView =
                serde_json::from_slice(&serde_json::to_vec(&view).unwrap()).unwrap();
            assert_eq!(mob(l, id).as_view().mob_signal(), MobSignal::Rest);
            peer.mob_signal()
        };
        ticks(&mut life, &mut w, point(0, 0), 1);
        assert_eq!(signal(&life), MobSignal::Fuse(0));
        ticks(&mut life, &mut w, point(0, 0), 12);
        assert_eq!(signal(&life), MobSignal::Fuse(12));
        life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        assert_eq!(signal(&life), MobSignal::Fuse(12));
        ticks(&mut life, &mut w, point(10, 0), 5);
        // One last growth step at the turn, then four steps of deflation.
        assert_eq!(signal(&life), MobSignal::Fuse(9));
        ticks(&mut life, &mut w, point(10, 0), 9);
        assert_eq!(signal(&life), MobSignal::Rest);
        ticks(&mut life, &mut w, point(0, 0), 1);
        assert_eq!(signal(&life), MobSignal::Fuse(0));
        ticks(&mut life, &mut w, point(0, 0), 1);
        assert_eq!(signal(&life), MobSignal::Fuse(1));
    }
}

#[test]
fn contact_impulse_and_visible_strike_are_not_replayed_during_recovery() {
    let (mut life, mut w) = arena();
    let (mut actor, mut p) = player(33, 0);
    let id = add(&mut life, Zombie, 1, 0);
    life.tick_players(&mut w, [(&actor, &p)]);
    life.brains.get_mut(&id).unwrap().next_attack = 0;
    let start = p.feet;
    life.tick_avatar(&mut w, &mut actor, &mut p, false);
    assert!(p.feet[0] < start[0]);
    assert!(actor.vitals.hurt_phase() > 0.);
    assert_eq!(
        life.visible(start)
            .iter()
            .find(|e| e.id == id)
            .unwrap()
            .mob_signal(),
        MobSignal::Strike(0)
    );
    let after = p.feet;
    life.tick_avatar(&mut w, &mut actor, &mut p, false);
    assert_eq!(after, p.feet);
    actor.vitals = Default::default();
    actor.vitals.health = 1;
    life.brains.get_mut(&id).unwrap().next_attack = 0;
    life.tick_avatar(&mut w, &mut actor, &mut p, false);
    assert_eq!(actor.vitals.death_message(), "Slain by a zombie");
}

#[test]
fn gourds_carved_head_prevents_new_enderman_gaze_but_does_not_cancel_anger() {
    let (mut life, mut w) = arena();
    let id = add(&mut life, Enderman, 12, 0);
    let (mut actor, mut p) = player(12, 0);
    p.yaw = std::f32::consts::FRAC_PI_2;
    p.pitch = (0.88_f32 / 12.).atan();
    let mask = Some(crate::Stack::one(4256));
    actor.gear.armor[0] = mask;
    life.tick_players(&mut w, [(&actor, &p)]);
    assert!(life.brains[&id].alarm.is_none());
    actor.gear.armor[0] = None;
    actor.pack.items.belt[0] = mask;
    for _ in 0..5 {
        life.tick_players(&mut w, [(&actor, &p)]);
    }
    assert!(life.brains[&id].alarm.is_some());
    actor.gear.armor[0] = actor.pack.items.belt[0].take();
    life.tick_players(&mut w, [(&actor, &p)]);
    assert!(life.brains[&id].alarm.is_some());
}

#[test]
fn detonations_start_at_the_actual_position_after_a_fuse_reload() {
    for charged in [false, true] {
        let (mut life, mut w) = arena();
        let at = [-0.125, Y as f32, 0.875];
        life.entity(at, Body::Creature(Creeper), 20);
        let id = life.entities.last().unwrap().id;
        if charged {
            life.charged_creepers.insert(id);
        }
        let player = point(1, 0);
        ticks(&mut life, &mut w, player, 12);
        life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        for _ in 0..24 {
            let before = mob(&life, id).at;
            ticks(&mut life, &mut w, player, 1);
            if let Some(blast) = life.blasts().first() {
                assert_eq!(blast.at, cell(before));
                assert_eq!(blast.origin(), before);
                assert_eq!(blast.power, if charged { 6. } else { 3. });
                break;
            }
        }
        assert!(!life.entities.iter().any(|e| e.id == id));
    }
}

#[test]
fn charged_blast_awards_one_head_only_for_a_newly_killed_eligible_target() {
    for (victims, expected) in [
        (vec![Creeper], vec![4320]),
        (vec![Skeleton], vec![4324]),
        (vec![WitherSkeleton], vec![4325]),
        (vec![WitherSkeleton, WitherSkeleton], vec![4325]),
        (vec![Zombie], vec![4326]),
        (vec![Piglin], vec![4322]),
        (vec![Piglin, PiglinBrute], vec![4322]),
        (
            vec![Creeper, Piglin, Zombie, Skeleton],
            vec![4320, 4322, 4324, 4326],
        ),
        (vec![PiglinBrute, Pigman, Husk, Stray, Bogged, Cow], vec![]),
    ] {
        for charged in [false, true] {
            let (mut life, mut w) = arena();
            let id = add(&mut life, Creeper, 0, 0);
            if charged {
                life.charged_creepers.insert(id);
            }
            life.entity(point(-1, 0), Body::Creature(Skeleton), 0);
            let far = add(&mut life, Zombie, 20, 1);
            for &kind in &victims {
                life.entity(point(1, 0), Body::Creature(kind), 1);
            }
            let power = if charged { 6 } else { 3 };
            life.resolve_actions(&mut w, vec![Action::Blast(id, point(0, 0), power)]);
            assert_eq!(mob(&life, far).health, 20);
            assert!(life.entities.iter().all(|e| e.id != id));
            let heads: Vec<_> = life
                .entities
                .iter()
                .filter_map(|e| match e.body {
                    Body::Drop(s) if matches!(s.id, 4320..=4326) => Some(s),
                    _ => None,
                })
                .collect();
            assert_eq!(
                heads.len(),
                usize::from(charged && !expected.is_empty()),
                "{victims:?}"
            );
            for s in heads {
                assert!(expected.contains(&s.id));
                assert_eq!(s, Stack::one(s.id));
            }
        }
    }
}

#[test]
fn every_mounted_head_drops_the_portable_item_after_a_blast() {
    for id in 4320..=4326 {
        let mut w = World::new(7);
        let mut life = Life::default();
        let base = Block::from_item(id, 0).unwrap();
        for (x, wall) in [(-1, false), (1, true)] {
            w.set(x, Y, 0, base.head_pose(4, wall, true).unwrap());
        }
        let blast = life.machines.detonate(&mut w, [0, Y, 0], 4, life.time);
        assert_eq!(blast.broken.len(), 2);
        life.apply_blast(&mut w, blast);
        assert_eq!(life.entities.len(), 2, "{base:?}");
        assert!(
            life.entities
                .iter()
                .all(|e| matches!(e.body, Body::Drop(s) if s == Stack::one(id)))
        );
    }
}

#[test]
fn wearing_the_matching_head_halves_initial_detection_range() {
    for (kind, head) in [(Creeper, 4320), (Skeleton, 4324), (Zombie, 4326)] {
        let half = if kind == Zombie { 17 } else { 8 };
        for (worn, range, detected) in [
            (head, half, true),
            (head, half + 1, false),
            (head, 10, kind == Zombie),
            (4321, 10, true),
        ] {
            let (mut life, mut w) = arena();
            let (mut actor, p) = player(41, 0);
            actor.gear.armor[0] = Some(Stack::one(worn));
            let id = add(&mut life, kind, range, 0);
            for _ in 0..if kind == Skeleton { 3 } else { 1 } {
                life.entities[0].at = point(range, 0);
                life.tick_players(&mut w, [(&actor, &p)]);
            }
            assert_eq!(
                matches!(life.brains[&id].plan.focus, Some(Focus::Player(41))),
                detected,
                "{kind:?} {range} {worn}"
            );
        }
    }
}

#[test]
fn lightning_charges_even_a_wounded_creeper_without_direct_damage() {
    let (mut life, mut w) = arena();
    let fresh = add(&mut life, Creeper, 0, 0);
    life.entity(point(1, 0), Body::Creature(Creeper), 1);
    let wounded = life.entities.last().unwrap().id;
    let outside = add(&mut life, Creeper, 8, 0);
    let zombie = add(&mut life, Zombie, 2, 0);
    for strike in 1..=2 {
        life.strike_creatures(
            &mut w,
            crate::environment::Lightning {
                at: [0, Y, 0],
                tick: life.time,
            },
        );
        for (id, hp) in [(fresh, 20), (wounded, 1)] {
            assert_eq!(mob(&life, id).health, hp);
            assert!(life.charged_creepers.contains(&id));
            assert!(life.burning.contains_key(&id));
        }
        assert!(!life.charged_creepers.contains(&outside));
        assert!(!life.burning.contains_key(&outside));
        assert_eq!(mob(&life, zombie).health, 20 - 5 * strike);
    }
}

#[test]
fn a_lightning_charged_creeper_pays_a_head_after_reloading_mid_fuse() {
    let (mut life, mut w) = arena();
    let id = add(&mut life, Creeper, 1, 0);
    life.strike_creatures(
        &mut w,
        crate::environment::Lightning {
            at: [1, Y, 0],
            tick: life.time,
        },
    );
    assert!(life.charged_creepers.contains(&id));
    ticks(&mut life, &mut w, point(0, 0), 12);
    life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    let victim = add(&mut life, Zombie, 2, 0);
    ticks(&mut life, &mut w, point(0, 0), 20);
    assert!(!life.entities.iter().any(|e| e.id == id || e.id == victim));
    assert_eq!(
        life.entities
            .iter()
            .filter(|e| matches!(e.body, Body::Drop(s) if s == Stack::one(4326)))
            .count(),
        1
    );
}

#[test]
fn visible_monsters_and_missiles_keep_moving_only_with_loaded_neighbors() {
    use rustcraft_voxel::{ChunkPos, Column};
    for (ready, observers, moves) in [
        (true, &[point(0, 8)][..], true),
        (false, &[point(0, 8)][..], false),
        (true, &[point(-8, 8)][..], false),
        (true, &[point(-8, 8), point(0, 8)][..], true),
    ] {
        let (mut life, mut w) = arena();
        for x in 4..=6 {
            for z in -1..=1 {
                if ready || (x, z) != (6, 1) {
                    w.install(ChunkPos { x, z }, Column::empty_for(w.generator()));
                }
            }
        }
        let start = [88.5, Y as f32 + 2., 8.5];
        w.set(88, Y - 1, 8, Block::Stone);
        life.entity(start, Body::Creature(Zombie), 20);
        let zombie = life.entities.last().unwrap().id;
        let cow = add(&mut life, Cow, 84, 8);
        let arrow_start = [88.5, Y as f32 + 4., 8.5];
        life.entity(
            arrow_start,
            Body::Missile {
                velocity: [0.3, 0., 0.],
                arrow: true,
            },
            1,
        );
        let arrow = life.entities.last().unwrap().id;
        let snow_start = [88.5, Y as f32 + 4., 5.5];
        life.entity(
            snow_start,
            Body::Missile {
                velocity: [0.5, 0., 0.],
                arrow: false,
            },
            1,
        );
        let snow = life.entities.last().unwrap().id;
        assert_eq!(
            observers
                .iter()
                .any(|&p| life.visible(p).iter().any(|e| e.id == zombie)),
            observers.contains(&point(0, 8))
        );
        let loaded = w.loaded_count();
        for _ in 0..10 {
            life.tick(&mut w, observers);
        }
        assert_eq!(life.brains.contains_key(&zombie), moves, "{observers:?}");
        assert_eq!(mob(&life, zombie).at[1] < start[1], moves);
        assert_eq!(mob(&life, arrow).at != arrow_start, moves, "arrow motion");
        assert_eq!(mob(&life, snow).at != snow_start, moves, "snowball motion");
        // The cow at x=84 is still inside the view even from x=-8.
        assert_eq!(life.brains.contains_key(&cow), ready);
        assert_eq!(w.loaded_count(), loaded);
    }
}

#[test]
fn a_visible_archer_can_acquire_a_golem_beyond_the_near_field() {
    use rustcraft_voxel::{ChunkPos, Column};
    let (mut life, mut w) = arena();
    for x in 4..=6 {
        for z in -1..=1 {
            w.install(ChunkPos { x, z }, Column::empty_for(w.generator()));
        }
    }
    for x in 64..112 {
        for z in 0..16 {
            w.set(x, Y - 1, z, Block::Stone);
        }
    }
    life.rules.difficulty = Difficulty::Hard;
    life.set_world_time(18_000);
    let archer = add(&mut life, Skeleton, 81, 8);
    life.entity(point(94, 8), Body::Creature(IronGolem), 100);
    let golem = life.entities.last().unwrap().id;
    let loaded = w.loaded_count();
    // This archer first spots the golem on its second scheduled scan.
    ticks(&mut life, &mut w, point(0, 8), 2);
    assert_eq!(life.brains[&archer].plan.focus, None);
    ticks(&mut life, &mut w, point(0, 8), 1);
    assert_eq!(
        life.brains[&archer].plan.focus,
        Some(Focus::Creature(golem))
    );
    ticks(&mut life, &mut w, point(0, 8), 20);
    assert!(
        life.entities
            .iter()
            .any(|e| matches!(e.body, Body::Missile { arrow: true, .. }))
    );
    ticks(&mut life, &mut w, point(0, 8), 24);
    assert!(mob(&life, golem).health < 100);
    assert_eq!(w.loaded_count(), loaded);
}
