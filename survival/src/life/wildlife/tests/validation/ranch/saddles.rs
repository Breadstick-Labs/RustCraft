use super::*;

#[test]
fn hand_shears_drop_one_saddle_even_with_a_full_pack() {
    let (empty, mut w) = arena();
    for mode in [Survival, Creative] {
        let mut l = empty.clone();
        let (mut a, p) = farmer(mode);
        let id = add(&mut l, Pig, 0, -2);
        l.entities[0].fleece = 34;
        l.saddles.insert(id, None);
        l = reload(&l);
        assert!(!l.shear_outlet(&mut w, [0, Y, -2]));
        a.pack.items.belt.fill(Some(Stack::one(1)));
        a.pack.items.bag.fill(Some(Stack::one(1)));
        a.pack.items.belt[0] = Some(Stack::one(359));
        for cmd in [Use, RepeatUse, Use] {
            press(&mut l, &mut w, &mut a, &p, cmd);
            assert!(a.mount.is_none());
            assert_eq!(
                a.pack.items.belt[0].unwrap().damage(),
                u16::from(mode == Survival)
            );
            assert_eq!(a.journal.used[&359], 1);
            assert!(!l.saddles.contains_key(&id));
            assert_eq!(drops(&l), [Stack::one(329)]);
            assert!(
                l.visible(p.feet)
                    .iter()
                    .any(|e| e.id == id && matches!(e.body, Body::Creature(Pig)) && e.fleece == 34)
            );
            l = reload(&l);
            a = saved(&a);
        }
    }
}

#[test]
fn only_an_empty_saddle_can_be_removed_and_equipped_again() {
    let (mut l, mut w) = arena();
    let (mut rider, p) = farmer(Survival);
    let (mut other, _) = player(27, 0);
    let id = add(&mut l, Pig, 0, -2);
    rider.pack.items.belt[0] = Some(Stack::one(329));
    press(&mut l, &mut w, &mut rider, &p, Use);
    assert_eq!(l.saddles[&id], None);
    assert!(rider.pack.items.belt[0].is_none());
    w.set(0, Y + 2, -2, Block::Stone);
    press(&mut l, &mut w, &mut rider, &p, Use);
    assert!(rider.mount.is_none());
    w.set(0, Y + 2, -2, Block::Air);
    press(&mut l, &mut w, &mut rider, &p, Use);
    rider = saved(&rider);
    l = reload(&l);
    other.pack.items.belt[0] = Some(Stack::one(359));
    press(&mut l, &mut w, &mut other, &p, Use);
    l.validate_ride(&mut rider);
    assert!(matches!(rider.mount,Some(Ride::Pig(n)) if n==id));
    assert!(other.mount.is_none() && drops(&l).is_empty());
    assert_eq!(other.pack.items.belt[0], Some(Stack::one(359)));
    press(&mut l, &mut w, &mut rider, &p, Command::Dismount);
    assert!(rider.mount.is_none());
    press(&mut l, &mut w, &mut other, &p, Use);
    assert_eq!(drops(&l), [Stack::one(329)]);
    other.pack.items.belt[0] = Some(Stack::one(329));
    press(&mut l, &mut w, &mut other, &p, Use);
    assert_eq!(l.saddles[&id], None);
    l.entities[0].health = 0;
    l = reload(&l);
    for _ in 0..2 {
        l.tick(&mut w, &[]);
        assert_eq!(drops(&l).iter().filter(|s| s.id == 329).count(), 2);
        assert!(!l.saddles.contains_key(&id));
    }
}
