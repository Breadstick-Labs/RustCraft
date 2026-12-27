use super::*;

fn debt(l: &Life, kind: Creature) -> u16 {
    let e = &l.entities[0];
    let physical = l.alchemy.conditions.get(&e.id).map_or(0, |c| c.resistance);
    let magic = l.alchemy.witch_damage.get(&e.id).copied().unwrap_or(0);
    (kind.max_hp() - e.health) * 100 + 20 * u16::from(physical) + u16::from(magic)
}

fn resisted(kind: Creature, missing: u16) -> Life {
    let mut l = Life::default();
    l.rules.spawn_monsters = false;
    l.rules.spawn_animals = false;
    l.set_world_time(17_999);
    l.entity(
        [4.5, 112., 0.5],
        Body::Creature(kind),
        kind.max_hp() - missing,
    );
    l.alchemy.absorb(
        l.next_id,
        Dose {
            effect: Effect::Resistance,
            amplifier: 0,
            ticks: 200,
            splash: false,
        },
        true,
    );
    l
}

#[test]
fn a_second_arrow_cannot_recover_fifths_paid_by_healing() {
    let mut w = tipped_arena();
    let mut healing = Stack::one(532);
    healing.load_arrow(
        Formula::find(Kind::Healing, Grade::Strong)
            .unwrap()
            .stack(Delivery::Tipped),
    );
    for kind in [Creature::Pillager, Creature::Witch] {
        for (missing, unpaid) in [(3, 60), (4, 160), (2, 0), (0, 0)] {
            let mut l = resisted(kind, missing);
            let mut a = Explorer {
                owner: 71,
                ..Default::default()
            };
            let aim = Aim {
                direction: [1., -0.09, 0.],
                ..AIM
            };
            // At tick 19 or 20 the next bolt rolls seven regardless of
            // whether the target has closed to one tick of flight.
            for (bow, delay, expected) in [
                (healing, 18, unpaid),
                (Stack::charged_crossbow(), 4, unpaid + 560),
            ] {
                a.pack.items.belt[0] = Some(bow);
                l.act(&mut w, &mut a, aim, false, Some(Command::Use));
                assert_eq!(a.pack.items.belt[0].unwrap().loaded_arrow(), None);
                for _ in 0..delay {
                    l = reload(&l);
                    l.tick(&mut w, &[AIM.feet]);
                }
                l = reload(&l);
                assert_eq!(
                    debt(&l, kind),
                    expected,
                    "{kind:?} missing {missing} after {delay}"
                );
                assert_eq!(
                    l.alchemy.potion_wounded(&l.entities[0], kind.max_hp()),
                    expected > 0
                );
            }
        }
    }
}

#[test]
fn healing_pays_both_kinds_of_damage_without_rounding_at_the_cap() {
    let kind = Creature::Witch;
    // First take 0.72 magical and 0.8 physical damage, then heal four.
    for (missing, unpaid) in [(3, 52), (2, 0), (4, 152), (5, 252)] {
        let mut l = resisted(kind, missing);
        assert_eq!(l.alchemy.magical_hit(&l.entities[0], 6), Some(0));
        assert_eq!(l.alchemy.damage(&l.entities[0], 1), 0);
        assert_eq!(debt(&l, kind), missing * 100 + 152);
        l = reload(&l);
        l.alchemy.potion_heal(&mut l.entities[0], 4, kind.max_hp());
        l = reload(&l);
        assert_eq!(debt(&l, kind), unpaid, "missing {missing}");
        l.alchemy.potion_heal(&mut l.entities[0], 0, kind.max_hp());
        assert_eq!(debt(&l, kind), unpaid);
        l.alchemy.potion_heal(&mut l.entities[0], 1, kind.max_hp());
        assert_eq!(debt(&l, kind), unpaid.saturating_sub(100));
    }
}

#[test]
fn regeneration_pays_only_the_remaining_fraction_after_the_whole_point() {
    let kind = Creature::Pillager;
    let mut l = resisted(kind, 1);
    assert_eq!(l.alchemy.damage(&l.entities[0], 1), 0);
    l.alchemy.absorb(
        l.next_id,
        Dose {
            effect: Effect::Regeneration,
            amplifier: 0,
            ticks: 100,
            splash: false,
        },
        false,
    );
    advance(&mut l);
    assert_eq!(debt(&l, kind), 80);
    l = reload(&l);
    for _ in 0..49 {
        advance(&mut l);
    }
    assert_eq!(debt(&l, kind), 80);
    advance(&mut l);
    assert_eq!(debt(&l, kind), 0);
    assert!(l.alchemy.active(l.next_id, Effect::Resistance).is_some());
}
