use super::*;
use crate::{CraftGrid, creative, mining::harvest_state, placement};
use rustcraft_voxel::Block::*;

const SITE: Cell = [0, 100, 0];
const LOOK: Aim = Aim {
    feet: [0.5, 100., 2.5],
    hit: Some((SITE, [0, 100, 1])),
    can_place: true,
    ..AIM
};

fn arena(g: Generator, b: Block) -> (World, Life, Explorer) {
    let mut w = World::with_generator(7, g);
    let mut a = Explorer::default();
    a.journey.dimension = Dimension::of(&w);
    for x in -1..=1 {
        for z in -1..=3 {
            for y in 98..=104 {
                w.set(x, y, z, if y == 99 { Obsidian } else { Air });
            }
        }
    }
    w.set(0, 100, 0, b);
    (w, Life::default(), a)
}

fn saved(w: &World) -> World {
    let mut data = vec![];
    w.snapshot().write_to(&mut data).unwrap();
    World::from_bytes(&data).unwrap()
}

fn end_ring(w: &mut World) -> [Cell; 12] {
    for offset in -1..=1 {
        w.set(offset, 100, -2, EndPortalFrameSouth);
        w.set(2, 100, offset, EndPortalFrameWest);
        w.set(offset, 100, 2, EndPortalFrameNorth);
        w.set(-2, 100, offset, EndPortalFrameEast);
    }
    let (origin, frames) = rustcraft_voxel::portals::end_frame(w, [0, 100, -2]).unwrap();
    assert_eq!(origin, SITE);
    frames
}

fn insert_eye(life: &mut Life, w: &mut World, actor: &mut Explorer, p: Cell) {
    let aim = Aim {
        feet: [0.5, 102., 0.5],
        hit: Some((p, [p[0], p[1] + 1, p[2]])),
        ..LOOK
    };
    life.act(w, actor, aim, false, Some(Command::Use));
}

#[test]
fn end_portal_observer_pulses_once_for_the_first_or_last_eye_across_reload() {
    let socket = [0, 100, -2];
    let watching = [0, 100, -3];
    let sideways = [0, 99, -2];
    for last in [false, true] {
        let (mut w, mut life, mut actor) = arena(Generator::Void, Air);
        let frames = end_ring(&mut w);
        actor.pack.items.belt[0] = Some(Stack {
            count: 13,
            ..Stack::one(381)
        });
        if last {
            for p in frames.into_iter().filter(|&p| p != socket) {
                insert_eye(&mut life, &mut w, &mut actor, p);
            }
        }
        for p in [watching, sideways] {
            assert!(life.change(&mut w, p, Observer));
            life.machines.edit(&mut w, p, [0., 0., 1.], [0, -1, 0]);
        }
        let players = [[0.5, 102., 0.5]];
        life.tick(&mut w, &players);
        life.take_changes();
        insert_eye(&mut life, &mut w, &mut actor, socket);
        assert_eq!(at(&mut w, SITE), if last { EndPortal } else { Air });
        let spare = actor.pack.items.belt[0];
        assert_eq!(spare.unwrap().count, if last { 1 } else { 12 });
        for elapsed in 0..15 {
            // Save before the first sample and again after the falling edge.
            if matches!(elapsed, 0 | 5) {
                w = saved(&w);
                life = reload(&life);
            }
            if elapsed == 10 {
                insert_eye(&mut life, &mut w, &mut actor, socket);
                assert_eq!(actor.pack.items.belt[0], spare);
            }
            life.tick(&mut w, &players);
            life.take_changes();
            let expected = if matches!(elapsed, 2 | 3) { 15 } else { 0 };
            assert_eq!(life.machines.signal(watching), expected, "{last} {elapsed}");
            assert_eq!(life.machines.signal(sideways), 0);
        }
    }
}

#[test]
fn end_portal_releases_chest_dispenser_and_unsupported_torch_once_across_reload() {
    use rustcraft_voxel::portals;

    let (mut w, mut life, mut actor) = arena(Generator::Void, Stone);
    let frames = end_ring(&mut w);
    let chest = [-1, 100, 0];
    let dispenser = [1, 100, 0];
    let torch = [0, 101, 0];
    let diamonds = Stack {
        count: 7,
        ..Stack::one(264)
    };
    assert!(life.change(&mut w, chest, Chest));
    assert!(life.open_storage(&mut w, chest));
    *life.storage_slot(chest, 26).unwrap() = Some(diamonds);
    assert!(life.change(&mut w, dispenser, Dispenser));
    assert!(life.machines.load_dispenser(&mut w, dispenser, 262, 0, 64));
    assert!(life.change(&mut w, torch, Torch));
    life.torches.insert(torch);
    actor.pack.items.belt[0] = Some(Stack {
        count: 13,
        ..Stack::one(381)
    });
    for &frame in &frames[..11] {
        insert_eye(&mut life, &mut w, &mut actor, frame);
    }
    // Drain the placement updates before removing the torch's support.
    life.tick(&mut w, &[LOOK.feet]);
    life.take_changes();
    assert_eq!(at(&mut w, torch), Torch);
    assert_eq!(life.chest(chest).unwrap()[26], Some(diamonds));
    assert!(drops(&life).is_empty());
    insert_eye(&mut life, &mut w, &mut actor, frames[11]);
    let changes = life.take_changes();
    for p in portals::end_interior(SITE) {
        assert_eq!(at(&mut w, p), EndPortal);
        assert!(changes.contains(&p));
    }
    assert!(life.chest(chest).is_none());
    assert!(life.machines.is_empty());
    assert_eq!(life.machines.stored_stacks().next(), None);
    assert_eq!(drops(&life), [4, 23, 54, 262, 264]);
    assert!(
        life.entities
            .iter()
            .any(|e| matches!(e.body, Body::Drop(s) if s == diamonds))
    );

    // Save with the support update pending. A repeated press on the last
    // socket must leave the spare eye and all of the original drops alone.
    w = saved(&w);
    life = reload(&life);
    insert_eye(&mut life, &mut w, &mut actor, frames[11]);
    assert_eq!(actor.pack.items.belt[0], Some(Stack::one(381)));
    for _ in 0..2 {
        life.tick(&mut w, &[LOOK.feet]);
        assert_eq!(at(&mut w, torch), Air);
        assert!(!life.torches.contains(&torch));
        assert_eq!(drops(&life), [4, 23, 50, 54, 262, 264]);
    }
}

#[test]
fn end_portal_preserves_packed_boxes_and_removes_paired_blocks_once() {
    let (mut w, mut life, _) = arena(Generator::Void, Air);
    let cargo = Stack::one(388);
    assert!(life.change(&mut w, SITE, GreenShulkerBox));
    *life.storage_slot(SITE, 7).unwrap() = Some(cargo);
    let foot = [1, 100, 0];
    let (head, other) = BedFootNorth.bed_partner(foot).unwrap();
    assert!(life.change(&mut w, foot, BedFootNorth));
    assert!(life.change(&mut w, head, other));
    let lower = [-1, 99, 0];
    let (upper, other) = IronDoor.door_partner(lower).unwrap();
    assert!(life.change(&mut w, lower, IronDoor));
    assert!(life.change(&mut w, upper, other));
    let lever = [0, 100, 1];
    assert!(life.change(&mut w, lever, LeverFloorNorth));
    life.machines
        .edit(&mut w, lever, LOOK.direction, [0, -1, 0]);
    assert!(life.machines.interact(&mut w, lever, 0));
    life.machines.tick(&mut w, 0);
    assert_eq!(life.machines.signal(lever), 15);

    life.open_end_portal(&mut w, SITE);
    assert_eq!(life.machines.signal(lever), 0);
    assert_eq!(at(&mut w, lower), Air);
    for p in [SITE, upper, head, foot, lever] {
        assert_eq!(at(&mut w, p), EndPortal);
    }
    assert_eq!(drops(&life), [69, 330, 355, GreenShulkerBox.launch_id()]);
    let mut life: Life = reload(&life);
    Life::check_custody(
        [(Dimension::Overworld, &life)].into_iter(),
        std::iter::empty(),
    )
    .unwrap();
    let packed = life
        .entities
        .iter()
        .find_map(|e| match e.body {
            Body::Drop(s) if s.is_shulker_box() => Some(s),
            _ => None,
        })
        .unwrap();
    assert_eq!(life.shulkers.take(packed).unwrap()[7], Some(cargo));
}

#[test]
fn craft_pick_place_and_mine_only_the_portable_forms() {
    assert!(harvest_state(EndGateway, 278, false, true).is_none());
    assert_eq!(placement::pick(EndGateway), None);
    assert!(!Stack::one(4382).valid());
    assert!(!EndGateway.is_solid());
    assert_eq!(EndGateway.emission(), 15);
    assert_eq!(Block::respawn_anchor(5), None);
    for (key, id, base, ingredients, pick) in [
        (
            "lodestone",
            4383,
            Lodestone,
            [128, 128, 128, 128, 265, 128, 128, 128, 128],
            270,
        ),
        (
            "respawn_anchor",
            4384,
            RespawnAnchor,
            [4223, 4223, 4223, 89, 89, 89, 4223, 4223, 4223],
            278,
        ),
    ] {
        let stack = Stack::one(id);
        let mut grid = CraftGrid {
            slots: ingredients.map(|i| Some(Stack::one(i))),
        };
        assert_eq!(grid.result(true), Some(stack));
        grid.slots[4] = Some(Stack::one(4));
        assert_ne!(grid.result(true), Some(stack));
        assert!(stack.valid());
        assert_eq!(
            creative::search(key)
                .filter(|(i, _, _)| creative::key(*i as usize) == Some(key))
                .count(),
            1
        );
        assert_eq!(placement::block(stack), Some(base));
        let (mut w, mut l, mut a) = arena(Generator::Tall, Air);
        a.pack.items.belt[0] = Some(stack);
        l.act(
            &mut w,
            &mut a,
            Aim {
                hit: Some(([0, 99, 0], SITE)),
                ..LOOK
            },
            false,
            Some(Command::Use),
        );
        assert_eq!(at(&mut w, SITE), base);
        for &b in Block::ALL.iter().filter(|b| b.launch_id() == id) {
            assert_eq!(placement::pick(b), Some(stack));
            assert_eq!(
                harvest_state(b, if id == 4384 { 257 } else { 0 }, false, true)
                    .unwrap()
                    .drop,
                None
            );
            assert_eq!(
                harvest_state(b, pick, false, true).unwrap().drop,
                Some(stack)
            );
        }
    }
}

#[test]
fn binding_tracks_dimension_and_removal_even_in_an_unloaded_column() {
    let (mut w, mut l, mut a) = arena(Generator::Tall, Lodestone);
    a.pack.items.belt[0] = Some(Stack {
        count: 2,
        ..Stack::one(345)
    });
    l.act(&mut w, &mut a, LOOK, false, Some(Command::Use));
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(345)));
    assert!(a.journal.has(crate::progress::Goal::Lodestone));
    let bound = *a
        .pack
        .items
        .belt
        .iter()
        .chain(&a.pack.items.bag)
        .flatten()
        .find(|s| s.id == 692)
        .unwrap();
    assert!(bound.valid());
    assert!(
        !Stack {
            meta: u64::MAX,
            ..bound
        }
        .valid()
    );
    assert_eq!(bound.lodestone_target(&w), Some(SITE));
    let mut a: Explorer = reload(&a);
    a.pack.items.belt[0] = Some(bound);
    a.gear.offhand = Some(bound);
    let nether = World::with_generator(7, Generator::TallNether);
    assert_eq!(bound.lodestone_target(&nether), None);
    a.check_lodestones(&nether);
    let mut w = saved(&w);
    a.check_lodestones(&w);
    assert_eq!(a.pack.items.belt[0], Some(bound));
    assert_eq!(a.gear.offhand, Some(bound));
    assert_eq!(a.offhand_view().unwrap().stack, Stack::one(692));
    assert_eq!(bound.lodestone_target(&w), Some(SITE));
    w.set(0, 100, 0, Air);
    a.check_lodestones(&saved(&w));
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(692)));
    assert_eq!(a.gear.offhand, Some(Stack::one(692)));
    w.set(0, 100, 0, Lodestone);
    assert_eq!(a.pack.items.belt[0].unwrap().lodestone_target(&w), None);
    assert_eq!(a.gear.offhand.unwrap().lodestone_target(&w), None);
    l.act(&mut w, &mut a, LOOK, false, Some(Command::Use));
    assert_eq!(a.pack.items.belt[0], Some(bound));
}

#[test]
fn charge_bind_save_and_spend_one_per_nether_death() {
    let (mut w, mut l, mut a) = arena(Generator::TallNether, RespawnAnchor);
    a.bed = Some([10; 3]);
    l.act(&mut w, &mut a, LOOK, false, Some(Command::Use));
    assert_eq!(a.anchor, None);
    a.pack.items.belt[0] = Some(Stack {
        count: 5,
        ..Stack::one(89)
    });
    for (n, light) in [0, 3, 7, 11, 15].into_iter().enumerate() {
        let b = at(&mut w, SITE);
        assert_eq!(b.anchor_charges(), Some(n as u8));
        assert_eq!(a.journal.has(crate::progress::Goal::Anchor), n == 4);
        assert_eq!(b.emission(), light);
        assert_eq!(a.anchor, None);
        l.act(&mut w, &mut a, LOOK, false, Some(Command::Use));
    }
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(89)));
    assert_eq!(a.anchor, Some(SITE));
    assert_eq!(a.bed, None);
    let mut a: Explorer = reload(&a);
    let mut w = saved(&w);
    for n in (0..4).rev() {
        a.vitals.health = 0;
        let out = l.act(&mut w, &mut a, LOOK, false, Some(Command::Respawn));
        assert_eq!(out.teleport, Some([0.5, 100., -0.5]));
        assert_eq!(at(&mut w, SITE).anchor_charges(), Some(n));
    }
    a.vitals.health = 0;
    let out = l.act(&mut w, &mut a, LOOK, false, Some(Command::Respawn));
    let trip = out.travel.unwrap();
    assert_eq!(trip.dest, Dimension::Overworld);
    assert_eq!(a.anchor, None);
    l.depart_world(&mut w, &mut a, LOOK.feet);
    let mut home = World::new(7);
    let mut life = Life {
        time: 1400,
        ..Life::default()
    };
    life.arrive(&mut home, &mut a, trip);
    assert!(matches!(
        a.interaction.message(life.time),
        Some(Feedback::AnchorMissing)
    ));
}

#[test]
fn missing_blocked_and_hardcore_do_not_spend_charges() {
    for block in [Air, RespawnAnchor, RespawnAnchor1] {
        let (mut w, mut l, mut a) = arena(Generator::TallNether, block);
        a.anchor = Some(SITE);
        a.vitals.health = 0;
        a.mode = Mode::Hardcore;
        assert!(
            l.act(&mut w, &mut a, LOOK, false, Some(Command::Respawn))
                .teleport
                .is_none()
        );
        assert_eq!(a.vitals.health, 0);
        a.mode = Mode::Survival;
        for x in -1..=1 {
            for z in -1..=1 {
                w.set(x, 101, z, Obsidian);
                w.set(x, 102, z, Obsidian);
            }
        }
        let out = l.act(&mut w, &mut a, LOOK, false, Some(Command::Respawn));
        assert_eq!(out.travel.unwrap().dest, Dimension::Overworld);
        assert_eq!(at(&mut w, SITE), block);
        assert_eq!(a.anchor, None);
    }
}

#[test]
fn returning_through_exit_uses_anchor_without_debit() {
    use crate::progress::Goal;
    let (mut end, _, mut a) = arena(Generator::TallEnd, EndPortal);
    let (mut w, mut l, _) = arena(Generator::TallNether, RespawnAnchor1);
    a.anchor = Some(SITE);
    let mut trip = a.journey.contact(&mut end, center(SITE)).unwrap();
    a.resolve_anchor(&mut trip, Some(&mut w));
    assert_eq!(trip.dest, Dimension::Nether);
    assert!(!a.journal.has(Goal::Dragon));
    assert_eq!(l.arrive(&mut w, &mut a, trip), [0.5, 100., -0.5]);
    assert!(a.journal.has(Goal::Dragon));
    assert!(!a.journal.has(Goal::DragonKill));
    assert_eq!(at(&mut w, SITE), RespawnAnchor1);
}

#[test]
fn charging_is_safe_but_setting_spawn_explodes_in_other_dimensions() {
    for g in [Generator::Tall, Generator::TallEnd] {
        let (mut w, mut l, mut a) = arena(g, RespawnAnchor);
        a.pack.items.belt[0] = Some(Stack::one(89));
        l.act(&mut w, &mut a, LOOK, false, Some(Command::Use));
        assert_eq!(at(&mut w, SITE), RespawnAnchor1);
        assert!(l.blasts().is_empty());
        l.act(&mut w, &mut a, LOOK, false, Some(Command::Use));
        assert_eq!(l.blasts()[0].power, 5.);
        assert_eq!(at(&mut w, SITE), Fire);
        assert!(a.vitals.health < 20);
        assert_eq!(a.anchor, None);
    }
}

#[test]
fn dispenser_charges_without_setting_spawn() {
    let (mut w, mut l, _) = arena(Generator::TallNether, RespawnAnchor);
    let p = [0, 101, 0];
    let switch = [0, 102, 0];
    for (pos, b) in [(p, Dispenser), (switch, Lever)] {
        w.set(0, pos[1], 0, b);
        l.machines.edit(&mut w, pos, [0., -1., 0.], [0, -1, 0]);
    }
    assert!(l.machines.load_dispenser(&mut w, p, 89, 0, 64));
    l.machines.interact(&mut w, switch, 0);
    for _ in 0..6 {
        l.tick(&mut w, &[LOOK.feet]);
    }
    assert_eq!(at(&mut w, SITE), RespawnAnchor1);
}

const NEAR: Point = [60.5, 68., 0.5];
const FAR: Point = [1152.5, 65., 0.5];

fn defeat(w: &mut World, l: &mut Life) {
    let mut dragon = crate::dragon::Dragon::new(w.seed());
    dragon.phase = crate::dragon::Phase::Dying(199);
    l.encounter.dragon = Some(dragon);
    l.encounter_tick(w, &[NEAR], &[NEAR]);
}

#[test]
fn gateway_birth_travel_reload_cooldown_and_obstruction() {
    let mut w = World::with_generator(7, Generator::FurnishedEnd);
    let mut l = Life::default();
    let mut a = Explorer::default();
    a.journey.dimension = Dimension::End;
    let aim = Aim { feet: NEAR, ..AIM };
    assert_eq!(l.act(&mut w, &mut a, aim, false, None).teleport, None);
    assert_eq!(w.loaded_block(cell(FAR)), None);
    defeat(&mut w, &mut l);
    assert_eq!(at(&mut w, cell(NEAR)), EndGateway);
    assert_eq!(at(&mut w, cell(FAR)), EndGateway);
    let mut w = saved(&w);
    let mut l: Life = reload(&l);
    assert_eq!(w.loaded_block(cell(FAR)), None);
    l.time = 100;
    assert_eq!(l.gateway_beams(&w)[0], Some((cell(NEAR), true, 1.)));
    l.time = 200;
    assert_eq!(l.gateway_beams(&w), [None; 2]);
    w.set(59, 68, 0, Rail);
    let id = l
        .fleet
        .launch(
            &mut w,
            rustcraft_voxel::vehicles::VehicleKind::Cart,
            [59, 68, 0],
            aim.direction,
        )
        .unwrap();
    let ticket = l.fleet.board(id, l.time).unwrap();
    a.mount = Some(Ride::Craft(ticket));
    let riding = l.act(&mut w, &mut a, aim, false, None).teleport.unwrap();
    assert!(riding[0] < 61.);
    assert!(a.mount.is_some());
    l.arrivals.insert(a.owner, LOOK.feet);
    assert_eq!(
        l.act(&mut w, &mut a, aim, false, None).teleport,
        Some(LOOK.feet)
    );
    a.pending_fall = 8;
    a.falling = true;
    assert!(!a.journal.has(crate::progress::Goal::Gateway));
    let exit = l.act(&mut w, &mut a, aim, false, None).teleport.unwrap();
    assert_eq!(exit, [1153.5, 65., 0.5]);
    assert!(a.journal.has(crate::progress::Goal::Gateway));
    assert_eq!(a.pending_fall, 0);
    assert!(!a.falling);
    assert_eq!(l.enter_gateway(&mut w, exit), None);
    let mut l: Life = reload(&l);
    l.time += 20;
    assert_eq!(l.gateway_beams(&w)[0], Some((cell(NEAR), false, 1.)));
    // Another player can enter the block during its cooldown. Contact
    // counts even though this second player does not travel.
    let mut visitor = Explorer {
        owner: 11,
        ..Default::default()
    };
    visitor.journey.dimension = Dimension::End;
    l.tick_actor(&mut w, &mut visitor, [62.5, 68., 0.5], false);
    assert!(!visitor.journal.has(crate::progress::Goal::Gateway));
    l.tick_actor(&mut w, &mut visitor, NEAR, false);
    assert!(visitor.journal.has(crate::progress::Goal::Gateway));
    assert_eq!(l.enter_gateway(&mut w, NEAR), None);
    l.time += 19;
    assert_eq!(l.enter_gateway(&mut w, NEAR), None);
    assert_eq!(l.enter_gateway(&mut w, FAR), Some([61.5, 68., 0.5]));
    l.time += 1;
    w.set(1153, 66, 0, Stone);
    assert_eq!(l.enter_gateway(&mut w, NEAR), None);
    w.set(1153, 66, 0, Air);
    assert_eq!(l.enter_gateway(&mut w, NEAR), Some(exit));
    l.time = 2400;
    assert_eq!(l.enter_gateway(&mut w, NEAR), None);
    l.time += 40;
    assert_eq!(l.enter_gateway(&mut w, NEAR), Some(exit));
    w.set(60, 67, 0, Air);
    assert_eq!(l.enter_gateway(&mut w, FAR), None);
}

#[test]
fn gateway_preserves_edits_and_historical_glowstone_pads() {
    let mut l = Life::default();
    let mut w = World::with_generator(7, Generator::FurnishedEnd);
    w.set(1152, 65, 0, Stone);
    let mut w = saved(&w);
    defeat(&mut w, &mut l);
    assert_eq!(at(&mut w, cell(FAR)), Stone);
    assert_eq!(at(&mut w, cell(NEAR)), Air);
    assert_eq!(l.enter_gateway(&mut w, NEAR), None);
    for legacy in [
        Generator::EndIslands,
        Generator::NaturalEnd,
        Generator::TallEnd,
    ] {
        let mut world = World::with_generator(7, legacy);
        assert_eq!(
            Life::default().enter_gateway(&mut world, NEAR),
            Some([1153.5, 65., 0.5])
        );
        assert_eq!(l.enter_gateway(&mut world, NEAR), Some([1153.5, 65., 0.5]));
    }
    assert_eq!(l.enter_gateway(&mut World::new(7), NEAR), None);
}

#[test]
fn ruined_portals_preserve_existing_slots_on_open_hopper_blast_and_replacement() {
    use rustcraft_voxel::{
        ChestSource,
        structures::{Kind, preview},
    };
    let mut awarded = 0;
    for kind in [Kind::RuinedPortal, Kind::NetherRuinedPortal] {
        let g = kind.generator();
        let view = preview(kind);
        let [x, _, z] = view
            .blocks
            .iter()
            .find(|(_, b)| b.launch_id() == 54)
            .unwrap()
            .0;
        let source = ChestSource::Landmark(kind);
        let mut w = World::with_generator(view.seed, g);
        let p = (w.min_y()..w.max_y())
            .map(|y| [view.origin[0] + x, y, view.origin[2] + z])
            .find(|&p| w.chest_source(p) == Some(source))
            .expect("ruined portal chest");
        let mut old = Life::default();
        old.prepare_chest(view.seed, Generator::Cages, p, Some(source));
        let baseline = *old.chest(p).unwrap();
        assert!(!baseline.iter().flatten().any(|s| s.id == 4383));
        let mut first = Life::default();
        first.prepare_chest(view.seed, g, p, Some(source));
        let expected = *first.chest(p).unwrap();
        let reward = expected.iter().flatten().find(|s| s.id == 4383).copied();
        if let Some(s) = reward {
            assert!((1..=2).contains(&s.count));
            awarded += 1;
        }
        assert_eq!(expected.map(|s| s.filter(|s| s.id != 4383)), baseline);
        for hopper in [false, true] {
            let mut w = saved(&w);
            let mut l = Life::default();
            if hopper {
                assert!(l.hopper_chest(&mut w, p).is_none());
                assert!(at(&mut w, p).is_chest());
                assert!(l.hopper_chest(&mut w, p).is_some());
            }
            w.set(p[0], p[1] + 1, p[2], Air);
            assert!(l.open_storage(&mut w, p));
            assert_eq!(*l.chest(p).unwrap(), expected);
            l.environment.chests.get_mut(&p).unwrap().fill(None);
            let mut l: Life = reload(&l);
            assert!(l.open_storage(&mut w, p));
            assert_eq!(*l.chest(p).unwrap(), [None; 27]);
            let b = at(&mut w, p);
            assert!(l.change(&mut w, p, Air));
            assert!(l.change(&mut w, p, b));
            assert!(l.open_storage(&mut w, p));
            assert_eq!(*l.chest(p).unwrap(), [None; 27]);
        }
        let mut l = Life::default();
        let blast = l.machines.detonate(&mut w, p, 5, l.time);
        assert_eq!(blast.site_chests.get(&p), Some(&source));
        l.apply_blast(&mut w, blast);
        let spilled = l
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(s) if s.id == 4383 => Some(s),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(spilled, reward.into_iter().collect::<Vec<_>>());
    }
    assert!(awarded > 0);
}

#[test]
fn lodestone_target_survives_storage_and_creative_charging_preserves_glowstone() {
    let (mut w, mut life, mut a) = arena(Generator::TallNether, Lodestone);
    a.pack.items.belt[0] = Some(Stack::one(345));
    life.act(&mut w, &mut a, LOOK, false, Some(Command::Use));
    let bound = a.pack.items.belt[0].take().unwrap();
    assert_eq!(bound.lodestone_target(&w), Some(SITE));
    let chest = [1, 100, 1];
    w.set(1, 100, 1, Chest);
    assert!(life.open_storage(&mut w, chest));
    life.environment.chests.get_mut(&chest).unwrap()[0] = Some(bound);
    w.set(0, 100, 0, Air);
    life.tick_actor(&mut w, &mut a, LOOK.feet, false);
    let mut life: Life = reload(&life);
    w.set(0, 100, 0, Lodestone);
    a.pack.items.belt[0] = life.environment.chests.get_mut(&chest).unwrap()[0].take();
    life.tick_actor(&mut w, &mut a, LOOK.feet, false);
    assert_eq!(a.pack.items.belt[0], Some(bound));
    a.pack.items.belt[0] = Some(Stack::one(89));
    w.set(0, 100, 0, RespawnAnchor1);
    a.mode = Mode::Creative;
    life.act(&mut w, &mut a, LOOK, false, Some(Command::Use));
    assert_eq!(at(&mut w, SITE), RespawnAnchor2);
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(89)));
}

#[test]
fn portal_rolls_never_apply_to_unrelated_sources_or_existing_saves() {
    use rustcraft_voxel::{ChestSource, structures::Kind};
    let mut totals = [0; 3];
    for seed in 0..900 {
        let portal = Some(ChestSource::Landmark(Kind::RuinedPortal));
        let mut life = Life::default();
        life.prepare_chest(seed, Generator::CopperVeins, SITE, portal);
        for g in [Generator::Trials, Generator::Watersheds, Generator::CURRENT] {
            let mut other = Life::default();
            other.prepare_chest(seed, g, SITE, portal);
            if g == Generator::Fields {
                // Fields adds apples and brewing ingredients only to empty
                // slots. Every older prize, including the portal roll, stays put.
                let legacy = life.chest(SITE).unwrap();
                let current = other.chest(SITE).unwrap();
                for (i, (old, new)) in legacy.iter().zip(current).enumerate() {
                    if old.is_none()
                        && let Some(s) = new
                        && matches!(
                            (s.id, s.count, s.meta),
                            (322 | 701, 1, 0) | (382 | crate::alchemy::GOLDEN_CARROT, 4..=12, 0)
                        )
                    {
                        continue;
                    }
                    assert_eq!(old, new, "portal seed {seed} slot {i}");
                }
            } else {
                assert_eq!(other.chest(SITE), life.chest(SITE));
            }
        }
        let below = Some(ChestSource::Landmark(Kind::NetherRuinedPortal));
        let mut old = Life::default();
        old.prepare_chest(seed, Generator::NetherOres, SITE, below);
        let mut current = Life::default();
        current.prepare_chest(seed, Generator::CURRENT.nether(), SITE, below);
        assert_eq!(current.chest(SITE), old.chest(SITE));
        let count = life
            .chest(SITE)
            .unwrap()
            .iter()
            .flatten()
            .find(|s| s.id == 4383)
            .map_or(0, |s| s.count);
        totals[count as usize] += 1;
        for (g, source) in [
            (Generator::Cages, portal),
            (Generator::Tall, portal),
            (
                Generator::TallNether,
                Some(ChestSource::Landmark(Kind::NetherRuinedPortal)),
            ),
            (Generator::CopperVeinsWilderness, portal),
            (Generator::WILDERNESS, portal),
            (Generator::WILDERNESS.nether(), below),
            (Generator::CURRENT.nether(), portal),
            (Generator::CURRENT, below),
            (
                Generator::NetherOresWilderness,
                Some(ChestSource::Landmark(Kind::NetherRuinedPortal)),
            ),
            (
                Generator::CopperVeins,
                Some(ChestSource::Landmark(Kind::BuriedTreasure)),
            ),
            (
                Generator::NetherOres,
                Some(ChestSource::Landmark(Kind::BastionRemnant)),
            ),
        ] {
            let mut control = Life::default();
            control.prepare_chest(seed, g, SITE, source);
            let original = *control.chest(SITE).unwrap();
            assert!(!original.iter().flatten().any(|s| s.id == 4383));
            control.prepare_chest(seed, Generator::CopperVeins, SITE, portal);
            assert_eq!(control.chest(SITE), Some(&original));
        }
    }
    assert!(
        totals.into_iter().all(|n| (240..=360).contains(&n)),
        "{totals:?}"
    );
}

#[test]
fn historical_player_and_world_have_no_anchor_or_gateway_clock() {
    let mut actor = serde_json::to_value(Explorer::default()).unwrap();
    actor.as_object_mut().unwrap().remove("anchor");
    let actor: Explorer = serde_json::from_value(actor).unwrap();
    assert_eq!(actor.anchor, None);
    let mut save = serde_json::to_value(Life::default()).unwrap();
    for key in ["gateway_birth", "gateway_ready"] {
        save.as_object_mut().unwrap().remove(key);
    }
    let life: Life = serde_json::from_value(save).unwrap();
    assert_eq!(life.gateway_birth, None);
    assert_eq!(life.gateway_ready, [0; 2]);
}

#[test]
fn nether_ores_bastions_supply_anchor_material_once_without_replacing_loot() {
    use crate::stations::SNOUT;
    use rustcraft_voxel::{ChestSource, structures::Kind};
    let source = ChestSource::Landmark(Kind::BastionRemnant);
    let mut w = World::with_generator(1, Generator::NetherOres);
    // Two bastions in one seed supply enough for a recipe. The first also
    // contains the older independent prize. A third misses the anchor
    // roll but draws the Snout pattern from its separate pool.
    for (p, count, stencil) in [
        ([-410, 33, 248], 4, false),
        ([231, 33, 7], 4, false),
        ([105, 40, -279], 0, true),
    ] {
        assert_eq!(w.chest_source(p), Some(source));
        let mut life = Life::default();
        assert!(life.open_storage(&mut w, p));
        let slots = *life.chest(p).unwrap();
        let expected = (count > 0).then_some(Stack {
            count,
            ..Stack::one(4223)
        });
        assert_eq!(
            slots.iter().flatten().find(|s| s.id == 4223).copied(),
            expected
        );
        let pattern = stencil.then_some(Stack::one(SNOUT));
        let mut patterns = slots.iter().flatten().filter(|s| s.id == SNOUT).copied();
        assert_eq!(patterns.next(), pattern);
        assert_eq!(patterns.next(), None);
        // The generator without a furnished bastion has neither bonus.
        // Every original prize must remain in its original slot.
        let old = slots.map(|s| s.filter(|s| !matches!(s.id, 4223 | SNOUT)));
        for (generator, contents) in [
            (Generator::CURRENT.nether(), slots),
            (Generator::WILDERNESS.nether(), old),
            (Generator::CURRENT.end(), old),
        ] {
            let mut other = Life::default();
            other.prepare_chest(1, generator, p, Some(source));
            assert_eq!(*other.chest(p).unwrap(), contents, "{generator:?}");
        }
        for version in 1..=46 {
            let g = Generator::from_version(version).unwrap();
            if g != Generator::NetherOres {
                let mut other = Life::default();
                other.prepare_chest(1, g, p, Some(source));
                assert_eq!(*other.chest(p).unwrap(), old, "version {version}");
            }
        }
        life.environment.chests.get_mut(&p).unwrap().fill(None);
        let mut life: Life = reload(&life);
        let mut copy = saved(&w);
        assert!(life.open_storage(&mut copy, p));
        assert_eq!(*life.chest(p).unwrap(), [None; 27]);
        let b = at(&mut copy, p);
        assert!(life.change(&mut copy, p, Air));
        assert!(life.change(&mut copy, p, b));
        assert_eq!(copy.chest_source(p), None);
        assert!(life.open_storage(&mut copy, p));
        assert_eq!(*life.chest(p).unwrap(), [None; 27]);

        let mut fresh = Life::default();
        let blast = fresh.machines.detonate(&mut w, p, 5, fresh.time);
        assert_eq!(blast.site_chests.get(&p), Some(&source));
        fresh.apply_blast(&mut w, blast);
        let mut spilled = fresh.entities.iter().filter_map(|e| match e.body {
            Body::Drop(s) if s.id == 4223 => Some(s),
            _ => None,
        });
        assert_eq!(spilled.next(), expected);
        assert_eq!(spilled.next(), None);
        let mut patterns = fresh.entities.iter().filter_map(|e| match e.body {
            Body::Drop(s) if s.id == SNOUT => Some(s),
            _ => None,
        });
        assert_eq!(patterns.next(), pattern);
        assert_eq!(patterns.next(), None);
    }
}

#[test]
fn ticking_hopper_can_be_first_to_collect_heart_and_anchor_material() {
    for (g, seed, p @ [x, y, z], id, count) in [
        (Generator::CopperVeins, 3905553, [-55, 59, 345], 690, 1),
        (Generator::Trials, 3905553, [-55, 59, 345], 690, 1),
        (Generator::NetherOres, 1, [231, 33, 7], 4223, 4),
    ] {
        let mut w = World::with_generator(seed, g);
        let mut life = Life::default();
        let below = [x, y - 1, z];
        assert!(life.change(&mut w, below, Hopper));
        life.machines.edit(&mut w, below, [1., 0., 0.], [0, -1, 0]);
        assert!(life.chest(p).is_none());
        for _ in 0..64 {
            life.time += 1;
            life.machines.tick(&mut w, life.time);
            life.tick_hoppers(&mut w, &[center(p)]);
        }
        let expected = Stack {
            count,
            ..Stack::one(id)
        };
        assert!(life.hopper(below).unwrap().contains(&Some(expected)));
        let mut life: Life = reload(&life);
        w.set(x, y + 1, z, Air);
        assert!(life.open_storage(&mut w, p));
        assert!(!life.chest(p).unwrap().iter().flatten().any(|s| s.id == id));
    }
}
