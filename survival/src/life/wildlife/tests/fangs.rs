use super::*;
use crate::enchant::Enchantments;
use Creature::*;

fn blade(levels: &[(u8, u8)]) -> Stack {
    let mut blade = Stack {
        meta: 146,
        ..Stack::one(276)
    };
    let mut bonus = Enchantments(0);
    for &(spell, rank) in levels {
        bonus.add(spell, rank);
    }
    blade.enchant(bonus);
    assert!(blade.valid());
    blade
}

fn pair(l: &mut Life, kit: bool, item: Option<Stack>, target: Creature) -> (Mob, u64) {
    l.entity(
        point(0, 0),
        if kit {
            Body::Young(Fox)
        } else {
            Body::Creature(Fox)
        },
        10,
    );
    let fox = Mob::snapshot(&l.entities[0], &l.environment, false, l.time).unwrap();
    if let Some(item) = item {
        l.fox_equip(fox.id, item);
    }
    let target = add(l, target, 1, 0);
    (fox, target)
}

#[test]
fn fox_weapon_changes_damage_once_and_keeps_its_original_wear() {
    let (initial, mut world) = arena();
    let mut book = Stack::one(403);
    book.enchant(blade(&[(16, 5), (20, 1)]).spells());
    assert!(book.valid());
    for kit in [false, true] {
        for (item, power) in [
            (None, 2),
            (Some(book), 2),
            (Some(Stack::one(388)), 2),
            (Some(Stack::one(261)), 2),
            (Some(Stack::one(268)), 5),
            (Some(Stack::one(267)), 7),
            (Some(Stack::one(276)), 8),
            (Some(Stack::one(663)), 9),
            (Some(Stack::one(275)), 10),
            (Some(Stack::one(279)), 10),
            (Some(Stack::one(256)), 6),
            (Some(Stack::one(531)), 10),
            (Some(blade(&[(16, 1)])), 9),
            (Some(blade(&[(16, 5)])), 11),
        ] {
            let mut l = initial.clone();
            let (fox, id) = pair(&mut l, kit, item, Cow);
            l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            assert!(
                l.resolve_actions(&mut world, vec![Action::Strike(id, fox)])
                    .is_empty()
            );
            assert_eq!(mob(&l, id).health, 20 - power, "{kit} {item:?}");
            assert_eq!(l.carried(mob(&l, fox.id)), item);
            assert!(!l.burning.contains_key(&id));
        }
    }
}

#[test]
fn fox_fire_respects_immunity_and_rescue_and_never_shortens_a_burn() {
    let (initial, mut w) = arena();
    for (victim, prior, ticks) in [(Cow, 0, 80), (Cow, 175, 175), (Blaze, 0, 0), (Fox, 0, 0)] {
        let mut l = initial.clone();
        let (fox, id) = pair(&mut l, true, Some(blade(&[(20, 1), (21, 3)])), victim);
        if victim == Fox {
            l.fox_equip(id, Stack::one(705));
            l.entities[1].health = 3;
        }
        if prior > 0 {
            l.burning.insert(id, l.time + prior);
        }
        assert!(
            l.resolve_actions(&mut w, vec![Action::Strike(id, fox)])
                .is_empty()
        );
        assert_eq!(
            l.burning.get(&id).copied(),
            (ticks > 0).then_some(l.time + ticks)
        );
        if victim == Fox {
            assert_eq!(mob(&l, id).health, 1);
            assert!(l.alchemy.fireproof(id));
            assert!(l.carried(mob(&l, id)).is_none());
        }
    }
}

#[test]
fn fox_looting_belongs_to_the_killer_not_an_earlier_or_later_bite() {
    let (initial, mut w) = arena();
    for first in [true, false] {
        for health in [2, 8, 10, 12] {
            let mut l = initial.clone();
            let (fox, id) = pair(&mut l, false, Some(blade(&[(20, 2), (21, 3)])), Chicken);
            l.entities[1].health = health;
            let other = add(&mut l, Fox, 1, 1);
            let unarmed = Mob::snapshot(mob(&l, other), &l.environment, false, l.time).unwrap();
            let order = if first {
                [fox, unarmed]
            } else {
                [unarmed, fox]
            };
            let result = l.resolve_actions(&mut w, Vec::from(order.map(|m| Action::Strike(id, m))));
            let fatal = if first {
                health <= 8
            } else {
                health > 2 && health <= 10
            };
            assert_eq!(result.get(&id).copied(), fatal.then_some(3));
            assert_eq!(mob(&l, id).health, health.saturating_sub(10));
            assert_eq!(
                l.burning.get(&id).copied(),
                (first || health > 2).then_some(l.time + 160)
            );
            assert!(!l.recent_hits.take(id, l.time));
        }
    }
}

#[test]
fn fox_burn_persists_through_reload_and_water_quenches_before_the_pulse() {
    for wet in [false, true] {
        let (mut l, mut w) = arena();
        l.time = 19;
        let (fox, id) = pair(&mut l, true, Some(blade(&[(20, 2)])), Cow);
        l.creature_strike(&w, id, fox);
        assert_eq!(mob(&l, id).health, 12);
        if wet {
            w.set(1, Y, 0, Block::Water);
        }
        l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        assert_eq!(l.burning.get(&id), Some(&179));
        ticks(&mut l, &mut w, point(-17, 0), 1);
        assert_eq!(l.burning.contains_key(&id), !wet);
        assert_eq!(mob(&l, id).health, if wet { 12 } else { 11 });
    }
}

#[test]
fn fox_knockback_moves_a_survivor_away_but_stops_at_a_wall() {
    for wall in [false, true] {
        let (mut l, mut w) = arena();
        if wall {
            w.set(2, Y, 0, Block::Stone);
            w.set(2, Y + 1, 0, Block::Stone);
        }
        let (fox, id) = pair(&mut l, false, Some(blade(&[(19, 2)])), Cow);
        let at = mob(&l, id).at;
        l.resolve_actions(&mut w, vec![Action::Strike(id, fox)]);
        assert_eq!(mob(&l, id).health, 12);
        let after = mob(&l, id).at;
        assert_eq!(at[2], after[2]);
        if wall {
            assert!(after[0] < 2.0);
        } else {
            assert!(after[0] > at[0] + 0.8);
        }
    }
}
