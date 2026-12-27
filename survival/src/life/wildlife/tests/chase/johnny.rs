use super::*;
use crate::progress::Mode;
use brain::Focus;

fn renamed(l: &mut Life, w: &World, name: &str) -> u64 {
    let id = add(l, Vindicator, 0, 0);
    let (mut a, _) = player(31, -1);
    for label in [name, "Renamed"] {
        a.pack.items.belt[0] = Some(
            l.library
                .engrave(w, Stack::one(421), TagName::new(label).unwrap())
                .unwrap(),
        );
        assert!(l.use_tag(&mut a, 0, 0));
        assert!(a.pack.items.belt[0].is_none());
        reload(l);
        assert_eq!(l.name_for(id), Some(label));
    }
    id
}

fn observe(l: &mut Life, w: &mut World) {
    let (mut a, p) = player(31, -3);
    a.mode = Mode::Creative;
    l.tick_players(w, [(&a, &p)]);
}

#[test]
fn johnny_spares_village_children_but_not_other_young_targets() {
    let (base, mut w) = arena();
    for (kind, young, ordinary, johnny) in [
        (Villager, true, false, false),
        (Villager, false, true, true),
        (WanderingTrader, false, true, true),
        (IronGolem, false, true, true),
        (SnowGolem, false, false, true),
        (Cow, true, false, true),
        (Zombie, true, false, true),
        (Creeper, false, false, true),
        (Witch, false, false, true),
        (Vex, false, false, true),
        (HappyGhast, false, false, true),
        (Ghast, false, false, false),
    ] {
        for name in ["johnny", "Johnny ", "Johnny"] {
            let mut l = base.clone();
            let id = renamed(&mut l, &w, name);
            let target = add(&mut l, kind, 1, 0);
            if young {
                l.entities.last_mut().unwrap().body = Body::Young(kind);
            }
            let hp = mob(&l, target).health;
            observe(&mut l, &mut w);
            let attacks = if name == "Johnny" { johnny } else { ordinary };
            assert_eq!(
                mob(&l, target).health < hp,
                attacks,
                "{name} {kind:?} young={young}"
            );
            assert_eq!(
                l.brains[&id].plan.focus,
                attacks.then_some(Focus::Creature(target))
            );
        }
    }
}

#[test]
fn johnny_skips_a_nearer_axolotl_playing_dead() {
    for hiding in [false, true] {
        let (mut l, mut w) = arena();
        let id = renamed(&mut l, &w, "Johnny");
        let target = add(&mut l, Axolotl, 1, 0);
        let other = add(&mut l, Cow, 4, 0);
        w.set(1, Y, 0, Block::Water);
        let hp = mob(&l, target).health;
        if hiding {
            let amphibian = mob(&l, target).clone();
            assert!((0..64).any(|t| Brain::axolotl_impact(&mut l.brains, &w, &amphibian, t, 3)));
            reload(&mut l);
        }
        observe(&mut l, &mut w);
        assert_eq!(mob(&l, target).health < hp, !hiding);
        assert_eq!(
            l.brains[&id].plan.focus,
            Some(Focus::Creature(if hiding { other } else { target }))
        );
    }
}

#[test]
fn a_stale_pursuit_or_alert_does_not_make_a_protected_target_eligible() {
    let (base, mut w) = arena();
    for kind in [Villager, Pillager, Evoker, Illusioner, Vindicator, Ghast] {
        for alert in [true, false] {
            let mut l = base.clone();
            let id = renamed(&mut l, &w, "Johnny");
            let old = add(&mut l, Cow, 4, 0);
            observe(&mut l, &mut w);
            assert_eq!(l.brains[&id].plan.focus, Some(Focus::Creature(old)));
            // Model a pre-fix save whose remembered target now fails eligibility.
            let e = l.entities.iter_mut().find(|e| e.id == old).unwrap();
            e.body = if kind == Villager {
                Body::Young(kind)
            } else {
                Body::Creature(kind)
            };
            e.at = point(1, 0);
            let hp = e.health;
            if alert {
                l.brains.get_mut(&id).unwrap().defend = Some((old, l.time + 15));
            }
            let next = add(&mut l, Cow, -1, 0);
            reload(&mut l);
            observe(&mut l, &mut w);
            assert_eq!(mob(&l, old).health, hp, "{kind:?} alert={alert}");
            assert!(mob(&l, next).health < 20);
            assert_eq!(l.brains[&id].plan.focus, Some(Focus::Creature(next)));
        }
    }
}

#[test]
fn both_observers_see_the_rename_and_strike_but_only_the_shield_owner_is_disabled() {
    for name in ["Johnny", "johnny"] {
        let (mut l, mut w) = arena();
        l.rules.difficulty = Difficulty::Normal;
        let id = renamed(&mut l, &w, name);
        let (mut a, p) = player(31, 1);
        let (b, q) = player(32, 4);
        a.pack.items.belt[0] = Some(Stack::one(combat::SHIELD));
        l.act(
            &mut w,
            &mut a,
            Aim {
                feet: p.feet,
                direction: [-1., 0., 0.],
                ..aim(0.)
            },
            false,
            Some(Command::Use),
        );
        l.time += 6;
        l.tick_players(&mut w, [(&b, &q), (&a, &p)]);
        l.tick_actor(&mut w, &mut a, p.feet, false);
        assert_eq!(a.vitals.health, 20);
        assert_eq!(a.pack.items.belt[0].unwrap().meta, 14);
        for (owner, eyes) in [(31, p.feet), (32, q.feet)] {
            let entities = l.visible(eyes);
            assert_eq!(
                entities.iter().find(|e| e.id == id).unwrap().mob_signal(),
                MobSignal::Strike(0)
            );
            assert_eq!(
                l.village_view(eyes, owner, &entities).name_for(id),
                Some("Renamed")
            );
        }
        reload(&mut l);
        assert!(l.afflictions.disabled(31, l.time + 99));
        assert!(!l.afflictions.disabled(31, l.time + 100));
        assert!(!l.afflictions.disabled(32, l.time));
    }
}
