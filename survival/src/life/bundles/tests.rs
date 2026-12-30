use super::*;
use crate::CraftGrid;
use Dimension::{Nether, Overworld};

fn stack(id: u16, count: u8) -> Stack {
    Stack {
        count,
        ..Stack::one(id)
    }
}

fn aim() -> Aim {
    Aim {
        feet: [0.5, 115., 0.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: None,
        can_place: false,
    }
}

fn valid(life: &Life, actor: &Explorer) -> bool {
    Life::check_custody([(Overworld, life)].into_iter(), [actor].into_iter()).is_ok()
}

fn packed(life: &mut Life) -> Stack {
    let mut bundle = Stack::one(783);
    for id in [4, 5, 264] {
        life.bundles
            .insert(Overworld, &mut bundle, &mut Some(Stack::one(id)))
            .unwrap();
    }
    bundle
}

#[test]
fn an_offhand_bundle_leaves_a_missed_main_hand_placement_armed() {
    for full in [false, true] {
        let mut world = World::with_generator(17, rustcraft_voxel::Generator::Void);
        let mut life = Life::default();
        let mut actor = Explorer::default();
        let mut bundle = Stack::one(783);
        if full {
            life.bundles
                .insert(Overworld, &mut bundle, &mut Some(stack(264, 64)))
                .unwrap();
        }
        actor.pack.items.belt[0] = Some(Stack::one(1));
        actor.gear.offhand = Some(bundle);
        life.act(&mut world, &mut actor, aim(), false, Some(Command::Use));
        assert_eq!(actor.interaction.hand, Hand::Main);
        assert!(life.entities.is_empty());

        world.set(0, 116, -3, Block::Stone);
        let face = Aim {
            hit: Some(([0, 116, -3], [0, 116, -2])),
            can_place: true,
            ..aim()
        };
        life.time += 4;
        let placed = life.act(
            &mut world,
            &mut actor,
            face,
            false,
            Some(Command::RepeatUse),
        );
        assert_eq!(placed.changed, Some([0, 116, -2]));
        assert_eq!(world.get(0, 116, -2), Block::Stone);
        assert_eq!(actor.pack.items.belt[0], None);
        assert_eq!(actor.gear.offhand, Some(bundle));
        assert!(valid(&life, &actor));
    }
}

#[test]
fn an_offhand_bundle_still_empties_when_a_tool_or_refused_meal_passes_use() {
    let mut world = World::new(17);
    for main in [Stack::one(278), Stack::one(297)] {
        let mut life = Life::default();
        let mut actor = Explorer::default();
        actor.vitals.food = 20;
        actor.pack.items.belt[0] = Some(main);
        actor.gear.offhand = Some(packed(&mut life));
        life.act(&mut world, &mut actor, aim(), false, Some(Command::Use));
        assert_eq!(actor.interaction.hand, Hand::Off);
        assert_eq!(life.entities.len(), 1);
        for tick in [12, 14] {
            life.time = tick;
            life.act(
                &mut world,
                &mut actor,
                aim(),
                false,
                Some(Command::RepeatUse),
            );
        }
        assert_eq!(life.entities.len(), 3);
        assert_eq!(actor.gear.offhand, Some(Stack::one(783)));
        assert_eq!(actor.pack.items.belt[0], Some(main));
        assert!(valid(&life, &actor));
    }
}

#[test]
fn held_bundle_empties_in_order_on_host_ticks_in_either_hand() {
    let mut world = World::new(17);
    for hand in Hand::BOTH {
        for mode in [
            crate::progress::Mode::Survival,
            crate::progress::Mode::Creative,
        ] {
            let mut life = Life::default();
            let mut actor = Explorer {
                mode,
                ..Default::default()
            };
            *actor.stack_in_mut(hand, 0) = Some(packed(&mut life));
            let repeat = Some(Command::RepeatUse);
            life.time = 100;
            life.act(&mut world, &mut actor, aim(), false, repeat);
            assert!(life.entities.is_empty());
            life.act(&mut world, &mut actor, aim(), false, Some(Command::Use));
            assert_eq!(life.entities.len(), 1);
            assert_eq!(actor.interaction.hand, hand);
            if hand == Hand::Off {
                actor.pack.items.belt[0] = Some(Stack::one(1));
            }
            for (elapsed, count) in [(1, 1), (11, 1), (12, 2), (12, 2), (13, 2), (14, 3), (20, 3)] {
                life.time = 100 + elapsed;
                life.act(&mut world, &mut actor, aim(), false, repeat);
                assert_eq!(life.entities.len(), count, "{hand:?} {mode:?} {elapsed}");
                assert!(valid(&life, &actor));
            }
            for (drop, id) in life.entities.iter().zip([264, 5, 4]) {
                assert!(matches!(drop.body, Body::Drop(s) if s == Stack::one(id)));
            }
            assert_eq!(actor.stack_in(hand, 0), Some(Stack::one(783)));
            assert!(actor.placing.is_none());
        }
    }
}

#[test]
fn held_bundle_cannot_resume_after_interruptions_or_ticket_replacement() {
    let mut world = World::new(17);
    for stop in ["release", "cancel", "switch", "replace", "reload", "expire"] {
        let mut life = Life::default();
        let mut actor = Explorer::default();
        actor.pack.items.belt[0] = Some(packed(&mut life));
        life.act(&mut world, &mut actor, aim(), false, Some(Command::Use));
        let mut target = aim();
        let mut command = Command::RepeatUse;
        life.time += 12;
        match stop {
            "release" => command = Command::ReleaseWeapon,
            "cancel" => command = Command::CancelWeapon,
            "switch" => target.slot = 1,
            "replace" => {
                let mut other = packed(&mut life);
                life.bundles.pop(Overworld, &mut other).unwrap();
                actor.pack.items.bag[0] = actor.pack.items.belt[0].replace(other);
            }
            "reload" => {
                actor = serde_json::from_slice(&serde_json::to_vec(&actor).unwrap()).unwrap()
            }
            "expire" => life.time += 188,
            _ => unreachable!(),
        }
        life.act(&mut world, &mut actor, target, false, Some(command));
        life.time += 2;
        life.act(
            &mut world,
            &mut actor,
            aim(),
            false,
            Some(Command::RepeatUse),
        );
        assert_eq!(life.entities.len(), 1, "{stop}");
        assert!(actor.placing.is_none(), "{stop}");
        assert!(valid(&life, &actor), "{stop}");
    }
}

#[test]
fn make_dye_and_reopen_a_mixed_bundle() {
    let mut grid = CraftGrid::default();
    grid.slots[1] = Some(Stack::one(287));
    grid.slots[4] = Some(Stack::one(334));
    let mut actor = Explorer::default();
    let mut life = Life::default();
    let mut bundle = grid.result(false).unwrap();
    assert_eq!(bundle, Stack::one(780));
    let mut put = |stack: Stack| {
        let mut input = Some(stack);
        life.bundles
            .insert(Overworld, &mut bundle, &mut input)
            .unwrap();
        input
    };
    assert_eq!(put(stack(264, 38)), None);
    assert_eq!(put(stack(332, 6)), None);
    assert_eq!(put(stack(264, 5)), Some(stack(264, 3)));
    assert_eq!(bundle.bundle_weight(), Some(64));
    assert!(!bundle.grantable() && !bundle.creative_copyable());
    for dye in 0..16 {
        let mut coloring = CraftGrid::default();
        coloring.slots[0] = Some(bundle);
        coloring.slots[1] = Stack::dye(dye);
        assert_eq!(
            coloring.collect(false, &mut actor.pack.items),
            Some(Stack {
                id: 796 - u16::from(dye),
                ..bundle
            })
        );
        let recolored = actor.pack.items.belt[0].take().unwrap();
        assert_eq!(recolored.payload(), bundle.payload());
        assert!(coloring.slots.iter().all(Option::is_none));
        coloring.slots[1] = Some(recolored);
        coloring.slots[0] = Stack::dye(dye);
        let before = coloring.slots;
        assert_eq!(coloring.collect(false, &mut actor.pack.items), None);
        assert_eq!(coloring.slots, before);
    }
    actor.pack.items.belt[0] = Some(bundle);
    assert!(valid(&life, &actor));
    let json = serde_json::to_vec(&life).unwrap();
    let mut loaded: Life = serde_json::from_slice(&json).unwrap();
    let mut held = actor.pack.items.belt[0].take().unwrap();
    assert_eq!(
        loaded.bundles.pop(Overworld, &mut held),
        Some(stack(264, 40))
    );
    assert_eq!(held.bundle_weight(), Some(24));
    assert_eq!(
        loaded.bundles.pop(Overworld, &mut held),
        Some(stack(332, 6))
    );
    assert_eq!(held, Stack::one(780));
    assert!(valid(&loaded, &actor));
}

#[test]
fn guarded_clicks_check_both_ends_and_do_not_predict_private_contents() {
    let mut w = World::new(17);
    let mut life = Life::default();
    let mut actor = Explorer {
        station: Station::Pack,
        ..Default::default()
    };
    actor.pack.items.belt[0] = Some(Stack::one(783));
    actor.pack.cursor = Some(stack(4, 52));
    let click = actor.pack.guarded_click(Slot::Belt(0), false).unwrap();
    assert!(!actor.pack.apply_guarded_click(click));
    life.act(&mut w, &mut actor, aim(), false, Some(click));
    let packed = actor.pack.items.belt[0].unwrap();
    assert_eq!(packed.bundle_weight(), Some(52));
    assert_eq!(actor.pack.cursor, None);
    life.act(&mut w, &mut actor, aim(), false, Some(click));
    assert_eq!(actor.pack.items.belt[0], Some(packed));
    let remove = actor.pack.guarded_click(Slot::Belt(0), true).unwrap();
    life.act(&mut w, &mut actor, aim(), false, Some(remove));
    assert_eq!(actor.pack.cursor, Some(stack(4, 52)));
    actor.pack.cursor = Some(stack(5, 52));
    life.act(
        &mut w,
        &mut actor,
        aim(),
        false,
        Some(Command::Click(Slot::Belt(0), false)),
    );
    assert_ne!(actor.pack.items.belt[0], Some(packed));
    life.act(&mut w, &mut actor, aim(), false, Some(remove));
    assert_eq!(actor.pack.cursor, None);
    assert!(valid(&life, &actor));
    life.act(&mut w, &mut actor, aim(), false, Some(Command::Close));
    life.act(&mut w, &mut actor, aim(), false, Some(Command::Use));
    assert_eq!(actor.pack.items.belt[0], Some(Stack::one(783)));
    assert!(matches!(life.entities[0].body,Body::Drop(s) if s == stack(5,52)));
    assert!(valid(&life, &actor));
}

#[test]
fn nested_bundles_cross_with_their_owner_and_cannot_duplicate_or_cycle() {
    let mut home = Life::default();
    let mut away = Life::default();
    let mut actor = Explorer::default();
    let mut child = Stack::one(781);
    home.bundles
        .insert(Overworld, &mut child, &mut Some(stack(4, 60)))
        .unwrap();
    let mut outer = Stack::one(783);
    home.bundles
        .insert(Overworld, &mut outer, &mut Some(child))
        .unwrap();
    assert_eq!(outer.bundle_weight(), Some(64));
    actor.pack.cursor = Some(outer);
    assert!(valid(&home, &actor));
    actor.pack.items.bag[0] = Some(child);
    assert!(!valid(&home, &actor));
    actor.pack.items.bag[0] = None;
    actor.journey.dimension = Nether;
    away.bring_homes(home.take_homes(&actor));
    let checked = |away: &Life| {
        Life::check_custody(
            [(Overworld, &home), (Nether, away)].into_iter(),
            [&actor].into_iter(),
        )
        .is_ok()
    };
    assert!(checked(&away));
    assert!(home.bundles.packed.is_empty());
    let saved = away.bundles.packed.clone();
    away.bundles
        .packed
        .get_mut(&ticket(child).unwrap())
        .unwrap()[0] = outer;
    assert!(!checked(&away));
    away.bundles.packed = saved;
    assert!(checked(&away));
    away.discard_home(actor.pack.cursor.take().unwrap());
    assert!(away.bundles.packed.is_empty());
}

#[test]
fn carried_bundle_obeys_slot_limits_and_will_not_swallow_a_box() {
    let mut bags = Bundles::default();
    let mut cursor = Some(Stack::one(780));
    let mut slot = Some(Stack::one(4337));
    assert!(bags.click(Overworld, &mut cursor, &mut slot, false));
    assert_eq!(slot, Some(Stack::one(4337)));
    slot = Some(Stack::one(278));
    assert!(bags.click(Overworld, &mut cursor, &mut slot, false));
    assert!(slot.is_none());
    assert_eq!(cursor.unwrap().bundle_weight(), Some(64));
    let mut full = Some(Stack::one(4));
    assert!(bags.click(Overworld, &mut cursor, &mut full, false));
    assert_eq!(full, Some(Stack::one(4)));
    assert!(bags.click(Overworld, &mut cursor, &mut slot, true));
    assert_eq!(cursor, Some(Stack::one(780)));
    assert_eq!(slot, Some(Stack::one(278)));
    for meta in [1, 63, 128, 7 << 6, 1 << 53, u64::MAX] {
        assert!(Stack::checked(780, meta, 1).is_none());
    }
}

#[test]
fn broken_drops_release_only_the_outer_layer_but_despawn_retires_all_cargo() {
    for (breaks, void) in [(true, false), (false, false), (true, true)] {
        let mut w = World::new(17);
        let mut life = Life::default();
        let mut inner = Stack::one(789);
        let mut outer = Stack::one(780);
        let coins = stack(264, 7);
        life.bundles
            .insert(Overworld, &mut inner, &mut Some(coins))
            .unwrap();
        life.bundles
            .insert(Overworld, &mut outer, &mut Some(inner))
            .unwrap();
        let y = if void { w.min_y() as f32 - 65. } else { 119. };
        life.drop_stack([0.5, y, 0.5], outer);
        if breaks {
            life.entities[0].health = 0;
        } else {
            life.entities[0].age = 6000;
        }
        life.wildlife_step(&mut w, &[]);
        if breaks && !void {
            assert_eq!(life.entities.len(), 1);
            assert!(matches!(life.entities[0].body, Body::Drop(s) if s == inner));
            assert_eq!(life.bundles.contents(inner), Some(&[coins][..]));
        } else {
            assert!(life.bundles.packed.is_empty());
            assert!(life.entities.is_empty());
        }
        assert!(valid(&life, &Explorer::default()));
    }
}

#[test]
fn bundle_custody_cannot_be_forged_by_saving_a_different_fill_or_reusing_an_id() {
    let mut life = Life::default();
    let mut actor = Explorer::default();
    let mut bundle = Stack::one(780);
    life.bundles
        .insert(Overworld, &mut bundle, &mut Some(stack(4, 15)))
        .unwrap();
    let json = serde_json::to_string(&bundle).unwrap();
    assert_eq!(serde_json::from_str::<Stack>(&json).unwrap(), bundle);
    actor.pack.cursor = Some(Stack {
        meta: bundle.meta + 1,
        ..bundle
    });
    assert!(!valid(&life, &actor));
    actor.pack.cursor = Some(bundle);
    life.bundles.issued = 0;
    assert!(!valid(&life, &actor));
    life.bundles.issued = PayloadId::MAX_BUNDLE_SERIAL;
    let mut input = Some(stack(4, 1));
    assert!(
        life.bundles
            .insert(Overworld, &mut bundle, &mut input)
            .is_none()
    );
    assert_eq!(Some(bundle), actor.pack.cursor);
    assert_eq!(input, Some(stack(4, 1)));
    assert!(valid(&life, &actor));
}

#[test]
fn offhand_bundle_clicks_preserve_worked_books_and_painted_gear_in_either_direction() {
    use crate::enchant::Enchantments;
    let mut marks = Enchantments::default();
    marks.add(16, 4);
    let mut direct = Stack::one(403);
    direct.enchant(marks);
    direct.record_work(2);
    marks.add(34, 3);
    let mut mixed = Stack::one(403);
    mixed.enchant(marks);
    mixed.record_work(1);
    let mut boots = Stack::one(301).with_trim(760, Stack::one(775)).unwrap();
    boots.set_damage(35);
    boots.record_work(1);
    boots = boots.with_armor_tint([92, 250, 16]).unwrap();
    for (item, name) in [
        (direct, "Enchanted Book · Sharpness IV"),
        (mixed, "Enchanted Book"),
        (Stack::one(403), "Enchanted Book · Frost Walker I"),
        (boots, crate::item(301).unwrap().name),
    ] {
        for carried in [true, false] {
            let mut world = World::new(17);
            let mut life = Life::default();
            let mut actor = Explorer {
                station: Station::Pack,
                ..Default::default()
            };
            let empty = Stack::one(783);
            actor.gear.offhand = Some(if carried { empty } else { item });
            actor.pack.cursor = Some(if carried { item } else { empty });
            let click = |right| Some(Command::Click(Slot::Offhand, right));
            life.act(&mut world, &mut actor, aim(), false, click(false));
            let (outer, other) = if carried {
                (actor.gear.offhand.unwrap(), actor.pack.cursor)
            } else {
                (actor.pack.cursor.unwrap(), actor.gear.offhand)
            };
            assert_eq!(outer.bundle_weight(), Some(64));
            assert_eq!(other, None);
            assert!(valid(&life, &actor));
            let view = life.bundle_view(&actor, None);
            assert!(view.valid_for(&actor, None));
            assert_eq!(view.next_out(outer), Some((name.to_owned(), 1, 0)));
            let saved = serde_json::to_vec(&(life, actor)).unwrap();
            let (mut life, mut actor): (Life, Explorer) = serde_json::from_slice(&saved).unwrap();
            actor.station = Station::Pack;
            assert!(valid(&life, &actor));
            life.act(&mut world, &mut actor, aim(), false, click(true));
            assert_eq!(actor.gear.offhand, Some(if carried { empty } else { item }));
            assert_eq!(actor.pack.cursor, Some(if carried { item } else { empty }));
            assert!(life.bundles.packed.is_empty() && valid(&life, &actor));
        }
    }
}
