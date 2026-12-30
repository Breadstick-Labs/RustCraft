use super::Hand;
use crate::{
    ITEMS, Slot, Stack, creative,
    life::{Aim, Command, Explorer, Life, Station, combat, consumable_stack, meal_ticks},
    progress::Mode,
};
use rustcraft_voxel::{Block, World};

mod residents;
mod targets;

const AIR: Aim = Aim {
    feet: [7.5, 112., 4.5],
    direction: [0., 0., 1.],
    slot: 2,
    hit: None,
    can_place: true,
};
const FLOOR: Aim = Aim {
    hit: Some(([7, 111, 7], [7, 112, 7])),
    ..AIR
};

fn catalog() -> impl Iterator<Item = Stack> {
    ITEMS
        .iter()
        .map(|def| def.fresh())
        .chain(creative::variants())
        .chain((0..creative::PALETTE.len()).filter_map(creative::stack))
}

#[test]
fn every_registered_item_variant_and_palette_stack_equips_saves_and_returns_intact() {
    let mut w = World::new(77);
    let mut life = Life::default();
    let mut a = Explorer {
        station: Station::Pack,
        ..Default::default()
    };
    for stack in catalog() {
        assert!(stack.valid(), "{stack:?}");
        a.pack.cursor = Some(stack);
        life.act(
            &mut w,
            &mut a,
            AIR,
            false,
            Some(Command::Click(Slot::Offhand, false)),
        );
        assert_eq!(a.gear.offhand, Some(stack));
        assert_eq!(a.pack.cursor, None);
        let view = a.offhand_view().unwrap();
        assert!(view.valid(), "{stack:?} -> {view:?}");
        assert_eq!(view.stack.id, stack.id);
        assert_eq!(view.stack.count, 1);
        let saved = serde_json::to_vec(&a.gear).unwrap();
        a.gear = serde_json::from_slice(&saved).unwrap();
        life.act(
            &mut w,
            &mut a,
            AIR,
            false,
            Some(Command::SwapBelt(Slot::Offhand, 2)),
        );
        assert_eq!(a.pack.items.belt[2].take(), Some(stack));
        assert_eq!(a.gear.offhand, None);
        assert_eq!(a.offhand_view(), None);
    }
}

#[test]
fn every_catalog_use_matches_the_same_item_in_the_main_hand() {
    // Reuse a pair of identical loaded columns. Clear the fixture between
    // trials and give each interaction a fresh world simulation and player.
    let mut worlds = [World::new(77), World::new(77)];
    let mut seen = std::collections::BTreeSet::new();
    for stack in catalog().filter(|s| seen.insert((s.id, s.meta))) {
        for aim in [AIR, FLOOR] {
            let run = |w: &mut World, left: bool| {
                w.set(7, 111, 7, Block::Stone);
                w.set(7, 112, 7, Block::Air);
                w.set(7, 113, 7, Block::Air);
                let mut life = Life::default();
                let mut a = Explorer::default();
                a.vitals.food = 5;
                a.pack.items.bag[0] = Some(Stack::one(262));
                if left {
                    a.gear.offhand = Some(stack);
                } else {
                    a.pack.items.belt[2] = Some(stack);
                }
                let out = life.act(w, &mut a, aim, false, Some(Command::Use));
                let pose = if left {
                    assert_eq!(a.main_pose(), None);
                    a.offhand_view().and_then(|s| s.pose)
                } else {
                    a.main_pose()
                };
                if a.interaction.eating() {
                    life.time += meal_ticks(stack.id);
                    life.act(w, &mut a, aim, false, Some(Command::EndMeal));
                } else if pose.is_some() {
                    life.time += 25;
                    life.act(w, &mut a, aim, false, Some(Command::ReleaseWeapon));
                }
                if left {
                    std::mem::swap(&mut a.pack.items.belt[2], &mut a.gear.offhand);
                }
                (
                    out.changed,
                    w.get(7, 111, 7),
                    w.get(7, 112, 7),
                    a.pack.items,
                    a.gear.offhand,
                    a.gear.armor,
                    a.vitals.food,
                    a.station,
                    pose,
                    life.entities.len(),
                    a.interaction.notice,
                    crate::progress::GOALS
                        .iter()
                        .map(|&g| a.journal.count(g))
                        .collect::<Vec<_>>(),
                )
            };
            let main = run(&mut worlds[0], false);
            let left = run(&mut worlds[1], true);
            assert_eq!(left, main, "{stack:?} on {:?}", aim.hit);
        }
    }
}

#[test]
fn shield_replaces_sword_guard_and_only_the_shield_takes_wear() {
    let mut w = World::new(77);
    for main in [None, Some(Stack::one(267)), Some(Stack::one(278))] {
        let mut life = Life::default();
        let mut a = Explorer::default();
        a.pack.items.belt[2] = main;
        a.gear.offhand = Some(Stack::one(combat::SHIELD));
        life.act(&mut w, &mut a, AIR, false, Some(Command::Use));
        assert_eq!(a.main_pose(), None);
        assert_eq!(
            a.offhand_view().unwrap().pose,
            Some(combat::FIRST_GUARD_POSE)
        );
        assert!(!a.guard_hit(4, [0., 0., -1.], 4));
        assert!(!a.guard_hit(5, [0., 0., 1.], 4));
        assert!(a.guard_hit(5, [0., 0., -1.], 4));
        assert_eq!(a.gear.offhand.unwrap().meta, 5);
        life.act(&mut w, &mut a, AIR, false, Some(Command::ReleaseWeapon));
        assert!(!a.guard_hit(6, [0., 0., -1.], 4));
        assert_eq!(a.pack.items.belt[2], main);
        a.gear.offhand.as_mut().unwrap().meta = 331;
        life.act(&mut w, &mut a, AIR, false, Some(Command::Use));
        assert!(a.guard_hit(7, [0., 0., -1.], 4));
        assert_eq!(a.gear.offhand, None);
        assert_eq!(a.pack.items.belt[2], main);
    }
}

#[test]
fn a_held_placement_cannot_mark_an_offhand_map_or_spend_a_book() {
    let mut world = World::with_generator(371, rustcraft_voxel::Generator::Fields);
    let blank = Stack::one(822);
    for other in [
        blank,
        blank.mark_map([0, 9]).unwrap(),
        Stack::knowledge_book("SPYGLASS").unwrap(),
    ] {
        let mut actor = Explorer::default();
        let mut life = Life::default();
        actor.pack.items.belt[AIR.slot] = Some(Stack::one(1));
        actor.gear.offhand = Some(other);
        world.set(7, 111, 7, Block::Stone);
        world.set(7, 112, 7, Block::Air);
        life.act(&mut world, &mut actor, AIR, false, Some(Command::Use));
        assert_eq!(actor.interaction.hand, Hand::Main, "{other:?}");
        assert_eq!(actor.gear.offhand, Some(other));
        assert!(!actor.journal.used.contains_key(&other.id));
        life.time += 4;
        let out = life.act(
            &mut world,
            &mut actor,
            FLOOR,
            false,
            Some(Command::RepeatUse),
        );
        assert_eq!(out.changed, Some([7, 112, 7]));
        assert_eq!(world.get(7, 112, 7), Block::Stone);
        assert_eq!(actor.pack.items.belt[AIR.slot], None);
        assert_eq!(actor.gear.offhand, Some(other));
    }
}

#[test]
fn a_placement_press_in_air_does_not_raise_the_offhand_spyglass() {
    let mut world = World::with_generator(77, rustcraft_voxel::Generator::Void);
    let mut actor = Explorer::default();
    actor.pack.items.belt[AIR.slot] = Some(Stack::one(1));
    actor.gear.offhand = Some(Stack::one(combat::SPYGLASS));
    Life::default().act(&mut world, &mut actor, AIR, false, Some(Command::Use));
    assert!(!actor.using_spyglass(AIR.slot));
    assert_eq!(actor.interaction.hand, Hand::Main);
    assert!(!actor.journal.used.contains_key(&combat::SPYGLASS));
}

#[test]
fn spyglass_holds_end_on_attack_timeout_and_selection_changes_without_granting_a_guard() {
    let mut world = World::with_generator(77, rustcraft_voxel::Generator::Void);
    let mut life = Life::default();
    for hand in Hand::BOTH {
        let mut actor = Explorer::default();
        *actor.stack_in_mut(hand, AIR.slot) = Some(Stack::one(combat::SPYGLASS));
        life.act(&mut world, &mut actor, AIR, false, Some(Command::Use));
        life.time += 1199;
        life.act(&mut world, &mut actor, AIR, false, None);
        assert!(actor.using_spyglass(AIR.slot));
        assert!(!actor.guard_hit(life.time, AIR.direction, 4));
        life.time += 1;
        life.act(&mut world, &mut actor, AIR, false, None);
        assert!(actor.weapon_pose.is_none());
        life.act(&mut world, &mut actor, AIR, false, Some(Command::Use));
        life.act(&mut world, &mut actor, AIR, false, Some(Command::Attack));
        assert!(actor.weapon_pose.is_none());
        life.act(&mut world, &mut actor, AIR, false, Some(Command::Use));
        life.act(&mut world, &mut actor, Aim { slot: 1, ..AIR }, false, None);
        assert!(actor.weapon_pose.is_none());
        assert_eq!(actor.journal.used[&combat::SPYGLASS], 3);
    }
}

#[test]
fn both_hands_share_shield_designs_but_only_the_active_one_takes_wear() {
    let mut world = World::new(77);
    let banner = Stack::ominous_banner();
    let mut shield = Stack::one(combat::SHIELD).decorate_shield(banner).unwrap();
    let visible = shield;
    shield.set_damage(230);
    shield.record_work(2);
    let other = Stack::one(combat::SHIELD)
        .decorate_shield(Stack::one(4263))
        .unwrap();
    for main in [true, false] {
        let mut actor = Explorer::default();
        let mut life = Life::default();
        actor.pack.items.belt[AIR.slot] = main.then_some(shield);
        actor.gear.offhand = Some(if main { other } else { shield });
        life.act(&mut world, &mut actor, AIR, false, Some(Command::Use));
        let look = actor.offhand_view().unwrap();
        assert!(look.valid());
        assert_eq!(look.stack, if main { other } else { visible });
        assert_eq!(look.active, !main);
        assert_eq!(actor.main_pose().is_some(), main);
        assert!(!actor.guard_hit(4, [0., 0., -1.], 4));
        assert!(actor.guard_hit(5, [0., 0., -1.], 4));
        let worn = if main {
            assert_eq!(actor.gear.offhand, Some(other));
            actor.pack.items.belt[AIR.slot].unwrap()
        } else {
            assert_eq!(actor.pack.items.belt[AIR.slot], None);
            actor.gear.offhand.unwrap()
        };
        assert_eq!(worn.damage(), 235);
        assert_eq!(worn.previous_work(), 3);
        assert_eq!(worn.shield_banner(), Some(banner));
        assert_eq!(worn.public_cargo(), visible);
        assert!(visible.valid_public_cargo());
        assert!(!worn.valid_public_cargo());
    }
}

#[test]
fn all_meals_obey_release_and_selection_then_finish_from_the_correct_stack() {
    let mut w = World::new(77);
    for food in catalog().filter(|&s| consumable_stack(s)) {
        let mut life = Life::default();
        let mut a = Explorer::default();
        a.vitals.food = 5;
        let pick = Some(Stack::one(278));
        a.pack.items.belt[2] = pick;
        a.gear.offhand = Some(food);
        for (aim, end) in [
            (AIR, Some(Command::EndMeal)),
            (Aim { slot: 3, ..AIR }, None),
        ] {
            life.act(&mut w, &mut a, AIR, false, Some(Command::Use));
            assert!(
                a.interaction.eating() && a.interaction.hand == Hand::Off,
                "{food:?}"
            );
            life.time += meal_ticks(food.id) - 1;
            life.act(&mut w, &mut a, aim, false, end);
            assert!(!a.interaction.eating());
            assert_eq!(a.gear.offhand, Some(food));
        }
        life.act(&mut w, &mut a, AIR, false, Some(Command::Eat));
        life.time += meal_ticks(food.id);
        life.act(&mut w, &mut a, AIR, false, Some(Command::EndMeal));
        assert_ne!(a.gear.offhand, Some(food), "{food:?}");
        assert_eq!(a.pack.items.belt[2], pick);
    }
}

#[test]
fn placement_repeats_only_from_the_original_hand_and_stations_take_priority() {
    for mode in [Mode::Survival, Mode::Creative] {
        let mut w = World::new(77);
        let mut life = Life::default();
        let mut a = Explorer {
            mode,
            ..Default::default()
        };
        a.gear.offhand = Some(Stack {
            count: 3,
            ..Stack::one(1)
        });
        a.pack.items.belt[2] = Some(Stack::one(278));
        let miss = life.act(&mut w, &mut a, AIR, false, Some(Command::Use));
        assert_eq!(miss.changed, None);
        assert_eq!(a.swing, 0);
        for z in [7, 8] {
            w.set(7, 111, z, Block::Stone);
            w.set(7, 112, z, Block::Air);
            let aim = Aim {
                hit: Some(([7, 111, z], [7, 112, z])),
                ..AIR
            };
            let out = life.act(&mut w, &mut a, aim, false, Some(Command::RepeatUse));
            assert_eq!(out.changed, Some([7, 112, z]));
            assert_eq!(w.get(7, 112, z), Block::Stone);
        }
        assert_eq!(
            a.gear.offhand.unwrap().count,
            if mode == Mode::Creative { 3 } else { 1 }
        );
        assert_eq!(a.pack.items.belt[2], Some(Stack::one(278)));
        w.set(7, 111, 7, Block::CraftingTable);
        w.set(7, 112, 7, Block::Air);
        a.gear.offhand = Some(Stack::one(combat::SHIELD));
        life.act(&mut w, &mut a, FLOOR, false, Some(Command::Use));
        assert_ne!(a.station, Station::Closed);
        assert!(a.weapon.is_none());
    }
}

#[test]
fn crouching_with_either_hand_places_against_inventory_faces() {
    let mut w = World::with_generator(77, rustcraft_voxel::Generator::Void);
    let mut player = rustcraft_voxel::player::Player::new(77);
    player.feet = FLOOR.feet;
    let (face, above) = FLOOR.hit.unwrap();
    w.set(7, 110, 7, Block::Stone);
    let press = |life: &mut Life,
                 w: &mut World,
                 a: &mut Explorer,
                 player: &rustcraft_voxel::player::Player| {
        life.act_from(w, a, FLOOR, false, Some(Command::Use), Some(player))
    };
    for id in [
        54, 58, 61, 116, 117, 149, 210, 4250, 4291, 4293, 4294, 4295, 4296, 4299, 4300, 4377, 4378,
    ] {
        let station = Block::from_launch_id(id).unwrap();
        w.set(7, 111, 7, station);
        w.set(7, 112, 7, Block::Air);
        let mut life = Life::default();
        let mut a = Explorer::default();
        player.sneaking = true;
        press(&mut life, &mut w, &mut a, &player);
        assert_ne!(a.station, Station::Closed, "empty hands on {station:?}");
        life.act(&mut w, &mut a, FLOOR, false, Some(Command::Close));
        for hand in Hand::BOTH {
            for mode in [Mode::Survival, Mode::Creative] {
                w.set(7, 112, 7, Block::Air);
                let mut a = Explorer {
                    mode,
                    ..Default::default()
                };
                let stone = Stack::one(1);
                *a.stack_in_mut(hand, FLOOR.slot) = Some(stone);
                player.sneaking = false;
                press(&mut life, &mut w, &mut a, &player);
                assert_ne!(a.station, Station::Closed, "{hand:?} on {station:?}");
                assert_eq!(a.stack_in(hand, FLOOR.slot), Some(stone));
                assert_eq!(w.get(7, 112, 7), Block::Air);
                life.act(&mut w, &mut a, FLOOR, false, Some(Command::Close));

                player.sneaking = true;
                let out = press(&mut life, &mut w, &mut a, &player);
                assert_eq!(out.changed, Some(above), "{hand:?} against {station:?}");
                assert_eq!(a.station, Station::Closed);
                assert_eq!(a.interaction.hand, hand);
                assert_eq!(
                    a.stack_in(hand, FLOOR.slot),
                    (mode == Mode::Creative).then_some(stone)
                );
                assert_eq!(a.stack_in(hand.other(), FLOOR.slot), None);
                assert_eq!(w.get(7, 112, 7), Block::Stone);
                assert_eq!(w.get(face[0], face[1], face[2]).launch_id(), id);
            }
        }
    }
}

#[test]
fn creative_offhand_assignment_checks_the_live_slot_and_rejects_hidden_destinations() {
    let mut w = World::new(77);
    let mut life = Life::default();
    let mut a = Explorer {
        mode: Mode::Creative,
        station: Station::Pack,
        ..Default::default()
    };
    let mut assign = |a: &mut Explorer, slot, expected, index| {
        life.act(
            &mut w,
            a,
            AIR,
            false,
            Some(Command::CatalogSlot {
                slot,
                expected,
                index,
            }),
        );
    };
    assign(&mut a, Slot::Bag(0), None, Some(0));
    assert!(a.pack.items.bag[0].is_none());
    assign(&mut a, Slot::Offhand, None, Some(0));
    assert_eq!(a.gear.offhand, creative::stack(0));
    assign(&mut a, Slot::Offhand, None, None);
    assert_eq!(a.gear.offhand, creative::stack(0));
    assign(&mut a, Slot::Offhand, creative::stack(0), None);
    assert!(a.gear.offhand.is_none());
    a.mode = Mode::Survival;
    assign(&mut a, Slot::Offhand, None, Some(0));
    assert!(a.gear.offhand.is_none());
}

#[test]
fn creative_sweep_can_paint_the_offhand_but_cannot_include_a_hidden_slot() {
    let mut w = World::new(77);
    let mut life = Life::default();
    let mut a = Explorer {
        mode: Mode::Creative,
        station: Station::Pack,
        ..Default::default()
    };
    let held = Stack::one(1);
    a.pack.cursor = Some(held);
    let mut paint = crate::life::Spread::CREATIVE_ONE;
    assert!(paint.visit(Slot::Offhand, held, None));
    assert!(paint.visit(Slot::Belt(1), held, None));
    let mut hidden = paint;
    assert!(hidden.visit(Slot::Bag(1), held, None));
    life.act(&mut w, &mut a, AIR, false, Some(Command::Spread(hidden)));
    assert!(a.gear.offhand.is_none() && a.pack.items.bag[1].is_none());
    life.act(&mut w, &mut a, AIR, false, Some(Command::Spread(paint)));
    assert_eq!(a.gear.offhand, Some(held));
    assert_eq!(a.pack.items.belt[1], Some(held));
    assert_eq!(a.pack.cursor, Some(held));
}

#[test]
fn offhand_bow_and_crossbow_spend_one_arrow_and_keep_the_projectile_payload() {
    for id in [261, 532] {
        let mut w = World::new(77);
        let mut life = Life::default();
        let mut a = Explorer::default();
        let arrow = Stack::one(crate::alchemy::SPECTRAL);
        a.gear.offhand = Some(Stack::one(id));
        a.pack.items.belt[0] = Some(Stack::one(262));
        a.pack.items.belt[2] = Some(arrow);
        a.pack.items.bag[0] = Some(Stack::one(262));
        life.act(&mut w, &mut a, AIR, false, Some(Command::Use));
        assert_eq!(a.offhand_view().unwrap().pose, Some(1));
        life.time += 25;
        if id == 532 {
            // The automatic load runs outside the Use handler.
            life.finish_loading(&mut a);
            assert_eq!(a.gear.offhand.unwrap().loaded_arrow(), Some(arrow));
            assert_eq!(
                a.offhand_view().unwrap().stack.loaded_arrow(),
                Some(Stack::one(262))
            );
            assert!(life.entities.is_empty());
            life.act(&mut w, &mut a, AIR, false, Some(Command::Use));
        } else {
            life.act(&mut w, &mut a, AIR, false, Some(Command::ReleaseWeapon));
        }
        assert!(a.pack.items.belt[2].is_none());
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(262)));
        assert_eq!(a.pack.items.bag[0], Some(Stack::one(262)));
        assert_eq!(a.gear.offhand.unwrap().id, id);
        assert!(a.gear.offhand.unwrap().loaded_arrow().is_none());
        assert_eq!(life.entities.len(), 1);
        assert_eq!(
            life.alchemy.payloads.get(&life.entities[0].id),
            Some(&arrow)
        );
    }
}

#[test]
fn hand_context_keeps_both_slots_in_place_and_nested_actions_restore_the_owner() {
    let mut a = Explorer::default();
    let pick = Some(Stack::one(278));
    let food = Some(Stack::one(260));
    a.pack.items.belt[2] = pick;
    a.gear.offhand = food;
    a.with_hand(Hand::Off, |a| {
        assert_eq!(a.held(2), food);
        assert_eq!(a.pack.items.belt[2], pick);
        assert_eq!(a.gear.offhand, food);
        a.with_hand(Hand::Main, |a| assert_eq!(a.held(2), pick));
        assert_eq!(a.held_mut(2).take(), food);
    });
    assert_eq!(a.held(2), pick);
    assert_eq!(a.gear.offhand, None);
}

#[test]
fn swap_hands_transfers_the_complete_stack_and_ends_active_use() {
    let mut w = World::new(77);
    let mut life = Life::default();
    let mut a = Explorer::default();
    let pick = Some(Stack {
        meta: 7,
        ..Stack::one(278)
    });
    a.pack.items.belt[2] = pick;
    for stack in catalog().map(Some).chain([None]) {
        a.gear.offhand = stack;
        for (main, off) in [(stack, pick), (pick, stack)] {
            life.act(&mut w, &mut a, AIR, false, Some(Command::SwapHands));
            assert_eq!(a.pack.items.belt[2], main);
            assert_eq!(a.gear.offhand, off);
        }
    }
    a.gear.offhand = Some(Stack::one(combat::SHIELD));
    life.act(&mut w, &mut a, AIR, false, Some(Command::Use));
    assert!(a.weapon.is_some());
    life.act(&mut w, &mut a, AIR, false, Some(Command::SwapHands));
    assert!(a.weapon.is_none() && a.weapon_pose.is_none());
    assert_eq!(a.gear.offhand, pick);
    a.station = Station::Pack;
    life.act(&mut w, &mut a, AIR, false, Some(Command::SwapHands));
    assert_eq!(a.gear.offhand, pick);
}

#[test]
fn partial_offhand_vessels_return_products_to_the_first_free_hotbar_slot() {
    let mut w = World::new(77);
    let mut life = Life::default();
    let mut a = Explorer::default();
    let water = [7, 111, 7];
    a.pack.items.belt[..2].fill(Some(Stack::one(278)));
    a.gear.offhand = Some(Stack {
        count: 2,
        ..Stack::one(325)
    });
    for remaining in [325, 326] {
        w.set(water[0], water[1], water[2], Block::Water);
        life.act(&mut w, &mut a, FLOOR, false, Some(Command::Use));
        assert_eq!(a.interaction.hand, Hand::Off);
        assert_eq!(
            a.pack.items.belt[2],
            (remaining == 325).then_some(Stack::one(326))
        );
        assert!(a.pack.items.belt[3].is_none());
        assert_eq!(a.gear.offhand, Some(Stack::one(remaining)));
        a.pack.items.belt[2] = None;
    }
    assert_eq!(a.gear.offhand, Some(Stack::one(326)));
}

#[test]
fn offhand_payment_cannot_free_a_hotbar_slot_for_the_goods() {
    let mut a = Explorer::default();
    let full = Some(Stack {
        count: 64,
        ..Stack::one(1)
    });
    a.pack.items.belt.fill(full);
    a.pack.items.bag.fill(full);
    a.gear.offhand = Some(Stack::one(388));
    let buy =
        |a: &mut Explorer| a.exchange_held(2, 1, |items| items.insert(Stack::one(297)).is_none());
    assert!(!a.with_hand(Hand::Off, buy));
    assert_eq!(a.gear.offhand, Some(Stack::one(388)));
    a.pack.items.belt[2] = None;
    assert!(a.with_hand(Hand::Off, buy));
    assert_eq!(a.gear.offhand, None);
    assert_eq!(a.pack.items.belt[2], Some(Stack::one(297)));
}

#[test]
fn refused_main_hand_armor_swap_passes_the_cake_to_every_offhand_candle() {
    let mut w = World::new(77);
    let helmet = Some(Stack::one(310));
    for main in [Some(Stack::one(280)), helmet] {
        for id in 4200..=4216 {
            let mut life = Life::default();
            let mut a = Explorer::default();
            a.gear.armor[0] = helmet;
            a.pack.items.belt[2] = main;
            a.gear.offhand = Some(Stack::one(id));
            w.set(7, 110, 7, Block::Stone);
            w.set(7, 111, 7, Block::Cake);
            w.set(7, 112, 7, Block::Air);
            let out = life.act(&mut w, &mut a, FLOOR, false, Some(Command::Use));
            assert_eq!(out.changed, Some([7, 111, 7]));
            assert_eq!(w.get(7, 111, 7).cake_candle(), Some((id, false)));
            assert_eq!(w.get(7, 112, 7), Block::Air);
            assert_eq!(a.gear.armor[0], helmet);
            assert_eq!(a.pack.items.belt[2], main);
            assert_eq!(a.gear.offhand, None);
            assert_eq!(a.interaction.hand, Hand::Off);
            assert_eq!(a.swing, 6);
        }
    }
}

#[test]
fn every_armor_piece_can_swap_from_either_hand_and_preserves_the_worn_piece() {
    let mut w = World::new(77);
    for piece in ITEMS.iter().map(|d| d.fresh()) {
        let Some(index) = crate::equipment(piece.id).armor_slot() else {
            continue;
        };
        for mode in [Mode::Creative, Mode::Survival] {
            for hand in Hand::BOTH {
                let mut life = Life::default();
                let mut a = Explorer {
                    mode,
                    ..Default::default()
                };
                let worn = Stack { meta: 1, ..piece };
                a.gear.armor[usize::from(index)] = Some(worn);
                *a.stack_in_mut(hand, AIR.slot) = Some(piece);
                life.act(&mut w, &mut a, AIR, false, Some(Command::Use));
                assert_eq!(
                    a.stack_in(hand, AIR.slot),
                    Some(worn),
                    "{piece:?} {mode:?} {hand:?}"
                );
                assert_eq!(a.gear.armor[usize::from(index)], Some(piece));
                assert_eq!(a.interaction.hand, hand);
            }
        }
    }
}

#[test]
fn a_crossbow_in_the_offhand_can_draw_the_main_rocket_when_there_is_no_launch_face() {
    for release in [false, true] {
        let mut w = World::new(77);
        let mut life = Life::default();
        let mut a = Explorer::default();
        let rocket = Stack::checked(844, 2, 1);
        a.gear.offhand = Some(Stack::one(532));
        a.pack.items.belt[2] = Stack::checked(844, 2, 2);
        a.pack.items.bag[0] = Some(Stack::one(262));
        life.act(&mut w, &mut a, AIR, false, Some(Command::Use));
        assert_eq!(a.offhand_view().unwrap().pose, Some(1));
        life.time += 25;
        if release {
            life.act(&mut w, &mut a, AIR, false, Some(Command::ReleaseWeapon));
        } else {
            life.finish_loading(&mut a);
        }
        assert_eq!(a.gear.offhand.unwrap().loaded_arrow(), rocket);
        assert_eq!(a.pack.items.belt[2], rocket);
        assert_eq!(a.pack.items.bag[0], Some(Stack::one(262)));
        assert_eq!(
            a.offhand_view().unwrap().stack.loaded_arrow(),
            Some(Stack::one(262))
        );
        life.act(&mut w, &mut a, AIR, false, Some(Command::Use));
        assert_eq!(a.gear.offhand, Stack::checked(532, 3, 1));
        assert_eq!(a.pack.items.belt[2], rocket);
        assert_eq!(life.entities.len(), 1);
    }
}

#[test]
fn public_hand_keeps_dye_and_trim_but_never_publishes_wear_or_private_payloads() {
    let mut a = Explorer::default();
    let color = [17, 59, 92];
    let original = Stack::checked(301, 3, 1)
        .unwrap()
        .with_armor_tint(color)
        .unwrap();
    let tinted = original
        .with_trim(crate::trim::TEMPLATES[0], Stack::one(264))
        .unwrap();
    a.gear.offhand = Some(tinted);
    let look = a.offhand_view().unwrap();
    assert!(look.valid());
    assert_eq!(look.stack.leather_tint(), Some(color));
    assert_eq!(look.stack.trim(), tinted.trim());
    assert_ne!(look.stack, tinted);
    assert_eq!(a.gear.offhand, Some(tinted));
    let compass =
        Stack::bind_lodestone([120, 36, -257], crate::travel::Dimension::Overworld).unwrap();
    for value in [
        compass,
        Stack::checked(845, 4, 1).unwrap(),
        Stack::checked(4337, 4, 1).unwrap(),
    ] {
        a.gear.offhand = Some(value);
        let public = a.offhand_view().unwrap();
        assert!(public.valid());
        assert_eq!(public.stack, Stack::one(value.id));
        assert_eq!(a.gear.offhand, Some(value));
    }
}
