//! Point the live placement ray through a small pen. Check the hand, pack,
//! animal, visible pickups and journal separately after each transaction.
use super::*;
use Command::{EndMeal, RepeatUse, Use};
use Mode::{Creative, Survival};

mod bucket;
mod carry;
mod flight;
mod harvest;
mod juveniles;
mod meals;
mod mooshroom;
mod pond;
mod rainbow;
mod saddles;
mod toast;

fn farmer(mode: Mode) -> (Explorer, Player) {
    let (mut a, mut p) = player(7, 0);
    a.mode = mode;
    p.yaw = 0.;
    p.pitch = -0.4;
    (a, p)
}

fn press(l: &mut Life, w: &mut World, a: &mut Explorer, p: &Player, cmd: Command) {
    let target = crate::placement::target(w, p, a.pack.items.belt[p.slot]);
    let aim = Aim {
        feet: p.feet,
        direction: p.forward().into(),
        slot: p.slot,
        hit: target.map(|t| t.hit),
        can_place: target.is_some_and(|t| t.clear_of(p)),
    };
    l.act_from(w, a, aim, false, Some(cmd), Some(p));
}

fn drops(l: &Life) -> Vec<Stack> {
    l.entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) => Some(s),
            _ => None,
        })
        .collect()
}

fn saved(a: &Explorer) -> Explorer {
    serde_json::from_slice(&serde_json::to_vec(a).unwrap()).unwrap()
}

#[test]
fn each_dye_changes_once_and_one_shear_harvests_its_wool() {
    let (empty, mut w) = arena();
    w.set(0, Y, -3, Block::FenceGate);
    for mode in [Survival, Creative] {
        for (meta, color) in (0..16).zip((0u8..16).rev()) {
            let mut l = empty.clone();
            let (mut a, p) = farmer(mode);
            let tick = meta % 3;
            l.time = tick;
            let sheep = add(&mut l, Sheep, 0, -2);
            // Change away from a different initial color even on white.
            l.entities[0].paint(if color == 0 { 14 } else { 0 });
            let dye = Stack {
                count: 2,
                ..Stack::dye(meta as u8).unwrap()
            };
            a.pack.items.belt[0] = Some(dye);
            for cmd in [Use, RepeatUse, Use] {
                press(&mut l, &mut w, &mut a, &p, cmd);
                assert_eq!(mob(&l, sheep).form.coat(), color);
                assert_eq!(
                    a.pack.items.belt[0],
                    Some(Stack {
                        count: if mode == Survival { 1 } else { 2 },
                        ..dye
                    })
                );
                assert_eq!(a.journal.used[&dye.id], 1);
            }
            l = reload(&l);
            a.pack.items.belt[0] = Some(Stack {
                meta: 236,
                ..Stack::one(359)
            });
            press(&mut l, &mut w, &mut a, &p, Use);
            a = saved(&a);
            l = reload(&l);
            press(&mut l, &mut w, &mut a, &p, Use);
            let tool = a.pack.items.belt[0].unwrap();
            assert_eq!(tool.damage(), if mode == Survival { 237 } else { 236 });
            let opposite = Stack {
                count: 2,
                ..Stack::dye(15 - meta as u8).unwrap()
            };
            assert!(opposite.valid() && opposite != dye);
            a.pack.items.belt[0] = Some(opposite);
            press(&mut l, &mut w, &mut a, &p, Use);
            assert_eq!(a.pack.items.belt[0], Some(opposite));
            let wool = drops(&l);
            // First animal, ticks 0, 1 and 2 exercise all three quantities.
            assert_eq!(
                wool,
                [Stack {
                    id: 35,
                    meta: color.into(),
                    count: [2, 1, 3][tick as usize]
                }]
            );
            assert_eq!(a.journal.used[&dye.id], 1);
            assert_eq!(a.journal.used[&359], 1);
            assert!(
                l.entities
                    .iter()
                    .find(|e| e.id == sheep)
                    .unwrap()
                    .form
                    .shorn()
            );
            assert_eq!(
                mob(&l, sheep).form,
                Form::Wool {
                    dye: color,
                    shorn: true
                }
            );
            assert_eq!(w.get(0, Y, -3), Block::FenceGate);
            record(
                "ranch_dye",
                format!("{mode:?}/{meta}"),
                json!({
                    "item":dye.id,"dye":meta,"fleece":mob(&l,sheep).form.coat() | 16,"wool":wool[0],
                    "tool":tool.id,"damage":tool.damage(),"wear":tool.damage()-236,
                    "dye_uses":a.journal.used[&dye.id],"shear_uses":a.journal.used[&359]
                }),
            );
        }
    }
}

#[test]
fn containers_fill_in_the_hand_or_leave_one_overflow_product() {
    let (empty, mut w) = arena();
    w.set(0, Y, -3, Block::Dispenser);
    for (kind, id, count, product) in [
        (Cow, 325, 1, 335),
        (Goat, 325, 1, 335),
        (Mooshroom, 325, 1, 335),
        (Mooshroom, 281, 1, 282),
        (Mooshroom, 281, 2, 282),
    ] {
        for mode in [Survival, Creative] {
            for space in ["belt", "bag", "full"] {
                let mut l = empty.clone();
                let (mut a, mut p) = farmer(mode);
                p.slot = 5;
                add(&mut l, kind, 0, -2);
                if space != "belt" {
                    a.pack.items.belt.fill(Some(Stack::one(1)));
                }
                if space == "full" {
                    a.pack.items.bag.fill(Some(Stack::one(1)));
                }
                let input = Stack {
                    count,
                    ..Stack::one(id)
                };
                a.pack.items.belt[p.slot] = Some(input);
                let mut expected = a.pack.items.clone();
                let filled = Some(Stack::one(product));
                let mut overflow = Vec::new();
                if mode == Survival && count == 1 {
                    expected.belt[p.slot] = filled;
                } else {
                    if mode == Survival {
                        expected.belt[p.slot] = Some(Stack::one(id));
                    }
                    match space {
                        "belt" => expected.belt[0] = filled,
                        "bag" => expected.bag[0] = filled,
                        _ if mode == Creative => {}
                        _ => overflow.push(Stack::one(product)),
                    }
                }
                press(&mut l, &mut w, &mut a, &p, Use);
                let (tick, sound) = a.interaction.gesture(l.time).sound.unwrap();
                assert_eq!(tick, l.time);
                a = saved(&a);
                assert!(a.interaction.gesture(l.time).sound.is_none());
                l = reload(&l);
                for cmd in [RepeatUse, EndMeal] {
                    press(&mut l, &mut w, &mut a, &p, cmd);
                    assert_eq!(a.pack.items, expected);
                    assert_eq!(drops(&l), overflow);
                    assert_eq!(a.journal.used[&id], 1);
                    assert!(!a.interaction.eating());
                }
                record(
                    "ranch_container",
                    format!("{kind:?}/{id}/{count}/{mode:?}/{space}"),
                    json!({
                        "item":id,"hand":a.pack.items.belt[p.slot],"drops":drops(&l),"uses":a.journal.used[&id],
                        "product":product,"sound":sound,"slot":a.pack.items.belt.iter().chain(&a.pack.items.bag).position(|s|*s==filled)
                    }),
                );
            }
        }
    }
}

#[test]
fn cancelling_then_finishing_a_serving_returns_one_reusable_container() {
    let (empty, mut w) = arena();
    for (id, product) in [(281, 282), (325, 335)] {
        let mut l = empty.clone();
        let (mut a, mut p) = farmer(Survival);
        p.slot = 8;
        add(&mut l, Mooshroom, 0, -2);
        a.vitals.food = 10;
        a.poison = 140;
        a.pack.items.belt[p.slot] = Some(Stack::one(id));
        press(&mut l, &mut w, &mut a, &p, Use);
        for elapsed in [31, 32] {
            press(&mut l, &mut w, &mut a, &p, Command::Eat);
            assert!(a.interaction.eating());
            l.time += elapsed;
            press(&mut l, &mut w, &mut a, &p, EndMeal);
            let done = elapsed == 32;
            assert!(!a.interaction.eating());
            assert_eq!(
                a.pack.items.belt[p.slot],
                Some(Stack::one(if done { id } else { product }))
            );
            assert_eq!(
                a.journal.used.get(&product).copied().unwrap_or(0),
                u32::from(done)
            );
            assert_eq!(a.vitals.food, if done && product == 282 { 16 } else { 10 });
            assert_eq!(a.poison, if done && product == 335 { 0 } else { 140 });
        }
        press(&mut l, &mut w, &mut a, &p, Use);
        assert_eq!(a.journal.used[&id], 2);
        assert_eq!(a.pack.items.belt[p.slot], Some(Stack::one(product)));
        assert!(drops(&l).is_empty());
    }
}

#[test]
fn conversion_keeps_the_injured_animal_but_cancels_its_courtship_cue() {
    let (mut l, mut w) = arena();
    let (mut a, p) = farmer(Mode::Hardcore);
    let id = add(&mut l, Mooshroom, 0, -2);
    l.entities[0].health = 4;
    l.time = 599;
    l.environment.love.insert(id, 600);
    assert_eq!(l.courting_animals(&l.visible(p.feet)), [id]);
    a.pack.items.belt[0] = Some(Stack {
        meta: 237,
        ..Stack::one(359)
    });
    press(&mut l, &mut w, &mut a, &p, Use);
    l = reload(&l);
    assert!(l.courting_animals(&l.visible(p.feet)).is_empty());
    assert!(matches!(mob(&l, id).body, Body::Creature(Cow)));
    assert_eq!(mob(&l, id).health, 4);
    assert_eq!(
        drops(&l),
        [Stack {
            count: 5,
            ..Stack::one(40)
        }]
    );
    assert!(a.pack.items.belt[0].is_none());
    assert_eq!(a.journal.used[&359], 1);
}

#[test]
fn animal_interactions_cannot_open_a_gate_or_stock_a_device_behind_the_animal() {
    let (empty, mut w) = arena();
    for (body, id, meta) in [
        (Body::Young(Sheep), 351, 1),
        (Body::Young(Sheep), 721, 0),
        (Body::Young(Sheep), 351, 257),
        (Body::Young(Sheep), 351, 15),
        (Body::Young(Sheep), 359, 0),
        (Body::Young(Cow), 325, 0),
        (Body::Young(Mooshroom), 281, 0),
        (Body::Young(Mooshroom), 325, 0),
        (Body::Young(Mooshroom), 359, 0),
        (Body::Creature(Sheep), 351, 15),
        (Body::Creature(Sheep), 351, 257),
        (Body::Creature(Sheep), 721, 1),
        (Body::Creature(Cow), 359, 0),
        (Body::Creature(Cow), 281, 0),
    ] {
        for b in [Block::Dispenser, Block::FenceGate] {
            let mut l = empty.clone();
            let (mut a, p) = farmer(Survival);
            let behind = [0, Y, -3];
            w.set(0, Y, -3, b);
            l.machines.edit(&mut w, behind, [0., 0., -1.], [0, -1, 0]);
            l.entity(point(0, -2), body, 8);
            assert_eq!(p.target(&mut w).unwrap().cell.to_array(), behind);
            let tool = Some(Stack {
                meta,
                ..Stack::one(id)
            });
            a.pack.items.belt[0] = tool;
            press(&mut l, &mut w, &mut a, &p, Use);
            if id == 351 && meta == 15 {
                assert!(a.interaction.notice.is_none());
            }
            assert_eq!(l.entities.len(), 1);
            if id == 351 && meta == 1 {
                // Only red dye can change the lamb's white coat here.
                assert_eq!(a.pack.items.belt[0], None);
                assert_eq!(a.journal.used[&id], 1);
                assert_eq!(l.entities[0].form.coat(), 14);
            } else {
                assert_eq!(a.pack.items.belt[0], tool, "{body:?}, {id}");
                assert!(a.journal.used.is_empty());
                assert_eq!(l.entities[0].form.coat(), 0);
            }
            assert!(!w.get(0, Y, -3).is_open_gate());
            w.set(0, Y, -3, Block::Air);
            l.machines.edit(&mut w, behind, [0.; 3], [0, -1, 0]);
            assert!(l.machines.take_spills().is_empty());
        }
    }
}

#[test]
fn an_intervening_block_or_calf_still_prevents_milking_the_adult() {
    let (empty, mut w) = arena();
    for (front, pitch) in [
        (Block::Stone, -0.4),
        (Block::Dispenser, -0.4),
        (Block::FenceGate, -0.66),
        (Block::Air, -0.55),
    ] {
        let mut l = empty.clone();
        let (mut a, mut p) = farmer(Survival);
        let q = [
            0,
            Y + i32::from(matches!(front, Block::Stone | Block::Dispenser)),
            -1,
        ];
        w.set(0, q[1], -1, front);
        l.machines.edit(&mut w, q, [0., 0., -1.], [0, -1, 0]);
        p.pitch = pitch;
        if front == Block::Air {
            l.entity(point(0, -2), Body::Young(Cow), 10);
            add(&mut l, Cow, 0, -3);
        } else {
            assert_eq!(p.target(&mut w).unwrap().cell.to_array(), q);
            add(&mut l, Cow, 0, -2);
        }
        a.pack.items.belt[0] = Some(Stack::one(325));
        press(&mut l, &mut w, &mut a, &p, Use);
        assert_eq!(
            a.pack.items.belt[0],
            (front != Block::Dispenser).then(|| Stack::one(325))
        );
        assert_eq!(w.get(0, q[1], -1).is_open_gate(), front == Block::FenceGate);
        assert!(drops(&l).is_empty());
        w.set(0, q[1], -1, Block::Air);
        l.machines.edit(&mut w, q, [0.; 3], [0, -1, 0]);
        if front == Block::Dispenser {
            assert_eq!(l.machines.take_spills(), [(q, 325, 0, 1)]);
        }
    }
}

#[test]
fn either_saved_shorn_marker_blocks_new_wool_until_a_complete_graze() {
    let (empty, mut w) = arena();
    for (flag, recorded) in [(true, true), (true, false), (false, true)] {
        for interrupted in [false, true] {
            let mut l = empty.clone();
            w.set(0, Y - 1, -2, Block::Grass);
            let id = add(&mut l, Sheep, 0, -2);
            let mut old = serde_json::to_value(&l).unwrap();
            old["entities"][0].as_object_mut().unwrap().remove("form");
            old["entities"][0]["fleece"] = serde_json::json!(if flag { 30 } else { 14 });
            if recorded {
                old["environment"]["shorn"] = serde_json::json!([id]);
            }
            l = serde_json::from_value(old).unwrap();
            l.prepare_wool(true).unwrap();
            assert!(l.environment.legacy_shorn.is_empty());
            l = reload(&l);
            let (mut a, p) = farmer(Survival);
            assert_eq!(
                l.visible(p.feet)[0].form,
                Form::Wool {
                    dye: 14,
                    shorn: true
                }
            );
            let last = Some(Stack {
                meta: 237,
                ..Stack::one(359)
            });
            a.pack.items.belt[0] = last;
            press(&mut l, &mut w, &mut a, &p, Use);
            assert_eq!(a.pack.items.belt[0], last);
            assert!(drops(&l).is_empty());
            let mut lost = l.clone();
            lost.creature_loot(mob(&l, id), 0);
            assert!(matches!(
                drops(&lost).as_slice(),
                [Stack {
                    id: 423,
                    count: 1..=2,
                    meta: 0
                }]
            ));
            for t in 1..=67 {
                if t == 34 {
                    l = reload(&l);
                }
                if interrupted && t == 35 {
                    w.set(0, Y - 1, -2, Block::Stone);
                }
                if interrupted && t == 36 {
                    w.set(0, Y - 1, -2, Block::Grass);
                }
                l.tick(&mut w, &[point(9, 0)]);
            }
            assert_eq!(
                l.visible(p.feet)[0].form,
                Form::Wool {
                    dye: 14,
                    shorn: interrupted
                }
            );
            press(&mut l, &mut w, &mut a, &p, Use);
            assert_eq!(a.pack.items.belt[0], if interrupted { last } else { None });
            assert_eq!(drops(&l).len(), usize::from(!interrupted));
            assert!(drops(&l).iter().all(|s| s.id == 35 && s.meta == 14));
        }
    }
}
