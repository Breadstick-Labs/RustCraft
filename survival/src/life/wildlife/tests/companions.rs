use super::*;
use crate::progress::Mode;
use Creature::*;

mod birds;
mod cats;
mod foxes;
mod wolf;

fn reload(life: &Life) -> Life {
    serde_json::from_slice(&serde_json::to_vec(life).unwrap()).unwrap()
}

fn press(life: &mut Life, w: &mut World, a: &mut Explorer, cmd: Command) {
    let look = Aim {
        feet: point(0, 0),
        direction: [0., -0.5, -0.8660254],
        ..aim(0.)
    };
    life.act(w, a, look, false, Some(cmd));
}

fn outcome(life: &mut Life, id: u64, odds: u64, success: bool) {
    while mix(life.time ^ id).is_multiple_of(odds) != success {
        life.time += 1;
    }
}

fn view(life: &Life, id: u64) -> ActorView {
    let mut entity = mob(life, id).as_view();
    life.signal_view(&mut entity, mob(life, id).age, None);
    entity
}

#[test]
fn taming_uses_one_valid_offering_and_persists_without_disclosing_player_ids() {
    let (base, mut w) = arena();
    for (kind, item, odds) in [
        (Wolf, 352, 3),
        (Cat, 349, 3),
        (Cat, crate::fish::RAW_SALMON, 3),
        (Parrot, 295, 10),
        (Parrot, 361, 10),
        (Parrot, 362, 10),
        (Parrot, crate::orchard::BEETROOT_SEEDS, 10),
        (Parrot, crate::orchard::TORCHFLOWER_SEEDS, 10),
        (Parrot, crate::orchard::PITCHER_POD, 10),
    ] {
        for mode in [Mode::Creative, Mode::Survival] {
            let mut life = base.clone();
            let id = add(&mut life, kind, 0, -2);
            life.entities[0].health = 1;
            let (mut a, _) = player(9_988_776_655, 0);
            a.mode = mode;
            a.pack.items.belt[0] = Some(Stack {
                count: 2,
                ..Stack::one(item)
            });
            for success in [false, true] {
                outcome(&mut life, id, odds, success);
                press(&mut life, &mut w, &mut a, Command::Use);
                assert_eq!(
                    view(&life, id).pet_meal_age(),
                    matches!(kind, Cat | Parrot).then_some(0)
                );
                life = reload(&life);
                assert_eq!(view(&life, id).pet_meal_age(), None);
                assert_eq!(
                    life.environment.owner.contains_key(&id),
                    success,
                    "{kind:?} {item}"
                );
                let pet = view(&life, id);
                assert_eq!(pet.bonded(), success);
                use crate::progress::Goal as Award;
                assert_eq!(a.journal.has(Award::Tame), success);
                assert_eq!(
                    a.journal.count(Award::CatCatalogue),
                    u32::from(success && kind == Cat)
                );
                assert_eq!(
                    a.journal.count(Award::WolfPack),
                    u32::from(success && kind == Wolf)
                );
                assert_eq!(pet.seated(), success && kind != Parrot);
                assert_eq!(pet.health, if success && kind == Wolf { 40 } else { 1 });
                assert!(!serde_json::to_string(&pet).unwrap().contains("9988776655"));
                assert_eq!(
                    a.pack.items.belt[0].map_or(0, |s| s.count),
                    if mode == Mode::Creative {
                        2
                    } else {
                        u8::from(!success)
                    }
                );
                assert!(life.environment.love.is_empty());
            }
        }
    }
}

#[test]
fn collar_dyes_roundtrip_in_views_without_equipping_host_or_letting_guests_command() {
    let (base, mut w) = arena();
    for kind in [Wolf, Cat] {
        let mut life = base.clone();
        let (mut owner, _) = player(17, 0);
        let (mut guest, _) = player(19, 0);
        let id = add(&mut life, kind, 0, -2);
        life.entities[0].health = kind.max_hp();
        life.entities[0].form = Form::breed(kind, 3, 1);
        let kit = MobKit::default()
            .with_armor(3, ArmorMaterial::Netherite)
            .with_left_handed(true);
        life.entities[0].kit = kit;
        let damage = life.entities[0].physical_damage(12);
        life.environment.owner.insert(id, owner.owner);
        assert_eq!(view(&life, id).collar_dye(), Some(1));
        for meta in 0..16 {
            let stack = Stack::dye(meta);
            guest.pack.items.belt[0] = stack;
            let old = view(&life, id).collar_dye();
            press(&mut life, &mut w, &mut guest, Command::Use);
            assert_eq!(view(&life, id).collar_dye(), old);
            assert_eq!(guest.pack.items.belt[0], stack);
            owner.pack.items.belt[0] = stack;
            press(&mut life, &mut w, &mut owner, Command::Use);
            assert_eq!(owner.pack.items.belt[0], None);
            life = reload(&life);
            let mut projected = view(&life, id);
            projected.kit = MobKit::try_from(u32::from(projected.kit)).unwrap();
            assert_eq!(projected.collar_dye(), Some(meta));
            assert_eq!(projected.form, Form::breed(kind, 3, 1));
            assert_eq!(projected.kit, kit);
            assert!(projected.bonded());
            assert!(!projected.seated());
            assert_eq!(mob(&life, id).kit, kit);
            assert_eq!(mob(&life, id).physical_damage(12), damage);
            assert_eq!(mob(&life, id).form, Form::breed(kind, 3, 1));
        }
        owner.pack.items.belt[0] = Stack::dye(15);
        press(&mut life, &mut w, &mut owner, Command::Use);
        assert!(view(&life, id).seated());
        assert!(owner.pack.items.belt[0].is_some());
        guest.pack.items.belt[0] = None;
        press(&mut life, &mut w, &mut guest, Command::Use);
        assert!(view(&life, id).seated());
    }
}

#[test]
fn airborne_and_guest_parrot_orders_fail_and_cookies_kill_once() {
    let (base, mut w) = arena();
    for mode in [Mode::Survival, Mode::Creative] {
        let mut life = base.clone();
        let (mut owner, p) = player(3, 0);
        let (mut guest, _) = player(4, 0);
        guest.mode = mode;
        let id = add(&mut life, Parrot, 0, -2);
        life.environment.owner.insert(id, owner.owner);
        life.entities[0].at[1] += 1.;
        assert!(!life.companion_use(&mut w, p.feet, &mut owner, 0, 0));
        assert!(!view(&life, id).seated());
        life.entities[0].at[1] -= 1.;
        owner.pack.items.belt[0] = Some(Stack::one(295));
        press(&mut life, &mut w, &mut owner, Command::Use);
        assert!(view(&life, id).seated());
        assert_eq!(owner.pack.items.belt[0], Some(Stack::one(295)));
        press(&mut life, &mut w, &mut guest, Command::Use);
        assert!(view(&life, id).seated());
        guest.pack.items.belt[0] = Some(Stack {
            count: 2,
            ..Stack::one(357)
        });
        press(&mut life, &mut w, &mut guest, Command::Use);
        assert_eq!(mob(&life, id).health, 0);
        assert!(!view(&life, id).seated());
        let remaining = guest.pack.items.belt[0];
        assert_eq!(
            remaining.unwrap().count,
            if mode == Mode::Survival { 1 } else { 2 }
        );
        assert!(life.companion_use(&mut w, p.feet, &mut guest, 0, 0));
        assert_eq!(guest.pack.items.belt[0], remaining);
    }
}

#[test]
fn attack_preempts_a_wild_bone_and_invalid_food_cannot_heal() {
    let (mut life, mut w) = arena();
    let (mut a, p) = player(4, 0);
    let id = add(&mut life, Wolf, 0, -2);
    press(&mut life, &mut w, &mut a, Command::Attack);
    assert!(mob(&life, id).health < 20);
    life = reload(&life);
    outcome(&mut life, id, 3, true);
    a.pack.items.belt[0] = Some(Stack::one(352));
    press(&mut life, &mut w, &mut a, Command::Use);
    assert!(!view(&life, id).bonded());
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(352)));
    life.environment.owner.insert(id, 8);
    let health = mob(&life, id).health;
    for invalid in [
        Stack {
            count: 0,
            ..Stack::one(364)
        },
        Stack {
            meta: 998,
            ..Stack::one(364)
        },
    ] {
        a.pack.items.belt[0] = Some(invalid);
        assert!(life.companion_use(&mut w, p.feet, &mut a, 0, 0));
        assert_eq!(a.pack.items.belt[0], Some(invalid));
        assert_eq!(mob(&life, id).health, health);
    }
}

#[test]
fn visitors_can_feed_a_cat_but_only_the_owner_can_restore_its_health() {
    let (mut life, mut w) = arena();
    let (mut owner, _) = player(1, 0);
    let (mut guest, _) = player(2, 0);
    let id = add(&mut life, Cat, 0, -2);
    life.entities[0].health = 1;
    life.environment.owner.insert(id, owner.owner);
    life.environment.sitting.insert(id);
    guest.pack.items.belt[0] = Some(Stack {
        count: 2,
        ..Stack::one(349)
    });
    for _ in 0..2 {
        press(&mut life, &mut w, &mut guest, Command::Use);
    }
    assert!(life.environment.love.contains_key(&id));
    assert!(view(&life, id).cat_courting());
    assert_eq!(view(&life, id).pet_meal_age(), Some(0));
    assert!(!view(&life, id).cat_begging());
    assert!(view(&life, id).seated());
    assert_eq!(mob(&life, id).health, 1);
    assert_eq!(guest.pack.items.belt[0], Some(Stack::one(349)));
    owner.pack.items.belt[0] = Some(Stack::one(349));
    press(&mut life, &mut w, &mut owner, Command::Use);
    assert_eq!(mob(&life, id).health, 3);
    assert!(view(&life, id).seated());
}

#[test]
fn orders_interrupt_follow_through_reload_and_twelve_blocks_regroup_distinct_pets() {
    let (base, mut w) = arena();
    let (mut owner, mut p) = player(91, 0);
    for kind in [Cat, Wolf, Parrot] {
        let mut life = base.clone();
        p.feet = point(0, 0);
        let id = add(&mut life, kind, 0, -2);
        life.environment.owner.insert(id, owner.owner);
        life.tick_players(&mut w, [(&owner, &p)]);
        assert_eq!(life.brains[&id].plan.goal, Goal::Rest);
        press(&mut life, &mut w, &mut owner, Command::Use);
        assert!(view(&life, id).seated(), "{kind:?}");
        p.feet = point(18, -2);
        life = reload(&life);
        for _ in 0..12 {
            life.tick_players(&mut w, [(&owner, &p)]);
        }
        assert_eq!(mob(&life, id).at, point(0, -2));
        assert_eq!(life.brains[&id].plan.goal, Goal::Sit);
        press(&mut life, &mut w, &mut owner, Command::Use);
        assert!(!view(&life, id).seated());
        p.feet = point(11, -2);
        life.tick_players(&mut w, [(&owner, &p)]);
        assert_eq!(life.brains[&id].plan.goal, Goal::Follow);
        assert!(mob(&life, id).at[0] > 0.5 && mob(&life, id).at[0] < 1.);
        p.feet = mob(&life, id).at;
        p.feet[0] += 12.;
        life.tick_players(&mut w, [(&owner, &p)]);
        assert!(
            dist(p.feet, mob(&life, id).at) < 9.,
            "{kind:?} {:?}",
            mob(&life, id).at
        );
    }
    let mut life = base;
    p.feet = point(16, 0);
    for (z, kind) in [Cat, Parrot, Wolf].into_iter().enumerate() {
        let id = add(&mut life, kind, -16, z as i32);
        life.environment.owner.insert(id, owner.owner);
    }
    life.tick_players(&mut w, [(&owner, &p)]);
    for pet in &life.entities {
        assert!(dist(pet.at, p.feet) < 9.);
        assert!(
            life.entities
                .iter()
                .all(|other| other.id == pet.id || dist(other.at, pet.at) > 0.75)
        );
    }
}

#[test]
fn parrot_flies_over_a_step_and_returns_to_ground_but_cannot_pass_a_ceiling() {
    let (base, mut w) = arena();
    // Keep the landing site visible after the bird is old enough to board.
    let (mut owner, p) = player(3, 7);
    owner.flying = true;
    w.set(0, Y, 0, Block::Stone);
    for blocked in [false, true] {
        if blocked {
            for x in -3..=6 {
                w.set(x, Y + 1, 0, Block::Stone);
            }
        }
        let mut life = base.clone();
        let id = add(&mut life, Parrot, -3, 0);
        life.environment.owner.insert(id, owner.owner);
        let mut peak = Y as f32;
        for t in 0..150 {
            if t == 15 {
                life = reload(&life);
            }
            life.tick_players(&mut w, [(&owner, &p)]);
            let pet = mob(&life, id).collision_body().unwrap();
            assert!(terrain::fits(&mut w, pet, pet.at), "{:?}", pet.at);
            if pet.at[1] > Y as f32 + 0.001 && (pet.at[1] - pet.at[1].round()).abs() > 0.001 {
                assert!(view(&life, id).parrot_flying(), "{:?}", pet.at);
            }
            peak = peak.max(pet.at[1]);
        }
        let at = mob(&life, id).at;
        assert_eq!(at[1], Y as f32);
        assert!(!view(&life, id).parrot_flying());
        assert_eq!(at[0] < 0., blocked, "{at:?} {peak}");
        if !blocked {
            assert!(peak >= Y as f32 + 1.);
        }
    }
}

#[test]
fn trust_requires_a_close_approach_and_is_not_a_tame_order() {
    let (mut life, mut w) = arena();
    let (mut a, p) = player(14, 0);
    let id = add(&mut life, Ocelot, 0, -2);
    a.pack.items.belt[0] = Some(Stack::one(349));
    assert!(!life.companion_use(&mut w, p.feet, &mut a, 0, 0));
    life.tick_players(&mut w, [(&a, &p)]);
    assert_eq!(life.brains[&id].plan.goal, Goal::Follow);
    outcome(&mut life, id, 3, true);
    let [x, y, z] = mob(&life, id).at;
    assert!(!life.companion_use(&mut w, [x, y, z + 3.], &mut a, 0, 0));
    press(&mut life, &mut w, &mut a, Command::Use);
    assert!(a.pack.items.belt[0].is_none());
    life = reload(&life);
    assert!(view(&life, id).bonded());
    assert!(life.environment.owner.is_empty());
    press(&mut life, &mut w, &mut a, Command::Use);
    assert!(!view(&life, id).seated());
    life.tick_players(&mut w, [(&a, &p)]);
    assert_ne!(life.brains[&id].plan.goal, Goal::Flee);
    life.families.trust.clear();
    life.brains.clear();
    life.tick_players(&mut w, [(&a, &p)]);
    assert_eq!(life.brains[&id].plan.goal, Goal::Flee);
}

#[test]
fn fox_kits_recognize_both_feeders_and_cats_inherit_the_standing_parents_owner() {
    let (base, mut w) = arena();
    for kind in [Fox, Cat] {
        let mut life = base.clone();
        let (a, p) = player(14, 1);
        let (b, q) = player(15, -1);
        for (x, owner) in [(1, a.owner), (-1, b.owner)] {
            let id = add(&mut life, kind, x, -2);
            if kind == Cat {
                life.environment.owner.insert(id, owner);
                if x > 0 {
                    life.environment.sitting.insert(id);
                } else {
                    life.families.collars.insert(id, 4);
                }
            }
            life.environment.love.insert(id, 600);
            life.families.fed(id, owner);
        }
        for _ in 0..50 {
            life.tick_players(&mut w, [(&a, &p), (&b, &q)]);
        }
        life = reload(&life);
        assert_eq!(life.entities.len(), 3, "{kind:?}");
        let child = life.entities[2].id;
        assert!(view(&life, child).bonded());
        if kind == Cat {
            // The red and blue collars mix independently of which parent stood.
            assert_eq!(view(&life, child).collar_dye(), Some(5));
            assert_eq!(life.environment.owner[&child], b.owner);
            assert!(!view(&life, child).seated());
        } else {
            assert_eq!(life.families.trust[&child], [a.owner, b.owner]);
            assert!(!life.environment.owner.contains_key(&child));
            life.tick_players(&mut w, [(&a, &p), (&b, &q)]);
            assert_ne!(life.brains[&child].plan.goal, Goal::Flee);
            let (other, r) = player(17, 0);
            life.brains.clear();
            life.tick_players(&mut w, [(&other, &r)]);
            assert_eq!(life.brains[&child].plan.goal, Goal::Flee);
        }
    }
}

#[test]
fn losing_the_owner_on_the_bite_tick_cancels_the_attack_even_after_reload() {
    let (base, mut w) = arena();
    let (owner, p) = player(71, 0);
    let (peer, q) = player(72, -5);
    let mut fallen = owner.clone();
    fallen.vitals.health = 0;
    for i in 0..6 {
        let mut life = base.clone();
        life.next_id += i;
        let id = add(&mut life, Wolf, 0, -2);
        life.environment.owner.insert(id, owner.owner);
        let enemy = add(&mut life, Zombie, 1, -2);
        life.tick_players(&mut w, [(&owner, &p), (&peer, &q)]);
        assert_ne!(life.brains[&id].plan.goal, Goal::Pursue);
        assert_eq!(mob(&life, enemy).health, 20);
        life.protect_owner(owner.owner, enemy, p.feet);
        life.brains.get_mut(&id).unwrap().next_attack = life.time + 2 + i;
        let due = life.brains[&id].next_attack;
        for _ in 2..due {
            life.tick_players(&mut w, [(&owner, &p), (&peer, &q)]);
        }
        for mut waiting in [life.clone(), reload(&life)] {
            let mut dead = waiting.clone();
            dead.tick_players(&mut w, [(&fallen, &p), (&peer, &q)]);
            waiting.tick_players(&mut w, [(&peer, &q)]);
            for paused in [&waiting, &dead] {
                assert_eq!(paused.brains[&id].plan.goal, Goal::Sit);
                assert_eq!(mob(paused, enemy).health, 20);
                assert!(!paused.environment.sitting.contains(&id));
            }
            waiting.tick_players(&mut w, [(&peer, &q), (&owner, &p)]);
            assert_eq!(waiting.brains[&id].plan.goal, Goal::Pursue);
            assert!(mob(&waiting, enemy).health < 20);
        }
        life.tick_players(&mut w, [(&owner, &p), (&peer, &q)]);
        assert!(mob(&life, enemy).health < 20);
    }
}

#[test]
fn pets_stop_following_as_soon_as_the_owner_leaves_and_resume_on_return() {
    let (base, mut w) = arena();
    let (owner, p) = player(71, 11);
    let (peer, q) = player(72, -5);
    for kind in [Wolf, Cat, Parrot] {
        let mut life = base.clone();
        let id = add(&mut life, kind, 0, 0);
        life.environment.owner.insert(id, owner.owner);
        life.tick_players(&mut w, [(&owner, &p), (&peer, &q)]);
        let x = mob(&life, id).at[0];
        life.tick_players(&mut w, [(&peer, &q)]);
        assert_eq!(life.brains[&id].plan.goal, Goal::Sit);
        assert_eq!(mob(&life, id).at[0], x);
        life.tick_players(&mut w, [(&owner, &p)]);
        assert_eq!(life.brains[&id].plan.goal, Goal::Follow);
        assert!(mob(&life, id).at[0] > x);
    }
}

#[test]
fn coat_collections_ignore_repeats_and_other_players_between_tames() {
    use crate::progress::Goal as Award;
    for (kind, item, goal) in [
        (Wolf, 352, Award::WolfPack),
        (Cat, 349, Award::CatCatalogue),
    ] {
        let (mut a, _) = player(7, 0);
        let (mut b, _) = player(8, 0);
        assert_eq!(usize::from(goal.required()), kind.coats().len());
        for coat in 0..goal.required() {
            for actor in [&mut b, &mut a] {
                let (mut l, mut w) = arena();
                let id = add(&mut l, kind, 0, -2);
                l.entities[0].paint(if actor.owner == 8 { 0 } else { coat });
                actor.pack.items.belt[0] = Some(Stack::one(item));
                outcome(&mut l, id, 3, true);
                press(&mut l, &mut w, actor, Command::Use);
            }
            a = serde_json::from_slice(&serde_json::to_vec(&a).unwrap()).unwrap();
            assert_eq!(b.journal.count(goal), 1);
            assert_eq!(a.journal.count(goal), u32::from(coat) + 1);
            assert_eq!(a.journal.has(goal), coat + 1 == goal.required());
        }
        let mut expected = Explorer::default();
        expected.gear.gain(50);
        assert_eq!(
            (a.gear.levels, a.gear.progress),
            (expected.gear.levels, expected.gear.progress)
        );
    }
}
