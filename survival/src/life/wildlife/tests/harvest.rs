use super::*;
use Creature::*;

mod equipment;
mod rewards;

fn victim(kind: Creature) -> Entity {
    let mut life = Life::default();
    add(&mut life, kind, 0, 0);
    life.entities.pop().unwrap()
}

fn count(life: &Life, item: u16) -> u32 {
    life.entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) if s.id == item => {
                assert!(s.valid());
                Some(u32::from(s.count))
            }
            _ => None,
        })
        .sum()
}

#[test]
fn undead_archers_drop_plain_ammunition_and_only_reward_one_matching_tipped_arrow() {
    use crate::alchemy::{Delivery, Formula, Grade, Kind, TIPPED};
    for (kind, potion) in [
        (Stray, Kind::Slowness),
        (Bogged, Kind::Poison),
        (Parched, Kind::Weakness),
    ] {
        let e = victim(kind);
        let tip = Formula::find(potion, Grade::Base)
            .unwrap()
            .stack(Delivery::Tipped);
        for (level, expected) in [(0, 2048), (1, 3072), (2, 3584), (3, 3755)] {
            let mut l = Life::default();
            let mut totals = [0u32; 3];
            for t in 0..4096 {
                l.time = t;
                l.creature_loot(&e, level);
                assert_eq!(count(&l, TIPPED), 0);
                totals[0] += count(&l, 262);
                totals[1] += count(&l, 352);
                l.entities.clear();
                l.player_loot(&e, level);
                let n = count(&l, TIPPED);
                assert!(n <= 1);
                assert!(
                    l.entities
                        .iter()
                        .all(|e| matches!(e.body,Body::Drop(s) if s==tip || s.id==261 && s.valid() && s.damage()>0))
                );
                totals[2] += n;
                l.entities.clear();
            }
            let ordinary = 4096 + 2048 * u32::from(level);
            assert!(
                totals[0].abs_diff(ordinary) < 280 && totals[1].abs_diff(ordinary) < 280,
                "{kind:?} {totals:?}"
            );
            assert!(totals[2].abs_diff(expected) < 130, "{kind:?} {totals:?}");
        }
    }
}

#[test]
fn undead_flesh_and_ice_are_independent_of_rare_player_rewards() {
    use crate::alchemy::ICE_BALL;
    for kind in [Zombie, Husk, Frostbite, Drowned, Pigman] {
        for young in [false, true] {
            let mut e = victim(kind);
            if young {
                e.body = Body::Young(kind);
            }
            for level in [0, 3] {
                let mut l = Life::default();
                let mut totals = [0u32; 5];
                for time in 0..4096 {
                    l.time = time;
                    l.creature_loot(&e, level);
                    for (total, item) in totals.iter_mut().zip([367, ICE_BALL, 371]) {
                        *total += count(&l, item);
                    }
                    assert_eq!(count(&l, 605) + count(&l, 266), 0);
                    l.entities.clear();
                    l.player_loot(&e, level);
                    totals[3] += count(&l, 605);
                    totals[4] += count(&l, 266);
                    l.entities.clear();
                }
                let bonus = 2048 * u32::from(level);
                let mut expected = [4096 + bonus, 0, 0, 0, 0];
                match kind {
                    Pigman => {
                        expected[0] = 2048 + bonus;
                        expected[2] = 2048 + bonus;
                        expected[4] = if level == 0 { 102 } else { 225 };
                    }
                    Frostbite => expected[1] = 6144 + bonus,
                    Drowned => expected[3] = if level == 0 { 451 } else { 696 },
                    _ => (),
                }
                for (i, (got, want)) in totals.into_iter().zip(expected).enumerate() {
                    assert!(
                        got.abs_diff(want)
                            <= if want == 0 {
                                0
                            } else if i < 3 {
                                320
                            } else {
                                85
                            },
                        "{kind:?} young={young} L{level} {i} {got} vs {want}"
                    );
                }
            }
        }
    }
}

#[test]
fn undead_rare_pool_chooses_one_ingot_or_crop_including_uninfected_zombies() {
    let l = Life::default();
    for kind in [Zombie, Husk] {
        let e = victim(kind);
        for level in [0, 1, 2, 3] {
            let mut totals = [0u32; 3];
            for time in 0..24000 {
                let rewards = crate::life::loot::credited_drops(&e, time, level, &l.burning);
                assert!(rewards.iter().flatten().count() <= 1);
                for (_, s) in rewards.into_iter().flatten() {
                    assert_eq!(s.count, 1);
                    let i = [265, crate::alchemy::CARROT, crate::orchard::POTATO]
                        .iter()
                        .position(|&id| id == s.id)
                        .unwrap();
                    totals[i] += 1;
                }
            }
            assert!(
                totals
                    .iter()
                    .all(|n| n.abs_diff(200 + u32::from(level) * 80) < 80),
                "{totals:?}"
            );
        }
    }
}

#[test]
fn delayed_kill_credit_survives_reload_and_expires_on_tick_100() {
    let (base, mut w) = arena();
    for delay in [1, 20, 99, 100, 101] {
        let mut l = base.clone();
        let id = add(&mut l, ElderGuardian, 0, 0);
        let (mut actor, _) = player(7, 0);
        l.time = 19;
        l.act(
            &mut w,
            &mut actor,
            Aim {
                feet: point(0, 2),
                ..aim(0.5)
            },
            false,
            Some(Command::Attack),
        );
        assert_eq!(mob(&l, id).health, 19);
        l.time += delay - 1;
        let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        l.entities[0].health = 0;
        l.tick(&mut w, &[point(10, 0)]);
        assert_eq!(count(&l, 4232), u32::from(delay < 100), "delay {delay}");
        assert_eq!(
            l.encounter.view(point(0, 0)).rewards.len(),
            usize::from(delay < 100)
        );
        l.tick(&mut w, &[point(10, 0)]);
        assert_eq!(count(&l, 4232), u32::from(delay < 100));
    }
}

fn hot_blade() -> Stack {
    let mut fire = crate::enchant::Enchantments(0);
    fire.add(20, 1);
    let mut s = Stack::one(276);
    s.enchant(fire);
    s
}

#[test]
fn fire_aspect_cooks_a_kill_on_a_weapon_but_stays_stored_in_a_book() {
    let sword = hot_blade();
    let mut book = Stack::one(403);
    book.enchant(sword.spells());
    let (initial, mut w) = arena();
    for (held, cooked) in [(book, false), (sword, true)] {
        let mut l = initial.clone();
        l.entity(point(0, 0), Body::Creature(Cow), 1);
        let (mut actor, _) = player(7, 0);
        actor.pack.items.belt[0] = Some(held);
        l.act(
            &mut w,
            &mut actor,
            Aim {
                feet: point(0, 2),
                direction: [0., -0.35, -0.93675],
                ..aim(0.5)
            },
            false,
            Some(Command::Attack),
        );
        assert_eq!(count(&l, 364) > 0, cooked);
        assert_eq!(count(&l, 363) > 0, !cooked);
    }
}

#[test]
fn fire_aspect_kill_cooks_despite_resistance_but_does_not_ignite_survivors() {
    let (initial, mut w) = arena();
    for health in [1, 20] {
        let mut l = initial.clone();
        let id = add(&mut l, Hoglin, 0, 0);
        l.entities[0].health = health;
        l.alchemy.apply_coating(
            id,
            Hoglin,
            crate::alchemy::Dose {
                effect: crate::alchemy::Effect::FireResistance,
                ticks: 200,
                amplifier: 0,
                splash: false,
            },
        );
        assert!(l.alchemy.fireproof(id));
        let (mut actor, _) = player(7, 0);
        actor.pack.items.belt[0] = Some(hot_blade());
        l.act(
            &mut w,
            &mut actor,
            Aim {
                feet: point(0, 2),
                direction: [0., -0.35, -0.93675],
                ..aim(0.5)
            },
            false,
            Some(Command::Attack),
        );
        if health == 1 {
            assert!(count(&l, 320) >= 2);
            assert_eq!(count(&l, 319), 0);
        } else {
            assert!(mob(&l, id).health < health);
        }
        assert!(!l.burning.contains_key(&id));
    }
}

#[test]
fn a_burning_final_tick_rewards_the_sword_hit_once() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, ElderGuardian, 0, 0);
    l.time = 19;
    l.entities[0].health = 8;
    let (mut actor, _) = player(7, 0);
    actor.pack.items.belt[0] = Some(hot_blade());
    l.act(
        &mut w,
        &mut actor,
        Aim {
            feet: point(0, 2),
            ..aim(0.5)
        },
        false,
        Some(Command::Attack),
    );
    assert_eq!(mob(&l, id).health, 1);
    let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    // The tick-20 burn pulse is inside the sword hit's hurt window.
    ticks(&mut l, &mut w, point(10, 0), 20);
    assert_eq!(l.time, 39);
    assert_eq!(mob(&l, id).health, 1);
    assert_eq!(count(&l, 4232), 0);
    let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    ticks(&mut l, &mut w, point(10, 0), 1);
    assert!(!l.entities.iter().any(|e| e.id == id));
    assert_eq!(count(&l, 4232), 1);
    ticks(&mut l, &mut w, point(10, 0), 20);
    assert_eq!(count(&l, 4232), 1);
}

#[test]
fn nonfatal_wolf_and_arrow_hits_grant_only_owner_credit_and_do_not_double_pay() {
    let (initial, mut w) = arena();
    for shot in [true, false] {
        for owned in [true, false] {
            for direct in [true, false] {
                let mut l = initial.clone();
                let victim = add(&mut l, ElderGuardian, 0, 0);
                if shot {
                    l.launch_projectile(
                        above(point(-2, 0), 0.7),
                        [2.2, 0., 0.],
                        262,
                        owned.then_some(7),
                    );
                    l.tick(&mut w, &[point(10, 0)]);
                } else {
                    let wolf = add(&mut l, Wolf, 1, 0);
                    if owned {
                        l.environment.owner.insert(wolf, 7);
                    }
                    let source =
                        Mob::snapshot(mob(&l, wolf), &l.environment, true, l.time).unwrap();
                    l.creature_strike(&w, victim, source);
                }
                assert!((1..20).contains(&mob(&l, victim).health));
                let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
                l.time += 20;
                l.entities
                    .iter_mut()
                    .find(|e| e.id == victim)
                    .unwrap()
                    .health = u16::from(direct);
                if direct {
                    let (mut actor, _) = player(9, 0);
                    l.act(
                        &mut w,
                        &mut actor,
                        Aim {
                            feet: point(0, 2),
                            ..aim(0.5)
                        },
                        false,
                        Some(Command::Attack),
                    );
                    assert_eq!(actor.journal.kills, 1);
                }
                l.tick(&mut w, &[point(10, 0)]);
                assert_eq!(count(&l, 4232), u32::from(owned || direct));
                assert_eq!(
                    l.encounter.view(point(0, 0)).rewards.len(),
                    usize::from(owned || direct)
                );
            }
        }
    }
}

#[test]
fn legacy_magma_cream_depends_on_size_just_like_new_cubes() {
    let mut l = Life::default();
    let mut e = victim(MagmaCube);
    let mut total = 0;
    for t in 0..128 {
        l.time = t;
        e.form = Form::Natural;
        l.creature_loot(&e, 3);
        let paid = count(&l, 378);
        total += paid;
        l.entities.clear();
        e.form = Form::Cube { units: 2 };
        l.creature_loot(&e, 3);
        assert_eq!(count(&l, 378), paid);
        l.entities.clear();
    }
    assert!(total > 0);
}

#[test]
fn adult_hoglin_loot_cooks_without_changing_yield() {
    let mut life = Life::default();
    let e = victim(Hoglin);
    for level in 0..=3 {
        let mut seen = [false; 8];
        let mut leather = [false; 5];
        for t in 0..4096 {
            life.time = t;
            life.creature_loot(&e, level);
            let meat = count(&life, 319);
            let hides = count(&life, 334);
            assert!((2..=4 + u32::from(level)).contains(&meat));
            assert!(hides <= 1 + u32::from(level));
            seen[meat as usize] = true;
            leather[hides as usize] = true;
            life.entities.clear();
            life.burning.insert(e.id, t + 1);
            life.creature_loot(&e, level);
            assert_eq!(count(&life, 320), meat);
            assert_eq!(count(&life, 319), 0);
            assert_eq!(count(&life, 334), hides);
            life.entities.clear();
        }
        assert!(seen[2..=4 + usize::from(level)].iter().all(|&x| x));
        assert!(leather[..=1 + usize::from(level)].iter().all(|&x| x));
    }
    let mut baby = e;
    baby.body = Body::Young(Hoglin);
    life.creature_loot(&baby, 3);
    assert!(life.entities.is_empty());
}

#[test]
fn eyes_and_rods_need_credit_and_apply_the_bonus_to_empty_stacks() {
    const N: u32 = 8192;
    for (kind, item, expected) in [
        (Spider, 375, [2, 5, 8, 11]),
        (CaveSpider, 375, [2, 5, 8, 11]),
        (Blaze, 369, [3, 6, 9, 12]),
    ] {
        let mut life = Life::default();
        let e = victim(kind);
        for level in 0..=3 {
            let mut total = 0;
            for t in 0..N {
                life.time = u64::from(t);
                life.creature_loot(&e, level);
                assert_eq!(count(&life, item), 0);
                life.player_loot(&e, level);
                let n = count(&life, item);
                assert!(n <= 1 + u32::from(level));
                total += n;
                life.entities.clear();
            }
            let target = N * expected[usize::from(level)] / 6;
            assert!(
                total.abs_diff(target) < N / 20,
                "{kind:?} at {level}, {total} vs {target}"
            );
        }
    }
}

#[test]
fn looting_also_grows_an_empty_coal_or_cream_drop() {
    const N: u32 = 8192;
    for (kind, id, odds) in [(WitherSkeleton, 263, 3), (MagmaCube, 378, 4)] {
        let mut life = Life::default();
        let mut e = victim(kind);
        if kind == MagmaCube {
            e.form = Form::Cube { units: 2 };
        }
        for level in 0..=3 {
            let mut total = 0;
            for t in 0..N {
                life.time = u64::from(t);
                life.creature_loot(&e, level);
                total += count(&life, id);
                life.entities.clear();
            }
            let target = N / odds + N * u32::from(level) / 2;
            assert!(
                total.abs_diff(target) < N / 20,
                "{kind:?} at {level}, {total}"
            );
        }
    }
}

#[test]
fn guardian_primary_slots_are_exclusive_and_player_fish_is_a_separate_draw() {
    const N: u32 = 16384;
    for kind in [Guardian, ElderGuardian] {
        let elder = kind == ElderGuardian;
        let mut life = Life::default();
        let e = victim(kind);
        for level in [0, 3] {
            let mut rates = [0_u32; 4];
            let mut catches = [0_u32; 4];
            for t in 0..N {
                life.time = u64::from(t);
                if t % 2 == 1 {
                    life.burning.insert(e.id, life.time + 1);
                }
                let hot = t % 2 == 1;
                let cod = if hot { 350 } else { 349 };
                let salmon = if hot {
                    crate::fish::COOKED_SALMON
                } else {
                    crate::fish::RAW_SALMON
                };
                life.player_loot(&e, level);
                assert_eq!(count(&life, 4232), u32::from(elder));
                let fish = [cod, salmon, crate::fish::REEF, crate::fish::PUFFER]
                    .map(|id| count(&life, id));
                assert!(fish.iter().sum::<u32>() <= 1);
                for (total, n) in catches.iter_mut().zip(fish) {
                    *total += n;
                }
                life.entities.clear();
                life.creature_loot(&e, level);
                let (shards, crystals, food) =
                    (count(&life, 648), count(&life, 649), count(&life, cod));
                assert_eq!(
                    count(&life, 4232) + count(&life, if hot { 349 } else { 350 }),
                    0
                );
                assert!(food == 0 || crystals == 0);
                assert!(shards <= 2 + u32::from(level) && food + crystals <= 1 + u32::from(level));
                rates[0] += shards;
                rates[1] += u32::from(crystals > 0);
                rates[2] += u32::from(food > 0);
                rates[3] += fish.iter().sum::<u32>();
                life.entities.clear();
            }
            let targets = [
                N * (2 + u32::from(level)) / 2,
                if elder { N / 3 } else { N * 2 / 5 },
                if elder { N / 2 } else { N * 2 / 5 },
                N * (5 + 2 * u32::from(level)) / 200,
            ];
            for (n, target) in rates.into_iter().zip(targets) {
                assert!(
                    n.abs_diff(target) < N / 50,
                    "{kind:?} at {level}, {rates:?} vs {targets:?}"
                );
            }
            assert!(rates[3].abs_diff(targets[3]) < N / 200);
            for (n, p) in catches.into_iter().zip([60, 25, 2, 13]) {
                assert!(n > 0 && n.abs_diff(rates[3] * p / 100) < rates[3] / 12);
            }
        }
    }
}

#[test]
fn one_sponge_for_a_credited_elder_guardian_across_kill_paths() {
    let (initial, mut world) = arena();
    let reload =
        |life: &Life| serde_json::from_slice::<Life>(&serde_json::to_vec(life).unwrap()).unwrap();
    for path in ["hand", "bow", "dispenser", "pet", "wild", "environment"] {
        let mut life = initial.clone();
        let target = add(&mut life, ElderGuardian, 0, 0);
        life.entities.last_mut().unwrap().health = 1;
        match path {
            "hand" => {
                let (mut actor, _) = player(7, 0);
                let mut attack = aim(0.5);
                attack.feet = point(0, 2);
                life.act(&mut world, &mut actor, attack, false, Some(Command::Attack));
            }
            "bow" | "dispenser" => {
                for _ in 0..2 {
                    life.launch_projectile(
                        above(point(-2, 0), 0.7),
                        [2.2, 0., 0.],
                        262,
                        (path == "bow").then_some(7),
                    );
                }
                life = reload(&life);
            }
            "pet" | "wild" => {
                let wolf = add(&mut life, Wolf, 1, 0);
                if path == "pet" {
                    life.environment.owner.insert(wolf, 7);
                }
                let source =
                    Mob::snapshot(mob(&life, wolf), &life.environment, true, life.time).unwrap();
                life.creature_strike(&world, target, source);
                life.creature_strike(&world, target, source);
            }
            _ => life.entities.last_mut().unwrap().health = 0,
        }
        life.tick(&mut world, &[point(10, 0)]);
        assert!(!life.entities.iter().any(|e| e.id == target), "{path}");
        life = reload(&life);
        life.tick(&mut world, &[point(10, 0)]);
        assert_eq!(
            count(&life, 4232),
            u32::from(matches!(path, "hand" | "bow" | "pet")),
            "{path}"
        );
    }
}

#[test]
fn tide_template_ignores_credit_looting_and_heat_and_excludes_ordinary_guardians() {
    let mut life = Life::default();
    let elder = victim(ElderGuardian);
    let normal = victim(Guardian);
    let mut successes = 0;
    for now in 0..16384 {
        life.time = now;
        let mut expected = None;
        for rank in 0..=3 {
            if rank > 0 {
                life.burning.insert(elder.id, now + 1);
                life.player_loot(&elder, rank);
                assert_eq!(count(&life, crate::trim::TIDE), 0);
            }
            life.creature_loot(&elder, rank);
            let copies = count(&life, crate::trim::TIDE);
            assert!(copies <= 1);
            assert_eq!(copies, *expected.get_or_insert(copies));
            life.entities.clear();
        }
        successes += expected.unwrap();
        life.creature_loot(&normal, 3);
        assert_eq!(count(&life, crate::trim::TIDE), 0);
        life.entities.clear();
    }
    assert!((3040..=3510).contains(&successes), "{successes}");
}
