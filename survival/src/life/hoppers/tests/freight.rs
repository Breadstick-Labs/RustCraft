use super::*;
use rustcraft_voxel::{Generator, vehicles::VehicleKind};

fn cart(b: Block) -> (Life, World, u64) {
    let mut l = Life::default();
    let mut w = World::new(79);
    put(&mut l, &mut w, DOWN, Block::Stone);
    put(&mut l, &mut w, P, b);
    let id = l
        .fleet
        .launch(
            &mut w,
            VehicleKind::from_item(408).unwrap(),
            P,
            [1., 0., 0.],
        )
        .unwrap();
    (l, w, id)
}

fn advance(l: &mut Life, w: &mut World) {
    l.time += 1;
    l.step_machines(w, &[center(P)]);
    l.tick_hoppers(w, &[center(P)]);
}

#[test]
fn only_the_drop_that_joined_after_the_cart_can_be_collected_on_its_last_tick() {
    for (earlier_cart, restart) in [(false, false), (false, true), (true, true)] {
        let (mut l, mut w) = (Life::default(), World::with_generator(79, Generator::Void));
        put(&mut l, &mut w, DOWN, Block::Stone);
        put(&mut l, &mut w, P, Block::Rail);
        if earlier_cart {
            let other = offset(P, [-4, 0, 0]);
            put(&mut l, &mut w, offset(other, [0, -1, 0]), Block::Stone);
            put(&mut l, &mut w, other, Block::Rail);
            l.fleet
                .launch(&mut w, VehicleKind::Cart, other, [1., 0., 0.])
                .unwrap();
        }
        l.drop_stack(center(UP), Stack::one(260));
        let kind = VehicleKind::HopperCart { enabled: true };
        let id = l.fleet.launch(&mut w, kind, P, [1., 0., 0.]).unwrap();
        l.drop_stack(center(UP), Stack::one(264));
        for drop in &mut l.entities {
            drop.age = 5_999;
        }
        if restart {
            reload(&mut l, &mut w);
            at(&mut w, P);
        }
        l.tick(&mut w, &[center(P)]);
        assert_eq!(
            l.cart_slots(id).unwrap(),
            [stack(264, 1), None, None, None, None]
        );
        assert!(l.entities.is_empty());
    }
}

#[test]
fn legacy_drops_keep_cart_priority_on_the_last_tick() {
    let (mut l, mut w, id) = cart(Block::Rail);
    l.drop_stack(center(UP), Stack::one(264));
    l.entities[0].age = 5_999;
    let mut saved = serde_json::to_value(&l).unwrap();
    saved["entities"][0]
        .as_object_mut()
        .unwrap()
        .remove("fleet_at_drop")
        .unwrap();
    let mut l: Life = serde_json::from_value(saved).unwrap();
    l.tick(&mut w, &[center(P)]);
    assert_eq!(l.cart_slots(id).unwrap()[0], stack(264, 1));
}

#[test]
fn stationary_hoppers_skip_expiring_drops_and_collect_the_next_stack() {
    for (item, lifetime) in [(264, 6_000), (689, 12_000)] {
        let (mut l, mut w) = (Life::default(), World::with_generator(79, Generator::Void));
        put(&mut l, &mut w, P, Block::Hopper);
        l.rules.advance_time = false;
        l.drop_stack(center(UP), Stack::one(item));
        l.drop_stack(center(UP), stack(item, 2).unwrap());
        l.entities[0].age = lifetime - 1;
        l.entities[1].age = lifetime - 2;
        l.tick(&mut w, &[center(P)]);
        assert_eq!(l.hopper(P).unwrap()[0], stack(item, 2));
        assert!(l.entities.is_empty());
    }
}

#[test]
fn minecart_collects_twenty_per_second_without_a_block_hopper() {
    let (mut l, mut w, id) = cart(Block::Rail);
    put(&mut l, &mut w, UP, Block::Chest);
    l.prepare_storage(&mut w, UP);
    *l.storage_slot(UP, 0).unwrap() = stack(265, 24);
    for n in 1..=20 {
        if n == 11 {
            reload(&mut l, &mut w);
            w.get(-1, 111, 3);
        }
        advance(&mut l, &mut w);
        assert_eq!(l.cart_slots(id).unwrap()[0], stack(265, n));
        assert_eq!(l.chest(UP).unwrap()[0], stack(265, 24 - n));
    }
}

#[test]
fn same_tick_power_stops_and_restarts_collection() {
    let (mut l, mut w, id) = cart(Block::ActivatorRail);
    put(&mut l, &mut w, UP, Block::Chest);
    l.prepare_storage(&mut w, UP);
    *l.storage_slot(UP, 0).unwrap() = stack(4, 5);
    put(&mut l, &mut w, EAST, Block::Lever);
    assert!(l.machines.interact(&mut w, EAST, 0));
    advance(&mut l, &mut w);
    assert!(at(&mut w, P).activator_powered());
    assert_eq!(l.cart_slots(id).unwrap()[0], None);
    reload(&mut l, &mut w);
    assert_eq!(
        l.fleet.views().next().unwrap().kind,
        VehicleKind::HopperCart { enabled: false }
    );
    assert!(l.machines.interact(&mut w, EAST, l.time));
    advance(&mut l, &mut w);
    assert!(!at(&mut w, P).activator_powered());
    assert_eq!(l.cart_slots(id).unwrap()[0], stack(4, 1));
}

#[test]
fn empty_slots_do_not_slide_on_extraction_or_drop_twice() {
    let (mut l, mut w, id) = cart(Block::Rail);
    l.edit_cart_slot(id, 3, |s| *s = stack(388, 1)).unwrap();
    l.edit_cart_slot(id, 4, |s| *s = stack(210, 3)).unwrap();
    assert_eq!(l.fleet.take_cargo_if(id, |_, _| true), Some((388, 0)));
    reload(&mut l, &mut w);
    assert_eq!(
        l.cart_slots(id).unwrap(),
        [None, None, None, None, stack(210, 3)]
    );
    assert_eq!(l.fleet.break_vehicle(id), vec![(210, 0, 3), (408, 0, 1)]);
    assert!(l.fleet.break_vehicle(id).is_empty());
}

fn aimed() -> Aim {
    Aim {
        feet: [-0.5, 110., 6.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: None,
        can_place: true,
    }
}

fn gesture(l: &mut Life, w: &mut World, actor: &mut Explorer, c: Command) {
    l.act(w, actor, aimed(), false, Some(c));
}

#[test]
fn two_viewers_share_live_slots_and_a_stale_gesture_returns_the_cursor_once() {
    let (mut l, mut w, id) = cart(Block::Rail);
    let (mut a, mut b) = (Explorer::default(), Explorer::default());
    a.pack.items.belt[0] = stack(4, 16);
    for who in [&mut a, &mut b] {
        gesture(&mut l, &mut w, who, Command::Use);
        assert_eq!(who.station, Station::HopperCart(id));
        assert_eq!(l.storage_view(&who.station), Some(vec![None; 5]));
    }
    for i in [5, 6, 27, 53, 255] {
        gesture(
            &mut l,
            &mut w,
            &mut a,
            Command::MoveStack(Slot::Belt(0), Slot::Chest(i)),
        );
        assert_eq!(a.pack.items.belt[0], stack(4, 16));
    }
    gesture(&mut l, &mut w, &mut a, Command::QuickMove(Slot::Belt(0)));
    gesture(&mut l, &mut w, &mut b, Command::Click(Slot::Chest(0), true));
    assert_eq!(b.pack.cursor, stack(4, 8));
    let mut sweep = Spread::default();
    for i in 1..5 {
        assert!(sweep.visit(Slot::Chest(i), b.pack.cursor.unwrap(), None));
    }
    gesture(&mut l, &mut w, &mut b, Command::Spread(sweep));
    assert_eq!(
        l.cart_slots(id).unwrap(),
        [
            stack(4, 8),
            stack(4, 1),
            stack(4, 1),
            stack(4, 1),
            stack(4, 1)
        ]
    );
    gesture(&mut l, &mut w, &mut a, Command::SwapBelt(Slot::Chest(2), 1));
    assert_eq!(a.pack.items.belt[1], stack(4, 1));
    assert_eq!(
        l.fleet.break_vehicle(id),
        [(4, 0, 8), (4, 0, 1), (4, 0, 1), (4, 0, 1), (408, 0, 1)]
    );
    let replacement = l
        .fleet
        .launch(
            &mut w,
            VehicleKind::from_item(408).unwrap(),
            P,
            [1., 0., 0.],
        )
        .unwrap();
    assert_ne!(replacement, id);
    for who in [&mut a, &mut b] {
        gesture(&mut l, &mut w, who, Command::Click(Slot::Chest(1), false));
        assert_eq!(who.station, Station::Closed);
        assert!(who.pack.cursor.is_none());
    }
    assert_eq!(b.pack.items.belt[0], stack(4, 4));
    assert_eq!(l.cart_slots(replacement).unwrap(), [None; 5]);
}

#[test]
fn cart_motion_closes_inventory_before_the_next_click() {
    let (mut l, mut w, id) = cart(Block::ActiveRail);
    for i in 1..=16 {
        w.set(P[0] + i, P[1], P[2], Block::ActiveRail);
    }
    let mut actor = Explorer::default();
    gesture(&mut l, &mut w, &mut actor, Command::Use);
    assert_eq!(actor.station, Station::HopperCart(id));
    actor.pack.cursor = stack(4, 6);
    for t in 1..=26 {
        l.fleet.tick(&mut w, &mut l.machines, &[center(P)], t);
    }
    assert!(!l.validate_station(&mut w, &mut actor, aimed().feet));
    assert_eq!(actor.station, Station::Closed);
    assert_eq!(actor.pack.items.belt[0], stack(4, 6));
    assert_eq!(l.cart_slots(id).unwrap(), [None; 5]);
}

#[test]
fn malformed_vehicle_and_slot_payloads_do_not_acquire_an_owner() {
    use serde_json::{from_value, json, to_value};
    let (mut l, _, id) = cart(Block::Rail);
    assert!(l.fleet.store(id, 265, 0, 64));
    let clean = to_value(&l).unwrap();
    assert!(clean["fleet"]["crafts"][0].is_object());
    for (key, bad) in [
        ("rider", json!(2)),
        ("fuel", json!(1)),
        ("cargo", json!([[265, 0, 1]])),
    ] {
        let mut value = clean.clone();
        value["fleet"]["crafts"][0][key] = bad;
        assert!(from_value::<Life>(value).is_err(), "{key}");
    }
    for raw in [
        [0, 1, 0],
        [0, 0, 1],
        [4, 0, 0],
        [4, 0, 65],
        [65535, 0, 1],
        [588, 275, 1],
        [257, 251, 1],
        [408, 1, 1],
        [211, 0, 65],
    ] {
        let mut value = clean.clone();
        value["fleet"]["crafts"][0]["cargo"][0] = json!(raw);
        assert!(from_value::<Life>(value).is_err(), "{raw:?}");
    }
    for broken in [0, id + 1] {
        let mut value = clean.clone();
        value["fleet"]["crafts"][0]["view"]["id"] = json!(broken);
        assert!(from_value::<Life>(value).is_err());
    }
    let mut duplicate = clean.clone();
    let vehicle = clean["fleet"]["crafts"][0].clone();
    duplicate["fleet"]["crafts"]
        .as_array_mut()
        .unwrap()
        .push(vehicle);
    assert!(from_value::<Life>(duplicate).is_err());
}

#[test]
fn cart_on_a_seam_keeps_strict_pickup_bounds_after_reload() {
    use serde_json::{from_value, json, to_value};
    for x in [-65_536, -16, 0, 16, 65_536] {
        let mut w = World::new(79);
        for u in x - 1..=x + 1 {
            w.set(u, 110, 3, Block::Stone);
            w.set(u, 111, 3, Block::Rail);
        }
        let mut l = Life::default();
        let kind = VehicleKind::HopperCart { enabled: true };
        let id = l
            .fleet
            .launch(&mut w, kind, [x, 111, 3], [1., 0., 0.])
            .unwrap();
        let mut saved = to_value(l).unwrap();
        // Restore a cart centered exactly on the seam.
        let x = x as f32;
        saved["fleet"]["crafts"][0]["view"]["at"][0] = json!(x);
        for edge in [x - 0.865, x + 0.865] {
            for drop_x in [edge.next_down(), edge, edge.next_up()] {
                let mut l: Life = from_value(saved.clone()).unwrap();
                l.drop_stack([drop_x, 111.25, 3.5], Stack::one(4));
                l.tick(&mut w, &[[x, 111., 11.5]]);
                let inside = (drop_x - x).abs() < 0.865;
                assert_eq!(
                    l.cart_slots(id).unwrap()[0],
                    inside.then(|| Stack::one(4)),
                    "{x} {drop_x}"
                );
            }
        }
    }
}

#[test]
fn single_cover_collection_respects_item_bounds_and_excludes_the_next_level() {
    let (mut l, mut w, id) = cart(Block::Rail);
    put(&mut l, &mut w, UP, Block::Stone);
    for (k, p) in [
        (1, [-0.5, 114., 3.5]),
        (2, [0.4, 111.15, 3.5]),
        (3, [-0.5, 113., 3.5]),
        (4, [-1.35, 111.15, 3.5]),
    ] {
        l.drop_stack(p, Stack::one(k));
    }
    for _ in 0..3 {
        advance(&mut l, &mut w);
    }
    assert_eq!(
        l.cart_slots(id).unwrap(),
        [stack(3, 1), stack(4, 1), None, None, None]
    );
    assert_eq!(l.entities.len(), 2);
}

mod validation;

#[test]
fn locked_carts_still_accept_side_feeds_and_the_lower_hopper_can_drain_them() {
    // A lever on stone also strongly powers the block beside the lower
    // hopper. Glass keeps the collector paused but insulates that hopper.
    for (support, drain) in [(Block::Stone, false), (Block::Glass, true)] {
        let (mut l, mut w, id) = cart(Block::ActivatorRail);
        put(&mut l, &mut w, DOWN, Block::Hopper);
        put(&mut l, &mut w, offset(EAST, [0, -1, 0]), support);
        put(&mut l, &mut w, EAST, Block::Lever);
        assert!(l.machines.interact(&mut w, EAST, 0));
        let west = offset(P, [-1, 0, 0]);
        put(&mut l, &mut w, west, Block::HopperEast);
        slots(&mut l, west)[0] = stack(4, 12);
        for _ in 0..20 {
            advance(&mut l, &mut w);
        }
        assert_eq!(
            l.fleet.views().next().unwrap().kind,
            VehicleKind::HopperCart { enabled: false }
        );
        assert_eq!(at(&mut w, DOWN), Block::hopper([0, -1, 0], drain));
        let cargo = if drain { None } else { stack(4, 3) };
        let below = if drain { stack(4, 3) } else { None };
        for pass in 0..2 {
            if pass == 1 {
                reload(&mut l, &mut w);
            }
            assert_eq!(l.cart_slots(id).unwrap(), [cargo, None, None, None, None]);
            assert_eq!(l.hopper(DOWN).unwrap()[0], below);
            assert_eq!(l.hopper(west).unwrap()[0], stack(4, 9));
        }
    }
}

#[test]
fn cart_never_pushes_into_a_chest_and_brewing_wells_are_extracted_before_returned_glass() {
    let (mut l, mut w, id) = cart(Block::Rail);
    put(&mut l, &mut w, DOWN, Block::Chest);
    l.prepare_storage(&mut w, DOWN);
    put(&mut l, &mut w, UP, Block::BrewingStand);
    l.stand(UP).ingredient = stack(374, 1);
    l.stand(UP).bottles[2] = stack(373, 1);
    l.stand(UP).fuel.powder = stack(377, 2);
    advance(&mut l, &mut w);
    assert_eq!(l.cart_slots(id).unwrap()[0], stack(373, 1));
    for _ in 0..9 {
        advance(&mut l, &mut w);
    }
    assert!(l.chest(DOWN).unwrap().iter().all(Option::is_none));
    assert_eq!(
        l.cart_slots(id).unwrap(),
        [stack(373, 1), stack(374, 1), None, None, None]
    );
    assert_eq!(l.stand(UP).ingredient, None);
    assert_eq!(l.stand(UP).fuel.powder, stack(377, 2));
}

#[test]
fn five_hit_cart_returns_a_single_assembled_carrier_and_exact_contents() {
    let (mut l, mut w, id) = cart(Block::Rail);
    assert!(l.fleet.store(id, 210, 0, 64));
    let mut a = Explorer::default();
    for _ in 0..4 {
        gesture(&mut l, &mut w, &mut a, Command::Attack);
        assert_eq!(l.cart_slots(id).unwrap()[0], stack(210, 1));
    }
    gesture(&mut l, &mut w, &mut a, Command::Attack);
    assert!(l.cart_slots(id).is_none());
    let loose = l
        .entities
        .iter()
        .filter_map(|e| {
            if let Body::Drop(s) = e.body {
                Some(s)
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    assert_eq!(loose, [Stack::one(210), Stack::one(408)]);
}

#[test]
fn a_pre_hopper_fleet_keeps_occupied_seats_loose_cargo_and_ids() {
    use serde_json::{from_value, json, to_value};
    // Explicit old schema, so serializing the new type cannot mask drift.
    let make = |id, kind: &str, rider: Option<u64>| {
        json!({
            "view":{"id":id,"kind":kind,"at":[f64::from(id),111.25,-2.5],"yaw":0.0},
            "dir":[1.0,0.0],"speed":0.125,"fuel":0,"cargo":[],
            "rider":rider,"last_ridden":67
        })
    };
    let mut source = json!({"next":7,"crafts":[
        make(1,"Boat",Some(2)),make(3,"Cart",Some(6)),
        make(4,"ChestCart",None),make(7,"FurnaceCart",None)
    ]});
    let enchanted = (1_u64 << 52) | 249;
    source["crafts"][2]["cargo"] = json!([[4, 0, 31], [257, enchanted, 1], [373, 65535, 1]]);
    source["crafts"][3]["fuel"] = json!(123);
    let mut saved = to_value(Life::default()).unwrap();
    saved["fleet"] = source.clone();
    let mut restored: Life = from_value(saved.clone()).unwrap();
    // Upgrading changes only the wear envelope. Keep the entire historical
    // fleet, its riders, raw cargo, inactive fuel and next id identical as
    // JSON values across subsequent saves.
    let modern = json!(["equipment_cargo", source, []]);
    assert_eq!(to_value(&restored).unwrap()["fleet"], modern);
    restored = from_value(to_value(restored).unwrap()).unwrap();
    let view = restored.fleet.vehicle_chest_slots(4).unwrap();
    assert_eq!(view.len(), 27);
    assert_eq!(view[2], (373, 65535, 1));
    assert_eq!(view[26], (0, 0, 0));
    assert_eq!(to_value(&restored).unwrap()["fleet"], modern);
    let mut spent = to_value(&restored).unwrap();
    spent["fleet"][1]["crafts"][2]["cargo"][1][1] = json!(enchanted + 1);
    assert!(from_value::<Life>(spent).is_err());
    let mut legacy = saved.clone();
    legacy["fleet"]["crafts"][2]["cargo"][1][1] = json!(enchanted + 1);
    let recovered: Life = from_value(legacy).unwrap();
    assert_eq!(to_value(&recovered).unwrap()["fleet"], modern);
    let mut edited = restored.clone();
    *edited.fleet.window_slot(4, 26).unwrap() = (407, 0, 1);
    let edited: Life = from_value(to_value(edited).unwrap()).unwrap();
    let slots = edited.fleet.vehicle_chest_slots(4).unwrap();
    assert_eq!(&slots[..26], &view[..26]);
    assert_eq!(slots[26], (407, 0, 1));
    assert_eq!(restored.fleet.rider_kind(2), Some(VehicleKind::Boat));
    assert_eq!(restored.fleet.rider_kind(6), Some(VehicleKind::Cart));
    assert_eq!(restored.fleet.unload(4), Some((373, 65535, 1)));
    assert_eq!(restored.fleet.unload(4), Some((257, enchanted, 1)));
    assert_eq!(restored.fleet.unload(4), Some((4, 0, 31)));
    for rider in [0, 1, 2, 3, 4, 7, 8] {
        saved["fleet"]["crafts"][1]["rider"] = json!(rider);
        assert!(from_value::<Life>(saved.clone()).is_err(), "{rider}");
    }
}

#[test]
fn placed_activator_steps_recompute_after_reload_and_support_loss() {
    for [dx, dz] in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
        for high_first in [true, false] {
            let mut l = Life::default();
            let mut w = World::new(79);
            let mut actor = Explorer::default();
            let high = offset(P, [dx, 1, dz]);
            let riser = offset(high, [0, -1, 0]);
            let feet = [1.5, 111.0, 5.5];
            for q in if high_first { [high, P] } else { [P, high] } {
                let floor = offset(q, [0, -1, 0]);
                w.set(floor[0], floor[1], floor[2], Block::Stone);
                actor.pack.items.belt[0] = stack(211, 1);
                let aim = Aim {
                    feet,
                    hit: Some((floor, q)),
                    slot: 0,
                    direction: [dx as f32, -1., dz as f32],
                    can_place: true,
                };
                assert_eq!(
                    l.act(&mut w, &mut actor, aim, false, Some(Command::Use))
                        .changed,
                    Some(q)
                );
                assert_eq!(actor.pack.items.belt[0], None);
            }
            advance(&mut l, &mut w);
            assert_eq!(
                at(&mut w, P),
                Block::activator(dx != 0, Some([dx, dz]), false, false)
            );
            assert_eq!(
                at(&mut w, high),
                Block::activator(dx != 0, None, false, false)
            );
            reload(&mut l, &mut w);
            assert_eq!(at(&mut w, P).activator_rise(), Some([dx, dz]));
            assert!(l.change(&mut w, riser, Block::Air));
            for _ in 0..3 {
                l.tick(&mut w, &[feet]);
            }
            assert_eq!(at(&mut w, high), Block::Air);
            assert_eq!(at(&mut w, P), Block::activator(dx != 0, None, false, false));
            let dropped = l
                .entities
                .iter()
                .filter_map(|e| {
                    if let Body::Drop(s) = e.body {
                        Some(s)
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>();
            assert_eq!(dropped, [Stack::one(211)]);
        }
    }
}

#[test]
fn a_crowd_cannot_hide_a_selected_vehicle_or_confuse_colliding_entity_ids() {
    let (mut l, _, id) = cart(Block::Rail);
    let feet = aimed().feet;
    // More than two frames forces the streaming priority filter as well
    // as the final sort. Residents and carts use separate ID counters.
    for _ in 0..=2 * Life::VIEW_LIMIT {
        l.entity(feet, Body::Creature(Creature::Pig), 1);
    }
    assert_eq!(l.entities[0].id, id);
    let plain = l.visible(feet);
    assert_eq!(plain.len(), Life::VIEW_LIMIT);
    assert!(
        plain
            .iter()
            .all(|e| matches!(e.body, Body::Creature(Creature::Pig)))
    );
    let selected = l.visible_for(feet, &Station::HopperCart(id));
    assert_eq!(selected.len(), Life::VIEW_LIMIT);
    let mut colliding = selected.iter().filter(|e| e.id == id);
    assert!(matches!(colliding.next().unwrap().body,Body::Vehicle(k,_) if k.hopper()));
    assert!(matches!(
        colliding.next().unwrap().body,
        Body::Creature(Creature::Pig)
    ));
    assert!(colliding.next().is_none());
}

#[test]
fn a_hopper_pulls_from_a_cart_overhanging_the_edge_after_reload() {
    use serde_json::{from_value, json, to_value};

    for x in [-16, 0, 16] {
        let mut w = World::new(79);
        let mut life = Life::default();
        let below = [x, 110, 3];
        put(&mut life, &mut w, below, Block::Hopper);
        w.set(x - 1, 110, 3, Block::Stone);
        for u in [x - 1, x] {
            w.set(u, 111, 3, Block::Rail);
        }
        let id = life
            .fleet
            .launch(
                &mut w,
                VehicleKind::ChestCart,
                [x - 1, 111, 3],
                [1., 0., 0.],
            )
            .unwrap();
        assert!(life.fleet.store(id, 4, 0, 64));
        let mut saved = to_value(life).unwrap();
        let edge = x as f32 - 0.49;
        for a in [edge.next_down(), edge, edge.next_up()] {
            saved["fleet"]["crafts"][0]["view"]["at"][0] = json!(a);
            let mut trial: Life = from_value(saved.clone()).unwrap();
            trial.tick(&mut w, &[center(below)]);
            let overlaps = x as f32 - a < 0.49;
            assert_eq!(
                trial.hopper(below).unwrap()[0],
                overlaps.then(|| Stack::one(4))
            );
            assert_eq!(trial.fleet.stored_stacks().count(), usize::from(!overlaps));
        }
    }
}

#[test]
fn the_top_of_a_cart_on_a_slope_accepts_the_outlet_above_it() {
    use serde_json::{from_value, json, to_value};

    let (mut life, mut w) = (Life::default(), World::new(79));
    for (x, y, b) in [
        (3, 110, Block::Stone),
        (3, 111, Block::Rail),
        (4, 111, Block::Stone),
        (4, 112, Block::Rail),
    ] {
        w.set(x, y, 3, b);
    }
    let sender = [3, 112, 4];
    put(&mut life, &mut w, sender, Block::hopper([0, 0, -1], true));
    slots(&mut life, sender)[0] = stack(4, 1);
    let id = life
        .fleet
        .launch(&mut w, VehicleKind::ChestCart, [3, 111, 3], [1., 0., 0.])
        .unwrap();
    let mut saved = to_value(life).unwrap();
    for (x, inside) in [(3.15998_f32, false), (3.16, true)] {
        saved["fleet"]["crafts"][0]["view"]["at"][0] = json!(x);
        let mut trial: Life = from_value(saved.clone()).unwrap();
        trial.tick(&mut w, &[[3.5, 111., 9.5]]);
        let bottom = trial.fleet.views().next().unwrap().at[1];
        assert_eq!(112. - bottom < 0.7, inside);
        assert_eq!(
            trial.fleet.take_cargo_if(id, |_, _| true),
            inside.then_some((4, 0))
        );
        assert_eq!(trial.hopper(sender).unwrap()[0].is_none(), inside);
    }
}

#[test]
fn a_piston_driven_rail_checks_its_floor_across_an_immediate_checkpoint() {
    let trigger = offset(P, [-2, 0, 0]);
    let target_floor = offset(EAST, [0, -1, 0]);
    let observer = [[-0.5, 111., 7.5]];
    for rail in [
        Block::ActivatorRailEastWest,
        Block::Rail,
        Block::PoweredRail,
        Block::DetectorRail,
    ] {
        for supported in [false, true] {
            let (mut l, mut w) = (Life::default(), World::new(79));
            let [x, y, z] = target_floor;
            w.set(x, y, z, if supported { Block::Stone } else { Block::Air });
            put(&mut l, &mut w, DOWN, Block::Hopper);
            slots(&mut l, DOWN)[0] = stack(4, 37);
            put(&mut l, &mut w, offset(P, [-1, 0, 0]), Block::StickyPiston);
            put(&mut l, &mut w, trigger, Block::Lever);
            put(&mut l, &mut w, P, rail);
            for _ in 0..8 {
                l.tick(&mut w, &observer);
                l.take_changes();
            }
            assert!(l.machines.interact(&mut w, trigger, l.time));
            l.tick(&mut w, &observer);
            assert!(at(&mut w, P).is_piston_head());
            assert_eq!(at(&mut w, EAST).launch_id(), rail.launch_id());
            // Save before anyone consumes the rendering and network changes.
            reload(&mut l, &mut w);
            assert_eq!(at(&mut w, target_floor) == Block::Stone, supported);
            for _ in 0..4 {
                l.tick(&mut w, &observer);
                l.take_changes();
            }
            let dropped = l
                .entities
                .iter()
                .filter_map(|e| match e.body {
                    Body::Drop(s) if s.id == rail.launch_id() => Some(u32::from(s.count)),
                    _ => None,
                })
                .sum::<u32>();
            let expected = if supported { rail.launch_id() } else { 0 };
            assert_eq!(at(&mut w, EAST).launch_id(), expected, "{rail:?}");
            assert_eq!(dropped, u32::from(!supported), "{rail:?}");
            assert_eq!(l.hopper(DOWN).unwrap()[0], stack(4, 37));
        }
    }
}
