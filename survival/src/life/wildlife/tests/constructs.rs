use super::*;
use Creature::{CopperGolem, IronGolem, SnowGolem};

const HEAD: Cell = [15, Y + 3, 0];

fn offset(mut p: Cell, axis: usize, n: i32) -> Cell {
    p[axis] += n;
    p
}

fn place(w: &mut World, [x, y, z]: Cell, b: Block) {
    w.set(x, y, z, b);
}

#[test]
fn iron_frame_has_four_clear_corners_in_every_orientation_and_needs_a_carved_head() {
    let (mut l, mut w) = arena();
    for axis in 0..3 {
        for arm in (0..3).filter(|&x| x != axis) {
            for d in [-1, 1] {
                let middle = offset(HEAD, axis, d);
                let foot = offset(HEAD, axis, d * 2);
                let parts = [
                    middle,
                    foot,
                    offset(middle, arm, -1),
                    offset(middle, arm, 1),
                ];
                for p in parts {
                    place(&mut w, p, Block::IronBlock);
                }
                place(&mut w, HEAD, Block::Pumpkin);
                assert!(!l.construct_golem(&mut w, HEAD, false));
                place(
                    &mut w,
                    HEAD,
                    if d == 1 {
                        Block::JackOLantern
                    } else {
                        Block::CarvedPumpkin
                    },
                );
                for row in [HEAD, foot] {
                    for side in [-1, 1] {
                        let p = offset(row, arm, side);
                        place(&mut w, p, Block::Water);
                        assert!(!l.construct_golem(&mut w, HEAD, false));
                        place(&mut w, p, Block::Air);
                        assert!(parts.iter().all(|&q| at(&mut w, q) == Block::IronBlock));
                    }
                }
                assert!(l.construct_golem(&mut w, HEAD, false));
                assert!(!l.construct_golem(&mut w, HEAD, false));
                assert!(parts.iter().all(|&q| at(&mut w, q) == Block::Air));
                let e = l.entities.last().unwrap();
                assert!(matches!(e.body, Body::Creature(IronGolem)));
                assert_eq!((e.health, e.fleece), (100, 16));
                assert_eq!(e.at.map(|x| x.floor() as i32), foot);
            }
        }
    }
    assert_eq!(l.entities.len(), 12);
}

#[test]
fn copper_cast_has_all_finishes_and_snow_precedes_copper_when_both_fit() {
    let (mut l, mut w) = arena();
    for axis in 0..3 {
        for d in [-1, 1] {
            for stage in 0..4 {
                for waxed in [true, false] {
                    let base = offset(HEAD, axis, d);
                    let mut patina = Block::CopperBlock.patina().unwrap();
                    patina.stage = stage;
                    patina.waxed = waxed;
                    place(
                        &mut w,
                        base,
                        Block::CopperBlock.with_patina(patina).unwrap(),
                    );
                    place(&mut w, HEAD, Block::carved_pumpkin(stage));
                    assert!(l.construct_golem(&mut w, HEAD, false));
                    let b = at(&mut w, base);
                    patina.waxed = false;
                    assert_eq!(
                        (b.launch_id(), b.patina(), b.chest_turn()),
                        (241, Some(patina), stage)
                    );
                    let e = l.entities.last().unwrap();
                    assert!(matches!(e.body, Body::Creature(CopperGolem)));
                    assert_eq!(e.fleece, stage);
                    assert_eq!(e.at.map(|x| x.floor() as i32), HEAD);
                    place(&mut w, base, Block::Air);
                }
            }
            let rival = offset(HEAD, (axis + 1) % 3, 1);
            place(&mut w, rival, Block::CopperBlock);
            for n in [d, d * 2] {
                place(&mut w, offset(HEAD, axis, n), Block::Snow);
            }
            assert!(l.construct_golem(&mut w, HEAD, true));
            assert!(matches!(
                l.entities.last().unwrap().body,
                Body::Creature(SnowGolem)
            ));
            assert_eq!(at(&mut w, rival), Block::CopperBlock);
            place(&mut w, rival, Block::Air);
        }
    }
    assert_eq!(l.entities.len(), 54);
}

#[test]
fn mixed_patina_join_retains_the_neighbor_inventory_without_wax() {
    let (mut l, mut w) = arena();
    let base = offset(HEAD, 1, -1);
    let q = offset(base, 0, 1);
    place(&mut w, base, Block::WaxedOxidizedCopper);
    place(
        &mut w,
        q,
        Block::CopperChest
            .with_patina(Block::WaxedExposedCopper.patina().unwrap())
            .unwrap()
            .chest_pose(0, 0),
    );
    l.environment.chests.entry(q).or_insert([None; 27])[3] = Some(Stack::one(265));
    place(&mut w, HEAD, Block::CarvedPumpkin);
    assert!(l.construct_golem(&mut w, HEAD, false));
    assert_eq!(l.entities.len(), 1);
    assert_eq!(l.entities[0].fleece, 3);
    let b = at(&mut w, base);
    assert_eq!(b.patina(), Block::ExposedCopper.patina());
    assert_eq!(b.chest_partner(base), Some((q, at(&mut w, q))));
    assert_eq!(l.environment.chests[&q][3], Some(Stack::one(265)));
}

#[test]
fn powered_dispenser_commits_only_complete_frames_and_ejects_unsuitable_heads() {
    for (id, ok) in [(4256, true), (86, false), (91, false)] {
        let (mut l, mut w) = arena();
        let device = offset(HEAD, 0, -1);
        let button = offset(HEAD, 0, -2);
        for (p, b) in [(device, Block::Dispenser), (button, Block::StoneButton)] {
            l.change(&mut w, p, b);
            l.machines.edit(&mut w, p, [1., 0., 0.], [0, -1, 0]);
        }
        for n in [-1, -2] {
            place(&mut w, offset(HEAD, 1, n), Block::Snow);
        }
        assert!(l.machines.load_dispenser(&mut w, device, id, 0, 1));
        assert!(l.machines.interact(&mut w, button, 0));
        ticks(&mut l, &mut w, point(1, 0), 7);
        assert_eq!(l.entities.len(), 1, "{id}");
        if ok {
            assert!(matches!(l.entities[0].body, Body::Creature(SnowGolem)));
        } else {
            assert!(matches!(l.entities[0].body,Body::Drop(s) if s==Stack::one(id)));
        }
        assert_eq!(
            at(&mut w, offset(HEAD, 1, -1)),
            if ok { Block::Air } else { Block::Snow }
        );
    }
}

#[test]
fn iron_repairs_are_live_targeted_capped_and_project_only_visible_cracks() {
    let (mut l, mut w) = arena();
    let (mut a, p) = player(7, 0);
    l.spawn_creature(point(0, -2), IronGolem);
    l.entities[0].fleece = 16;
    for (hp, cracks) in [
        (100, 0),
        (75, 0),
        (74, 1),
        (50, 1),
        (49, 2),
        (25, 2),
        (24, 3),
        (1, 3),
    ] {
        l.entities[0].health = hp;
        assert_eq!(l.visible(p.feet)[0].fleece, cracks);
        assert_eq!(l.entities[0].fleece, 16);
    }
    l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    let gaze = Aim {
        feet: p.feet,
        ..aim(0.)
    };
    for hp in [26, 51, 76, 100, 100] {
        let prior = l.entities[0].health;
        a.pack.items.belt[0] = Some(Stack::one(265));
        l.act(&mut w, &mut a, gaze, false, Some(Command::Use));
        assert_eq!(l.entities[0].health, hp);
        assert_eq!(a.pack.items.belt[0].is_some(), prior == 100);
    }
    l.entities[0].health = 3;
    a.mode = crate::progress::Mode::Creative;
    l.act(&mut w, &mut a, gaze, false, Some(Command::Use));
    assert_eq!(l.entities[0].health, 28);
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(265)));
    l.entities[0].health = 0;
    assert!(!l.pet_use(&mut a, 0, 0, 265));
}

#[test]
fn golems_drop_only_their_materials_and_never_experience() {
    for kind in [IronGolem, CopperGolem, SnowGolem] {
        for looting in [0, 3] {
            let mut bounds = (u8::MAX, 0);
            let mut flowers = 0;
            for time in 0..256 {
                let mut l = Life {
                    time,
                    ..Life::default()
                };
                l.spawn_creature(point(0, 0), kind);
                let e = l.entities.pop().unwrap();
                l.creature_loot(&e, looting);
                let mut units = 0;
                for drop in l.entities {
                    let Body::Drop(s) = drop.body else { panic!() };
                    assert!(s.valid());
                    if kind == IronGolem && s.id == 250 {
                        assert_eq!(s.meta, farming::POPPY.meta);
                        flowers = flowers.max(s.count);
                    } else {
                        assert_eq!(
                            s.id,
                            match kind {
                                IronGolem => 265,
                                CopperGolem => 605,
                                _ => 332,
                            }
                        );
                        units += s.count;
                    }
                }
                bounds = (bounds.0.min(units), bounds.1.max(units));
                assert_eq!(crate::encounter::Encounter::creature_xp(kind, time), 0);
            }
            assert_eq!(
                bounds,
                match kind {
                    IronGolem => (3, 5),
                    CopperGolem => (1, 3 + looting),
                    _ => (0, 15),
                }
            );
            assert_eq!(flowers, if kind == IronGolem { 2 } else { 0 });
        }
    }
}

#[test]
fn ordinary_use_consumes_one_head_or_one_shear_action_and_never_spends_twice() {
    for (head, held) in [(Block::Air, 91), (Block::Air, 4256), (Block::Pumpkin, 359)] {
        let (mut l, mut w) = arena();
        let mut a = Explorer::default();
        let top = offset(HEAD, 1, -1);
        for p in [
            top,
            offset(top, 1, -1),
            offset(top, 0, -1),
            offset(top, 0, 1),
        ] {
            place(&mut w, p, Block::IronBlock);
        }
        place(&mut w, HEAD, head);
        let gaze = Aim {
            feet: [15.5, (Y + 2) as f32, -2.5],
            direction: [0., -0.2, 1.],
            slot: 0,
            hit: Some(if held == 359 {
                (HEAD, offset(HEAD, 2, -1))
            } else {
                (top, HEAD)
            }),
            can_place: true,
        };
        a.pack.items.belt[0] = Some(Stack::one(held));
        l.act(&mut w, &mut a, gaze, false, Some(Command::Use));
        assert_eq!(
            l.entities
                .iter()
                .filter(|e| matches!(e.body, Body::Creature(IronGolem)))
                .count(),
            1,
            "{held}"
        );
        assert_eq!(at(&mut w, HEAD), Block::Air);
        if held == 359 {
            assert!(
                l.entities
                    .iter()
                    .any(|e| matches!(e.body,Body::Drop(s) if s.id==361 && s.count==4))
            );
            assert_ne!(a.pack.items.belt[0], Some(Stack::one(held)));
        } else {
            assert!(a.pack.items.belt[0].is_none());
        }
    }
}

#[test]
fn an_unavailable_corner_above_the_ceiling_cannot_count_as_air() {
    let (mut l, mut w) = arena();
    let ceiling = w.max_y() - 1;
    let head = [15, ceiling - 1, 0];
    let top = offset(head, 0, 1);
    for p in [
        top,
        offset(top, 1, -1),
        offset(top, 1, 1),
        offset(top, 0, 1),
    ] {
        place(&mut w, p, Block::IronBlock);
    }
    // An unavailable corner is only possible when an arm is itself
    // outside the world. A complete sideways T at the last row still fits.
    assert!(l.construct_golem(&mut w, head, true));
    let invalid = offset(head, 1, 1);
    for p in [top, offset(top, 1, 1), offset(invalid, 0, 2)] {
        place(&mut w, p, Block::IronBlock);
    }
    assert!(!l.construct_golem(&mut w, invalid, true));
    assert!(!l.construct_golem(&mut w, offset(invalid, 1, 1), true));
    assert_eq!(l.entities.len(), 1);
}
