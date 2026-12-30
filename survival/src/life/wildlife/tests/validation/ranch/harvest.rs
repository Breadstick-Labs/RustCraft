use super::*;

#[test]
fn goat_fills_the_last_bucket_in_hand_only_when_adult() {
    for young in [false, true] {
        let (mut l, mut w) = arena();
        let (mut a, p) = farmer(Survival);
        add(&mut l, Goat, 0, -2);
        if young {
            l.entities[0].body = Body::Young(Goat);
        }
        a.pack.items.belt[0] = Some(Stack::one(325));
        press(&mut l, &mut w, &mut a, &p, Use);
        assert_eq!(
            a.pack.items.belt[0],
            Some(Stack::one(if young { 325 } else { 335 }))
        );
    }
}

#[test]
fn shearing_once_is_authoritative_and_survives_restart() {
    for kind in [SnowGolem, Bogged] {
        let (mut l, mut w) = arena();
        let (mut a, p) = farmer(Survival);
        let id = add(&mut l, kind, 0, -2);
        a.pack.items.belt[0] = Some(Stack::one(359));
        press(&mut l, &mut w, &mut a, &p, Use);
        l = reload(&l);
        assert_eq!(mob(&l, id).form.coat(), 1);
        let first = drops(&l);
        if kind == SnowGolem {
            assert_eq!(first, [Stack::one(4256)]);
        } else {
            assert!(first.iter().all(|s| matches!(s.id, 39 | 40)));
            assert_eq!(first.iter().map(|s| s.count).sum::<u8>(), 2);
        }
        let mut b = farmer(Survival).0;
        b.pack.items.belt[0] = Some(Stack::one(359));
        press(&mut l, &mut w, &mut b, &p, Use);
        assert_eq!(drops(&l), first);
        assert_eq!(b.pack.items.belt[0], Some(Stack::one(359)));
    }
}

#[test]
fn brown_and_red_caps_are_distinct_after_conversion() {
    for coat in [1, 0] {
        let (mut l, mut w) = arena();
        let (mut a, p) = farmer(Survival);
        let id = add(&mut l, Mooshroom, 0, -2);
        l.entities[0].paint(coat);
        a.pack.items.belt[0] = Some(Stack::one(359));
        press(&mut l, &mut w, &mut a, &p, Use);
        assert_eq!(
            drops(&l),
            [Stack {
                count: 5,
                ..Stack::one(if coat == 1 { 39 } else { 40 })
            }]
        );
        assert_eq!(mob(&l, id).form.coat(), 0);
    }
}

#[test]
fn creative_milk_does_not_multiply_for_a_repeat_press() {
    let (mut l, mut w) = arena();
    let (mut a, p) = farmer(Creative);
    add(&mut l, Cow, 0, -2);
    a.pack.items.belt[0] = Some(Stack::one(325));
    for _ in 0..2 {
        press(&mut l, &mut w, &mut a, &p, Use);
    }
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(325)));
    assert_eq!(
        a.pack
            .items
            .belt
            .iter()
            .flatten()
            .filter(|s| s.id == 335)
            .count(),
        1
    );
}

#[test]
fn powered_cut_waits_for_an_adult_and_pays_only_for_a_successful_cut() {
    for (young, damage, expected) in [
        (false, 236, Some((359, 237))),
        (false, 237, None),
        (true, 237, Some((359, 237))),
    ] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, Sheep, 0, -2);
        if young {
            l.entities[0].body = Body::Young(Sheep);
        }
        let outlet = [0, Y, -1];
        let switch = [0, Y + 1, -1];
        for (cell, block) in [(outlet, Block::Dispenser), (switch, Block::Lever)] {
            w.set(cell[0], cell[1], cell[2], block);
            l.machines.edit(&mut w, cell, [0., 0., -1.], [0, -1, 0]);
        }
        assert!(l.machines.load_dispenser(&mut w, outlet, 359, damage, 1));
        l.machines.interact(&mut w, switch, 0);
        for step in 0..8 {
            l.tick(&mut w, &[point(0, 4)]);
            if step == 1 {
                l = reload(&l);
            }
        }
        assert_eq!(l.machines.take_dispenser_if(outlet, |_, _| true), expected);
        assert_eq!(l.machines.take_dispenser_if(outlet, |_, _| true), None);
        assert_eq!(
            l.entities.iter().find(|e| e.id == id).unwrap().form.shorn(),
            !young
        );
        assert_eq!(drops(&l).len(), usize::from(!young));
    }
}

#[test]
fn outlet_cuts_one_overlapping_body_and_rejects_touching_or_dead_bodies() {
    let (mut l, mut w) = arena();
    let outlet = [0, Y, -2];
    let low = add(&mut l, Sheep, 0, -2);
    let high = add(&mut l, Sheep, 0, -2);
    l.entities.reverse();
    assert!(l.shear_outlet(&mut w, outlet));
    assert!(
        l.entities
            .iter()
            .find(|e| e.id == low)
            .unwrap()
            .form
            .shorn()
    );
    assert!(
        !l.entities
            .iter()
            .find(|e| e.id == high)
            .unwrap()
            .form
            .shorn()
    );
    let other = &mut l.entities[0];
    other.at[1] += 1.;
    assert!(!l.shear_outlet(&mut w, outlet));
    l.entities[0].at[1] -= 1.;
    l.entities[0].at[0] = 1.25;
    l.entities[0].health = 0;
    assert!(!l.shear_outlet(&mut w, outlet));
    l.entities[0].health = 1;
    assert!(l.shear_outlet(&mut w, outlet));
    assert_eq!(drops(&l).len(), 2);
    assert!(!l.shear_outlet(&mut w, outlet));
}

#[test]
fn survival_creative_and_hardcore_pay_for_only_one_trim() {
    for mode in [Survival, Creative, Mode::Hardcore] {
        for kind in [SnowGolem, Bogged] {
            let (mut l, mut w) = arena();
            let (mut a, p) = farmer(mode);
            add(&mut l, kind, 0, -2);
            a.pack.items.belt[0] = Some(Stack::one(359));
            for cmd in [Use, RepeatUse, Use] {
                press(&mut l, &mut w, &mut a, &p, cmd);
            }
            assert_eq!(a.journal.used[&359], 1);
            assert_eq!(
                a.pack.items.belt[0].unwrap().damage(),
                u16::from(mode != Creative)
            );
        }
    }
}

#[test]
fn powered_shears_cut_a_paid_or_creative_lead_before_the_coat() {
    for mode in [Survival, Creative] {
        let (mut life, mut world) = arena();
        let id = add(&mut life, Sheep, 0, -2);
        let (mut actor, player) = farmer(mode);
        let lead = Stack::one(420);
        actor.pack.items.belt[0] = Some(lead);
        press(&mut life, &mut world, &mut actor, &player, Use);
        assert_eq!(life.leads.len(), 1);
        let mut life = reload(&life);
        let at = [0, Y, -2];
        assert!(life.shear_outlet(&mut world, at));
        assert!(life.leads.is_empty());
        assert!(!mob(&life, id).form.shorn());
        assert_eq!(
            drops(&life),
            if mode == Survival { vec![lead] } else { vec![] }
        );
        let mut life = reload(&life);
        assert!(life.shear_outlet(&mut world, at));
        assert!(mob(&life, id).form.shorn());
        assert!(!life.shear_outlet(&mut world, at));
        let products = drops(&life);
        assert_eq!(
            products.iter().filter(|s| **s == lead).count(),
            usize::from(mode == Survival)
        );
        assert_eq!(products.iter().filter(|s| s.id == 35).count(), 1);
    }
}

#[test]
fn powered_shears_cut_all_escort_leads_once_at_the_holder() {
    let (mut life, mut world) = arena();
    let trader = add(&mut life, WanderingTrader, 0, -2);
    for x in [-4, 4] {
        let llama = add(&mut life, TraderLlama, x, -2);
        life.leads
            .push(leads::Link::escort(llama, trader, point(x, -2)));
    }
    let mut life = reload(&life);
    assert!(life.shear_outlet(&mut world, [0, Y, -2]));
    assert!(!life.shear_outlet(&mut world, [0, Y, -2]));
    assert!(life.leads.is_empty());
    assert_eq!(drops(&life), [Stack::one(420); 2]);
}

#[test]
fn powered_brush_chooses_the_first_overlapping_adult_in_section_order() {
    let (mut life, _) = arena();
    let near = add(&mut life, Armadillo, 0, -2);
    let across = add(&mut life, Armadillo, 0, -2);
    life.entities[1].at[0] = -0.1;
    assert!(life.brush_outlet([0, Y, -2]));
    assert!(mob(&life, across).form.armor().brushed);
    assert!(!mob(&life, near).form.armor().brushed);
    assert_eq!(drops(&life), [Stack::one(702)]);
}
