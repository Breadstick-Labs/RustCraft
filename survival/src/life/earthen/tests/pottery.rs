use super::*;
use crate::{CraftGrid, Inventory, enchant::Enchantments, placement};

fn grid([back, left, right, front]: [u16; 4]) -> CraftGrid {
    CraftGrid {
        slots: [0, back, 0, left, 0, right, 0, front, 0]
            .map(|id| (id != 0).then_some(Stack::one(id))),
    }
}

#[test]
fn earthen_pot_view_exposes_only_valid_nearby_patterns() {
    let pot = Stack {
        meta: 4097,
        ..Stack::one(4328)
    };
    let mut l = Life::default();
    let mut w = World::new(17);
    let a = Explorer::default();
    let b = Block::decorated_pot(0, false, false);
    assert!(l.change(&mut w, P, b));
    l.place_pattern(P, pot);
    assert!(l.fill_earthen(&mut w, P, Stack::one(264), None));
    let mut view = l.furnishing_view(&w, AIM.feet, &a);
    assert_eq!(view.pots, BTreeMap::from([(P, pot)]));
    assert_eq!(serde_json::to_value(&view).unwrap().get("pots"), None);
    assert!(l.furnishing_view(&w, [49., 114., 3.5], &a).pots.is_empty());
    w.unload(rustcraft_voxel::ChunkPos { x: 0, z: 0 });
    assert!(l.furnishing_view(&w, AIM.feet, &a).pots.is_empty());
    assert!(w.loaded_block(P).is_none());
    assert_eq!(at(&mut w, P), b);
    assert_eq!(l.furnishing_view(&w, AIM.feet, &a).pots, view.pots);
    for bad in [
        Stack::one(4328),
        Stack::one(264),
        Stack { count: 2, ..pot },
        Stack { meta: 4102, ..pot },
    ] {
        assert!(view.receive_pots(vec![(P, bad)]).is_none());
    }
    assert!(view.receive_pots(vec![(P, pot); 2]).is_none());
    assert!(
        view.receive_pots((0..257).map(|i| ([i, 1, 2], pot)).collect())
            .is_none()
    );
    assert_eq!(view.pots, BTreeMap::from([(P, pot)]));
    view.receive_pots(Vec::new()).unwrap();
    assert!(view.pots.is_empty());
    assert_eq!(
        l.empty_earthen(&mut w, P, None, |_| true),
        Some(Stack::one(264))
    );
}

#[test]
fn earthen_every_recipe_preserves_exact_sides() {
    let mut tags = std::collections::BTreeSet::new();
    let mut tooltips = std::collections::BTreeSet::new();
    let materials = [336, 680, 681, 693, 694, 695, 696, 697, 698, 699];
    for mut n in 0..materials.len().pow(4) {
        let sides = std::array::from_fn(|_| {
            let id = materials[n % materials.len()];
            n /= materials.len();
            id
        });
        let recipe = grid(sides);
        let pot = recipe.result(true).unwrap();
        assert!(tags.insert(pot.meta));
        let mut label = crate::labels::name(Some(pot));
        assert_eq!(label, "Decorated Pot");
        crate::labels::append_pot_materials(&mut label, pot);
        assert!(tooltips.insert(label));
        assert_eq!(pot.pot_sides(), Some(sides));
        assert_eq!(pot.meta == 0, sides == [336; 4]);
        assert_eq!(placement::block(pot), Some(Block::DecoratedPot));
        assert!(pot.valid());
        assert_eq!(pot.damage(), 0);
        assert_eq!(recipe.result(false), None);
        let saved = serde_json::to_vec(&pot).unwrap();
        assert_eq!(serde_json::from_slice::<Stack>(&saved).unwrap(), pot);
    }
    assert_eq!(tags.len(), 10_000);
    assert_eq!(grid([680, 681, 693, 695]).result(true).unwrap().meta, 6865);
    assert_eq!(
        grid([696, 697, 698, 699]).result(true).unwrap().meta,
        (1 << 20) | 6 | 7 << 5 | 8 << 10 | 9 << 15
    );
    let mut g = grid([680, 681, 693, 694]);
    let mut inv = Inventory::default();
    let preview = crate::life::crafter_result(&g.slots);
    let pot = g.collect(true, &mut inv).unwrap();
    assert_eq!(preview, Some(pot));
    assert!(g.slots.iter().all(Option::is_none));
    assert_eq!(g.collect(true, &mut inv), None);
    assert_eq!(inv.insert(pot), None);
    let other = grid([680, 693, 681, 694]).collect(true, &mut inv).unwrap();
    assert_eq!(inv.belt[0], Some(Stack { count: 2, ..pot }));
    assert_eq!(inv.belt[1], Some(other));
}

#[test]
fn earthen_rejects_malformed_materials_and_shells() {
    for (id, meta, count) in [
        (336, 1, 1),
        (680, 1, 1),
        (693, 0, 0),
        (681, 0, 65),
        (682, 0, 1),
    ] {
        let mut g = grid([695; 4]);
        g.slots[3] = Some(Stack { id, meta, count });
        assert_eq!(g.result(true), None);
    }
    for meta in [
        1,
        4096,
        4096 | 6,
        4096 | 7 << 3,
        4096 | 6 << 6,
        4096 | 7 << 9,
        8193,
        1 << 20,
        (1 << 20) | 1,
        (1 << 20) | 5 << 15,
        (1 << 20) | 6 | 24 << 10,
        (1 << 21) | 9,
        u64::MAX,
    ] {
        let pot = Stack {
            meta,
            ..Stack::one(4328)
        };
        assert_eq!(pot.pot_sides(), None);
        assert_eq!(placement::block(pot), None);
        assert!(serde_json::from_value::<Stack>(serde_json::to_value(pot).unwrap()).is_err());
    }
    let pot = grid([680; 4]).result(true).unwrap();
    for pot in [Stack::one(4328), Stack::one(681), Stack { count: 2, ..pot }] {
        let cells = vec![(P, Store::PatternedPot { pot, slot: None })];
        assert!(serde_json::from_value::<Stores>(serde_json::json!({"cells": cells})).is_err());
    }
}

fn drops(life: &Life) -> Vec<Stack> {
    let mut items: Vec<_> = life
        .entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(stack) => Some(stack),
            _ => None,
        })
        .collect();
    items.sort_by_key(|s| s.id);
    items
}

#[test]
fn earthen_pattern_turns_with_placement_and_survives_storage_pick_and_mining() {
    let shell = grid([680, 681, 693, 694]).result(true).unwrap();
    let fill = grid([695, 336, 336, 680]).result(true).unwrap();
    let mut silk = Enchantments::default();
    silk.add(33, 1);
    for (turn, direction) in [[0., 0., -1.], [1., 0., 0.], [0., 0., 1.], [-1., 0., 0.]]
        .into_iter()
        .enumerate()
    {
        let (mut life, mut w) = (Life::default(), World::new(77));
        let mut a = Explorer::default();
        let wet = turn % 2 == 1;
        w.set(15, 114, 0, Block::Stone);
        w.set(15, 115, 0, if wet { Block::Water } else { Block::Air });
        let place = Aim {
            hit: Some(([15, 114, 0], P)),
            direction,
            ..AIM
        };
        a.pack.items.belt[0] = Some(Stack { count: 2, ..shell });
        let blocked = Aim {
            can_place: false,
            ..place
        };
        life.act(&mut w, &mut a, blocked, false, Some(Command::Use));
        assert!(life.patterned_pots().next().is_none());
        assert_eq!(a.pack.items.belt[0], Some(Stack { count: 2, ..shell }));
        assert_eq!(
            life.act(&mut w, &mut a, place, false, Some(Command::Use))
                .changed,
            Some(P),
            "turn {turn}"
        );
        assert_eq!(a.pack.items.belt[0].take(), Some(shell));
        let b = at(&mut w, P);
        assert_eq!(b, Block::decorated_pot(turn as u8, wet, false));
        assert_eq!(
            shell.pot_faces(b.storage_turn()).unwrap(),
            [
                [680, 693, 694, 681],
                [681, 680, 693, 694],
                [694, 681, 680, 693],
                [693, 694, 681, 680]
            ][turn]
        );
        assert!(life.fill_earthen(&mut w, P, fill, None));
        assert!(!life.fill_earthen(&mut w, P, shell, None));
        let mut terrain = Vec::new();
        w.snapshot().write_to(&mut terrain).unwrap();
        w = World::from_bytes(&terrain).unwrap();
        life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        assert_eq!(at(&mut w, P), b);
        assert_eq!(life.patterned_pots().collect::<Vec<_>>(), [(P, shell)]);
        assert_eq!(life.earthen_signal(P), Some(1));
        assert_eq!(life.empty_earthen(&mut w, P, None, |_| true), Some(fill));
        assert_eq!(life.earthen_signal(P), Some(0));
        assert!(life.fill_earthen(&mut w, P, Stack::one(264), None));
        let mut creative = Explorer {
            mode: Mode::Creative,
            ..Default::default()
        };
        life.act(&mut w, &mut creative, AIM, false, Some(Command::PickBlock));
        assert_eq!(creative.pack.items.belt[0], Some(shell));
        let mut pick = Stack::one(278);
        pick.enchant(silk);
        let tool = [
            None,
            Some(pick),
            Some(Stack::one(278)),
            Some(Stack::one(678)),
        ][turn];
        a.pack.items.belt[0] = tool;
        life.act(&mut w, &mut a, AIM, true, None);
        assert_eq!(a.pack.items.belt[0], tool);
        assert_eq!(at(&mut w, P), if wet { Block::Water } else { Block::Air });
        life.reconcile_cell(&mut w, P);
        assert!(life.patterned_pots().next().is_none());
        if turn < 2 {
            assert_eq!(drops(&life), [Stack::one(264), shell]);
        } else {
            assert_eq!(drops(&life), [264, 680, 681, 693, 694].map(Stack::one));
        }
    }
}

#[test]
fn earthen_tridents_and_mining_tools_shatter_the_pattern_but_shears_lift_it() {
    let pot = grid([680, 681, 693, 694]).result(true).unwrap();
    for tool in [531, 256, 257, 258, 267, 292, 678, 359] {
        let (mut life, mut w, mut a) = (Life::default(), World::new(77), Explorer::default());
        assert!(life.change(&mut w, P, Block::decorated_pot(2, false, false)));
        life.place_pattern(P, pot);
        assert!(life.fill_earthen(&mut w, P, Stack::one(264), None));
        a.pack.items.belt[0] = Some(Stack::one(tool));
        assert_eq!(life.act(&mut w, &mut a, AIM, true, None).changed, Some(P));
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(tool)));
        if tool == 359 {
            assert_eq!(drops(&life), [Stack::one(264), pot]);
        } else {
            assert_eq!(
                drops(&life),
                [264, 680, 681, 693, 694].map(Stack::one),
                "tool {tool}"
            );
        }
    }
}

#[test]
fn earthen_shattering_and_displacement_release_one_shell_and_contents() {
    let shell = grid([695, 336, 695, 336]).result(true).unwrap();
    for action in ["blast", "piston", "arrows", "silk"] {
        for cracked in [false, true] {
            let (mut life, mut w) = (Life::default(), World::new(77));
            let b = Block::decorated_pot(2, false, cracked);
            assert!(life.change(&mut w, P, b));
            life.place_pattern(P, shell);
            assert!(life.fill_earthen(&mut w, P, Stack::one(264), None));
            match action {
                "blast" => {
                    let blast = life.machines.detonate(&mut w, P, 3, 0);
                    assert!(blast.broken.contains_key(&P));
                    life.apply_blast(&mut w, blast);
                }
                "piston" => {
                    for (x, block) in [(13, Block::Lever), (14, Block::StickyPiston)] {
                        w.set(x, 114, 0, Block::Stone);
                        w.set(x, 115, 0, block);
                        life.machines
                            .edit(&mut w, [x, 115, 0], [1., 0., 0.], [0, -1, 0]);
                    }
                    w.set(16, 115, 0, Block::Air);
                    assert!(life.machines.interact(&mut w, [13, 115, 0], 0));
                    life.tick(&mut w, &[]);
                    assert_eq!(at(&mut w, P), Block::PistonHeadEast);
                }
                "arrows" => {
                    w.set(15, 115, 1, Block::Air);
                    for _ in 0..2 {
                        life.throw_item([15.5, 115.5, 1.25], [0., 0., -1.], 262, None);
                    }
                    life.tick(&mut w, &[[15.5, 115., 3.]]);
                }
                _ => {
                    let mut pick = Stack::one(278);
                    let mut silk = Enchantments::default();
                    silk.add(33, 1);
                    pick.enchant(silk);
                    let mut a = Explorer::default();
                    a.pack.items.belt[0] = Some(pick);
                    life.act(&mut w, &mut a, AIM, true, None);
                }
            }
            life.reconcile_cell(&mut w, P);
            assert!(life.patterned_pots().next().is_none());
            if cracked || action == "arrows" {
                assert_eq!(
                    drops(&life),
                    [
                        Stack::one(264),
                        Stack {
                            count: 2,
                            ..Stack::one(336)
                        },
                        Stack {
                            count: 2,
                            ..Stack::one(695)
                        }
                    ],
                    "{action}"
                );
            } else {
                assert_eq!(drops(&life), [Stack::one(264), shell], "{action}");
            }
            assert!(life.change(&mut w, P, Block::DecoratedPot));
            assert_eq!(
                life.pot_item(P, Block::DecoratedPot),
                Some(Stack::one(4328))
            );
            assert!(life.empty_earthen(&mut w, P, None, |_| true).is_none());
        }
    }
}

#[test]
fn earthen_pot_placement_checks_the_inset_shape_across_a_column_edge() {
    let shell = grid([680, 681, 693, 694]).result(true).unwrap();
    let aim = Aim {
        hit: Some(([15, 114, 0], P)),
        ..AIM
    };
    // A pig's radius is 0.45. Only the first overlaps the pot's east edge at 15 + 15/16.
    for (x, blocked) in [(16.38, true), (16.40, false)] {
        let (mut life, mut w, mut a) = (Life::default(), World::new(77), Explorer::default());
        w.set(15, 114, 0, Block::Stone);
        w.set(15, 115, 0, Block::Water);
        life.spawn_creature([x, 115., 0.5], Creature::Pig);
        a.pack.items.belt[0] = Some(shell);
        assert!(life.animal_target(&mut w, aim, None).is_none());
        let out = life.act(&mut w, &mut a, aim, false, Some(Command::Use));
        assert_eq!(out.changed, (!blocked).then_some(P));
        assert_eq!(a.pack.items.belt[0], blocked.then_some(shell));
        assert_eq!(
            life.patterned_pots().next(),
            (!blocked).then_some((P, shell))
        );
        assert_eq!(
            at(&mut w, P),
            if blocked {
                Block::Water
            } else {
                Block::decorated_pot(0, true, false)
            }
        );
    }
}

#[test]
fn earthen_direct_pot_use_signals_even_when_nothing_fits() {
    let sensor = [16, 115, 0];
    for (initial, held, in_reach, accepted) in [
        (264, Some(Stack::one(264)), true, true),
        (264, Some(Stack::one(263)), true, false),
        (278, Some(Stack::one(278)), true, false),
        (264, None, true, false),
        (264, Some(Stack::one(264)), false, false),
    ] {
        let (mut life, mut w, mut a) = (Life::default(), World::new(77), Explorer::default());
        assert!(life.change(&mut w, P, Block::DecoratedPot));
        w.set(16, 115, 0, Block::SculkSensor);
        assert!(life.fill_earthen(&mut w, P, Stack::one(initial), None));
        life.tick(&mut w, &[]);
        assert_eq!(life.machines.sculk_frequency(sensor), 0);
        let aim = if in_reach {
            AIM
        } else {
            Aim {
                feet: [15.5, 114., 20.],
                ..AIM
            }
        };
        a.pack.items.belt[0] = held;
        let out = life.act(&mut w, &mut a, aim, false, Some(Command::Use));
        assert_eq!(out.changed, accepted.then_some(P));
        assert_eq!(a.pack.items.belt[0], if accepted { None } else { held });
        life.tick(&mut w, &[]);
        assert_eq!(
            life.machines.sculk_frequency(sensor),
            if in_reach { 11 } else { 0 }
        );
        let mut stored = Stack::one(initial);
        stored.count += u8::from(accepted);
        assert_eq!(life.earthen.stacks().next(), Some(stored));
    }
}

#[test]
fn earthen_dragon_fireball_shatters_a_wet_pot_but_a_splash_bottle_does_not() {
    use crate::alchemy::{BREATH, Delivery, Formula, Grade, Kind};
    let shell = grid([680, 681, 693, 694]).result(true).unwrap();
    let splash = Formula::find(Kind::Healing, Grade::Base)
        .unwrap()
        .stack(Delivery::Splash);
    for dragon in [false, true] {
        let (mut life, mut w) = (Life::default(), World::new(77));
        let pot = Block::decorated_pot(2, true, false);
        w.set(15, 115, 1, Block::Air);
        assert!(life.change(&mut w, P, pot));
        life.place_pattern(P, shell);
        assert!(life.fill_earthen(&mut w, P, Stack::one(264), None));
        let start = [15.5, 115.5, 1.25];
        if dragon {
            life.cast_dragon_fireball(start, center(P));
        } else {
            life.cast_bottle(start, AIM.direction, splash, None, [0.; 3]);
        }
        let actor = Explorer::default();
        life.tick(&mut w, &[AIM.feet]);
        if dragon {
            // The fireball covers 0.19 blocks on the first tick, then
            // crosses the face of the pot on the second tick.
            assert_eq!(at(&mut w, P), pot);
            assert!(
                life.elixir_view(AIM.feet, &[], &actor, [])
                    .splashes
                    .is_empty()
            );
            life.tick(&mut w, &[AIM.feet]);
        }
        let view = life.elixir_view(AIM.feet, &[], &actor, []);
        assert_eq!(view.splashes.len(), 1);
        assert_eq!(
            view.splashes[0].2,
            if dragon { Stack::one(BREATH) } else { splash }
        );
        if dragon {
            assert_eq!(at(&mut w, P), Block::Water);
            assert_eq!(drops(&life), [264, 680, 681, 693, 694].map(Stack::one));
            assert!(life.patterned_pots().next().is_none());
            for _ in 0..20 {
                life.tick(&mut w, &[AIM.feet]);
            }
            let view = life.elixir_view(AIM.feet, &[], &actor, []);
            assert_eq!(view.clouds.len(), 1);
            assert_eq!(view.clouds[0].source, Stack::one(BREATH));
        } else {
            assert_eq!(at(&mut w, P), pot);
            assert_eq!(life.pot_item(P, pot), Some(shell));
            assert_eq!(life.earthen.stacks().next(), Some(Stack::one(264)));
            assert!(drops(&life).is_empty());
        }
    }
}

#[test]
fn new_sherds_mix_with_both_saved_layouts_and_shatter_in_order() {
    for id in 730..=743 {
        let def = crate::item(id).unwrap();
        assert!(def.name.ends_with(" Pottery Sherd"));
        let (_, stack, name) = crate::creative::search(def.key.as_str()).next().unwrap();
        assert_eq!(name, def.name);
        assert_eq!(
            stack,
            Stack {
                count: 64,
                ..Stack::one(id)
            }
        );
        assert!(!Stack { meta: 1, ..stack }.valid());
        let sides = [id, 336, 681, 699];
        let mut g = grid(sides);
        let mut inventory = Inventory::default();
        let pot = g.collect(true, &mut inventory).unwrap();
        assert_eq!(g.slots, [None; 9]);
        assert_eq!(
            pot.meta,
            (1 << 20) | u64::from(id - 720) | 2 << 10 | 9 << 15
        );
        let saved: Stack = serde_json::from_slice(&serde_json::to_vec(&pot).unwrap()).unwrap();
        assert_eq!(saved.pot_sides(), Some(sides));
        let details = crate::labels::tooltip::describe(saved, Default::default()).plain();
        assert!(details.contains(&format!("Back · {name}")));
        assert_eq!(saved.pot_faces(2), Some([699, 336, id, 681]));
    }
    let pot = grid([730, 731, 742, 743]).result(true).unwrap();
    let (mut life, mut world, mut actor) = (Life::default(), World::new(77), Explorer::default());
    assert!(life.change(&mut world, P, Block::decorated_pot(1, false, false)));
    life.place_pattern(P, pot);
    let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    assert_eq!(life.patterned_pots().collect::<Vec<_>>(), [(P, pot)]);
    actor.pack.items.belt[0] = Some(Stack::one(278));
    life.act(&mut world, &mut actor, AIM, true, None);
    life.reconcile_cell(&mut world, P);
    assert_eq!(drops(&life), [730, 731, 742, 743].map(Stack::one));
}

#[test]
fn earthen_trial_shells_and_corridor_disc_survive_reload_without_duplicate_drops() {
    let mut sherds = std::collections::BTreeSet::new();
    for seed in 0..64 {
        let shell = trial_shell(seed, P);
        let [back, left, right, front] = shell.pot_sides().unwrap();
        assert_eq!([back, left, right], [336; 3]);
        assert!(shell.valid());
        sherds.insert(front);
    }
    assert_eq!(sherds, [733, 735, 741].into_iter().collect());
    let world = World::new(34);
    let mut life = Life::default();
    life.prepare_trial_pot(&world, P);
    let prize = Stack::one(2273);
    let shell = trial_shell(world.seed(), P);
    assert_eq!(life.earthen.stacks().collect::<Vec<_>>(), [prize]);
    life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    life.prepare_trial_pot(&world, P);
    assert_eq!(life.pot_item(P, Block::DecoratedPot), Some(shell));
    life.retire_earthen(P, Block::Air);
    life.retire_earthen(P, Block::Air);
    assert_eq!(drops(&life), [prize]);
}

#[test]
fn earthen_generated_pad_shows_the_same_sherd_before_pick_and_first_break() {
    use rustcraft_voxel::{ChunkPos, seed_from_text};
    let mut w = World::new(seed_from_text("-7407465778742464271"));
    let mut life = Life::default();
    let supply = [204, -18, 274];
    assert!(at(&mut w, supply).is_chest());
    let p @ [x, y, z] = w.site_pots_near(supply, 1).next().expect("chamber pot");
    let block = at(&mut w, p);
    let shell = trial_shell(w.seed(), p);
    let aim = Aim {
        feet: [x as f32 + 0.5, y as f32 - 1., z as f32 + 3.5],
        hit: Some((p, [x, y, z + 1])),
        ..AIM
    };
    let mut actor = Explorer {
        mode: Mode::Creative,
        ..Default::default()
    };
    let pos = ChunkPos::at(x, z);
    let loaded = w.loaded_count();
    let view = life.furnishing_view(&w, aim.feet, &actor);
    assert_eq!(view.pots.get(&p), Some(&shell));
    assert_eq!(w.loaded_count(), loaded);
    assert!(life.earthen.is_empty());
    w.unload(pos);
    assert!(
        !life
            .furnishing_view(&w, aim.feet, &actor)
            .pots
            .contains_key(&p)
    );
    assert_eq!(at(&mut w, p), block);
    life.act(&mut w, &mut actor, aim, false, Some(Command::PickBlock));
    assert_eq!(actor.pack.items.belt[0], Some(shell));
    assert!(life.earthen.is_empty());
    actor.mode = Mode::Survival;
    actor.pack.items.belt[0] = Some(Stack::one(278));
    life.act(&mut w, &mut actor, aim, true, None);
    assert_eq!(at(&mut w, p), Block::Air);
    let broken = drops(&life);
    assert!(broken.contains(&Stack {
        count: 3,
        ..Stack::one(336)
    }));
    assert!(broken.contains(&Stack::one(shell.pot_sides().unwrap()[3])));
    assert_eq!(broken.len(), 3);
    assert!(life.change(&mut w, p, block));
    assert_eq!(life.pot_at(&w, p, block), Some(Stack::one(4328)));
    assert_eq!(life.empty_earthen(&mut w, p, None, |_| true), None);
    assert!(
        !life
            .furnishing_view(&w, aim.feet, &actor)
            .pots
            .contains_key(&p)
    );
}
