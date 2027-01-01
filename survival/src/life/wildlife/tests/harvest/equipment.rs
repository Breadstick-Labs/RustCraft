use super::*;
use crate::life::{ArmorMaterial, Weapon, loot::credited_drops};

#[test]
fn a_saved_healing_splash_credits_the_same_rod_as_a_direct_hit_on_young_undead() {
    use crate::alchemy::{Delivery, Formula, Grade, Kind};
    let (base, mut world) = arena();
    // Break the bottle on the wall behind the smaller target.
    for y in Y..Y + 4 {
        world.set(0, y, -5, Block::Stone);
    }
    let feet = point(0, 0);
    for owned in [false, true] {
        let mut life = base.clone();
        let (mut actor, _) = player(42, 0);
        // A bottle with no thrower can hit the nearby player immediately.
        // Align the deaths, since equipment rolls depend on the death tick.
        life.time = if owned { 110 } else { 112 };
        life.entity(point(0, -2), Body::Young(Drowned), 1);
        let mut target = life.entities[0].clone();
        target.kit = target.kit.with_weapon(Weapon::FishingRod);
        life.entities[0].kit = target.kit;
        actor.pack.items.belt[0] = Some(
            Formula::find(Kind::Healing, Grade::Base)
                .unwrap()
                .stack(Delivery::Splash),
        );
        life.act(
            &mut world,
            &mut actor,
            Aim {
                feet,
                slot: 0,
                direction: [0., -0.4, -0.916515],
                can_place: false,
                hit: None,
            },
            false,
            Some(Command::Use),
        );
        assert!(actor.pack.items.belt[0].is_none());
        if !owned {
            life.throwers.clear();
        }
        for _ in 0..9 {
            life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
            life.tick(&mut world, &[point(-1, 0), feet]);
            if !life.entities.iter().any(|e| e.id == target.id) {
                break;
            }
        }
        assert!(!life.entities.iter().any(|e| e.id == target.id));
        assert_eq!(life.time, 113);
        assert_eq!(
            life.encounter.consume_creature_reward(target.id),
            owned.then_some(13)
        );
        assert_eq!(life.encounter.consume_creature_reward(target.id), None);
        assert!(life.ranged_kills.is_empty());
        let rod = credited_drops(&target, life.time, 0, &life.burning)
            .into_iter()
            .flatten()
            .map(|(_, s)| s)
            .find(|s| s.id == 346)
            .expect("direct kill must drop a rod for this fixture");
        assert_eq!(count(&life, 346), u32::from(owned));
        assert_eq!(
            life.entities
                .iter()
                .any(|e| matches!(e.body, Body::Drop(s) if s == rod)),
            owned
        );
    }
}

#[test]
fn drowned_rod_keeps_its_own_wear_and_looting_draw_alongside_copper() {
    let mut l = Life::default();
    let mut e = victim(Drowned);
    e.kit = e.kit.with_weapon(Weapon::FishingRod);
    for level in 0..=3 {
        let (mut n, mut both, mut uses) = (0u32, 0u32, 0u32);
        for t in 0..24000 {
            let rewards = credited_drops(&e, t, level, &l.burning);
            let mut rod = false;
            let mut copper = false;
            for (at, item) in rewards.into_iter().flatten() {
                assert_eq!(at, e.at);
                if item.id == 605 {
                    copper = true;
                    continue;
                }
                assert!(!rod && item.valid());
                assert_eq!((item.id, item.count), (346, 1));
                let wear = item.durability().unwrap();
                assert!((1..=wear.total - 4).contains(&wear.remaining));
                uses += u32::from(wear.remaining);
                rod = true;
            }
            n += u32::from(rod);
            both += u32::from(rod && copper);
        }
        assert!(
            n.abs_diff(2040 + 240 * u32::from(level)) < 170,
            "level {level}: {n}"
        );
        assert!((14..=17).contains(&(uses / n)));
        assert!(both > n / 15 && both < n / 4);
    }
    for t in 0..256 {
        l.time = t;
        l.creature_loot(&e, 3);
        assert_eq!(count(&l, 346), 0);
        l.entities.clear();
    }
}

#[test]
fn a_drowned_trident_is_a_single_worn_weapon_independent_of_the_shell() {
    let mut life = Life::default();
    for body in [Body::Creature(Drowned), Body::Young(Drowned)] {
        let mut e = victim(Drowned);
        e.body = body;
        e.kit = e.kit.with_weapon(Weapon::Trident).with_shell(true);
        let (mut weapons, mut uses) = (0u32, 0);
        for t in 0..8192 {
            let mut found = false;
            for (_, item) in credited_drops(&e, t, 0, &life.burning)
                .into_iter()
                .flatten()
            {
                if item.id != 531 {
                    continue;
                }
                assert!(!found && item.valid() && item.valid_for_transfer());
                assert_eq!(item.count, 1);
                let wear = item.durability().unwrap();
                assert_eq!(wear.total, 250);
                assert!((1..=246).contains(&wear.remaining));
                weapons += 1;
                uses += u32::from(wear.remaining);
                found = true;
            }
        }
        assert!((600..=800).contains(&weapons), "{weapons}/8192");
        assert!((55..=69).contains(&(uses / weapons)));
        for t in 0..256 {
            life.time = t;
            life.creature_loot(&e, 3);
            assert_eq!(count(&life, 531), 0);
            assert_eq!(count(&life, 691), 1);
            life.entities.clear();
        }
    }
}

#[test]
fn wielded_weapon_and_each_armor_piece_have_separate_worn_drops() {
    let l = Life::default();
    let mut e = victim(Skeleton);
    for slot in 0..4 {
        e.kit = e.kit.with_armor(slot, ArmorMaterial::Iron);
    }
    let mut slots = [0u32; 5];
    let mut simultaneous = 0;
    for t in 0..12000 {
        let mut seen = [false; 5];
        for (_, s) in credited_drops(&e, t, 0, &l.burning).into_iter().flatten() {
            let slot = [261, 306, 307, 308, 309]
                .iter()
                .position(|&id| id == s.id)
                .unwrap();
            assert!(s.valid() && s.damage() > 0 && !seen[slot]);
            seen[slot] = true;
            slots[slot] += 1;
        }
        simultaneous += usize::from(seen.into_iter().filter(|&v| v).count() > 1);
    }
    assert!(slots.iter().all(|&n| n.abs_diff(1020) < 120), "{slots:?}");
    assert!((500..950).contains(&simultaneous));
    for kind in [Skeleton, Vex] {
        let mut plain = victim(kind);
        if kind == Skeleton {
            plain.kit = plain.kit.with_weapon(Weapon::Bare);
        }
        for t in 0..512 {
            assert!(
                credited_drops(&plain, t, 3, &l.burning)
                    .into_iter()
                    .flatten()
                    .next()
                    .is_none()
            );
        }
    }
}

#[test]
fn only_the_credited_fatal_hit_releases_the_saved_rod_once() {
    let (base, mut w) = arena();
    for young in [false, true] {
        let mut seed = base.clone();
        let id = add(&mut seed, Drowned, 0, 0);
        let mob = &mut seed.entities[0];
        mob.kit = mob.kit.with_weapon(Weapon::FishingRod);
        if young {
            mob.body = Body::Young(Drowned);
        }
        mob.health = 1;
        let time = (200..)
            .find(|&t| {
                credited_drops(mob, t, 0, &seed.burning)
                    .into_iter()
                    .flatten()
                    .any(|(_, s)| s.id == 346)
            })
            .unwrap();
        for (shot, owner, age) in [
            (true, None, None),
            (true, Some(7), None),
            (false, None, Some(99)),
            (false, None, Some(100)),
            (false, None, None),
        ] {
            let mut life = seed.clone();
            life.time = time - 1;
            if shot {
                life.launch_projectile(above(point(-2, 0), 0.5), [2.2, 0., 0.], 262, owner);
            } else {
                if let Some(delay) = age {
                    life.recent_hits.remember(id, time - delay);
                }
                life.entities[0].health = 0;
            }
            let mut life: Life =
                serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
            ticks(&mut life, &mut w, point(10, 0), 2);
            assert!(!life.entities.iter().any(|e| e.id == id), "{young} {shot}");
            assert_eq!(
                count(&life, 346),
                u32::from(owner.is_some() || age == Some(99)),
                "{young} {shot} {owner:?} {age:?}"
            );
        }
    }
}
#[test]
fn offhand_shells_follow_natural_carriers_even_without_credit() {
    let mut l = Life::default();
    let mut source = Life::default();
    let (mut shells, mut young, mut armed, mut left) = (0u32, 0, 0, 0);
    for seed in 0..16000 {
        source.entities.push(victim(Drowned));
        source.equip_raider(seed, Drowned);
        let e = source.entities.pop().unwrap();
        let level = (seed % 4) as u8;
        l.time = seed;
        l.creature_loot(&e, level);
        let drops = count(&l, 691);
        assert_eq!(drops, u32::from(e.carries_shell()));
        l.entities.clear();
        if drops == 0 {
            continue;
        }
        assert_eq!(drops, 1);
        shells += 1;
        young += usize::from(matches!(e.body, Body::Young(Drowned)));
        armed += usize::from(e.weapon() != Weapon::Bare);
        left += usize::from(e.kit.left_handed());
        assert!(
            credited_drops(&e, seed, level, &l.burning)
                .into_iter()
                .flatten()
                .all(|(_, s)| s.id != 691)
        );
        // A Zombie or Frostbite can inherit the shell from a Drowned.
        // Neither a Husk nor a Skeleton is on that conversion path.
        for kind in [Husk, Skeleton, Zombie] {
            let mut other = victim(kind);
            other.kit = e.kit.with_shell(kind != Zombie);
            l.creature_loot(&other, level);
            assert_eq!(count(&l, 691), 0);
            l.entities.clear();
        }
    }
    assert!(shells.abs_diff(480) < 80, "{shells}");
    assert!(young > 0 && armed > 0 && left > 0);
}

#[test]
fn conversion_preserves_a_legacy_shell_in_both_intermediate_and_final_forms() {
    for kind in [Zombie, Frostbite] {
        for body in [Body::Creature(kind), Body::Young(kind)] {
            let (mut l, _) = arena();
            l.entity(point(0, 0), body, 20);
            let mut json = serde_json::to_value(&l).unwrap();
            // Older saves already kept both item bits across conversion.
            json["entities"][0]["kit"] = serde_json::json!(262148);
            let mut saved: Life = serde_json::from_value(json).unwrap();
            let e = saved.entities.pop().unwrap();
            assert_eq!(e.weapon(), Weapon::Trident);
            assert!(e.carries_shell());
            saved.creature_loot(&e, 0);
            assert_eq!(count(&saved, 691), 1);
        }
    }
    let mut patient = victim(Zombie);
    patient.form = Form::Infected(villagers::Outfit::from_code(3, false));
    patient.kit = patient.kit.with_shell(true);
    assert!(patient.zombie_villager().is_some());
    assert!(!patient.carries_shell());
}

#[test]
fn the_rank_survives_disarming_and_controls_both_captain_drops() {
    let mut rank = victim(Pillager);
    rank.lead_patrol();
    let mut l = Life::default();
    let mut levels = [0u32; 5];
    for time in 0..2048 {
        l.time = time;
        let mut e = rank.clone();
        if time % 2 == 0 {
            e.kit = e.kit.with_weapon(Weapon::Bare);
        }
        l.creature_loot(&e, (time % 4) as u8);
        assert_eq!(count(&l, 677), 1);
        assert_eq!(count(&l, 4257), 1);
        let mut banner = false;
        for e in l.entities.drain(..) {
            if let Body::Drop(s) = e.body {
                if let Some(n) = s.omen_amplifier() {
                    levels[usize::from(n)] += 1;
                }
                banner |= s.is_ominous_banner();
            }
        }
        assert!(banner);
    }
    assert!(
        levels.into_iter().all(|n| (320..500).contains(&n)),
        "{levels:?}"
    );
    for k in [Pillager, Vindicator, Evoker] {
        l.creature_loot(&victim(k), 3);
    }
    assert_eq!((count(&l, 677), count(&l, 4257)), (0, 0));
}

#[test]
fn copper_plate_credit_boundary_and_spawn_enchantments_survive_reload() {
    let (mut base, mut world) = arena();
    base.rules.difficulty = Difficulty::Hard;
    base.time = 3_600_000;
    let id = add(&mut base, Zombie, 0, 0);
    base.equip_raider(416, Zombie);
    let victim = &base.entities[0];
    assert!((0..4).all(|i| victim.kit.armor(i) == ArmorMaterial::Copper));
    let mut expected = Stack::one(726);
    base.recovery.restore_enchantments(id, 2, &mut expected);
    assert!(expected.spells().names().next().is_some());
    let time = (base.time + 100..)
        .find(|&t| credited_drops(victim, t, 0, &base.burning)[4].is_some())
        .unwrap();
    for delay in [None, Some(1), Some(99), Some(100)] {
        let mut life = base.clone();
        life.time = time - 1;
        if let Some(n) = delay {
            life.recent_hits.remember(id, time - n);
        }
        life.entities[0].health = 0;
        let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        assert!(life.valid_scavengers());
        ticks(&mut life, &mut world, point(10, 0), 2);
        let credited = delay.is_some_and(|n| n < 100);
        assert_eq!(count(&life, 726), u32::from(credited));
        for e in life.entities {
            if let Body::Drop(piece) = e.body
                && piece.id == 726
            {
                assert_eq!(piece.spells(), expected.spells());
                assert!(piece.damage() > 0);
            }
        }
    }
}
