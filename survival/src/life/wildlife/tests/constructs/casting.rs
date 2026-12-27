use super::*;
use rustcraft_voxel::Patina;

fn finishes() -> impl Iterator<Item = Patina> {
    (0..4).flat_map(|stage| [false, true].map(|waxed| Patina { stage, waxed }))
}

#[test]
fn a_cast_pair_uses_the_lighter_finish_and_needs_two_waxed_halves() {
    let (_, mut w) = arena();
    let base = offset(HEAD, 1, -1);
    for side in [-1, 1] {
        let q = offset(base, 0, side);
        for source in finishes() {
            for neighbor in finishes() {
                let mut l = Life::default();
                place(
                    &mut w,
                    base,
                    Block::CopperBlock.with_patina(source).unwrap(),
                );
                place(
                    &mut w,
                    q,
                    Block::CopperChest
                        .with_patina(neighbor)
                        .unwrap()
                        .chest_pose(0, 0),
                );
                l.environment.chests.entry(q).or_insert([None; 27])[3] = Some(Stack::one(265));
                place(&mut w, HEAD, Block::CarvedPumpkin);
                assert!(l.construct_golem(&mut w, HEAD, false));
                let b = at(&mut w, base);
                let expected = Patina {
                    stage: source.stage.min(neighbor.stage),
                    waxed: source.waxed && neighbor.waxed,
                };
                assert_eq!(b.patina(), Some(expected));
                assert_eq!(b.chest_partner(base), Some((q, at(&mut w, q))));
                assert_eq!(l.entities.len(), 1);
                assert_eq!(l.entities[0].form.coat(), source.stage);
                assert_eq!(l.environment.chests[&q][3], Some(Stack::one(265)));
            }
        }
        place(&mut w, q, Block::Air);
    }
}

#[test]
fn copper_heads_follow_the_placer_even_in_sideways_and_inverted_frames() {
    let (_, mut w) = arena();
    for axis in 0..3 {
        for d in [-1, 1] {
            let base = offset(HEAD, axis, d);
            for source in finishes() {
                for held in [91, 4256] {
                    for (turn, direction) in
                        [[0., 0., 1.], [-1., 0., 0.], [0., 0., -1.], [1., 0., 0.]]
                            .into_iter()
                            .enumerate()
                    {
                        let mut l = Life::default();
                        let mut a = Explorer::default();
                        place(
                            &mut w,
                            base,
                            Block::CopperBlock.with_patina(source).unwrap(),
                        );
                        a.pack.items.belt[0] = Some(Stack::one(held));
                        l.act(
                            &mut w,
                            &mut a,
                            Aim {
                                feet: [15.5, (Y + 2) as f32, -2.5],
                                direction,
                                slot: 0,
                                hit: Some((base, HEAD)),
                                can_place: true,
                            },
                            false,
                            Some(Command::Use),
                        );
                        assert!(a.pack.items.belt[0].is_none());
                        let b = at(&mut w, base);
                        assert_eq!(
                            (b.launch_id(), b.chest_turn(), b.patina()),
                            (241, turn as u8, Some(source))
                        );
                        assert_eq!(l.entities[0].form.coat(), source.stage);
                        assert_eq!(l.entities[0].at.map(|x| x.floor() as i32), HEAD);
                    }
                }
            }
            place(&mut w, base, Block::Air);
        }
    }
}

#[test]
fn dispenser_casts_face_north_and_only_accept_carved_pumpkins() {
    for axis in 0..3 {
        for d in [-1, 1] {
            for id in [91, 4256] {
                let (mut l, mut w) = arena();
                let device = offset(HEAD, axis, d);
                let button = offset(device, axis, d);
                let base = offset(HEAD, (axis + 1) % 3, 1);
                let mut direction = [0.; 3];
                direction[axis] = -d as f32;
                for (p, b) in [(device, Block::Dispenser), (button, Block::StoneButton)] {
                    l.change(&mut w, p, b);
                    l.machines.edit(&mut w, p, direction, [0, -1, 0]);
                }
                place(&mut w, base, Block::WaxedWeatheredCopper);
                assert!(l.machines.load_dispenser(&mut w, device, id, 0, 1));
                assert!(l.machines.interact(&mut w, button, 0));
                ticks(&mut l, &mut w, point(1, 0), 7);
                assert_eq!(l.entities.len(), 1);
                let b = at(&mut w, base);
                if id == 4256 {
                    assert_eq!(
                        (b.launch_id(), b.chest_turn(), b.patina()),
                        (241, 0, Block::WaxedWeatheredCopper.patina()),
                        "{axis} {d}"
                    );
                    assert!(matches!(l.entities[0].body, Body::Creature(CopperGolem)));
                    assert_eq!(l.entities[0].form.coat(), 2);
                } else {
                    assert_eq!(b, Block::WaxedWeatheredCopper);
                    assert!(matches!(l.entities[0].body,Body::Drop(s) if s==Stack::one(id)));
                }
            }
        }
    }
}

#[test]
fn weather_after_reload_distinguishes_a_sealed_chest_from_its_golem() {
    for source in [Block::CopperBlock, Block::WaxedCopperBlock] {
        let mut w = World::new(57);
        let mut l = Life::default();
        let head = [15, 115, -1];
        w.set(15, 114, -1, source);
        place(&mut w, head, Block::CarvedPumpkin);
        assert!(l.construct_golem(&mut w, head, false));
        l.weather_golems(&mut w);
        let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        l.environment.tick(&mut w, 4502, &[[15.5, 114., -0.5]]);
        let expected = if source == Block::CopperBlock {
            Block::ExposedCopper
        } else {
            source
        };
        assert_eq!(w.get(15, 114, -1).patina(), expected.patina());
        l.time += 552_001;
        l.weather_golems(&mut w);
        assert_eq!(l.entities[0].form.coat(), 1);
    }
}
