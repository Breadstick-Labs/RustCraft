use super::*;
use rustcraft_voxel::{ChunkPos, Column};

const PAD: Cell = [520, 66, 520];
const POS: Point = [520.5, 66., 520.5];

fn pool() -> World {
    let mut w = World::with_generator(136, Generator::Nether);
    for x in 30..=34 {
        for z in 30..=34 {
            w.install(ChunkPos { x, z }, Column::empty_for(w.generator()));
        }
    }
    // The only lava surface is the pack's first site.
    w.set(520, 65, 520, Block::Lava);
    w
}

fn spawn(w: &mut World, roll: u64) -> Life {
    let mut l = Life::default();
    assert!(l.try_group(w, PAD, Strider, roll));
    l.rules.spawn_monsters = false;
    l.rules.spawn_animals = false;
    assert!(matches!(l.entities[0].body, Body::Creature(Strider)));
    load(&l)
}

fn linked(l: &Life) -> Jockey {
    let [j] = l.jockeys[..] else {
        panic!("missing strider passenger")
    };
    assert!(j.linked(&l.entities));
    assert_eq!(
        l.jockey_vehicle(unique(&l.entities, j.rider).unwrap()),
        Some(Strider)
    );
    let a = Explorer::default();
    let view = l.horse_view(POS, &l.resident_views(), &a, []);
    assert_eq!(view.jockeys, [j]);
    assert!(view.valid(&l.resident_views(), &a, 0));
    j
}

#[test]
fn lava_pack_rolls_alone_calf_or_either_pigman_age_with_tack() {
    let mut w = pool();
    assert_eq!(spawn(&mut w, 0).entities.len(), 1);
    for (roll, kind, young, height) in [
        (35, Pigman, false, 1.),
        (644, Pigman, true, 1.5125),
        (6, Strider, true, 1.7),
    ] {
        let l = spawn(&mut w, roll);
        let j = linked(&l);
        let e = unique(&l.entities, j.rider).unwrap();
        let r = e.collision_body().unwrap();
        assert_eq!((r.kind, r.young), (kind, young));
        assert_eq!(e.at, above(POS, height));
        let pig = kind == Pigman;
        assert_eq!(e.weapon() == Weapon::FungusRod, pig);
        assert_eq!(
            l.horse_tack(j.mount).and_then(|t| t.saddle),
            pig.then_some(Stack::one(329))
        );
        assert_eq!(e.age, 0);
    }
}

#[test]
fn peaceful_removes_the_pigman_and_keeps_the_saddle_but_allows_a_calf() {
    let mut w = pool();
    let mut l = spawn(&mut w, 35);
    let j = linked(&l);
    l.rules.difficulty = Difficulty::Peaceful;
    l.tick(&mut w, &[above(POS, 4.)]);
    let l = load(&l);
    assert_eq!(l.entities.len(), 1);
    assert!(l.jockeys.is_empty());
    assert_eq!(l.horse_tack(j.mount).unwrap().saddle, Some(Stack::one(329)));
    for (roll, total) in [(35, 1), (108, 2)] {
        let mut l = Life::default();
        l.rules.difficulty = Difficulty::Peaceful;
        assert!(l.try_group(&mut w, PAD, Strider, roll));
        assert_eq!(l.entities.len(), total);
        if total == 2 {
            assert!(matches!(l.entities[1].body, Body::Young(Strider)));
            linked(&l);
        }
    }
}

#[test]
fn grown_strider_remains_a_passenger_after_reloading_in_either_order() {
    let mut w = pool();
    for reverse in [false, true] {
        let mut l = spawn(&mut w, 6);
        let j = linked(&l);
        l.entities[1].age = 23_998;
        if reverse {
            l.entities.reverse();
        }
        for young in [true, false, false] {
            l.tick(&mut w, &[above(POS, 4.)]);
            l = load(&l);
            assert_eq!(linked(&l), j);
            let r = unique(&l.entities, j.rider)
                .unwrap()
                .collision_body()
                .unwrap();
            assert_eq!((r.kind, r.young), (Strider, young));
            assert_eq!(at(&l, j.rider), above(at(&l, j.mount), 1.7));
        }
    }
}

#[test]
fn blocked_or_full_pack_never_gives_a_free_saddle() {
    let mut w = pool();
    for roll in [6, 35, 644] {
        w.set(520, 68, 520, Block::Stone);
        let l = spawn(&mut w, roll);
        assert_eq!(l.entities.len(), 1);
        assert!(l.horses.is_empty() && l.jockeys.is_empty());
        w.set(520, 68, 520, Block::Air);
        let mut l = Life::default();
        for _ in 0..255 {
            l.entity([0., 20., 0.], Body::Creature(Chicken), 4);
        }
        assert!(l.try_group(&mut w, PAD, Strider, roll));
        assert_eq!(l.entities.len(), 256);
        assert!(l.horses.is_empty() && l.jockeys.is_empty());
    }
}

#[test]
fn shears_cannot_remove_occupied_tack_and_each_survivor_keeps_its_id() {
    let mut w = pool();
    let mut l = spawn(&mut w, 35);
    let j = linked(&l);
    let aim = Aim {
        feet: [520.5, 66., 522.5],
        direction: [0., -0.52, -0.854],
        slot: 0,
        hit: None,
        can_place: false,
    };
    let mut a = Explorer::default();
    for hand in [Some(Stack::one(359)), None, Some(Stack::one(707))] {
        a.pack.items.belt[0] = hand;
        l.horse_use(&mut w, &mut a, aim, 0, None);
        assert_eq!(a.pack.items.belt[0], hand);
        assert!(a.mount.is_none());
        assert_eq!(l.horse_tack(j.mount).unwrap().saddle, Some(Stack::one(329)));
    }
    for id in [j.mount, j.rider] {
        let mut one = load(&l);
        let rider = one.entities[1].clone();
        let e = one.entities.remove(usize::from(id == j.rider));
        assert_eq!(one.jockey_vehicle(&rider), Some(Strider));
        one.finish_creature(&mut w, e, 0);
        let one = load(&one);
        assert!(one.jockeys.is_empty());
        let survivor = if id == j.mount { j.rider } else { j.mount };
        assert!(unique(&one.entities, survivor).is_some());
        let count = one
            .entities
            .iter()
            .filter(|e| matches!(e.body,Body::Drop(stack) if stack.id==329))
            .count();
        assert_eq!(count, usize::from(id == j.mount));
    }
}

#[test]
fn require_one_link_one_fungus_rod_and_the_saddle_on_both_sides() {
    let mut w = pool();
    let l = spawn(&mut w, 644);
    let j = linked(&l);
    let a = Explorer::default();
    for fault in 0..4 {
        let mut bad = l.clone();
        let mut frame = l.horse_view(POS, &l.resident_views(), &a, []);
        match fault {
            0 => {
                bad.horses.remove(&j.mount);
                frame.animals[0].tack.saddle = None;
            }
            1 => bad.entities[1].kit = bad.entities[1].kit.with_weapon(Weapon::GoldenSword),
            2 => bad.entities[1].at[1] += 0.0625,
            _ => {
                bad.jockeys.push(j);
                frame.jockeys.push(j);
            }
        }
        assert!(!bad.valid_horses());
        assert!(!frame.valid(&bad.resident_views(), &a, 0));
    }
}

fn top_aim() -> Aim {
    Aim {
        feet: [520.5, 66., 522.5],
        direction: [0., 0.52, -0.854],
        slot: 0,
        hit: None,
        can_place: false,
    }
}

fn grown_pair(w: &mut World) -> (Life, Jockey, Explorer) {
    let mut l = spawn(w, 6);
    let j = linked(&l);
    l.entities[1].age = 23_999;
    l.tick(w, &[above(POS, 4.)]);
    let mut a = Explorer::default();
    for (index, id) in [j.mount, j.rider].into_iter().enumerate() {
        a.pack.items.belt[0] = Some(Stack::one(329));
        l.horse_use(w, &mut a, top_aim(), index, None);
        assert!(a.pack.items.belt[0].is_none());
        assert_eq!(l.horse_tack(id).unwrap().saddle, Some(Stack::one(329)));
    }
    (load(&l), j, a)
}

fn board_top(l: &mut Life, w: &mut World, a: &mut Explorer, j: Jockey) {
    let at = l.horse_use(w, a, top_aim(), 1, None).unwrap().teleport;
    assert_eq!(a.mount, Some(Ride::Horse(j.rider)));
    assert_eq!(
        at,
        Some(above(unique(&l.entities, j.rider).unwrap().at, 1.1))
    );
    let view = l.horse_view(POS, &l.resident_views(), a, []);
    assert!(view.valid(&l.resident_views(), a, 0));
    assert_eq!(view.jockeys, [j]);
    assert_eq!(view.animal(j.rider).unwrap().rider, Some(0));
    assert_eq!(view.animal(j.mount).unwrap().rider, None);
    assert!(l.valid_horses());
}

#[test]
fn downward_spear_jab_excludes_both_striders_only_for_their_passenger() {
    for passenger in [true, false] {
        let mut w = pool();
        let (mut l, j, mut a) = grown_pair(&mut w);
        board_top(&mut l, &mut w, &mut a, j);
        let aim = Aim {
            feet: l.follow_horse(j.rider, a.owner).unwrap(),
            direction: [0., -1., 0.],
            ..top_aim()
        };
        if !passenger {
            a = Explorer {
                owner: 44,
                ..Explorer::default()
            };
        }
        a.pack.items.belt[0] = Some(Stack::one(536));
        let health =
            |l: &Life| [j.mount, j.rider].map(|id| unique(&l.entities, id).unwrap().health);
        let before = health(&l);
        let out = l.act(&mut w, &mut a, aim, false, Some(Command::Attack));
        assert!(out.thrust.is_some());
        assert_eq!(health(&l)[0] == before[0], passenger);
        assert_eq!(a.pack.items.belt[0] == Some(Stack::one(536)), passenger);
        if passenger {
            assert_eq!(health(&l), before);
        }
    }
}

#[test]
fn only_the_upper_adult_can_be_sheared_or_boarded_and_needs_headroom() {
    let mut w = pool();
    let (mut l, j, mut a) = grown_pair(&mut w);
    l.horse_use(&mut w, &mut a, top_aim(), 0, None);
    assert!(a.mount.is_none());
    let mut forged = load(&l);
    assert!(forged.horses.get_mut(&j.mount).unwrap().board(
        Strider,
        a.owner,
        forged.time,
        false,
        j.mount
    ));
    assert!(!forged.valid_horses());
    a.pack.items.belt[0] = Some(Stack::one(359));
    for i in [0, 1] {
        l.horse_use(&mut w, &mut a, top_aim(), i, None);
        assert_eq!(l.horse_tack(j.mount).unwrap().saddle, Some(Stack::one(329)));
        assert_eq!(l.horse_tack(j.rider).unwrap().saddle.is_none(), i == 1);
    }
    a.pack.items.belt[0] = Some(Stack::one(329));
    l.horse_use(&mut w, &mut a, top_aim(), 1, None);
    w.set(520, 70, 520, Block::Stone);
    l.horse_use(&mut w, &mut a, top_aim(), 1, None);
    assert!(a.mount.is_none());
    w.set(520, 70, 520, Block::Air);
    board_top(&mut l, &mut w, &mut a, j);
    let mut visitor = Explorer {
        owner: 99,
        ..Explorer::default()
    };
    visitor.pack.items.belt[0] = Some(Stack::one(359));
    l.horse_use(&mut w, &mut visitor, top_aim(), 1, None);
    assert_eq!(l.horse_tack(j.rider).unwrap().saddle, Some(Stack::one(329)));
    let mut bad = load(&l);
    bad.horses.get_mut(&j.rider).unwrap().tack.saddle = None;
    assert!(!bad.valid_horses());
    let mut frame = l.horse_view(POS, &l.resident_views(), &a, []);
    frame.animals[0].rider = Some(1);
    assert!(!frame.valid(&l.resident_views(), &a, 1));
}

#[test]
fn a_stacked_passenger_can_leave_on_solid_ground_or_expire_without_unlinking() {
    let mut w = pool();
    let (mut l, j, mut a) = grown_pair(&mut w);
    board_top(&mut l, &mut w, &mut a, j);
    let mut expired = load(&l);
    for _ in 0..6 {
        expired.tick(&mut w, &[above(POS, 3.)]);
    }
    assert!(expired.follow_horse(j.rider, a.owner).is_none());
    assert_eq!(linked(&load(&expired)), j);
    let mut l = load(&l);
    let cmd = Some(Command::Dismount);
    l.horse_action(&mut w, &mut a, top_aim(), None, cmd);
    assert!(a.mount.is_some());
    w.set(521, 65, 520, Block::Stone);
    let exit = l
        .horse_action(&mut w, &mut a, top_aim(), None, cmd)
        .unwrap()
        .teleport
        .unwrap();
    assert!(a.mount.is_none());
    assert_eq!(exit[1], 66.);
    assert_eq!(linked(&load(&l)), j);
}

#[test]
fn the_rod_and_human_stay_on_the_upper_strider_when_the_parent_dies() {
    let mut w = pool();
    let (mut l, j, mut a) = grown_pair(&mut w);
    a.pack.items.belt[0] = Some(Stack::one(707));
    board_top(&mut l, &mut w, &mut a, j);
    for _ in 0..2 {
        l.boost_strider(&mut a, 0);
    }
    assert_eq!(a.pack.items.belt[0].unwrap().meta, 1);
    assert!(l.brains[&j.rider].boost_until > l.time);
    assert_eq!(l.brains[&j.mount].boost_until, 0);
    for id in [j.mount, j.rider] {
        let mut one = load(&l);
        let e = one.entities.remove(usize::from(id == j.rider));
        one.finish_creature(&mut w, e, 0);
        let mut one = load(&one);
        assert!(one.jockeys.is_empty());
        assert_eq!(one.follow_horse(j.rider, a.owner).is_some(), id == j.mount);
    }
}

#[test]
fn the_whole_stack_waits_under_a_low_ceiling_in_either_entity_order() {
    for reverse in [true, false] {
        let mut w = pool();
        let (mut l, j, mut a) = grown_pair(&mut w);
        board_top(&mut l, &mut w, &mut a, j);
        for x in 520..=526 {
            w.set(x, 65, 520, Block::Lava);
            if x > 520 {
                w.set(x, 70, 520, Block::Stone);
            }
        }
        if reverse {
            l.entities.reverse();
        }
        for roof in [true, false] {
            if !roof {
                for x in 521..=526 {
                    w.set(x, 70, 520, Block::Air);
                }
            }
            for _ in 0..15 {
                l.follow_horse(j.rider, a.owner).unwrap();
                l.brains.get_mut(&j.rider).unwrap().plan =
                    Plan::go(Goal::Roam, [525.5, 66., 520.5], 0.10);
                l.tick(&mut w, &[above(POS, 3.)]);
                let top = l.follow_horse(j.rider, a.owner).unwrap();
                assert_eq!(at(&l, j.rider), above(at(&l, j.mount), 1.7));
                if roof {
                    assert!(top[0] + 0.29 <= 521., "{top:?}");
                }
                l = load(&l);
            }
        }
        assert!(at(&l, j.mount)[0] > 521., "{:?}", at(&l, j.mount));
    }
}
