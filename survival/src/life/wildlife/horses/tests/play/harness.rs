use super::*;
use Creature::HappyGhast;

fn harness(meta: u64) -> Stack {
    Stack {
        meta,
        ..Stack::one(708)
    }
}

fn use_item(l: &mut Life, w: &mut World, a: &mut Explorer, item: Stack) -> Option<Stack> {
    a.pack.items.belt[0] = Some(item);
    l.act(w, a, aim(FEET, PLACE), false, Some(Command::Use));
    a.pack.items.belt[0]
}

#[test]
fn only_living_adults_can_take_one_harness_and_it_isnt_armor() {
    let (mut l, mut w, mut a) = yard();
    let piece = harness(7);
    l.entity(PLACE, Body::Young(HappyGhast), 20);
    let id = l.next_id;
    assert_eq!(use_item(&mut l, &mut w, &mut a, piece), Some(piece));
    assert_eq!(l.horse_tack(id), None);
    l.entities[0].body = Body::Creature(HappyGhast);
    for other in [
        Stack::one(329),
        Stack::one(171),
        Stack::one(417),
        Stack::one(526),
        Stack::one(54),
    ] {
        assert_eq!(use_item(&mut l, &mut w, &mut a, other), Some(other));
        assert!(a.mount.is_none());
    }
    assert_eq!(use_item(&mut l, &mut w, &mut a, piece), None);
    let tack = l.horse_tack(id).unwrap();
    assert_eq!(tack.armor, Some(piece));
    assert_eq!(tack.saddle, None);
    assert_eq!(tack.material(), None);
    assert_eq!(tack.knockback_scale(), 1.);
    assert!(l.horses[&id].tamer.is_none());
    for k in [
        Creature::Horse,
        Creature::Strider,
        Creature::Nautilus,
        Creature::Camel,
        Creature::Llama,
    ] {
        assert_eq!(TackSlot::accepts_for(k, piece), None);
    }
    for bad in [harness(16), Stack { count: 2, ..piece }] {
        assert_eq!(TackSlot::accepts_for(HappyGhast, bad), None);
    }
    let mut p = Player::new(1);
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
    assert_eq!(a.station, Station::Closed);
    l.entities[0].health = 0;
    assert_eq!(
        use_item(&mut l, &mut w, &mut a, Stack::one(359))
            .unwrap()
            .damage(),
        0
    );
    assert_eq!(l.horse_tack(id), Some(tack));
}

#[test]
fn both_observers_see_the_original_color_after_reload_and_death_drops_it_once() {
    let (mut l, mut w, mut a) = yard();
    let mut b = Explorer {
        owner: 2,
        ..Explorer::default()
    };
    l.entity(PLACE, Body::Creature(HappyGhast), 20);
    let id = l.next_id;
    assert_eq!(use_item(&mut l, &mut w, &mut a, harness(13)), None);
    assert_eq!(
        use_item(&mut l, &mut w, &mut b, harness(6)),
        Some(harness(6))
    );
    (l, a) = checkpoint(&l, &a);
    assert!(l.valid_horses());
    let visible = l.visible(FEET);
    for (viewer, peer) in [(&a, &b), (&b, &a)] {
        let mut view = l.horse_view(FEET, &visible, viewer, [peer]);
        assert!(view.valid(&visible, viewer, 1));
        assert_eq!(view.animal(id).unwrap().tack.armor, Some(harness(13)));
        for other in [Stack::one(171), Stack::one(417), harness(16)] {
            view.animals[0].tack.armor = Some(other);
            assert!(!view.valid(&visible, viewer, 1));
        }
    }
    let (mut malformed, _) = checkpoint(&l, &a);
    malformed.horses.get_mut(&id).unwrap().tamer = Some(123);
    assert!(!malformed.valid_horses());
    malformed.horses.get_mut(&id).unwrap().tamer = None;
    malformed.entities[0].body = Body::Young(HappyGhast);
    assert!(!malformed.valid_horses());
    l.entities[0].health = 0;
    l.tick(&mut w, &[FEET]);
    (l, a) = checkpoint(&l, &a);
    l.tick(&mut w, &[FEET]);
    assert_eq!(a.pack.items.belt[0], None);
    assert_eq!(drops(&l, harness(13)), 1);
    assert_eq!(drops(&l, harness(6)), 0);
    assert!(l.horse_tack(id).is_none());
}

#[test]
fn shears_return_one_colored_harness_and_wear_once_in_survival() {
    for mode in [Mode::Survival, Mode::Creative] {
        let (mut l, mut w, mut a) = yard();
        a.mode = mode;
        l.entity(PLACE, Body::Creature(HappyGhast), 20);
        let piece = harness(15);
        assert_eq!(
            use_item(&mut l, &mut w, &mut a, piece),
            (mode == Mode::Creative).then_some(piece)
        );
        a.pack.items.belt[0] = Some(Stack::one(359));
        for _ in 0..2 {
            l.act(&mut w, &mut a, aim(FEET, PLACE), false, Some(Command::Use));
            assert_eq!(drops(&l, piece), 1);
            assert_eq!(
                a.pack.items.belt[0].unwrap().damage(),
                if mode == Mode::Creative { 0 } else { 1 }
            );
        }
        assert!(l.valid_horses());
    }
}

#[test]
fn a_dispenser_ejects_extra_harnesses_and_never_equips_a_juvenile() {
    for young in [true, false] {
        let (mut l, mut w, _) = yard();
        let device = [-1, 109, -1];
        let button = [-2, 109, -1];
        let body = if young {
            Body::Young(HappyGhast)
        } else {
            Body::Creature(HappyGhast)
        };
        l.entity([if young { 0.6 } else { 2.25 }, 109., -0.5], body, 20);
        let id = l.next_id;
        for (p, block) in [(device, Block::Dispenser), (button, Block::StoneButton)] {
            l.change(&mut w, p, block);
            l.machines.edit(&mut w, p, [1., 0., 0.], [0, -1, 0]);
        }
        for s in [harness(0), harness(10)] {
            assert!(l.machines.load_dispenser(&mut w, device, s.id, s.meta, 1));
            assert!(l.machines.interact(&mut w, button, l.time));
            for _ in 0..50 {
                l.time += 1;
                l.step_machines(&mut w, &[FEET]);
            }
        }
        assert_eq!(
            l.horse_tack(id).and_then(|t| t.armor),
            (!young).then_some(harness(0))
        );
        assert_eq!(drops(&l, harness(0)), usize::from(young));
        assert_eq!(drops(&l, harness(10)), 1);
        assert!(l.valid_horses());
    }
}
