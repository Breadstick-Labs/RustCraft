use super::*;
use Block::*;

const DRAWS: [(Block, Block, u16); 7] = [
    (Water, Air, 326),
    (Lava, Air, 327),
    (WetStoneStairsNorth, StoneStairsNorth, 326),
    (PowderSnow, Air, 652),
    (CauldronFull, Cauldron, 326),
    (LavaCauldron, Cauldron, 327),
    (PowderCauldronFull, Cauldron, 652),
];

fn empty(count: u8) -> Stack {
    Stack {
        count,
        ..Stack::one(325)
    }
}

fn equip(a: &mut Explorer, slot: usize, count: u8, full: bool) {
    if full {
        let filler = Some(Stack {
            count: 64,
            ..Stack::one(4)
        });
        a.pack.items.belt.fill(filler);
        a.pack.items.bag.fill(filler);
    }
    a.pack.items.belt[slot] = Some(empty(count));
}

#[test]
fn draws_keep_the_remainder_selected_and_deliver_one_filled_bucket_across_reload() {
    let (mut w, p) = scene(Generator::CURRENT);
    for (before, after, id) in DRAWS {
        for (count, full) in [
            (1, false),
            (1, true),
            (2, false),
            (2, true),
            (16, false),
            (16, true),
        ] {
            let mut life = Life::default();
            let mut a = Explorer::default();
            equip(&mut a, p.slot, count, full);
            let mut expected = a.pack.items.clone();
            let product = Stack::one(id);
            if count == 1 {
                expected.belt[p.slot] = Some(product);
            } else {
                expected.belt[p.slot] = Some(empty(count - 1));
                if !full {
                    expected.belt[0] = Some(product);
                }
            }
            w.set(0, 116, -2, before);
            let aim = look(&mut w, &p, &a);
            assert_eq!(aim.hit.unwrap().0, SITE, "{before:?}");
            let out = life.act_from(&mut w, &mut a, aim, false, Some(Command::Use), Some(&p));
            assert_eq!(out.changed, Some(SITE), "{before:?}");
            assert_eq!(w.get(0, 116, -2), after);
            let bytes = serde_json::to_vec(&(life, a)).unwrap();
            let (life, a): (Life, Explorer) = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(a.journal.used[&325], 1);
            assert_eq!(a.pack.items, expected, "{before:?} {count} {full}");
            let overflow = count > 1 && full;
            assert_eq!(life.entities.len(), usize::from(overflow));
            if overflow {
                let e = &life.entities[0];
                assert!(matches!(e.body, Body::Drop(s) if s == product));
                assert_eq!(e.at, p.feet);
            }
        }
    }
}

#[test]
fn creative_keeps_the_stack_and_takes_one_sample_per_fluid_without_drops() {
    let (mut w, p) = scene(Generator::CURRENT);
    for full in [false, true] {
        let mut life = Life::default();
        let mut a = Explorer::default();
        a.mode = Mode::Creative;
        equip(&mut a, p.slot, 16, full);
        for (before, after, _) in DRAWS {
            w.set(0, 116, -2, before);
            let aim = look(&mut w, &p, &a);
            life.act_from(&mut w, &mut a, aim, false, Some(Command::Use), Some(&p));
            assert_eq!(w.get(0, 116, -2), after);
            assert_eq!(a.pack.items.belt[p.slot], Some(empty(16)));
            assert!(life.entities.is_empty());
        }
        for id in [326, 327, 652] {
            let items = &a.pack.items;
            assert_eq!(
                items
                    .belt
                    .iter()
                    .chain(&items.bag)
                    .flatten()
                    .filter(|s| s.id == id)
                    .count(),
                usize::from(!full)
            );
        }
    }
}

#[test]
fn refused_draws_leave_the_source_and_hand_untouched() {
    let (mut w, p) = scene(Generator::CURRENT);
    let invalid = [
        empty(0),
        empty(17),
        Stack {
            meta: 1,
            ..empty(2)
        },
    ];
    for (before, hand) in DRAWS
        .into_iter()
        .flat_map(|(before, _, _)| invalid.map(|s| (before, s)))
        .chain([FlowingWater, FlowingLava, CauldronTwo, PowderCauldronTwo].map(|b| (b, empty(16))))
    {
        let mut life = Life::default();
        let mut a = Explorer::default();
        a.pack.items.belt[p.slot] = Some(hand);
        let original = a.pack.items.clone();
        w.set(0, 116, -2, before);
        let aim = look(&mut w, &p, &a);
        let out = life.act_from(&mut w, &mut a, aim, false, Some(Command::Use), Some(&p));
        assert_eq!(out.changed, None, "{before:?} {hand:?}");
        assert_eq!(w.get(0, 116, -2), before);
        assert_eq!(a.pack.items, original);
        assert!(a.journal.used.is_empty() && life.entities.is_empty());
    }
}

#[test]
fn stacked_milking_and_cube_capture_conserve_the_product_even_with_no_space() {
    use Creature::*;
    let (mut w, p) = scene(Generator::CURRENT);
    let aim = Aim {
        feet: p.feet,
        direction: p.forward().into(),
        slot: p.slot,
        hit: None,
        can_place: false,
    };
    let wool = Stack {
        meta: 14,
        ..Stack::one(35)
    };
    for kind in [Cow, Mooshroom, Goat, SulfurCube] {
        for full in [false, true] {
            let mut life = Life::default();
            let mut a = Explorer::default();
            life.entity([0.5, 116., -1.5], Body::Creature(kind), 5);
            let capture = kind == SulfurCube;
            if capture {
                a.pack.items.belt[p.slot] = Some(wool);
                life.act_from(&mut w, &mut a, aim, false, Some(Command::Use), Some(&p));
                assert_eq!(a.pack.items.belt[p.slot], None);
            }
            let forged = Stack {
                meta: 1,
                ..empty(16)
            };
            a.pack.items.belt[p.slot] = Some(forged);
            life.act_from(&mut w, &mut a, aim, false, Some(Command::Use), Some(&p));
            assert_eq!(a.pack.items.belt[p.slot], Some(forged));
            assert!(!a.journal.used.contains_key(&325));
            assert_eq!(life.entities.len(), 1);

            equip(&mut a, p.slot, 16, full);
            life.act_from(&mut w, &mut a, aim, false, Some(Command::Use), Some(&p));
            let bytes = serde_json::to_vec(&(life, a)).unwrap();
            let (life, a): (Life, Explorer) = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(a.pack.items.belt[p.slot], Some(empty(15)), "{kind:?}");
            assert_eq!(a.journal.used[&325], 1);
            assert_eq!(
                life.entities.len(),
                usize::from(!capture) + usize::from(full)
            );
            let filled = if full {
                let Body::Drop(s) = life.entities.last().unwrap().body else {
                    panic!("missing {kind:?} overflow")
                };
                s
            } else {
                a.pack.items.belt[0].unwrap()
            };
            if capture {
                assert_eq!(filled.sulfur_cube(), Some((5, Some(wool))));
            } else {
                assert_eq!(filled, Stack::one(335));
            }
        }
    }
}

#[test]
fn creative_samples_match_contents_even_in_the_bag_and_still_give_feedback() {
    use crate::life::{ActionSound, Feedback};
    let (mut w, p) = scene(Generator::CURRENT);
    let draw = Some((Feedback::DrewWater, ActionSound::DrawWater));
    let pour = Some((Feedback::PouredWater, ActionSound::PourWater));
    let draw_lava = Some((Feedback::DrewLava, ActionSound::DrawLava));
    let pour_lava = Some((Feedback::PouredLava, ActionSound::PourLava));
    for (before, hand, after, product, feedback) in [
        (Cauldron, 326, CauldronFull, 325, pour),
        (Cauldron, 327, LavaCauldron, 325, pour_lava),
        (Cauldron, 652, PowderCauldronFull, 325, None),
        (Cauldron, 373, CauldronOne, 374, pour),
        (CauldronOne, 373, CauldronTwo, 374, pour),
        (CauldronOne, 374, Cauldron, 373, draw),
        (Water, 374, Water, 373, draw),
        (Water, 325, Air, 326, draw),
        (Lava, 325, Air, 327, draw_lava),
        (CauldronFull, 325, Cauldron, 326, draw),
        (LavaCauldron, 325, Cauldron, 327, draw_lava),
        (PowderCauldronFull, 325, Cauldron, 652, None),
    ] {
        for (full, duplicate) in [(false, false), (false, true), (true, false)] {
            let mut life = Life::default();
            let mut a = Explorer::default();
            a.mode = Mode::Creative;
            equip(&mut a, p.slot, 16, full);
            if hand != 325 {
                a.pack.items.belt[p.slot] = Some(Stack::one(hand));
            }
            if duplicate {
                a.pack.items.bag[0] = Some(Stack {
                    count: if matches!(product, 325 | 374) { 3 } else { 1 },
                    ..Stack::one(product)
                });
            } else if !full && product == 373 {
                // A potion shares the bottle ID but has different contents.
                a.pack.items.bag[0] = Some(Stack {
                    meta: 8236,
                    ..Stack::one(373)
                });
            }
            let mut expected = a.pack.items.clone();
            if !full && !duplicate {
                expected.belt[0] = Some(Stack::one(product));
            }
            w.set(0, 116, -2, before);
            let aim = look(&mut w, &p, &a);
            let out = life.act_from(&mut w, &mut a, aim, false, Some(Command::Use), Some(&p));
            assert_eq!(out.changed, (before != after).then_some(SITE));
            assert_eq!(w.get(0, 116, -2), after);
            assert_eq!(a.journal.used[&hand], 1);
            assert_eq!(
                a.pack.items, expected,
                "{before:?} {hand} {full} {duplicate}"
            );
            assert!(life.entities.is_empty());
            assert_eq!(a.interaction.message(life.time), feedback.map(|f| f.0));
            assert_eq!(
                a.interaction.gesture(life.time).sound,
                feedback.map(|f| (life.time, f.1))
            );
        }
    }
}

#[test]
fn creative_distinguishes_repeat_captures_from_milk_samples_without_dropping_either() {
    use crate::life::{ActionSound, Feedback};
    let (mut w, p) = scene(Generator::CURRENT);
    let aim = Aim {
        feet: p.feet,
        direction: p.forward().into(),
        slot: p.slot,
        hit: None,
        can_place: false,
    };
    for kind in [Creature::Cow, Creature::SulfurCube] {
        let capture = kind == Creature::SulfurCube;
        for full in [false, true] {
            let mut life = Life::default();
            let mut a = Explorer::default();
            a.mode = Mode::Creative;
            equip(&mut a, p.slot, 16, full);
            if !full {
                a.pack.items.bag[0] = Some(Stack::one(if capture { 523 } else { 335 }));
            }
            let mut expected = a.pack.items.clone();
            for i in 0..2 {
                if capture || i == 0 {
                    life.entity([0.5, 116., -1.5], Body::Creature(kind), 8);
                }
                life.time += 50;
                life.act_from(&mut w, &mut a, aim, false, Some(Command::Use), Some(&p));
                if capture && !full {
                    expected.belt[i] = Some(Stack::one(523));
                } else if !capture {
                    assert_eq!(a.interaction.message(life.time), Some(Feedback::Milked));
                    assert_eq!(
                        a.interaction.gesture(life.time).sound,
                        Some((life.time, ActionSound::FillMilk))
                    );
                }
                assert_eq!(a.pack.items, expected);
                assert_eq!(life.entities.len(), usize::from(!capture));
            }
            assert_eq!(a.journal.used[&325], 2);
        }
    }
}
