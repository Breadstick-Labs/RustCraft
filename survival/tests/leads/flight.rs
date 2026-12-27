use super::*;
use Creature::*;

const SKY: [f32; 3] = [3.5, 109., 0.5];

fn pass(l: &mut Life, w: &mut World, a: &mut Explorer) {
    let mut p = Player::new(w.seed());
    p.relocate(FEET);
    p.sneaking = true;
    l.act_from(w, a, at(FEET, SKY), false, Some(Command::Use), Some(&p));
}

#[test]
fn a_ghastling_may_be_led_but_only_adults_hold_cargo() {
    for young in [true, false] {
        let (mut l, mut w, mut a) = paddock();
        let body = if young {
            Body::Young(HappyGhast)
        } else {
            Body::Creature(HappyGhast)
        };
        l.entity(SKY, body, 20);
        l.entity(COW, Body::Creature(Cow), 10);
        l.act(&mut w, &mut a, at(FEET, COW), false, Some(Command::Use));
        pass(&mut l, &mut w, &mut a);
        let lines = ropes(&save(&l), &a, FEET);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].local, young);
        if !young {
            assert_eq!(lines[0].to, SKY);
        }
        a.pack.items.belt[0] = Some(Stack::one(420));
        l.act(&mut w, &mut a, at(FEET, SKY), false, Some(Command::Use));
        assert_eq!(a.pack.items.belt[0], None);
        assert_eq!(ropes(&save(&l), &a, FEET).len(), 2);
    }
}

#[test]
fn a_carrier_has_one_paid_coil_per_subject_and_four_corners_for_heavy_cargo() {
    for (kind, n) in [
        (Horse, 4),
        (Donkey, 4),
        (Mule, 4),
        (ZombieHorse, 4),
        (SkeletonHorse, 4),
        (Camel, 4),
        (CamelHusk, 4),
        (Sniffer, 4),
        (Llama, 1),
        (TraderLlama, 1),
        (Cow, 1),
    ] {
        let (mut l, mut w, mut a) = paddock();
        l.entity(SKY, Body::Creature(HappyGhast), 20);
        l.entity(COW, Body::Creature(kind), 20);
        l.act(&mut w, &mut a, at(FEET, COW), false, Some(Command::Use));
        assert_eq!(a.pack.items.belt[0], None, "{kind:?}");
        pass(&mut l, &mut w, &mut a);
        let mut l = save(&l);
        let lines = ropes(&l, &a, FEET);
        assert_eq!(lines.len(), n, "{kind:?}");
        for (i, r) in lines.iter().enumerate() {
            assert!(!r.local && !r.knot);
            assert!(
                lines[..i]
                    .iter()
                    .all(|other| other.from != r.from && other.to != r.to)
            );
        }
        // Both visible, then only the subject, then both again.
        let border = [-94.5, 109., 0.5];
        assert!(l.visible(border).iter().any(|e| e.at == COW));
        assert!(ropes(&l, &a, border).is_empty());
        assert_eq!(ropes(&l, &a, FEET), lines);
        a.pack.items.belt[0] = Some(Stack::one(359));
        for _ in 0..2 {
            l.act(&mut w, &mut a, at(FEET, SKY), false, Some(Command::Use));
            l = save(&l);
            assert!(ropes(&l, &a, FEET).is_empty());
            assert_eq!(drops(&l), 1);
            assert_eq!(a.pack.items.belt[0].unwrap().damage(), 1);
        }
    }
}

#[test]
fn one_snip_detaches_all_connections_before_the_harness() {
    let (mut l, mut w, mut a) = paddock();
    l.entity(SKY, Body::Creature(HappyGhast), 20);
    let id = l.entities[0].id;
    a.pack.items.belt[0] = Some(Stack::one(708));
    l.act(&mut w, &mut a, at(FEET, SKY), false, Some(Command::Use));
    assert_eq!(a.pack.items.belt[0], None);
    let pig = [-2.5, 109., 0.5];
    for (kind, where_) in [(Horse, COW), (Pig, pig)] {
        l.entity(where_, Body::Creature(kind), 15);
        a.pack.items.belt[0] = Some(Stack::one(420));
        l.act(&mut w, &mut a, at(FEET, where_), false, Some(Command::Use));
        assert_eq!(a.pack.items.belt[0], None);
    }
    pass(&mut l, &mut w, &mut a);
    assert_eq!(ropes(&l, &a, FEET).len(), 5);
    a.pack.items.belt[0] = Some(Stack::one(420));
    l.act(&mut w, &mut a, at(FEET, SKY), false, Some(Command::Use));
    assert_eq!(ropes(&save(&l), &a, FEET).len(), 6);
    a.pack.items.belt[0] = Some(Stack::one(359));
    for wear in 1..=2 {
        l.act(&mut w, &mut a, at(FEET, SKY), false, Some(Command::Use));
        l = save(&l);
        assert!(ropes(&l, &a, FEET).is_empty());
        assert_eq!(drops(&l), 3);
        assert_eq!(l.horse_tack(id).unwrap().armor.is_some(), wear == 1);
        assert_eq!(a.pack.items.belt[0].unwrap().damage(), wear);
    }
}

#[test]
fn a_flying_subject_has_a_longer_lead_and_drops_it_only_once() {
    let (mut l, mut w, mut a) = paddock();
    l.entity(SKY, Body::Creature(HappyGhast), 20);
    l.act(&mut w, &mut a, at(FEET, SKY), false, Some(Command::Use));
    assert_eq!(a.pack.items.belt[0], None);
    for (distance, attached) in [(15.99, true), (16.01, false), (16.01, false)] {
        let [x, y, z] = l.entities[0].at;
        let at = [x - distance, y + 1.10, z];
        l.tick(&mut w, &[at]);
        l = save(&l);
        assert_eq!(ropes(&l, &a, at).len(), usize::from(attached));
        assert_eq!(drops(&l), u32::from(!attached));
    }
}
#[test]
fn a_lifted_animal_rises_but_its_own_twelve_block_limit_still_applies() {
    let (mut l, mut w, mut a) = paddock();
    l.entity(SKY, Body::Creature(HappyGhast), 20);
    l.entity(COW, Body::Creature(Cow), 10);
    l.act(&mut w, &mut a, at(FEET, COW), false, Some(Command::Use));
    pass(&mut l, &mut w, &mut a);
    l.entities[0].at = [COW[0], COW[1] + 10., COW[2]];
    let high = [COW[0], COW[1] + 14., COW[2]];
    for t in 0..30 {
        if t == 11 {
            l = save(&l);
        }
        l.tick(&mut w, &[high]);
        assert_eq!(ropes(&l, &a, high).len(), 1);
    }
    let below = l.entities[1].at;
    assert!((below[1] - 112.).abs() < 0.01, "{below:?}");
    let half = Cow.species().dimensions(false)[1] * 0.5;
    for d in [11.99, 12.01] {
        let at = [below[0], l.entities[1].at[1] + half + d - 2., below[2]];
        l.entities[0].at = at;
        l.tick(&mut w, &[[at[0], at[1] + 4., at[2]]]);
        assert_eq!(drops(&l), u32::from(d > 12.));
    }
}

#[test]
fn secondary_use_moves_only_the_animals_close_enough_to_reach_the_ghast() {
    let (mut l, mut w, mut a) = paddock();
    l.entity(SKY, Body::Creature(HappyGhast), 20);
    let pig = [-2.5, 109., 0.5];
    for (body, point) in [(Body::Young(Horse), COW), (Body::Creature(Pig), pig)] {
        l.entity(point, body, 10);
        a.pack.items.belt[0] = Some(Stack::one(420));
        l.act(&mut w, &mut a, at(FEET, point), false, Some(Command::Use));
        assert_eq!(a.pack.items.belt[0], None);
    }
    l.entities[2].at[0] = -10.;
    pass(&mut l, &mut w, &mut a);
    l = save(&l);
    let lines = ropes(&l, &a, FEET);
    assert_eq!(lines.len(), 5);
    assert_eq!(lines.iter().filter(|r| r.local).count(), 1);
    a.pack.items.belt[0] = Some(Stack::one(359));
    l.act(&mut w, &mut a, at(FEET, SKY), false, Some(Command::Use));
    let remaining = ropes(&save(&l), &a, FEET);
    assert_eq!(remaining.len(), 1);
    assert!(remaining[0].local);
    assert_eq!(drops(&l), 1);
}

#[test]
fn a_high_animal_stays_visible_until_its_center_reaches_the_limit() {
    let (mut l, mut w, mut a) = paddock();
    l.entity(SKY, Body::Creature(HappyGhast), 20);
    l.entity(COW, Body::Creature(Cow), 10);
    l.act(&mut w, &mut a, at(FEET, COW), false, Some(Command::Use));
    pass(&mut l, &mut w, &mut a);
    let rise = 2. + 11.99 - Cow.species().dimensions(false)[1] * 0.5;
    l.entities[1].at = [SKY[0], SKY[1] + rise, SKY[2]];
    assert_eq!(ropes(&save(&l), &a, FEET).len(), 1);
}

#[test]
fn a_local_carrier_keeps_its_own_lead_when_receiving_the_rest() {
    for parent in [false, true] {
        let (mut l, mut w, mut a) = paddock();
        let pig = [-2.5, 109., 0.5];
        for (kind, point) in [(HappyGhast, SKY), (Horse, COW), (Pig, pig)] {
            l.entity(point, Body::Creature(kind), 15);
        }
        l.act(&mut w, &mut a, at(FEET, SKY), false, Some(Command::Use));
        assert_eq!(a.pack.items.belt[0], None);
        if parent {
            // The player holds the pig, and the pig holds the ghast.
            let mut p = Player::new(w.seed());
            p.relocate(FEET);
            p.sneaking = true;
            l.act_from(
                &mut w,
                &mut a,
                at(FEET, pig),
                false,
                Some(Command::Use),
                Some(&p),
            );
            a.pack.items.belt[0] = Some(Stack::one(420));
            l.act(&mut w, &mut a, at(FEET, pig), false, Some(Command::Use));
            assert_eq!(a.pack.items.belt[0], None);
        }
        a.pack.items.belt[0] = Some(Stack::one(420));
        l.act(&mut w, &mut a, at(FEET, COW), false, Some(Command::Use));
        assert_eq!(a.pack.items.belt[0], None);
        let before = ropes(&l, &a, FEET);
        assert_eq!(before.iter().filter(|r| r.local).count(), 2);
        a.pack.items.belt[0] = Some(Stack::one(359));
        pass(&mut l, &mut w, &mut a);
        l = save(&l);
        let lines = ropes(&l, &a, FEET);
        assert_eq!(lines.len(), 5 + usize::from(parent), "{parent}");
        assert_eq!(lines.iter().filter(|r| r.local).count(), 1);
        assert_eq!(drops(&l), 0);
        assert_eq!(a.pack.items.belt[0].unwrap().damage(), 0);
        // No one else to transfer. The next use snips the carrier.
        pass(&mut l, &mut w, &mut a);
        l = save(&l);
        assert_eq!(drops(&l), 2);
        assert_eq!(a.pack.items.belt[0].unwrap().damage(), 1);
        let remaining = ropes(&l, &a, FEET);
        assert_eq!(remaining.len(), usize::from(parent));
        assert!(remaining.iter().all(|line| line.local));
    }
}
