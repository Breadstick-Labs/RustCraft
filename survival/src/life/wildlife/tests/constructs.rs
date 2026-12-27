use super::*;
use Creature::{CopperGolem, IronGolem, SnowGolem};

mod casting;
mod village;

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
                assert_eq!((e.health, e.form), (100, Form::Constructed));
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
                    assert_eq!(
                        (b.launch_id(), b.patina(), b.chest_turn()),
                        (241, Some(patina), stage)
                    );
                    let e = l.entities.last().unwrap();
                    assert!(matches!(e.body, Body::Creature(CopperGolem)));
                    assert_eq!(e.form.coat(), stage);
                    assert!(!l.copper_weather.contains_key(&e.id));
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
    l.entities[0].form = Form::Constructed;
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
        assert_eq!(l.visible(p.feet)[0].iron_cracks(), cracks);
        assert_eq!(l.entities[0].form, Form::Constructed);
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
            l.entities[0].form = Form::Constructed;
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
            .offering_flower()
    };
    l.families.offers.insert(id, (other, 10));
    ticks(&mut l, &mut w, point(-14, 0), 1);
    l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    assert!(flower(&l));
    assert!(matches!(
        mob(&l, id).form,
        Form::Natural | Form::Constructed
    ));
    l.spawn_creature(point(-4, 0), Creature::Husk);
    ticks(&mut l, &mut w, point(-14, 0), 1);
    assert!(!flower(&l));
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

#[test]
fn copper_golem_delivers_from_copper_to_a_matching_chest() {
    let (mut life, mut world) = arena();
    let source = [-4, Y, 0];
    let target = [5, Y, 0];
    place(&mut world, source, Block::CopperChest);
    place(&mut world, target, Block::Chest);
    let parcel = Stack {
        count: 16,
        ..Stack::one(265)
    };
    life.environment.chests.entry(source).or_insert([None; 27])[0] = Some(parcel);
    life.environment.chests.entry(target).or_insert([None; 27])[0] = Some(Stack::one(parcel.id));
    add(&mut life, CopperGolem, -7, 0);

    ticks(&mut life, &mut world, point(0, 5), 600);

    assert_eq!(life.environment.chests[&source][0], None);
    assert_eq!(
        life.environment.chests[&target][0],
        Some(Stack {
            count: 17,
            ..parcel
        })
    );
}

#[test]
fn copper_golem_navigates_around_a_wall_and_skips_a_covered_destination() {
    let (mut life, mut world) = arena();
    let [source, covered, target] = [[-5, Y, 0], [-2, Y, 0], [6, Y, 0]];
    place(&mut world, source, Block::CopperChest);
    place(&mut world, covered, Block::Chest);
    place(&mut world, [covered[0], Y + 1, covered[2]], Block::Stone);
    place(&mut world, target, Block::Chest);
    for z in -2..=2 {
        for y in Y..=Y + 2 {
            world.set(0, y, z, Block::Stone);
        }
    }
    let parcel = Stack {
        count: 16,
        ..Stack::one(265)
    };
    let mut supply = [None; 27];
    supply[0] = Some(parcel);
    life.environment.chests.insert(source, supply);
    let mut destination = [None; 27];
    destination[0] = Some(Stack {
        count: 60,
        ..parcel
    });
    life.environment.chests.insert(target, destination);
    let id = add(&mut life, CopperGolem, -6, 0);
    let mut navigated = false;
    for _ in 0..950 {
        life.tick(&mut world, &[]);
        let [x, _, z] = cell(mob(&life, id).at);
        navigated |= x == 0 && z.abs() > 2;
        if life.environment.chests[&target][1].is_some() {
            break;
        }
    }
    assert!(navigated);
    assert_eq!(life.environment.chests[&source][0], None);
    assert!(!life.environment.chests.contains_key(&covered));
    assert_eq!(life.copper_golem_cargo(id), None);
    assert_eq!(
        life.environment.chests[&target][0],
        Some(Stack {
            count: 64,
            ..parcel
        })
    );
    assert_eq!(
        life.environment.chests[&target][1],
        Some(Stack {
            count: 12,
            ..parcel
        })
    );
}

#[test]
fn copper_golem_parcel_survives_full_chests_broken_sources_and_checkpoints_at_every_stage() {
    for stage in 0..4 {
        let (mut life, mut world) = arena();
        let [source, full, other, target] = [[0, Y, 0], [3, Y, 0], [5, Y, 0], [8, Y, 0]];
        let copper = Block::CopperChest
            .with_patina(rustcraft_voxel::Patina { stage, waxed: true })
            .unwrap();
        place(&mut world, source, copper);
        place(&mut world, full, Block::Chest);
        place(&mut world, other, Block::TrappedChest);
        let charcoal = Stack {
            id: 263,
            meta: 1,
            count: 20,
        };
        let mut initial = [None; 27];
        initial[2] = Some(charcoal);
        life.environment.chests.insert(source, initial);
        let filled = [Some(Stack {
            count: 64,
            ..charcoal
        }); 27];
        life.environment.chests.insert(full, filled);
        let mut unmatched = [None; 27];
        unmatched[0] = Some(Stack::one(263));
        life.environment.chests.insert(other, unmatched);
        let id = add(&mut life, CopperGolem, -1, 0);
        life.entities.last_mut().unwrap().set_patina(stage);
        if stage == 3 {
            // Keep the oxidized carrier sorting for the full journey.
            // An unwaxed one can turn into a statue and spill its parcel.
            life.copper_weather.insert(id, Patina::Waxed);
        }

        for _ in 0..60 {
            life.tick(&mut world, &[]);
            assert_eq!(life.copper_golem_cargo(id), None, "stage {stage}");
        }
        life.tick(&mut world, &[]);
        let parcel = Stack {
            count: 16,
            ..charcoal
        };
        assert_eq!(life.copper_golem_cargo(id), Some(parcel), "stage {stage}");
        assert_eq!(
            life.environment.chests[&source][2],
            Some(Stack {
                count: 4,
                ..charcoal
            })
        );
        assert!(life.change(&mut world, source, Block::Air));
        let bytes = serde_json::to_vec(&life).unwrap();
        life = serde_json::from_slice(&bytes).unwrap();
        for _ in 0..450 {
            life.tick(&mut world, &[]);
            assert_eq!(life.copper_golem_cargo(id), Some(parcel), "stage {stage}");
        }
        assert_eq!(life.environment.chests[&full], filled);
        assert_eq!(life.environment.chests[&other], unmatched);
        assert!(!life.environment.chests.contains_key(&source));

        // An unvisited empty storage block need not have an inventory record.
        place(&mut world, target, Block::TrappedChest);
        for _ in 0..900 {
            life.tick(&mut world, &[]);
            if life.copper_golem_cargo(id).is_none() {
                break;
            }
        }
        assert_eq!(life.copper_golem_cargo(id), None, "stage {stage}");
        assert_eq!(life.environment.chests[&target][0], Some(parcel));
        let loose: Vec<_> = life
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(s) if s.matches(charcoal) => Some(s.count),
                _ => None,
            })
            .collect();
        assert_eq!(loose, [4]);
    }
}

#[test]
fn copper_golems_share_live_storage_with_other_golems_and_players() {
    let (mut life, mut world) = arena();
    let (source, target) = ([0, Y, 0], [6, Y, 0]);
    place(&mut world, source, Block::CopperChest);
    place(&mut world, target, Block::Chest);
    let mut stored = [None; 27];
    stored[0] = Some(Stack {
        count: 32,
        ..Stack::one(265)
    });
    life.environment.chests.insert(source, stored);
    let ids = [
        add(&mut life, CopperGolem, -1, 0),
        add(&mut life, CopperGolem, 0, -1),
    ];
    let (mut first, p1) = player(22, 0);
    let (mut second, p2) = player(45, 6);
    let search = |life: &Life| {
        ids.into_iter()
            .filter_map(|id| life.copper_golem_cargo(id))
            .count()
    };
    for _ in 0..61 {
        life.tick_players(&mut world, [(&first, &p1), (&second, &p2)]);
    }
    assert_eq!(search(&life), 1);
    assert_eq!(life.environment.chests[&source][0].unwrap().count, 16);

    // Two actors may hold a live station window while the golem sorts.
    let target_aim = Aim {
        hit: Some((target, [6, Y, 1])),
        feet: [6.5, Y as f32 - 1., 3.5],
        ..aim(6.5)
    };
    for actor in [&mut first, &mut second] {
        life.act(&mut world, actor, target_aim, false, Some(Command::Use));
        assert!(matches!(actor.station, Station::Chest(p) if p == target));
    }
    for _ in 0..650 {
        life.tick_players(&mut world, [(&second, &p2), (&first, &p1)]);
    }
    for actor in [&first, &second] {
        assert_eq!(life.viewer_storage(actor).unwrap()[0], stored[0]);
    }
    assert_eq!(search(&life), 0);
    assert_eq!(life.environment.chests[&source][0], None);
}

#[test]
fn a_carried_totem_rescues_the_sorter_once_and_its_hearts_expire() {
    let (mut life, mut world) = arena();
    let source = [0, Y, 0];
    place(&mut world, source, Block::CopperChest);
    let parcel = Stack::one(crate::life::rescue::TOTEM);
    life.environment.chests.entry(source).or_insert([None; 27])[0] = Some(parcel);
    let id = add(&mut life, CopperGolem, -1, 0);
    ticks(&mut life, &mut world, point(5, 0), 61);
    assert_eq!(life.copper_golem_cargo(id), Some(parcel));
    let [x, y, z] = mob(&life, id).at;
    let gaze = Aim {
        feet: [x, y, z + 2.],
        direction: [0., -0.5, -1.],
        ..aim(x)
    };
    life.entities
        .iter_mut()
        .find(|e| e.id == id)
        .unwrap()
        .health = 1;
    let mut actor = Explorer::default();
    life.act(&mut world, &mut actor, gaze, false, Some(Command::Attack));
    let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    assert_eq!(life.copper_golem_cargo(id), None);
    assert!(!life.physical_stacks().any(|s| s == parcel));
    let e = mob(&life, id).clone();
    assert_eq!(e.health, 1);
    for t in 1..100 {
        life.alchemy.finish_step(&life.entities, life.time + t);
    }
    assert_eq!(life.alchemy.damage(&e, 1), 0);
    life.alchemy.finish_step(&life.entities, life.time + 100);
    assert_eq!(life.alchemy.damage(&e, 1), 1);
}

#[test]
fn copper_golem_releases_a_parcel_once_on_use_or_death() {
    for claim in [false, true] {
        let (mut life, mut world) = arena();
        let source = [0, Y, 0];
        place(&mut world, source, Block::CopperChest);
        let parcel = Stack {
            count: 7,
            ..Stack::one(265)
        };
        life.environment.chests.entry(source).or_insert([None; 27])[0] = Some(parcel);
        let id = add(&mut life, CopperGolem, -1, 0);
        ticks(&mut life, &mut world, point(5, 0), 61);
        assert_eq!(life.copper_golem_cargo(id), Some(parcel));
        if claim {
            let [x, y, z] = mob(&life, id).at;
            let gaze = Aim {
                feet: [x, y, z + 2.],
                direction: [0., -0.5, -1.],
                ..aim(x)
            };
            for owner in [3, 4] {
                let mut actor = Explorer {
                    owner,
                    ..Default::default()
                };
                life.act(&mut world, &mut actor, gaze, false, Some(Command::Use));
            }
            assert_eq!(mob(&life, id).health, 20);
        } else {
            life.entities
                .iter_mut()
                .find(|e| e.id == id)
                .unwrap()
                .health = 0;
            ticks(&mut life, &mut world, point(5, 0), 2);
        }
        assert_eq!(life.copper_golem_cargo(id), None);
        assert_eq!(
            life.entities
                .iter()
                .filter(|e| matches!(e.body, Body::Drop(s) if s == parcel))
                .count(),
            1
        );
        assert_eq!(life.environment.chests[&source][0], None);
    }
}

#[test]
fn copper_golem_rechecks_chests_that_break_or_unload_during_inspection() {
    for unload in [false, true] {
        let (mut life, mut world) = arena();
        let source = [16, Y, 0];
        place(&mut world, source, Block::CopperChest);
        let parcel = Stack::one(265);
        life.environment.chests.entry(source).or_insert([None; 27])[0] = Some(parcel);
        let id = add(&mut life, CopperGolem, 15, 0);
        ticks(&mut life, &mut world, point(0, 0), 50);
        assert_eq!(life.copper_golem_cargo(id), None);
        if unload {
            let col = rustcraft_voxel::ChunkPos::at(source[0], source[2]);
            world.unload(col);
            assert!(world.loaded(col).is_none());
            assert_eq!(life.golem_chest_halves(&world, source, false), None);
            let now = life.time + 1;
            let me = Mob::snapshot(mob(&life, id), &life.environment, false, now).unwrap();
            let mobs = [(0, me)];
            let groups = nearby::groups(&mobs);
            let mut work = copper::Work::new(&mobs, &life.brains, now);
            assert!(
                life.brains[&id]
                    .copper
                    .as_ref()
                    .unwrap()
                    .claimed(now)
                    .is_some()
            );
            // Exercise the same turn without world streaming reloading the column.
            let senses = Senses {
                me,
                now,
                others: &mobs,
                groups: &groups,
                players: &[],
                moved_pets: &[],
                trusted: None,
                lead: None,
                mate: None,
                work: None,
                night: false,
                sunny: false,
                sitting: false,
                ridden: false,
                jockey_chicken: false,
                seats: &crate::life::wildlife::NO_SEATS,
            };
            life.copper_turn(&mut world, &senses, false, &mut work);
            assert!(
                life.brains[&id]
                    .copper
                    .as_ref()
                    .unwrap()
                    .claimed(now + 1)
                    .is_none()
            );
            assert!(world.loaded(col).is_none());
            assert_eq!(life.environment.chests[&source][0], Some(parcel));
        } else {
            assert!(life.change(&mut world, source, Block::Air));
            ticks(&mut life, &mut world, point(0, 0), 12);
            assert!(
                life.entities
                    .iter()
                    .any(|e| matches!(e.body, Body::Drop(s) if s == parcel))
            );
            assert!(!life.environment.chests.contains_key(&source));
        }
        assert_eq!(life.copper_golem_cargo(id), None);
    }
}

#[test]
fn a_fire_resistant_golem_still_takes_rain_damage_when_the_trail_rule_changes() {
    use crate::environment::{Precipitation, Weather};
    let (mut life, mut world) = arena_on(World::new(79));
    life.tick(&mut world, &[]);
    life.environment.weather = Weather::Rain;
    let id = add(&mut life, SnowGolem, 0, 0);
    life.alchemy.apply_coating(
        id,
        SnowGolem,
        crate::alchemy::Dose {
            effect: crate::alchemy::Effect::FireResistance,
            ticks: 200,
            amplifier: 0,
            splash: false,
        },
    );
    for x in 0..=3 {
        let here = point(x, 0);
        assert_eq!(
            Weather::Rain.precipitation(&mut world, here),
            Some(Precipitation::Rain)
        );
        life.entities.iter_mut().find(|e| e.id == id).unwrap().at = here;
        life.rules.mob_griefing = x % 2 == 0;
        ticks(&mut life, &mut world, point(7, 0), 1);
        assert_eq!(mob(&life, id).health, 19);
        assert_eq!(
            world.get(x, Y, 0) == Block::SnowLayer,
            life.rules.mob_griefing
        );
    }
    assert_eq!(world.get(0, Y, 0), Block::SnowLayer);
}
