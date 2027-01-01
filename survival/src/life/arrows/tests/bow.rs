use super::crossbow::input;
use super::*;
use crate::alchemy::{Delivery, Formula, SPECTRAL};
use crate::enchant::{Enchantments, INFINITY, POWER};

fn lit_bow(punch: u8) -> Stack {
    let mut bow = Stack::one(261);
    let mut ranks = Enchantments::default();
    ranks.add(crate::enchant::FLAME, 1);
    ranks.add(crate::enchant::PUNCH, punch);
    bow.enchant(ranks);
    bow
}

#[test]
fn bow_flame_and_punch_follow_the_shaft_but_water_only_quenches_the_flame() {
    use rustcraft_voxel::player::Player;
    for (block, punch, ticks) in [(Block::Air, 1, 100), (Block::Water, 2, 0)] {
        let (mut w, mut l, _) = draw(lit_bow(punch), Some(Stack::one(262)));
        w.set(1, 113, 0, block);
        let mut actor = Explorer {
            owner: 12,
            ..Explorer::default()
        };
        let mut p = Player::new(77);
        p.feet = [1.7, 112., 0.5];
        l.tick_players(&mut w, [(&actor, &p)]);
        l.tick_avatar(&mut w, &mut actor, &mut p, false);
        assert_eq!(actor.vitals.health, 17);
        assert_eq!(actor.vitals.fire_ticks, ticks);
        assert_eq!(p.launch_velocity(), Some([12. * f32::from(punch), 2., 0.]));
    }
}

fn resistance(ticks: u16) -> crate::alchemy::Dose {
    crate::alchemy::Dose {
        effect: crate::alchemy::Effect::FireResistance,
        ticks,
        amplifier: 0,
        splash: false,
    }
}

#[test]
fn fire_resistance_suppresses_burn_damage_only_until_expiry() {
    for (ticks, health) in [(5, 16), (200, 17)] {
        let (mut w, mut l, _) = draw(lit_bow(0), Some(Stack::one(262)));
        let mut actor = Explorer {
            owner: 12,
            ..Explorer::default()
        };
        actor.vitals.food = 15;
        actor.vitals.saturation = 0.;
        actor.gear.effects.push(resistance(ticks));
        let mut p = rustcraft_voxel::player::Player::new(77);
        p.feet = [1.7, 112., 0.5];
        for step in 0..27 {
            l.tick_players(&mut w, [(&actor, &p)]);
            l.tick_avatar(&mut w, &mut actor, &mut p, false);
            if step == 0 {
                assert_eq!((actor.vitals.health, actor.vitals.fire_ticks), (17, 100));
                actor = serde_json::from_value(serde_json::to_value(actor).unwrap()).unwrap();
            }
        }
        assert_eq!((actor.vitals.health, actor.vitals.fire_ticks), (health, 74));
    }
}

#[test]
fn a_protected_mob_retains_the_same_flame_deadline_across_reload() {
    for (ticks, health) in [(5, 16), (200, 17)] {
        let (mut w, mut l, _) = draw(lit_bow(0), Some(Stack::one(262)));
        w.set(2, 113, 0, Block::Air);
        for x in 0..=5 {
            w.set(x, 112, 0, Block::Stone);
        }
        let kind = Creature::Pillager;
        l.entity([1.6, 113., 0.5], Body::Creature(kind), 20);
        let id = l.next_id;
        l.alchemy.apply_coating(id, kind, resistance(ticks));
        l.tick(&mut w, &[FEET]);
        let until = l.time + 100;
        assert_eq!(l.burning.get(&id), Some(&until));
        l = serde_json::from_value(serde_json::to_value(l).unwrap()).unwrap();
        for _ in 0..26 {
            l.tick(&mut w, &[FEET]);
        }
        let target = l.entities.iter().find(|e| e.id == id).unwrap();
        assert_eq!(target.health, health);
        assert_eq!(l.burning.get(&id), Some(&until));
    }
}

#[test]
fn ravager_resistance_scales_both_the_hit_and_the_extra_punch() {
    for (kind, fraction) in [(Creature::Pillager, 1.), (Creature::Ravager, 0.25)] {
        for (rank, force) in [(0, 0.4), (1, 1.), (2, 1.6)] {
            let (mut w, mut l, _) = draw(lit_bow(rank), Some(Stack::one(262)));
            for x in 0..=5 {
                w.set(x, 112, 0, Block::Stone);
            }
            w.set(2, 113, 0, Block::Air);
            l.entity([1.6, 113., 0.5], Body::Creature(kind), 20);
            let id = l.next_id;
            // Read the impact before the target takes its first movement step.
            l.step_machines(&mut w, &[FEET]);
            let target = l.entities.iter().find(|e| e.id == id).unwrap();
            assert_eq!(target.health, 17);
            let shift = target.at[0] - 1.6;
            assert!(
                (shift - force * fraction).abs() < 0.001,
                "{kind:?} {rank} {shift}"
            );
        }
    }
}

#[test]
fn bow_guard_turns_aside_both_heat_and_punch() {
    let (mut w, mut l, _) = draw(lit_bow(2), Some(Stack::one(262)));
    let mut actor = Explorer {
        owner: 12,
        ..Explorer::default()
    };
    actor.pack.items.belt[0] = Some(Stack::one(combat::SHIELD));
    let mut p = rustcraft_voxel::player::Player::new(77);
    p.feet = [1.7, 112., 0.5];
    p.yaw = -std::f32::consts::FRAC_PI_2;
    let aim = Aim {
        feet: p.feet,
        direction: p.forward().into(),
        slot: 0,
        hit: None,
        can_place: true,
    };
    l.act(&mut w, &mut actor, aim, false, Some(Command::Use));
    l.time += 5;
    l.tick_players(&mut w, [(&actor, &p)]);
    l.tick_avatar(&mut w, &mut actor, &mut p, false);
    assert_eq!(actor.pack.items.belt[0].unwrap().damage(), 4);
    assert!(actor.journal.has(crate::progress::Goal::DeflectArrow));
    assert_eq!((actor.vitals.health, actor.vitals.fire_ticks), (20, 0));
    assert_eq!(p.launch_velocity(), None);
}

#[test]
fn bow_flame_ignites_a_creature_but_a_cold_arrow_does_not() {
    for (tool, expected) in [(lit_bow(1), true), (Stack::one(261), false)] {
        let (mut w, mut l, _) = draw(tool, Some(Stack::one(262)));
        // Stand the target one block above the shooter, at chest height.
        w.set(1, 112, 0, Block::Stone);
        l.entity([1.6, 113., 0.5], Body::Creature(Creature::Villager), 12);
        let id = l.next_id;
        l.rules.pvp = false;
        l.tick(&mut w, &[FEET]);
        let target = l.entities.iter().find(|e| e.id == id).unwrap();
        assert_eq!(target.health, 9);
        assert_eq!(
            l.burning.get(&id).copied(),
            expected.then_some(l.time + 100)
        );
    }
}

fn draw(weapon: Stack, ammo: Option<Stack>) -> (World, Life, Explorer) {
    let (w, mut l) = range();
    l.rules.pvp = true;
    let mut a = Explorer {
        owner: 11,
        ..Explorer::default()
    };
    a.pack.items.belt[0] = Some(weapon);
    a.gear.offhand = ammo;
    input(&mut l, &mut a, 0, Command::Use);
    l.time += 10;
    input(&mut l, &mut a, 0, Command::ReleaseWeapon);
    (
        w,
        serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap(),
        a,
    )
}

fn bow(rank: u8, infinity: bool) -> Stack {
    let mut bow = Stack::one(261);
    let mut spells = Enchantments::default();
    spells.add(POWER, rank);
    spells.add(INFINITY, u8::from(infinity));
    bow.enchant(spells);
    bow
}

#[test]
fn bow_power_is_fixed_at_release_even_if_the_weapon_breaks() {
    // Half draw gives 1.25 blocks per tick. Apply Power to the base
    // damage before multiplying by speed and rounding up.
    for (rank, expected) in [3, 4, 5, 5, 6, 7].into_iter().enumerate() {
        let mut weapon = bow(rank as u8, false);
        weapon.meta |= u64::from(crate::item(261).unwrap().wear - 1);
        let (mut w, mut l, a) = draw(weapon, Some(Stack::one(262)));
        assert_eq!(a.pack.items.belt[0], None);
        assert!(a.gear.offhand.is_none());
        let target = [(12, [1.6, 112., 0.5])];
        assert_eq!(
            l.hit_arrows(&mut w, &target),
            [(12, expected, None)],
            "rank {rank}"
        );
        assert!(l.hit_arrows(&mut w, &target).is_empty());
    }
}

#[test]
fn bow_infinity_requires_a_real_arrow_and_cannot_duplicate_its_pickup() {
    let tool = bow(1, true);
    let (_, empty, a) = draw(tool, None);
    assert!(empty.entities.is_empty());
    assert_eq!(a.pack.items.belt[0], Some(tool));
    for ammo in [
        Stack::one(262),
        Stack::one(SPECTRAL),
        Formula::from_index(7).unwrap().stack(Delivery::Tipped),
    ] {
        let (mut w, mut l, a) = draw(tool, Some(ammo));
        let regular = ammo.id == 262;
        assert_eq!(a.gear.offhand, regular.then_some(ammo));
        assert_eq!(a.pack.items.belt[0].unwrap().damage(), 1);
        for _ in 0..3 {
            l.tick(&mut w, &[FEET]);
        }
        assert_eq!(l.lodged_arrows.len(), 1);
        assert_eq!(l.lodged_arrows[0].recoverable, !regular);
        let mut collector = Explorer::default();
        for _ in 0..20 {
            l.tick(&mut w, &[FEET]);
            l.tick_actor(&mut w, &mut collector, [1.6, 112., 0.5], false);
        }
        assert_eq!(collector.pack.items.belt[0], (!regular).then_some(ammo));
    }
}
