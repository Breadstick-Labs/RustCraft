use super::*;
use Creature::{CopperGolem, IronGolem, SnowGolem};

const HEAD: Cell = [15, Y + 3, 0];

fn offset(mut p: Cell, axis: usize, n: i32) -> Cell {
    p[axis] += n;
    p
}

fn place(w: &mut World, [x, y, z]: Cell, b: Block) {
    w.set(x, y, z, b);
}

#[test]
fn iron_frame_has_four_clear_corners_in_every_orientation_and_needs_a_carved_head() {
    let (mut l, mut w) = arena();
    for axis in 0..3 {
        for arm in (0..3).filter(|&x| x != axis) {
            for d in [-1, 1] {
                let middle = offset(HEAD, axis, d);
                let foot = offset(HEAD, axis, d * 2);
                let parts = [
                    middle,
                    foot,
                    offset(middle, arm, -1),
                    offset(middle, arm, 1),
                ];
                for p in parts {
                    place(&mut w, p, Block::IronBlock);
                }
                place(&mut w, HEAD, Block::Pumpkin);
                assert!(!l.construct_golem(&mut w, HEAD, false));
                place(
                    &mut w,
                    HEAD,
                    if d == 1 {
                        Block::JackOLantern
                    } else {
                        Block::CarvedPumpkin
                    },
                );
                for row in [HEAD, foot] {
                    for side in [-1, 1] {
                        let p = offset(row, arm, side);
                        place(&mut w, p, Block::Water);
                        assert!(!l.construct_golem(&mut w, HEAD, false));
                        place(&mut w, p, Block::Air);
                        assert!(parts.iter().all(|&q| at(&mut w, q) == Block::IronBlock));
                    }
                }
                assert!(l.construct_golem(&mut w, HEAD, false));
                assert!(!l.construct_golem(&mut w, HEAD, false));
                assert!(parts.iter().all(|&q| at(&mut w, q) == Block::Air));
                let e = l.entities.last().unwrap();
                assert!(matches!(e.body, Body::Creature(IronGolem)));
                assert_eq!((e.health, e.fleece), (100, 16));
                assert_eq!(e.at.map(|x| x.floor() as i32), foot);
            }
        }
    }
    assert_eq!(l.entities.len(), 12);
}

#[test]
fn copper_cast_has_all_finishes_and_snow_precedes_copper_when_both_fit() {
    let (mut l, mut w) = arena();
    for axis in 0..3 {
        for d in [-1, 1] {
            for stage in 0..4 {
                for waxed in [true, false] {
                    let base = offset(HEAD, axis, d);
                    let mut patina = Block::CopperBlock.patina().unwrap();
                    patina.stage = stage;
                    patina.waxed = waxed;
                    place(
                        &mut w,
                        base,
                        Block::CopperBlock.with_patina(patina).unwrap(),
                    );
                    place(&mut w, HEAD, Block::carved_pumpkin(stage));
                    assert!(l.construct_golem(&mut w, HEAD, false));
                    let b = at(&mut w, base);
                    patina.waxed = false;
                    assert_eq!(
                        (b.launch_id(), b.patina(), b.chest_turn()),
                        (241, Some(patina), stage)
                    );
                    let e = l.entities.last().unwrap();
                    assert!(matches!(e.body, Body::Creature(CopperGolem)));
                    assert_eq!(e.fleece, stage);
                    assert_eq!(e.at.map(|x| x.floor() as i32), HEAD);
                    place(&mut w, base, Block::Air);
                }
            }
            let rival = offset(HEAD, (axis + 1) % 3, 1);
            place(&mut w, rival, Block::CopperBlock);
            for n in [d, d * 2] {
                place(&mut w, offset(HEAD, axis, n), Block::Snow);
            }
            assert!(l.construct_golem(&mut w, HEAD, true));
            assert!(matches!(
                l.entities.last().unwrap().body,
                Body::Creature(SnowGolem)
            ));
            assert_eq!(at(&mut w, rival), Block::CopperBlock);
            place(&mut w, rival, Block::Air);
        }
    }
    assert_eq!(l.entities.len(), 54);
}

#[test]
fn mixed_patina_join_retains_the_neighbor_inventory_without_wax() {
    let (mut l, mut w) = arena();
    let base = offset(HEAD, 1, -1);
    let q = offset(base, 0, 1);
    place(&mut w, base, Block::WaxedOxidizedCopper);
    place(
        &mut w,
        q,
        Block::CopperChest
            .with_patina(Block::WaxedExposedCopper.patina().unwrap())
            .unwrap()
            .chest_pose(0, 0),
    );
    l.environment.chests.entry(q).or_insert([None; 27])[3] = Some(Stack::one(265));
    place(&mut w, HEAD, Block::CarvedPumpkin);
    assert!(l.construct_golem(&mut w, HEAD, false));
    assert_eq!(l.entities.len(), 1);
    assert_eq!(l.entities[0].fleece, 3);
    let b = at(&mut w, base);
    assert_eq!(b.patina(), Block::ExposedCopper.patina());
    assert_eq!(b.chest_partner(base), Some((q, at(&mut w, q))));
    assert_eq!(l.environment.chests[&q][3], Some(Stack::one(265)));
}

#[test]
fn powered_dispenser_commits_only_complete_frames_and_ejects_unsuitable_heads() {
    for (id, ok) in [(4256, true), (86, false), (91, false)] {
        let (mut l, mut w) = arena();
        let device = offset(HEAD, 0, -1);
        let button = offset(HEAD, 0, -2);
        for (p, b) in [(device, Block::Dispenser), (button, Block::StoneButton)] {
            l.change(&mut w, p, b);
            l.machines.edit(&mut w, p, [1., 0., 0.], [0, -1, 0]);
        }
        for n in [-1, -2] {
            place(&mut w, offset(HEAD, 1, n), Block::Snow);
        }
        assert!(l.machines.load_dispenser(&mut w, device, id, 0, 1));
        assert!(l.machines.interact(&mut w, button, 0));
        ticks(&mut l, &mut w, point(1, 0), 7);
        assert_eq!(l.entities.len(), 1, "{id}");
        if ok {
            assert!(matches!(l.entities[0].body, Body::Creature(SnowGolem)));
        } else {
            assert!(matches!(l.entities[0].body,Body::Drop(s) if s==Stack::one(id)));
        }
        assert_eq!(
            at(&mut w, offset(HEAD, 1, -1)),
            if ok { Block::Air } else { Block::Snow }
        );
    }
}

#[test]
fn iron_repairs_are_live_targeted_capped_and_project_only_visible_cracks() {
    let (mut l, mut w) = arena();
    let (mut a, p) = player(7, 0);
    l.spawn_creature(point(0, -2), IronGolem);
    l.entities[0].fleece = 16;
    for (hp, cracks) in [
        (100, 0),
        (75, 0),
        (74, 1),
        (50, 1),
        (49, 2),
        (25, 2),
        (24, 3),
        (1, 3),
    ] {
        l.entities[0].health = hp;
        assert_eq!(l.visible(p.feet)[0].fleece, cracks);
        assert_eq!(l.entities[0].fleece, 16);
    }
    l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    let gaze = Aim {
        feet: p.feet,
        ..aim(0.)
    };
    for hp in [26, 51, 76, 100, 100] {
        let prior = l.entities[0].health;
        a.pack.items.belt[0] = Some(Stack::one(265));
        l.act(&mut w, &mut a, gaze, false, Some(Command::Use));
        assert_eq!(l.entities[0].health, hp);
        assert_eq!(a.pack.items.belt[0].is_some(), prior == 100);
    }
    l.entities[0].health = 3;
    a.mode = crate::progress::Mode::Creative;
    l.act(&mut w, &mut a, gaze, false, Some(Command::Use));
    assert_eq!(l.entities[0].health, 28);
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(265)));
    l.entities[0].health = 0;
    assert!(!l.pet_use(&mut a, 0, 0, 265));
}

#[test]
fn golems_drop_only_their_materials_and_never_experience() {
    for kind in [IronGolem, CopperGolem, SnowGolem] {
        for looting in [0, 3] {
            let mut bounds = (u8::MAX, 0);
            let mut flowers = 0;
            for time in 0..256 {
                let mut l = Life {
                    time,
                    ..Life::default()
                };
                l.spawn_creature(point(0, 0), kind);
                let e = l.entities.pop().unwrap();
                l.creature_loot(&e, looting);
                let mut units = 0;
                for drop in l.entities {
                    let Body::Drop(s) = drop.body else { panic!() };
                    assert!(s.valid());
                    if kind == IronGolem && s.id == 250 {
                        assert_eq!(s.meta, farming::POPPY.meta);
                        flowers = flowers.max(s.count);
                    } else {
                        assert_eq!(
                            s.id,
                            match kind {
                                IronGolem => 265,
                                CopperGolem => 605,
                                _ => 332,
                            }
                        );
                        units += s.count;
                    }
                }
                bounds = (bounds.0.min(units), bounds.1.max(units));
                assert_eq!(crate::encounter::Encounter::creature_xp(kind, time), 0);
            }
            assert_eq!(
                bounds,
                match kind {
                    IronGolem => (3, 5),
                    CopperGolem => (1, 3 + looting),
                    _ => (0, 15),
                }
            );
            assert_eq!(flowers, if kind == IronGolem { 2 } else { 0 });
        }
    }
}

#[test]
fn ordinary_use_consumes_one_head_or_one_shear_action_and_never_spends_twice() {
    for (head, held) in [(Block::Air, 91), (Block::Air, 4256), (Block::Pumpkin, 359)] {
        let (mut l, mut w) = arena();
        let mut a = Explorer::default();
        let top = offset(HEAD, 1, -1);
        for p in [
            top,
            offset(top, 1, -1),
            offset(top, 0, -1),
            offset(top, 0, 1),
        ] {
            place(&mut w, p, Block::IronBlock);
        }
        place(&mut w, HEAD, head);
        let gaze = Aim {
            feet: [15.5, (Y + 2) as f32, -2.5],
            direction: [0., -0.2, 1.],
            slot: 0,
            hit: Some(if held == 359 {
                (HEAD, offset(HEAD, 2, -1))
            } else {
                (top, HEAD)
            }),
            can_place: true,
        };
        a.pack.items.belt[0] = Some(Stack::one(held));
        l.act(&mut w, &mut a, gaze, false, Some(Command::Use));
        assert_eq!(
            l.entities
                .iter()
                .filter(|e| matches!(e.body, Body::Creature(IronGolem)))
                .count(),
            1,
            "{held}"
        );
        assert_eq!(at(&mut w, HEAD), Block::Air);
        if held == 359 {
            assert!(
                l.entities
                    .iter()
                    .any(|e| matches!(e.body,Body::Drop(s) if s.id==361 && s.count==4))
            );
            assert_ne!(a.pack.items.belt[0], Some(Stack::one(held)));
        } else {
            assert!(a.pack.items.belt[0].is_none());
        }
    }
}

#[test]
fn an_unavailable_corner_above_the_ceiling_cannot_count_as_air() {
    let (mut l, mut w) = arena();
    let ceiling = w.max_y() - 1;
    let head = [15, ceiling - 1, 0];
    let top = offset(head, 0, 1);
    for p in [
        top,
        offset(top, 1, -1),
        offset(top, 1, 1),
        offset(top, 0, 1),
    ] {
        place(&mut w, p, Block::IronBlock);
    }
    // An unavailable corner is only possible when an arm is itself
    // outside the world. A complete sideways T at the last row still fits.
    assert!(l.construct_golem(&mut w, head, true));
    let invalid = offset(head, 1, 1);
    for p in [top, offset(top, 1, 1), offset(invalid, 0, 2)] {
        place(&mut w, p, Block::IronBlock);
    }
    assert!(!l.construct_golem(&mut w, invalid, true));
    assert!(!l.construct_golem(&mut w, offset(invalid, 1, 1), true));
    assert_eq!(l.entities.len(), 1);
}

fn guard_pair(k: Creature, x: i32) -> (Life, World, u64, u64) {
    let (mut l, w) = arena();
    l.spawn_creature(point(0, 0), IronGolem);
    l.spawn_creature(point(x, 0), k);
    let ids = (l.entities[0].id, l.entities[1].id);
    (l, w, ids.0, ids.1)
}

fn pose(l: &Life, id: u64) -> MobSignal {
    l.visible(point(0, 0))
        .into_iter()
        .find(|m| m.id == id)
        .unwrap()
        .mob_signal()
}

#[test]
fn iron_patrol_acquires_only_monsters_at_visible_range_and_rechecks_obstacles() {
    use Creature::*;
    for (kind, range, should) in [
        (Zombie, 16, true),
        (Zombie, 17, false),
        (Pigman, 6, true),
        (Slime, 6, true),
        (Enderman, 6, true),
        (Spider, 6, true),
        (Pillager, 6, true),
        (Ghast, 6, false),
        (CamelHusk, 6, false),
        (ZombieHorse, 6, false),
        (ZombieNautilus, 6, false),
        (SkeletonHorse, 6, false),
        (Creeper, 6, false),
        (SulfurCube, 6, false),
        (Wolf, 6, false),
        (IronGolem, 6, false),
        (Villager, 6, false),
        (CopperGolem, 6, false),
        (SnowGolem, 6, false),
    ] {
        let (mut l, mut w, id, other) = guard_pair(kind, range);
        ticks(&mut l, &mut w, point(-14, 0), 1);
        let focus = l.brains[&id].plan.focus;
        assert_eq!(
            focus == Some(brain::Focus::Creature(other)),
            should,
            "{kind:?} d{range}"
        );
        if should {
            assert_eq!(pose(&l, id), MobSignal::Follow);
        }
    }
    let (mut l, mut w, id, other) = guard_pair(Zombie, 6);
    ticks(&mut l, &mut w, point(-14, 0), 1);
    assert_eq!(
        l.brains[&id].plan.focus,
        Some(brain::Focus::Creature(other))
    );
    for y in Y..Y + 4 {
        w.set(3, y, 0, Block::Stone);
    }
    ticks(&mut l, &mut w, point(-14, 0), 1);
    assert_eq!(l.brains[&id].plan.focus, None);
}

#[test]
fn pursuit_releases_on_real_contact_and_resumes_after_saving_mid_launch() {
    let (mut l, mut w, id, other) = guard_pair(Creature::Husk, 6);
    for t in 1..=50 {
        let m = l.entities.iter_mut().find(|e| e.id == other).unwrap();
        m.at = point(6, 0);
        m.health = 80;
        ticks(&mut l, &mut w, point(-14, 0), 1);
        if pose(&l, id) == MobSignal::Strike(0) {
            assert!((29..=38).contains(&t), "first strike t={t}");
            assert!((58..=73).contains(&mob(&l, other).health));
            assert_eq!(l.brains[&id].next_attack, l.time + 20);
            l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            ticks(&mut l, &mut w, point(-14, 0), 1);
            assert!(mob(&l, other).at[1] > Y as f32 + 0.7);
            assert_eq!(pose(&l, id), MobSignal::Strike(1));
            let after = mob(&l, other).health;
            for age in 2..10 {
                ticks(&mut l, &mut w, point(-14, 0), 1);
                assert_eq!(pose(&l, id), MobSignal::Strike(age));
                assert_eq!(mob(&l, other).health, after);
            }
            ticks(&mut l, &mut w, point(-14, 0), 1);
            assert!(!matches!(pose(&l, id), MobSignal::Strike(_)));
            return;
        }
    }
    panic!("no contact");
}

#[test]
fn guarded_attack_cannot_reach_above_its_head_or_through_a_wall() {
    for height in [0, 3] {
        let (mut l, mut w, id, other) = guard_pair(Creature::Husk, 1);
        if height == 0 {
            l.entities[1].at[0] = 2.31;
            for y in Y..Y + 3 {
                w.set(1, y, 0, Block::Stone);
            }
        } else {
            for y in Y..Y + 3 {
                w.set(1, y, 0, Block::Stone);
            }
            l.entities[1].at[1] += 3.;
        }
        let hp = l.entities[1].health;
        ticks(&mut l, &mut w, point(-14, 0), 1);
        assert_ne!(pose(&l, id), MobSignal::Strike(0));
        assert_eq!(mob(&l, other).health, hp);
    }
}

#[test]
fn only_the_instigator_is_at_risk_across_save_and_a_player_built_guardian_never_retaliates() {
    for (built, creative, peaceful) in [
        (false, false, false),
        (true, false, false),
        (false, true, false),
        (false, false, true),
    ] {
        let (mut l, mut w) = arena();
        l.rules.difficulty = if peaceful {
            Difficulty::Peaceful
        } else {
            Difficulty::Easy
        };
        l.spawn_creature(point(0, 0), IronGolem);
        let id = l.entities[0].id;
        if built {
            l.entities[0].fleece = 16;
        }
        let (mut a, mut p) = player(44, -1);
        let (mut b, mut q) = player(22, 1);
        let gaze = Aim {
            feet: p.feet,
            direction: [1., 0., 0.],
            ..aim(0.)
        };
        l.act(&mut w, &mut a, gaze, false, Some(Command::Attack));
        assert!(l.entities[0].health < 100);
        assert_eq!(l.entities[0].at, point(0, 0));
        p.feet = point(-1, 0);
        if creative {
            a.mode = crate::progress::Mode::Creative;
        }
        l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        l.tick_players(&mut w, [(&b, &q), (&a, &p)]);
        l.tick_avatar(&mut w, &mut b, &mut q, false);
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        assert_eq!(b.vitals.health, 20);
        assert_eq!(q.launch_velocity(), None);
        if built || creative || peaceful {
            assert_eq!(a.vitals.health, 20);
            assert_eq!(p.launch_velocity(), None);
            assert_ne!(pose(&l, id), MobSignal::Strike(0));
        } else {
            assert!(
                (8..=15).contains(&a.vitals.health),
                "hp {}",
                a.vitals.health
            );
            assert_eq!(p.launch_velocity(), Some([0., 16., 0.]));
            assert_eq!(pose(&l, id), MobSignal::Strike(0));
            let hp = a.vitals.health;
            l.tick_avatar(&mut w, &mut a, &mut p, false);
            assert_eq!(hp, a.vitals.health);
        }
    }
}

#[test]
fn flower_pose_survives_restart_but_combat_interrupts_the_transfer() {
    let (mut l, mut w, id, other) = guard_pair(CopperGolem, 2);
    l.set_world_time(1500);
    let flower = |l: &Life| {
        l.visible(point(0, 0))
            .into_iter()
            .find(|m| m.id == id)
            .unwrap()
            .fleece
            & 4
    };
    l.families.offers.insert(id, (other, 10));
    ticks(&mut l, &mut w, point(-14, 0), 1);
    l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    assert_eq!(flower(&l), 4);
    assert_eq!(mob(&l, id).fleece & 4, 0);
    l.spawn_creature(point(-4, 0), Creature::Husk);
    ticks(&mut l, &mut w, point(-14, 0), 1);
    assert_eq!(flower(&l), 0);
    ticks(&mut l, &mut w, point(-14, 0), 10);
    assert!(!l.families.carried.contains_key(&other));
}

#[test]
fn tiny_slimes_fall_on_contact_and_a_second_target_waits_for_a_fresh_swing() {
    let (mut l, mut w, id, first) = guard_pair(Creature::Slime, 1);
    assert!(l.entities[1].set_cube_size(1));
    ticks(&mut l, &mut w, point(-14, 0), 1);
    assert_eq!(pose(&l, id), MobSignal::Strike(0));
    assert!(!l.entities.iter().any(|m| m.id == first && m.health > 0));
    let other = add(&mut l, Creature::Husk, 1, 0);
    for t in 1..=20 {
        let m = l.entities.iter_mut().find(|m| m.id == other).unwrap();
        m.at = point(1, 0);
        ticks(&mut l, &mut w, point(-14, 0), 1);
        assert_eq!(pose(&l, id) == MobSignal::Strike(0), t == 20, "t {t}");
    }
}

fn sleepers(n: i32, beds: i32) -> (Life, World, Vec<u64>) {
    let (mut l, mut w) = arena();
    let mut ids = Vec::new();
    for x in 0..n {
        ids.push(add(&mut l, Creature::Villager, x, 0));
        if x < beds {
            w.set(x, Y, 1, Block::Bed);
        }
    }
    l.time = 99;
    ticks(&mut l, &mut w, point(-10, 0), 1);
    (l, w, ids)
}

fn guards(l: &Life) -> usize {
    l.entities
        .iter()
        .filter(|m| matches!(m.body, Body::Creature(Creature::IronGolem)) && m.health > 0)
        .count()
}

#[test]
fn a_threat_on_arrival_and_a_players_bed_prevent_rest_before_the_first_plan() {
    for (danger, occupied, rested) in [
        (true, false, false),
        (false, true, false),
        (false, false, true),
    ] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, Creature::Villager, 0, 0);
        w.set(0, Y, 1, Block::Bed);
        if occupied {
            l.occupied = Some([[0, Y, 1]].into());
        }
        if danger {
            add(&mut l, Creature::Husk, -4, 0);
        }
        l.time = 99;
        ticks(&mut l, &mut w, point(-10, 0), 1);
        assert_eq!(
            l.brains[&id].last_sleep.is_some(),
            rested,
            "danger={danger} occupied={occupied}"
        );
    }
}

#[test]
fn five_resting_neighbors_exchange_news_and_summon_once_even_with_natural_spawns_off() {
    for (n, beds, expected) in [(4, 4, 0), (5, 4, 0), (5, 5, 1), (7, 7, 1)] {
        let (mut l, mut w, ids) = sleepers(n, beds);
        assert_eq!(
            ids.iter()
                .filter(|id| l.brains[id].last_sleep == Some(100))
                .count(),
            beds as usize
        );
        l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        for x in 0..beds {
            w.set(x, Y, 1, Block::Air);
        }
        l.time = 1199;
        l.set_world_time(5000);
        ticks(&mut l, &mut w, point(-10, 0), 1);
        assert_eq!(guards(&l), expected, "n={n}, beds={beds}");
        for id in ids {
            assert_eq!(l.brains[&id].guard_seen, (expected == 1).then_some(1200));
        }
    }
}

#[test]
fn visible_threat_needs_three_sleepers_and_a_neighbor_guard_blocks_panic_after_reload() {
    for (n, previous, expected) in [(2, false, 0), (3, false, 1), (3, true, 0)] {
        let (mut l, mut w, ids) = sleepers(n, n);
        if previous {
            l.spawn_creature(point(12, 0), IronGolem);
        }
        add(&mut l, Creature::Husk, -5, 0);
        l.time = 192;
        ticks(&mut l, &mut w, point(-10, 0), 7);
        assert!(ids.iter().any(|id| l.brains[id].plan.goal == Goal::Flee));
        l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        ticks(&mut l, &mut w, point(-10, 0), 1);
        assert_eq!(
            guards(&l),
            expected + usize::from(previous),
            "n={n}, previous={previous}"
        );
        if n == 3 {
            assert!(ids.iter().all(|id| l.brains[id].guard_seen == Some(200)));
            l.entities
                .retain(|m| !matches!(m.body, Body::Creature(Creature::IronGolem)));
            l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            l.time = 299;
            ticks(&mut l, &mut w, point(-10, 0), 1);
            assert_eq!(guards(&l), 0);
        }
    }
}

#[test]
fn snow_trail_checks_four_loaded_corners_and_each_support_without_overwriting() {
    use Block::*;
    let (mut l, mut w) = arena();
    let p = [0., Y as f32, 0.];
    for (base, expected) in [
        (Stone, true),
        (PackedIce, true),
        (BlueIce, true),
        (HoneyBlock, true),
        (SoulSand, true),
        (Mud, true),
        (Glass, true),
        (Leaves, true),
        (Chest, false),
        (Slab, false),
        (Ice, false),
        (Barrier, false),
        (PowderSnow, false),
        (Fence, false),
        (Water, false),
    ] {
        for x in -1..=0 {
            for z in -1..=0 {
                w.set(x, Y - 1, z, base);
                w.set(x, Y, z, Air);
            }
        }
        l.trail_snow(&mut w, p);
        for x in -1..=0 {
            for z in -1..=0 {
                assert_eq!(w.get(x, Y, z) == SnowLayer, expected, "{base:?} x{x} z{z}");
            }
        }
    }
    w.set(-1, Y - 1, 0, Stone);
    w.set(0, Y - 1, 0, Stone);
    w.set(-1, Y, 0, Water);
    l.trail_snow(&mut w, p);
    assert_eq!(w.get(-1, Y, 0), Water);
    assert_eq!(w.get(0, Y, 0), SnowLayer);
    w.set(0, Y, 0, Air);
    w.unload(rustcraft_voxel::ChunkPos::at(-1, 0));
    l.trail_snow(&mut w, p);
    assert_eq!(w.get(0, Y, 0), SnowLayer);
    assert_eq!(w.loaded_block([-1, Y, 0]), None);
}

#[test]
fn continuous_exposure_ticks_even_in_heat_and_rinsing_is_not_fire_damage() {
    for (wet, proof) in [(false, false), (false, true), (true, true)] {
        let (mut l, mut w) = arena_in(rustcraft_voxel::Generator::NetherOres);
        let id = add(&mut l, SnowGolem, 0, 0);
        if proof {
            l.alchemy.apply_coating(
                id,
                SnowGolem,
                crate::alchemy::Dose {
                    effect: crate::alchemy::Effect::FireResistance,
                    ticks: 200,
                    amplifier: 0,
                    splash: false,
                },
            );
        }
        for t in 1..=31 {
            l.entities.iter_mut().find(|e| e.id == id).unwrap().at = point(0, 0);
            w.set(0, Y, 0, if wet { Block::Water } else { Block::Air });
            ticks(&mut l, &mut w, point(5, 0), 1);
            assert_eq!(
                w.get(0, Y, 0),
                if wet { Block::Water } else { Block::SnowLayer }
            );
            let losses = if proof && !wet { 0 } else { 1 + (t - 1) / 10 };
            assert_eq!(
                mob(&l, id).health,
                20 - losses,
                "t {t} proof {proof} wet {wet}"
            );
            if t == 6 {
                l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            }
        }
    }
}

#[test]
fn unpowered_golems_settle_in_water_even_while_pursuing_a_target() {
    for kind in [CopperGolem, IronGolem, SnowGolem] {
        let (mut l, mut w) = arena();
        for x in -6..=6 {
            for z in -5..=5 {
                for y in Y..=Y + 4 {
                    w.set(x, y, z, Block::Water);
                }
            }
        }
        let id = add(&mut l, kind, 0, 0);
        l.entities[0].at[1] += 4.;
        add(&mut l, Creature::Zombie, 4, 0);
        ticks(&mut l, &mut w, point(-18, 0), 20);
        let height = mob(&l, id).at[1] - Y as f32;
        assert!((3.3..3.85).contains(&height), "{kind:?} height {height}");
    }
}
