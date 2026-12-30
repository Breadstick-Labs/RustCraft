use super::*;
use crate::life::wildlife::Goal;
use Creature::{Donkey, Llama, Mule, SkeletonHorse, TraderLlama, ZombieHorse};

const EXTRA: [Creature; 6] = [Donkey, Mule, SkeletonHorse, ZombieHorse, Llama, TraderLlama];

#[test]
fn sunlight_checks_zombie_horse_body_armor_and_ignores_the_saddle() {
    let mut w = World::new(13);
    let mut l = Life::default();
    l.set_world_time(6000);
    let at = [0.5, 116., 0.5];
    w.set(0, 115, 0, Block::Stone);
    let id = adult(&mut l, ZombieHorse, at, true);
    let h = l.horses.get_mut(&id).unwrap();
    h.tack.armor = Some(Stack::one(417));
    h.tack.saddle = Some(Stack::one(329));
    for shielded in [true, false] {
        for _ in 0..200 {
            l.time += 1;
            l.prepare_mobs(&mut w, &[crate::life::wildlife::Observer::at(at)], false);
        }
        assert_eq!(l.burning.contains_key(&id), !shielded);
        if shielded {
            assert_eq!(
                l.horses.get_mut(&id).unwrap().tack.armor.take(),
                Some(Stack::one(417))
            );
        }
    }
}

fn adult(l: &mut Life, kind: Creature, p: Point, tame: bool) -> u64 {
    l.entity(p, Body::Creature(kind), kind.max_hp());
    let id = l.next_id;
    if tame {
        let h = l.horses.entry(id).or_insert_with(|| Horse::stock(kind, id));
        h.tamer = Some(801);
    }
    id
}

#[test]
fn diet_and_temper_are_species_specific_and_zombie_horses_do_not_grow_from_food() {
    for (kind, item, heal, growth, temper) in [
        (Donkey, 701, 10, 4800, 10),
        (Mule, 584, 4, 1200, 5),
        (Llama, 296, 2, 200, 3),
        (TraderLlama, 4099, 10, 1800, 6),
        (ZombieHorse, 40, 3, 0, 3),
    ] {
        let mut h = Horse::stock(kind, 1);
        let (mut health, mut age) = (1, 0);
        assert!(kind.accepts_food(item));
        assert_eq!(
            h.feed(kind, item, &mut health, &mut age, true, true),
            Feed::Ate
        );
        assert_eq!((health, age, h.temper), (1 + heal, growth, temper));
        assert_eq!(
            h.feed(kind, 319, &mut health, &mut age, true, true),
            Feed::Refused
        );
    }
    assert!(!SkeletonHorse.accepts_food(296));
    assert!(!ZombieHorse.accepts_food(296));
    assert!(!Llama.accepts_food(322));
    assert!(!Donkey.accepts_food(40));
}

#[test]
fn red_mushrooms_lure_zombie_horses_within_ten_blocks() {
    let red = Block::RedMushroom.launch_id();
    let brown = Block::BrownMushroom.launch_id();
    for (kind, item, range, injured, tame, follows) in [
        (ZombieHorse, red, 9.9, false, false, true),
        (ZombieHorse, red, 9.9, true, true, true),
        (ZombieHorse, red, 10.1, true, true, false),
        (ZombieHorse, brown, 9.9, true, false, false),
        (ZombieHorse, 701, 9.9, true, false, false),
        (SkeletonHorse, red, 9.9, true, true, false),
        (Donkey, red, 9.9, false, true, false),
        (Donkey, 701, 9.9, false, true, true),
    ] {
        let (mut l, mut w, mut a) = yard();
        l.set_world_time(18_000);
        let id = adult(&mut l, kind, PLACE, tame);
        l.entities.last_mut().unwrap().health -= if injured { 6 } else { 0 };
        a.pack.items.belt[0] = Some(Stack::one(item));
        let mut p = Player::new(25);
        p.relocate([PLACE[0], PLACE[1], PLACE[2] + range]);
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(
            l.brains[&id].plan.goal == Goal::Follow,
            follows,
            "{kind:?}, item {item}, distance {range}, injured {injured}, tamed {tame}"
        );
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(item)));
        if follows {
            assert_eq!(l.brains[&id].plan.destination, p.feet);
            for _ in 0..8 {
                l.tick_players(&mut w, [(&a, &p)]);
            }
            assert!(entity(&l, id).at[2] > PLACE[2] + 0.25);
            a.pack.items.belt[0] = None;
            for _ in 0..8 {
                l.tick_players(&mut w, [(&a, &p)]);
            }
            assert_ne!(l.brains[&id].plan.goal, Goal::Follow);
        }
        assert!(l.environment.love.is_empty());
    }
}

#[test]
fn zombie_horse_lure_includes_the_boundary_and_keeps_terrain_collision() {
    for (kind, item, obstacle, range, follows) in [
        (ZombieHorse, 40, false, 10., true),
        (ZombieHorse, 40, true, 9.9, true),
        (ZombieHorse, 40, true, 10., true),
        (ZombieHorse, 40, true, 10.1, false),
        (ZombieHorse, 39, true, 9.9, false),
        (Donkey, 701, true, 9.9, false),
        (Donkey, 701, false, 10., false),
    ] {
        let (mut l, mut w, mut a) = yard();
        l.set_world_time(18_000);
        let id = adult(&mut l, kind, PLACE, false);
        if obstacle {
            for y in 109..=112 {
                w.set(0, y, 4, Block::Stone);
            }
        }
        let mut p = Player::new(25);
        p.relocate([PLACE[0], PLACE[1], PLACE[2] + range]);
        a.pack.items.belt[0] = Some(Stack::one(item));
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(
            l.brains[&id].plan.goal == Goal::Follow,
            follows,
            "{kind:?} item {item} obstacle {obstacle} range {range}"
        );
        if follows && obstacle {
            assert_eq!(l.brains[&id].plan.destination, p.feet);
            for _ in 0..120 {
                l.tick_players(&mut w, [(&a, &p)]);
                let e = entity(&l, id);
                let body = e.collision_body().unwrap();
                assert!(crate::life::wildlife::terrain::fits(&mut w, body, e.at));
            }
            assert!(entity(&l, id).at[2] > PLACE[2] + 0.25);
            for y in 109..=112 {
                w.set(0, y, 4, Block::Air);
            }
            for _ in 0..120 {
                l.tick_players(&mut w, [(&a, &p)]);
            }
            assert!(entity(&l, id).at[2] > 5.5);
        }
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(item)));
        assert!(l.environment.love.is_empty());
    }
}

#[test]
fn zombie_horse_lure_picks_active_eligible_holders_by_distance_then_owner() {
    let (empty, mut w, mut first) = yard();
    first.owner = 7;
    first.pack.items.belt[0] = Some(Stack::one(Block::RedMushroom.launch_id()));
    let mut second = first.clone();
    second.owner = 8;
    let mut inactive = first.clone();
    inactive.owner = 3;
    inactive.vitals.health = 0;
    let mut decoy = first.clone();
    decoy.owner = 4;
    decoy.pack.items.belt[0] = Some(Stack::one(Block::BrownMushroom.launch_id()));
    let observer_at = |x, z| {
        let mut p = Player::new(25);
        p.relocate([x, PLACE[1], z]);
        p
    };
    let left = observer_at(PLACE[0] - 6., PLACE[2]);
    let near = observer_at(PLACE[0], PLACE[2] + 2.);
    for (distance, expected) in [(5., 8), (6., 7)] {
        let right = observer_at(PLACE[0] + distance, PLACE[2]);
        let observers = [
            (&first, &left),
            (&second, &right),
            (&inactive, &near),
            (&decoy, &near),
        ];
        for reverse in [false, true] {
            let mut l = empty.clone();
            let id = adult(&mut l, ZombieHorse, PLACE, false);
            let mut observers = observers;
            if reverse {
                observers.reverse();
            }
            l.tick_players(&mut w, observers);
            assert_eq!(l.brains[&id].plan.goal, Goal::Follow);
            assert_eq!(
                l.brains[&id].plan.destination,
                if expected == first.owner {
                    left.feet
                } else {
                    right.feet
                }
            );
        }
    }
}

#[test]
fn feeding_red_mushrooms_heals_zombie_horses_without_courtship() {
    let (mut l, mut w, mut a) = yard();
    let id = adult(&mut l, ZombieHorse, PLACE, true);
    let max = ZombieHorse.max_hp();
    l.entities.last_mut().unwrap().health = max - 4;
    let mushroom = Stack::one(Block::RedMushroom.launch_id());
    a.pack.items.belt[0] = Some(Stack {
        count: 3,
        ..mushroom
    });
    let age = entity(&l, id).age;
    for (hp, count) in [(max - 1, 2), (max, 1), (max, 1)] {
        l.act(&mut w, &mut a, aim(FEET, PLACE), false, Some(Command::Use));
        assert_eq!(entity(&l, id).health, hp);
        assert_eq!(entity(&l, id).age, age);
        assert_eq!(a.pack.items.belt[0], Some(Stack { count, ..mushroom }));
        assert!(l.environment.love.is_empty());
        assert!(a.mount.is_none());
        (l, a) = checkpoint(&l, &a);
    }
}

#[test]
fn a_guest_can_raise_temper_and_ride_through_reload_but_cannot_steal_a_seat() {
    for (kind, meal, count, limit) in [
        (Donkey, 701, 10, 100),
        (Mule, 322, 10, 100),
        (Llama, 4099, 5, 30),
        (TraderLlama, 296, 10, 30),
        (ZombieHorse, 40, 34, 100),
    ] {
        let (mut l, mut w, mut a) = yard();
        let id = adult(&mut l, kind, PLACE, false);
        assert!(l.valid_horses() && l.horses.is_empty());
        let visible = l.visible(FEET);
        assert!(l.horse_view(FEET, &visible, &a, []).valid(&visible, &a, 0));
        a.owner = 7;
        for _ in 0..count {
            a.pack.items.belt[0] = Some(Stack::one(meal));
            l.act(&mut w, &mut a, aim(FEET, PLACE), false, Some(Command::Use));
            assert!(a.pack.items.belt[0].is_none(), "{kind:?}");
        }
        assert_eq!(l.horses[&id].temper, limit);
        a.pack.items.belt[0] = Some(Stack::one(meal));
        l.act(&mut w, &mut a, aim(FEET, PLACE), false, Some(Command::Use));
        assert_eq!(a.pack.items.belt[0].take(), Some(Stack::one(meal)));
        let mut feet = l
            .act(&mut w, &mut a, aim(FEET, PLACE), false, Some(Command::Use))
            .teleport
            .expect("mount");
        (l, a) = checkpoint(&l, &a);
        assert!(l.valid_horses());
        let stranger = Explorer {
            owner: 8,
            mount: Some(Ride::Horse(id)),
            ..Explorer::default()
        };
        assert!(l.follow_horse(id, stranger.owner).is_none());
        let visible = l.visible(FEET);
        let view = l.horse_view(FEET, &visible, &a, []);
        assert!(view.valid(&visible, &a, 0));
        let bad = l.horse_view(FEET, &visible, &stranger, []);
        assert!(!bad.valid(&visible, &stranger, 0));
        for _ in 0..2000 {
            l.tick(&mut w, &[feet]);
            feet = l
                .act(&mut w, &mut a, aim(feet, PLACE), false, None)
                .teleport
                .expect("live rider");
            if l.horses[&id].tamer.is_some() {
                break;
            }
        }
        assert_eq!(l.horses[&id].tamer, Some(a.owner), "{kind:?}");
        assert!(matches!(entity(&l,id).body,Body::Creature(k) if k==kind));
    }
}

#[test]
fn hybrid_and_llama_pairs_produce_an_untamed_foal_and_mules_remain_sterile() {
    for (first, second, baby) in [
        (Creature::Horse, Donkey, Some(Mule)),
        (Donkey, Creature::Horse, Some(Mule)),
        (Donkey, Donkey, Some(Donkey)),
        (TraderLlama, Llama, Some(Llama)),
        (Llama, TraderLlama, Some(Llama)),
        (Llama, Llama, Some(Llama)),
        (TraderLlama, TraderLlama, Some(TraderLlama)),
        (Mule, Mule, None),
        (Mule, Donkey, None),
        (Llama, Donkey, None),
    ] {
        let (mut l, mut w, mut a) = yard();
        for (kind, x, coat) in [(first, -0.25, 1), (second, 1.25, 3)] {
            let p = [x, 109., -0.5];
            let id = adult(&mut l, kind, p, true);
            if matches!(kind, Llama | TraderLlama) {
                l.entities.last_mut().unwrap().paint(coat);
                let parent = l.horses.get_mut(&id).unwrap();
                parent.tack.armor = Some(cloth(u64::from(coat)));
                parent.strength = Some(coat + 1);
                parent.cargo = vec![Some(Stack::one(264)); usize::from(coat + 1) * 3];
            }
            a.pack.items.belt[0] = Some(Stack::one(if matches!(kind, Llama | TraderLlama) {
                4099
            } else {
                701
            }));
            l.act(
                &mut w,
                &mut a,
                aim([x, 109., 2.5], p),
                false,
                Some(Command::Use),
            );
            assert!(l.environment.love.contains_key(&id), "{kind:?}");
        }
        for _ in 0..25 {
            l.tick(&mut w, &[FEET]);
        }
        (l, a) = checkpoint(&l, &a);
        l.entities.reverse();
        for _ in 0..30 {
            l.tick(&mut w, &[FEET]);
        }
        (l, a) = checkpoint(&l, &a);
        let child = l.entities.iter().find_map(|e| match e.body {
            Body::Young(k) => Some((k, e)),
            _ => None,
        });
        assert_eq!(child.map(|(kind, _)| kind), baby, "{first:?}/{second:?}");
        assert_eq!(
            l.environment.cooldown.len(),
            if baby.is_some() { 2 } else { 0 }
        );
        assert!(l.valid_horses());
        let visible = l.visible(FEET);
        let view = l.horse_view(FEET, &visible, &a, []);
        assert!(view.valid(&visible, &a, 0));
        if let Some((kind @ (Mule | Donkey | Llama | TraderLlama), foal)) = child {
            let record = &l.horses[&foal.id];
            let projected = view.animal(foal.id).unwrap();
            assert!(record.traits.valid());
            assert_ne!(record.traits, Horse::stock(kind, foal.id).traits);
            let born = l.environment.cooldown[&1] - 6_000;
            assert!([(1_u64, 2_u64), (2, 1)].into_iter().any(|(id, mate)| {
                let roll = mix(w.seed() ^ id.rotate_left(31) ^ mate.rotate_left(17) ^ born);
                record.traits == l.horses[&id].traits.foal(l.horses[&mate].traits, roll)
                    && record.strength == kind.llama().then(|| calf_strength(2, 4, roll))
            }));
            assert_eq!(record.traits.health, foal.health);
            assert!(record.cargo.is_empty());
            assert_eq!(projected.cargo_slots, 0);
            assert_eq!(projected.max_health, foal.health);
            assert!(!projected.tame);
            assert_eq!(projected.tack, Tack::default());
            assert!(!l.environment.owner.contains_key(&foal.id));
        }
        if let Some((Llama | TraderLlama, calf)) = child {
            assert!(matches!(calf.form.coat(), 1 | 3));
            let projected = view.animal(calf.id).unwrap();
            assert_eq!(projected.tack, Tack::default());
            assert!(!projected.tame);
        }
    }
}

#[test]
fn wild_pack_animals_roll_health_but_keep_their_stock_speed_and_jump() {
    let w = World::new(25);
    for kind in [Donkey, Mule, Llama, TraderLlama] {
        let mut seen = [false; 16];
        for roll in 0..512 {
            let mut l = Life::default();
            if matches!(kind, Donkey | Llama) {
                l.admit_natural(&w, PLACE, kind, roll);
            } else {
                l.spawn_regional(PLACE, kind, roll, w.habitat(0, 109, -1));
            }
            let e = &l.entities[0];
            let health = Traits::wild(roll).health;
            assert_eq!(e.health, health, "{kind:?} draw {roll}");
            let h = &l.horses[&e.id];
            assert_eq!(h.traits.health, health);
            assert_eq!((h.traits.speed, h.traits.jump), (0.175, 0.5));
            assert!(h.tamer.is_none() && h.cargo.is_empty());
            seen[usize::from(health - 15)] = true;
        }
        assert!(seen.iter().all(|b| *b));
    }
}

#[test]
fn fresh_pack_maxima_survive_care_and_reload_while_legacy_animals_keep_their_cap() {
    for kind in [Donkey, Mule, Llama, TraderLlama] {
        let (mut l, mut w, mut a) = yard();
        let draw = (0..1000).find(|&r| Traits::wild(r).health == 15).unwrap();
        l.spawn_regional(PLACE, kind, draw, w.habitat(0, 109, -1));
        let id = l.next_id;
        l.entities[0].health = 14;
        (l, a) = checkpoint(&l, &a);
        a.pack.items.belt[0] = Some(Stack::one(296));
        l.act(&mut w, &mut a, aim(FEET, PLACE), false, Some(Command::Use));
        assert!(a.pack.items.belt[0].is_none());
        assert_eq!(l.entities[0].health, 15);
        let legacy = adult(&mut l, kind, [4., PLACE[1], 0.], false);
        (l, a) = checkpoint(&l, &a);
        assert!(l.valid_horses());
        let visible = l.visible(FEET);
        let view = l.horse_view(FEET, &visible, &a, []);
        assert!(view.valid(&visible, &a, 0));
        assert_eq!(view.animal(id).unwrap().max_health, 15);
        assert_eq!(view.animal(legacy).unwrap().max_health, 30);
        assert!(!l.horses.contains_key(&legacy));
    }
}

#[test]
fn inherited_pack_traits_bound_healing_save_and_snapshot_without_changing_stock_mounts() {
    use crate::life::splash::vitality_cap;

    for kind in [Donkey, Mule, Llama, TraderLlama, SkeletonHorse] {
        let (mut l, _, a) = yard();
        let id = adult(&mut l, kind, PLACE, false);
        l.entities[0].health = 14;
        assert_eq!(
            vitality_cap(&l.entities[0], kind, &l.environment.owner, &l.horses),
            kind.max_hp()
        );
        l.horses.insert(id, wild());
        (l, _) = checkpoint(&l, &a);
        let inherits = matches!(kind, Mule | Donkey | Llama | TraderLlama);
        assert_eq!(l.valid_horses(), inherits);
        let visible = l.visible(FEET);
        let mut view = l.horse_view(FEET, &visible, &a, []);
        assert_eq!(view.valid(&visible, &a, 0), inherits);
        if inherits {
            assert_eq!(
                vitality_cap(&l.entities[0], kind, &l.environment.owner, &l.horses),
                25
            );
            l.entities[0].health = 26;
            assert!(!l.valid_horses());
            assert!(!view.valid(&l.visible(FEET), &a, 0));
            for cap in [14, 31] {
                view.animals[0].max_health = cap;
                assert!(!view.valid(&visible, &a, 0));
            }
        }
    }
}

#[test]
fn wrong_tack_is_rejected_in_hand_dispenser_station_and_snapshot() {
    for kind in EXTRA {
        for (item, slot) in [(419, TackSlot::Armor), (329, TackSlot::Saddle)] {
            let (mut l, mut w, mut a) = yard();
            let id = adult(&mut l, kind, PLACE, true);
            let piece = Stack::one(item);
            let allowed = match slot {
                TackSlot::Armor => kind == ZombieHorse,
                TackSlot::Saddle => !matches!(kind, Llama | TraderLlama),
            };
            a.pack.items.belt[0] = Some(piece);
            l.act(&mut w, &mut a, aim(FEET, PLACE), false, Some(Command::Use));
            assert_eq!(a.pack.items.belt[0].is_none(), allowed, "{kind:?}");
            let visible = l.visible(FEET);
            let mut v = l.horse_view(FEET, &visible, &a, []);
            assert!(v.valid(&visible, &a, 0));
            if !allowed {
                assert!(!l.dispense_resident(&w, [0, 109, -1], piece));
                a.station = Station::Horse(id);
                a.pack.cursor = Some(piece);
                l.exchange_tack(&mut a, id, slot, None);
                assert_eq!(a.pack.cursor, Some(piece));
                let tack = &mut v.animals[0].tack;
                match slot {
                    TackSlot::Armor => tack.armor = Some(piece),
                    TackSlot::Saddle => tack.saddle = Some(piece),
                }
                l.horses.get_mut(&id).unwrap().tack = *tack;
                assert!(!l.valid_horses());
                assert!(!v.valid(&visible, &a, 0));
            }
        }
    }
}

#[test]
fn a_mount_is_transparent_to_its_rider_alone_and_other_targets_remain_exposed() {
    for kind in EXTRA {
        let (mut l, mut w, _) = yard();
        let id = adult(&mut l, kind, PLACE, true);
        assert!(l.horses.get_mut(&id).unwrap().board(kind, 42, 0, false, 1));
        let other = adult(&mut l, kind, [0.5, 109., -3.5], false);
        for owner in [42, 41] {
            let before = entity(&l, other).health;
            l.launch_projectile([0.5, 110., 1.5], [0., 0., -1.6], 262, Some(owner));
            for _ in 0..5 {
                l.time += 1;
                l.step_machines(&mut w, &[FEET]);
            }
            assert_eq!(
                entity(&l, id).health == kind.max_hp(),
                owner == 42,
                "{kind:?}"
            );
            assert_eq!(entity(&l, other).health < before, owner == 42, "{kind:?}");
        }
    }
}

#[test]
fn a_stationary_llama_is_narrower_than_a_donkey() {
    for kind in [Llama, TraderLlama, Donkey] {
        let (mut l, mut w, _) = yard();
        let id = adult(&mut l, kind, PLACE, true);
        l.launch_projectile([1., 110., 1.5], [0., 0., -1.6], 262, Some(41));
        for _ in 0..4 {
            l.time += 1;
            l.step_machines(&mut w, &[FEET]);
        }
        assert_eq!(entity(&l, id).health < kind.max_hp(), kind == Donkey);
    }
}

#[test]
fn only_the_valid_rider_can_steer_and_receive_the_landing_result() {
    for kind in EXTRA {
        let (mut l, mut w, mut a) = yard();
        let id = adult(&mut l, kind, PLACE, true);
        let steer = TackSlot::Saddle.allowed(kind);
        if steer {
            a.pack.items.belt[0] = Some(Stack::one(329));
            l.act(&mut w, &mut a, aim(FEET, PLACE), false, Some(Command::Use));
        }
        let mut p = Player::new(25);
        p.yaw = 0.;
        let mount = l.act(&mut w, &mut a, aim(FEET, PLACE), false, Some(Command::Use));
        p.relocate(mount.teleport.unwrap());
        let mut outsider = Explorer {
            owner: a.owner + 1,
            mount: Some(Ride::Horse(id)),
            ..Explorer::default()
        };
        for _ in 0..6 {
            l.control_horse(&a, &p, Some(([0., 1.], false)));
            l.control_horse(&outsider, &p, Some(([0., -1.], true)));
            l.tick_players(&mut w, [(&a, &p)]);
            p.relocate(l.follow_horse(id, a.owner).expect("seat"));
        }
        assert_eq!(entity(&l, id).at[2] < PLACE[2] - 0.5, steer, "{kind:?}");
        if steer {
            l.horse_steps.insert(
                (id, a.owner),
                RideStep::Moving {
                    jumped: true,
                    fall: 3,
                },
            );
            l.rider_landing(&mut outsider);
            assert_eq!(outsider.pending_fall, 0);
            l.rider_landing(&mut a);
            assert_eq!(a.pending_fall, 7);
            assert_eq!(a.journal.jumps, 1);
        }
    }
}

fn cloth(color: u64) -> Stack {
    Stack {
        meta: color,
        ..Stack::one(171)
    }
}

#[test]
fn all_carpet_tints_are_decor_only_and_both_carriers_validate_saved_and_live_slots() {
    for k in [Llama, TraderLlama] {
        let (mut l, w, mut a) = yard();
        let id = adult(&mut l, k, PLACE, true);
        assert!(TackSlot::can_decorate(k));
        assert!(!TackSlot::Armor.allowed(k));
        for color in 0..16 {
            let piece = cloth(color);
            assert!(piece.valid());
            assert_eq!(TackSlot::accepts_for(k, piece), Some(TackSlot::Armor));
            assert!(l.dispense_resident(&w, [0, 109, -1], piece));
            assert!(!l.dispense_resident(&w, [0, 109, -1], piece));
            (l, a) = checkpoint(&l, &a);
            let visible = l.visible(FEET);
            let mut view = l.horse_view(FEET, &visible, &a, []);
            assert!(l.valid_horses());
            assert!(view.valid(&visible, &a, 0));
            let tack = view.animals[0].tack;
            assert_eq!(tack.carpet(), Some(color as u8));
            assert_eq!(tack.material(), None);
            assert_eq!(tack.armor, Some(piece));
            assert_eq!(tack.saddle, None);
            for invalid in [
                cloth(16),
                cloth(u64::MAX),
                Stack { count: 2, ..piece },
                Stack::one(419),
            ] {
                view.animals[0].tack.armor = Some(invalid);
                assert!(!view.valid(&visible, &a, 0));
                l.horses.get_mut(&id).unwrap().tack.armor = Some(invalid);
                assert!(!l.valid_horses());
            }
            l.horses.get_mut(&id).unwrap().tack = Tack::default();
        }
    }
    for kind in [
        Creature::Horse,
        SkeletonHorse,
        ZombieHorse,
        Mule,
        Donkey,
        Creature::Camel,
    ] {
        assert!(!TackSlot::can_decorate(kind));
        assert_eq!(TackSlot::accepts_for(kind, cloth(1)), None);
    }
}

#[test]
fn a_tame_carrier_uses_one_from_the_stack_rejects_stale_swaps_and_drops_once() {
    for kind in [Llama, TraderLlama] {
        let (mut l, mut w, mut a) = yard();
        let id = adult(&mut l, kind, PLACE, true);
        let mut p = Player::new(25);
        p.relocate(FEET);
        p.sneaking = true;
        l.act_from(
            &mut w,
            &mut a,
            aim(FEET, PLACE),
            false,
            Some(Command::Use),
            Some(&p),
        );
        assert_eq!(a.station, Station::Horse(id));
        assert!(l.can_access_tack(&mut w, &a, FEET, id));
        assert!(!l.can_access_tack(&mut w, &a, [0.5, 109., 20.5], id));
        let mut swap = |l: &mut Life, a: &mut Explorer, expected| {
            l.act(
                &mut w,
                a,
                aim(FEET, PLACE),
                false,
                Some(Command::HorseSlot {
                    id,
                    slot: TackSlot::Armor,
                    expected,
                }),
            );
        };
        a.pack.cursor = Some(Stack {
            count: 2,
            ..cloth(7)
        });
        swap(&mut l, &mut a, None);
        assert_eq!(a.pack.cursor, Some(cloth(7)));
        assert_eq!(l.horse_tack(id).unwrap().carpet(), Some(7));
        a.pack.cursor = Some(cloth(15));
        swap(&mut l, &mut a, None);
        assert_eq!(a.pack.cursor, Some(cloth(15)));
        swap(&mut l, &mut a, Some(cloth(7)));
        assert_eq!(a.pack.cursor, Some(cloth(7)));
        (l, a) = checkpoint(&l, &a);
        assert_eq!(l.horse_tack(id).unwrap().carpet(), Some(15));
        l.entities.iter_mut().find(|e| e.id == id).unwrap().health = 0;
        for _ in 0..2 {
            l.tick(&mut w, &[FEET]);
        }
        assert!(!l.horses.contains_key(&id));
        assert_eq!(drops(&l, cloth(15)), 1);
        assert_eq!(a.pack.cursor, Some(cloth(7)));
    }
}

#[test]
fn hand_decor_requires_a_tame_adult_and_does_not_suppress_spit() {
    for kind in [Llama, TraderLlama] {
        for (tame, young) in [(false, true), (false, false), (true, false)] {
            let (mut l, mut w, mut a) = yard();
            let id = adult(&mut l, kind, PLACE, tame);
            if young {
                l.entities[0].body = Body::Young(kind);
            }
            let stack = Stack {
                count: 2,
                ..cloth(14)
            };
            a.pack.items.belt[0] = Some(stack);
            l.act(&mut w, &mut a, aim(FEET, PLACE), false, Some(Command::Use));
            assert!(!l.dispense_resident(&w, [0, 109, -1], cloth(9)));
            assert_eq!(
                a.pack.items.belt[0],
                Some(if tame { cloth(14) } else { stack })
            );
            if !tame {
                assert_eq!(l.horse_tack(id).unwrap().carpet(), None);
                continue;
            }
            assert_eq!(l.horse_tack(id).unwrap().carpet(), Some(14));
            let mut p = Player::new(25);
            p.relocate(FEET);
            l.alarm(id, a.owner, FEET);
            let mut launches = Vec::new();
            for t in 1..=170 {
                if t == 40 {
                    (l, a) = checkpoint(&l, &a);
                }
                l.entities.iter_mut().find(|e| e.id == id).unwrap().at = PLACE;
                l.tick_players(&mut w, [(&a, &p)]);
                if l.visible(FEET)
                    .iter()
                    .find(|e| e.id == id)
                    .unwrap()
                    .mob_signal()
                    == crate::life::MobSignal::Strike(0)
                {
                    launches.push(t);
                }
            }
            assert_eq!(launches.len(), 1, "{kind:?}");
            if kind == Llama {
                assert_eq!(launches, [41]);
            } else {
                assert!((143..=154).contains(&launches[0]));
            }
        }
    }
}
