use super::*;
use brain::Focus;

fn hunter(life: &mut Life, snow: bool, kit: bool) -> u64 {
    let id = add(life, Fox, 0, 0);
    let fox = life.entities.last_mut().unwrap();
    fox.paint(u8::from(snow));
    fox.health = Fox.max_hp();
    if kit {
        fox.body = Body::Young(Fox);
    }
    id
}

#[test]
fn coats_rank_food_before_distance_or_insertion_order() {
    for snow in [false, true] {
        for kit in [false, true] {
            for fish_first in [false, true] {
                let (mut life, mut w) = arena();
                let fox = hunter(&mut life, snow, kit);
                life.families.trust.insert(fox, [17, 23]);
                w.set(-8, Y, 0, Block::Water);
                let (hen, fish) = if fish_first {
                    let fish = add(&mut life, Cod, -8, 0);
                    (add(&mut life, Chicken, 8, 0), fish)
                } else {
                    (add(&mut life, Chicken, 8, 0), add(&mut life, Cod, -8, 0))
                };
                add(&mut life, Pufferfish, 2, 0);
                life.tick(&mut w, &[point(0, -7)]);
                let first = if snow { fish } else { hen };
                let second = if snow { hen } else { fish };
                assert_eq!(life.brains[&fox].plan.focus, Some(Focus::Creature(first)));
                assert_eq!(view(&life, fox).mob_signal(), MobSignal::Follow);
                let x = if snow { -4 } else { 4 };
                w.set(x, Y, 0, Block::Fence);
                life = reload(&life);
                life.tick(&mut w, &[point(0, -7)]);
                assert_eq!(life.brains[&fox].plan.focus, Some(Focus::Creature(second)));
            }
        }
    }
}

#[test]
fn a_kit_can_bite_prey_but_never_through_a_barrier() {
    for (kind, young, wet, hunt) in [
        (Rabbit, false, false, true),
        (Chicken, true, false, true),
        (Cod, false, true, true),
        (Salmon, false, true, true),
        (TropicalFish, false, true, true),
        (Pufferfish, false, true, false),
        (Turtle, false, false, false),
        (Turtle, true, false, true),
        (Turtle, true, true, false),
        (Sheep, true, false, false),
    ] {
        for fence in [false, true] {
            let (mut life, mut w) = arena();
            let id = hunter(&mut life, true, true);
            let target = add(&mut life, kind, 1, 0);
            life.entities[1].health = kind.max_hp();
            if young {
                life.entities.last_mut().unwrap().body = Body::Young(kind);
            }
            if wet {
                w.set(1, Y, 0, Block::Water);
            }
            if fence {
                life.entities[0].at[0] = 0.84;
                life.entities[1].at[0] = 1.97;
                w.set(1, Y, 0, Block::Fence);
            }
            life.tick(&mut w, &[point(0, -6)]);
            assert_eq!(
                mob(&life, target).health,
                kind.max_hp() - if hunt && !fence { 2 } else { 0 },
                "{kind:?} kit={young} wet={wet} barrier={fence} {:?}",
                life.brains[&id].plan
            );
            assert_eq!(
                view(&life, id).mob_signal() == MobSignal::Strike(0),
                hunt && !fence
            );
        }
    }
}

#[test]
fn an_aimed_pounce_survives_reload_and_only_a_miss_in_loose_snow_buries_the_nose() {
    for (surface, miss, buries) in [
        (Block::SnowLayer, false, false),
        (Block::Air, true, false),
        (Block::Snow, true, false),
        (Block::SnowLayer, true, true),
        (Block::SnowLayer2, true, true),
    ] {
        let (mut life, mut w) = arena();
        let id = hunter(&mut life, false, false);
        let hen = add(&mut life, Chicken, 8, 0);
        for x in 0..=13 {
            if surface == Block::Snow {
                w.set(x, Y - 1, 0, surface);
            } else {
                w.set(x, Y, 0, surface);
            }
        }
        let floor = if surface == Block::SnowLayer2 {
            Y as f32 + 0.125
        } else {
            Y as f32
        };
        life.entities[0].at[1] = floor;
        let mut apex = 0f32;
        let mut curl = 0;
        let mut stuck = 0;
        let mut landed = false;
        for t in 1..=105 {
            // Keep the bait still until the fox commits, then sidestep.
            let target = life.entities.iter_mut().find(|e| e.id == hen).unwrap();
            target.at = point(8, if miss && apex > 0. { 6 } else { 0 });
            life.tick(&mut w, &[point(0, -6)]);
            let fox = view(&life, id);
            let height = fox.at[1] - floor;
            if (height > 0. && apex == 0.) || (stuck == 8) || t == 20 {
                life = reload(&life);
            }
            apex = apex.max(height);
            if apex > 0. && height == 0. {
                landed = true;
            }
            match fox.mob_signal() {
                MobSignal::Draw(0..=6) if !landed => curl += 1,
                MobSignal::Draw(20) => {
                    assert!(landed);
                    stuck += 1;
                }
                _ => (),
            }
            if landed && (!buries || stuck > 0) && !matches!(fox.mob_signal(), MobSignal::Draw(20))
            {
                break;
            }
        }
        assert!(
            landed && (4.1..4.2).contains(&apex),
            "{surface:?} apex {apex}"
        );
        assert_eq!(curl, 26);
        assert_eq!(stuck, if buries { 42 } else { 0 });
        assert_eq!(mob(&life, hen).health, if miss { 20 } else { 18 });
    }
}

#[test]
fn old_brains_can_start_hunting_and_a_new_roof_aborts_takeoff() {
    for cover in [false, true] {
        let (mut life, mut w) = arena();
        let id = hunter(&mut life, false, false);
        let hen = add(&mut life, Chicken, 8, 0);
        let mut rise = 0f32;
        for t in 0..52 {
            life.entities.iter_mut().find(|e| e.id == hen).unwrap().at = point(8, 0);
            life.tick(&mut w, &[point(0, -6)]);
            if t == 2 {
                let mut old = serde_json::to_value(&life.brains[&id]).unwrap();
                assert!(old.as_object_mut().unwrap().remove("fox").is_some());
                life.brains.insert(id, serde_json::from_value(old).unwrap());
            }
            if t == 24 {
                assert!(matches!(
                    view(&life, id).mob_signal(),
                    MobSignal::Draw(0..=6)
                ));
                if cover {
                    w.set(5, Y + 4, 0, Block::Stone);
                }
            }
            rise = rise.max(mob(&life, id).at[1] - Y as f32);
        }
        if cover {
            assert_eq!(rise, 0.);
        } else {
            assert!(rise > 4.);
        }
    }
}

#[test]
fn fox_guard_reacts_to_either_feeder_being_hurt_but_not_to_a_stranger() {
    for kit in [false, true] {
        for victim in [17, 23, 47] {
            let (mut l, mut w) = arena();
            let id = hunter(&mut l, kit, kit);
            l.families.trust.insert(id, [17, 23]);
            let (mut a, p) = player(victim, 2);
            let (b, q) = player(if victim == 17 { 23 } else { 17 }, -5);
            let z = add(&mut l, Zombie, 1, 0);
            l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
            assert_eq!(mob(&l, z).health, 20);
            let brain = l.brains.get_mut(&z).unwrap();
            brain.alarm = Some(brain::Alarm {
                owner: victim,
                origin: p.feet,
                until: l.time + 60,
            });
            brain.next_attack = l.time + 1;
            l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
            l.tick_actor(&mut w, &mut a, p.feet, false);
            assert!(a.vitals.health < 20);
            l = reload(&l);
            l.tick_players(&mut w, [(&b, &q), (&a, &p)]);
            assert_eq!(
                l.brains[&id].plan.focus == Some(Focus::Creature(z)),
                victim != 47
            );
            for _ in 0..4 {
                l.tick_players(&mut w, [(&b, &q), (&a, &p)]);
            }
            assert_eq!(mob(&l, z).health, if victim != 47 { 19 } else { 20 });
        }
    }
}

#[test]
fn fox_den_shelter_needs_daylight_and_wakes_after_a_visitor_stands() {
    for (kit, roof) in [
        (false, Block::Stone),
        (true, Block::Stone),
        (false, Block::BrickSlab),
    ] {
        let (mut l, mut w) = arena();
        l.set_world_time(6000);
        let id = hunter(&mut l, kit, kit);
        let (a, mut p) = player(51, 1);
        p.sneaking = true;
        w.set(0, Y + 2, 0, roof);
        assert_eq!(w.light_at([0, Y, 0], 15), 14);
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(l.brains[&id].plan.goal, Goal::Shelter);
        let settled = if view(&l, id).fox_sleeping() {
            l.time
        } else {
            l.brains[&id].plan.until
        };
        assert!(settled - l.time <= 138);
        l = reload(&l);
        while l.time < settled {
            assert!(!view(&l, id).fox_sleeping());
            l.tick_players(&mut w, [(&a, &p)]);
        }
        assert!(view(&l, id).fox_sleeping());
        p.sneaking = false;
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(l.brains[&id].plan.goal, Goal::Flee);
    }
}

#[test]
fn fox_guard_rechecks_untrusted_attackers_after_restart_and_never_uses_a_stale_target() {
    for case in [
        "guard", "peaceful", "pvp off", "trusted", "hidden", "creative", "away", "expired",
        "legacy",
    ] {
        let (mut l, mut w) = arena();
        let id = hunter(&mut l, false, false);
        l.rules.pvp = true;
        l.families.trust.insert(id, [17, 23]);
        let (a, p) = player(17, 2);
        let (mut b, q) = player(if case == "trusted" { 23 } else { 47 }, 1);
        if case == "creative" {
            b.mode = Mode::Creative;
        }
        l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
        if case != "legacy" {
            l.defend_player(17, b.owner, p.feet);
        } else {
            assert!(!serde_json::to_string(&l).unwrap().contains("fox_guard"));
        }
        l = reload(&l);
        match case {
            "expired" => l.time += 99,
            "pvp off" => l.rules.pvp = false,
            "peaceful" => l.rules.difficulty = Difficulty::Peaceful,
            "hidden" => {
                w.set(1, Y, 0, Block::Stone);
                w.set(1, Y + 1, 0, Block::Stone);
            }
            _ => (),
        }
        for _ in 0..6 {
            if case == "away" {
                l.tick_players(&mut w, [(&b, &q)]);
            } else {
                l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
            }
            l.tick_actor(&mut w, &mut b, q.feet, false);
        }
        assert_eq!(
            l.brains[&id].plan.focus == Some(Focus::Player(b.owner)),
            case == "guard",
            "{case}"
        );
        assert_eq!(
            b.vitals.health,
            if case == "guard" { 18 } else { 20 },
            "{case}"
        );
    }
}

#[test]
fn fox_guard_checks_damage_source_and_visibility() {
    for kind in [
        Zombie, Skeleton, Pufferfish, Blaze, Bee, IronGolem, Goat, Dolphin, Slime, MagmaCube,
        Hoglin, Zoglin,
    ] {
        for wall in [false, true] {
            let (mut l, mut w) = arena();
            let id = hunter(&mut l, true, true);
            l.families.trust.insert(id, [17, 23]);
            let (a, p) = player(23, 4);
            let attacker = add(&mut l, kind, 3, 0);
            if wall {
                for y in Y..=Y + 3 {
                    w.set(1, y, 0, Block::Stone);
                }
            }
            l.protect_owner(23, attacker, p.feet);
            l.tick_players(&mut w, [(&a, &p)]);
            assert_eq!(
                l.brains[&id].plan.focus == Some(Focus::Creature(attacker)),
                !wall && matches!(kind, Zombie | Skeleton | Pufferfish | Blaze),
                "{kind:?} wall={wall}"
            );
        }
    }
}

#[test]
fn fox_den_interruptions_include_animals_and_visitors_behind_a_wall() {
    for case in [
        "tame",
        "wolf",
        "polar",
        "stranger",
        "feeder",
        "monster",
        "water",
        "uncovered",
        "night",
        "thunder",
        "rain",
    ] {
        let (mut l, mut w) = arena();
        let id = hunter(&mut l, false, false);
        l.set_world_time(6000);
        w.set(0, Y + 2, 0, Block::Stone);
        let (a, mut p) = player(23, 4);
        p.sneaking = true;
        for _ in 0..139 {
            l.tick_players(&mut w, [(&a, &p)]);
            if view(&l, id).fox_sleeping() {
                break;
            }
        }
        assert!(view(&l, id).fox_sleeping());
        assert!(!mob(&l, id).as_view().fox_sleeping());
        match case {
            "tame" | "wolf" => {
                let dog = add(&mut l, Wolf, 2, 0);
                if case == "tame" {
                    l.environment.owner.insert(dog, a.owner);
                }
            }
            "polar" => {
                add(&mut l, PolarBear, 3, 0);
            }
            "monster" => {
                add(&mut l, Zombie, 3, 0);
            }
            "stranger" => {
                p.sneaking = false;
                for y in Y..=Y + 3 {
                    w.set(1, y, 0, Block::Stone);
                }
            }
            "feeder" => {
                p.sneaking = false;
                l.families.trust.insert(id, [17, a.owner]);
            }
            "water" => {
                w.set(0, Y, 0, Block::Water);
            }
            "uncovered" => {
                w.set(0, Y + 2, 0, Block::Air);
            }
            "night" => l.set_world_time(15000),
            "thunder" => l.environment.weather = crate::environment::Weather::Thunder,
            "rain" => l.environment.weather = crate::environment::Weather::Rain,
            _ => unreachable!(),
        }
        l = reload(&l);
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(
            view(&l, id).fox_sleeping(),
            matches!(case, "tame" | "feeder" | "rain"),
            "{case}"
        );
        if matches!(case, "wolf" | "polar") {
            assert_eq!(l.brains[&id].plan.goal, Goal::Flee);
        }
    }
}

#[test]
fn fox_den_ignores_players_on_peaceful_and_checks_each_visitor_on_normal() {
    let (mut l, mut w) = arena();
    l.set_world_time(6000);
    l.rules.difficulty = Difficulty::Peaceful;
    let id = hunter(&mut l, false, false);
    l.families.trust.insert(id, [17, 23]);
    w.set(0, Y + 2, 0, Block::Stone);
    let (a, p) = player(17, -2);
    let (b, q) = player(47, 4);
    for _ in 0..139 {
        l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
    }
    assert!(view(&l, id).fox_sleeping());

    // An ordinary visitor behind a wall cannot trigger flight. Check the
    // den alert independently, with the nearer trusted player still here.
    for y in Y..=Y + 3 {
        w.set(1, y, 0, Block::Stone);
    }
    l = reload(&l);
    l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
    assert!(view(&l, id).fox_sleeping());
    let mut herd = l.clone();
    add(&mut herd, Cow, 3, 0);
    herd.tick_players(&mut w, [(&a, &p), (&b, &q)]);
    assert!(!view(&herd, id).fox_sleeping());

    l.rules.difficulty = Difficulty::Normal;
    let (c, r) = player(23, 4);
    l.tick_players(&mut w, [(&a, &p), (&c, &r)]);
    assert!(view(&l, id).fox_sleeping());
    l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
    assert!(!view(&l, id).fox_sleeping());
}

#[test]
fn fox_den_checks_concealment_and_the_visitors_body_at_the_boundary() {
    let (mut l, mut w) = arena();
    let id = hunter(&mut l, false, false);
    l.set_world_time(6000);
    w.set(0, Y + 2, 0, Block::Stone);
    for _ in 0..139 {
        l.tick(&mut w, &[point(4, 0)]);
    }
    assert!(view(&l, id).fox_sleeping());
    let (mut visitor, mut p) = player(47, 4);
    visitor.apply(crate::alchemy::Dose {
        effect: crate::alchemy::Effect::Invisibility,
        ticks: 100,
        amplifier: 0,
        splash: false,
    });
    l.tick_players(&mut w, [(&visitor, &p)]);
    assert!(view(&l, id).fox_sleeping());
    for y in Y..=Y + 3 {
        w.set(1, y, 0, Block::Stone);
    }
    for (x, sleeping) in [(3, true), (2, false)] {
        let mut next = l.clone();
        p.feet = point(x, 0);
        next.tick_players(&mut w, [(&visitor, &p)]);
        assert_eq!(view(&next, id).fox_sleeping(), sleeping, "invisible x={x}");
    }
    for (x, y, sleeping) in [(12, 0, false), (13, 0, true), (4, -7, false), (4, -8, true)] {
        let mut next = l.clone();
        let (a, mut p) = player(47, x);
        p.feet[1] += y as f32;
        next.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(view(&next, id).fox_sleeping(), sleeping, "x={x}, y={y}");
    }
}

#[test]
fn fox_den_idle_sit_is_interruptible_and_a_sunny_fox_can_find_cover() {
    for roof in [false, true] {
        let (mut l, mut w) = arena();
        let id = hunter(&mut l, true, false);
        l.set_world_time(6000);
        let (a, mut p) = player(18, 0);
        p.sneaking = true;
        if roof {
            for x in 2..=6 {
                for z in -6..=6 {
                    w.set(x, Y + 2, z, Block::Stone);
                }
            }
        } else {
            while !mix(w.seed() ^ id.rotate_left(31) ^ (l.time + 1)).is_multiple_of(50) {
                l.time += 1;
            }
        }
        let mut entered = false;
        for _ in 0..340 {
            l.tick_players(&mut w, [(&a, &p)]);
            let fox = view(&l, id);
            if fox.fox_sleeping() || (!roof && fox.fox_sitting()) {
                assert_eq!(fox.fox_sleeping(), roof);
                assert!(!fox.seated());
                entered = true;
                break;
            }
        }
        assert!(entered);
        p.sneaking = false;
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(l.brains[&id].plan.goal, Goal::Flee);
    }
}

#[test]
fn fox_den_allows_sleep_until_a_trusted_visitor_pulls_the_lead() {
    let (mut l, mut w) = arena();
    l.set_world_time(6000);
    let id = hunter(&mut l, true, false);
    let (mut a, mut p) = player(17, 2);
    l.families.trust.insert(id, [17, 23]);
    a.pack.items.belt[0] = Some(Stack::one(420));
    let ray = Aim {
        feet: p.feet,
        direction: [-0.85, -0.5268, 0.],
        ..aim(0.)
    };
    assert!(l.handle_lead(&mut w, &mut a, ray, Some(&p), false));
    assert!(a.pack.items.belt[0].is_none());
    w.set(0, Y + 2, 0, Block::Stone);
    for _ in 0..139 {
        l.tick_players(&mut w, [(&a, &p)]);
    }
    assert!(view(&l, id).fox_sleeping());
    l = reload(&l);
    p.feet = point(5, 0);
    l.tick_players(&mut w, [(&a, &p)]);
    assert!(!view(&l, id).fox_sleeping());
    assert_eq!(l.brains[&id].plan.goal, Goal::Tether);
    assert_eq!(l.leads.len(), 1);
}

#[test]
fn fox_guard_uses_only_a_real_pickup_and_scales_the_whole_bite() {
    let mut sword = Stack {
        meta: 137,
        ..Stack::one(276)
    };
    let mut spells = crate::enchant::Enchantments::default();
    spells.add(16, 3);
    spells.add(20, 2);
    spells.add(19, 1);
    sword.enchant(spells);
    assert!(sword.valid());
    use Difficulty::*;
    for kit in [false, true] {
        for (difficulty, item, damage, fire) in [
            (Peaceful, sword, 0, 0),
            (Easy, sword, 6, 160),
            (Normal, sword, 10, 160),
            (Hard, sword, 15, 160),
            (Normal, Stack::one(388), 2, 0),
            (Normal, Stack::one(267), 7, 0),
        ] {
            let (mut l, mut w) = arena();
            let id = hunter(&mut l, kit, kit);
            l.rules.pvp = true;
            l.rules.difficulty = difficulty;
            l.families.trust.insert(id, [17, 23]);
            l.families.carried.insert(id, item);
            l.families.fox_chew.insert(id, 40);
            let (a, p) = player(17, 2);
            let (mut b, q) = player(47, 1);
            l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
            l.defend_player(a.owner, b.owner, p.feet);
            l = reload(&l);
            for _ in 0..8 {
                l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
                l.tick_actor(&mut w, &mut b, q.feet, false);
                if b.vitals.health < 20 {
                    break;
                }
            }
            assert_eq!(
                b.vitals.health,
                20 - damage,
                "{kit} {difficulty:?} {item:?}"
            );
            assert_eq!(b.vitals.fire_ticks, fire);
            assert_eq!(reload(&l).families.carried.get(&id), Some(&item));
        }
    }
}
