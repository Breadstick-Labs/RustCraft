use super::*;
use Profession::{Cleric, Farmer, Nitwit, Unemployed};

const AT: Point = [8.5, 116., 6.5];
const OBSERVER: Point = [8.5, 116., 11.5];

fn patient(roll: u64) -> (Life, World, u64) {
    let mut l = Life::default();
    let mut w = World::new(39);
    l.rules.spawn_animals = false;
    l.rules.spawn_monsters = false;
    l.rules.advance_time = false;
    l.rules.difficulty = Difficulty::Hard;
    l.set_world_time(3000);
    for x in 4..=12 {
        for z in 2..=12 {
            w.set(x, 115, z, Block::Stone);
            w.set(x, 119, z, Block::Stone);
        }
    }
    l.infected_arrival(&w, infected(AT, roll), roll);
    let id = l.entities[0].id;
    (l, w, id)
}

fn finish(l: &mut Life, w: &mut World, id: u64) {
    l.recovery.patients.get_mut(&id).unwrap().cure = Some(Cure { owner: 11, left: 1 });
    *l = serde_json::from_slice(&serde_json::to_vec(&*l).unwrap()).unwrap();
    l.tick(w, &[OBSERVER]);
    assert_eq!(l.world_time(), 3000);
    assert_eq!(l.entities[0].age, 0);
    assert!(l.recovery.grateful(id, 11));
    *l = serde_json::from_slice(&serde_json::to_vec(&*l).unwrap()).unwrap();
}

fn job(l: &Life) -> Profession {
    l.entities[0].villager().unwrap().profession
}

#[test]
fn a_zombie_villager_egg_inherits_the_outfit_and_rolls_its_own_cure_outcome() {
    // The cleric parent gets a nitwit child and the nitwit parent gets
    // an unemployed one. Neither profession shows while the child is young.
    for (roll, time, adult) in [(9, 2, Nitwit), (25, 3, Unemployed)] {
        let (mut l, mut w, _) = patient(roll);
        let mut parent = l.entities[0].zombie_villager().unwrap();
        parent.origin = Origin::Swamp;
        l.entities[0].form = Form::Infected(parent);
        l.rules.spawn_monsters = true;
        l.time = time;
        l.set_world_time(3000);
        let mut actor = Explorer::default();
        actor.pack.items.belt[0] = Some(Stack {
            meta: u64::from(crate::eggs::ZOMBIE_VILLAGER.meta),
            ..Stack::one(383)
        });
        assert!(l.egg_on_mob(&mut w, &mut actor, 0, 0));
        assert_eq!(actor.pack.items.belt[0], None);
        assert_eq!(l.entities[0].zombie_villager(), Some(parent));
        let child = &l.entities[1];
        assert!(matches!(child.body, Body::Young(Creature::Zombie)));
        assert_eq!(
            child.zombie_villager(),
            Some(Outfit::newcomer(parent.origin))
        );
        let id = child.id;
        assert_eq!(l.recovery.patients[&id].gear.ids(), [0; 5]);
        assert!(l.valid_patients());

        // Isolate the child for the cure and reload on both sides of it.
        l.entities.swap_remove(0);
        l.prune_recovery(None);
        l.rules.spawn_monsters = false;
        finish(&mut l, &mut w, id);
        assert_eq!(job(&l), Unemployed);
        l.entities[0].age = Creature::Villager.growth_ticks() - 1;
        l.tick(&mut w, &[OBSERVER]);
        assert!(matches!(
            l.entities[0].body,
            Body::Creature(Creature::Villager)
        ));
        assert_eq!(job(&l), adult);
    }
}

#[test]
fn first_active_turn_releases_the_temporary_job_before_claiming_a_post() {
    for (roll, original, after, employed) in [
        (9, Cleric, Unemployed, Farmer),
        (25, Nitwit, Nitwit, Nitwit),
    ] {
        let (mut l, mut w, id) = patient(roll);
        let outfit = l.entities[0].zombie_villager().unwrap();
        assert_eq!(outfit.profession, original);
        w.set(9, 116, 6, Block::Composter);
        finish(&mut l, &mut w, id);
        assert_eq!(l.entities[0].villager(), Some(outfit));
        for _ in 0..21 {
            l.tick(&mut w, &[[220., 116., 6.5]]);
        }
        assert_eq!(job(&l), original);
        l.tick(&mut w, &[OBSERVER]);
        assert_eq!(job(&l), after);
        for _ in 0..20 {
            l.tick(&mut w, &[OBSERVER]);
        }
        assert_eq!(job(&l), employed);
        assert_eq!(l.careers.contains_key(&id), employed == Farmer);
        assert_eq!(l.entities[0].villager().unwrap().origin, outfit.origin);
    }
}

#[test]
fn cured_children_only_reveal_a_nitwit_at_maturity_even_after_another_bite() {
    // These natural rolls give a young nitwit and a young cleric.
    for (roll, adult) in [(127, Nitwit), (175, Farmer)] {
        let (mut l, mut w, id) = patient(roll);
        // Align the second birthday with a workstation scan so the
        // children cannot walk away before either can apply.
        l.time = 20 + id - 5;
        l.set_world_time(3000);
        let look = l.entities[0].zombie_villager().unwrap();
        assert_eq!(look.profession, Unemployed);
        w.set(9, 116, 6, Block::Composter);
        for round in 0..2 {
            if round == 1 {
                l.entities[0].health = 1;
                l.creature_strike(&w, id, Mob::unowned(Creature::Zombie, OBSERVER, false));
                assert_eq!(l.entities[0].zombie_villager(), Some(look));
            }
            l.entities[0].age = 24_000;
            finish(&mut l, &mut w, id);
            assert_eq!(l.entities[0].villager(), Some(look));
            l.entities[0].age = 23_998;
            l.tick(&mut w, &[OBSERVER]);
            assert!(matches!(
                l.entities[0].body,
                Body::Young(Creature::Villager)
            ));
            assert_eq!(job(&l), Unemployed);
            assert!(!l.careers.contains_key(&id));
        }
        l.tick(&mut w, &[OBSERVER]);
        assert!(matches!(
            l.entities[0].body,
            Body::Creature(Creature::Villager)
        ));
        assert_eq!(l.time % 20, id % 20);
        assert_eq!(job(&l), adult);
        assert_eq!(l.careers.contains_key(&id), adult == Farmer);
    }
}

#[test]
fn workstation_scans_at_the_second_and_third_turns_straddle_the_recovery_window() {
    for (turn, expected) in [(2, Unemployed), (3, Farmer)] {
        let (mut l, mut w, id) = patient(9);
        w.set(9, 116, 6, Block::Composter);
        l.time = 20 + id - turn - 1;
        l.set_world_time(3000);
        finish(&mut l, &mut w, id);
        for _ in 0..turn {
            l.tick(&mut w, &[OBSERVER]);
        }
        assert_eq!(l.time % 20, id % 20);
        assert_eq!(job(&l), expected);
    }
}
