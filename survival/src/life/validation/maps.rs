//! Maps are portable. A foreign sheet number must never address the local atlas.
use super::*;

const LAYERS: [Dimension; 3] = [Dimension::Overworld, Dimension::Nether, Dimension::End];
const CENTER: usize = 15 * 31 + 15;

fn scene(dim: Dimension) -> (Life, World, Explorer) {
    let mut world = World::with_generator(64, dim.generator());
    world.set(4, HEIGHT as i32 - 1, 4, Block::Stone);
    let mut actor = Explorer::default();
    actor.journey.teleported(dim);
    actor.pack.items.belt[0] = Some(Stack::one(358));
    (Life::default(), world, actor)
}

#[test]
fn only_the_home_atlas_can_receive_a_survey() {
    for origin in LAYERS {
        let (mut home, mut world, mut explorer) = scene(origin);
        home.act(&mut world, &mut explorer, AIM, false, None);
        let bound = explorer.pack.items.belt[0].unwrap();
        assert_eq!(bound.map_dimension(), Some(origin));
        assert_eq!(bound.spells().0, 0);
        assert!(crate::labels::name(Some(bound)).contains(&format!("{origin:?}")));
        for dest in LAYERS {
            let (mut local, mut layer, mut resident) = scene(dest);
            local.act(&mut layer, &mut resident, AIM, false, None);
            let local_sheet = resident.pack.items.belt[0].unwrap();
            assert_eq!(local_sheet.meta as u16, bound.meta as u16);
            home.depart_world(&mut world, &mut explorer, AIM.feet);
            assert!(explorer.chart.is_empty());
            explorer.journey.teleported(dest);
            layer.set(4, HEIGHT as i32 - 1, 4, Block::Sand);
            local.time = 1;
            local.act(&mut layer, &mut explorer, AIM, false, None);
            assert_eq!(explorer.pack.items.belt[0], Some(bound));
            assert_eq!(explorer.chart.is_empty(), origin != dest);
            let mut local = reload(&local);
            let mut reader: Explorer = reload(&resident);
            // Read from outside the six-pixel survey radius, within view.
            let mut away = AIM;
            away.feet[0] += 64.;
            local.act(&mut layer, &mut reader, away, false, None);
            let pixel = reader.chart[CENTER - 8];
            assert_eq!(pixel, if origin == dest { 12 } else { 1 });
            local.depart_world(&mut layer, &mut explorer, AIM.feet);
            explorer.journey.teleported(origin);
            home.act(&mut world, &mut explorer, AIM, false, None);
            assert_eq!(explorer.chart[CENTER], 1);
            record(
                "map",
                format!("{origin:?}-{dest:?}"),
                json!({
                    "sheet":bound.meta, "local":local_sheet.meta,
                    "saved_pixel":pixel, "returned_pixel":explorer.chart[CENTER]
                }),
            );
        }
    }
}

#[test]
fn creative_use_and_attacks_keep_one_sheet_and_selection_refreshes_immediately() {
    for dim in LAYERS {
        let (mut life, mut world, mut actor) = scene(dim);
        actor.mode = Mode::Creative;
        for t in 0..=30 {
            life.time = t;
            life.act(
                &mut world,
                &mut actor,
                AIM,
                false,
                Some(if t < 20 {
                    Command::Use
                } else {
                    Command::Attack
                }),
            );
            assert_eq!(actor.pack.items.belt[0].unwrap().map_dimension(), Some(dim));
            assert!(!life.atlas.contains(2));
        }
        let first = actor.pack.items.belt[0].unwrap();
        world.set(4, HEIGHT as i32 - 1, 4, Block::Sand);
        actor.pack.items.belt[1] = Some(Stack::one(358));
        life.time = 31;
        life.act(&mut world, &mut actor, Aim { slot: 1, ..AIM }, false, None);
        let second = actor.pack.items.belt[1].unwrap();
        assert_eq!(second.meta as u16, 2);
        assert_eq!(actor.chart[CENTER], 12);
        life.time = 32;
        let mut away = AIM;
        away.feet[0] += 64.;
        life.act(&mut world, &mut actor, away, false, None);
        assert_eq!(actor.chart[CENTER - 8], 1);
        record(
            "map",
            format!("creative-{dim:?}"),
            json!({
                "first":first.meta,"second":second.meta,"first_pixel":actor.chart[CENTER-8]
            }),
        );
    }
}

#[test]
fn old_sheet_numbers_bind_on_selection_or_departure_only_when_present() {
    for dim in LAYERS {
        let (mut life, mut world, mut actor) = scene(dim);
        let mut id = 0;
        life.atlas.survey(&world, &mut id, [0, 0]);
        let old = Stack {
            meta: u64::from(id),
            ..Stack::one(358)
        };
        actor.pack.items.belt[0] = Some(old);
        actor.pack.items.bag[0] = Some(old);
        actor.pack.cursor = Some(old);
        let mut actor: Explorer = reload(&actor);
        let mut life: Life = reload(&life);
        life.act(&mut world, &mut actor, AIM, false, None);
        let bound = actor.pack.items.belt[0].unwrap();
        assert_eq!(bound.map_dimension(), Some(dim));
        assert_eq!(actor.chart[CENTER], 1);
        actor.journey.teleported(Dimension::End);
        life.depart_world(&mut world, &mut actor, AIM.feet);
        // Selection tagged the belt copy first. Closing the cursor folds
        // the two identical legacy copies together before binding them.
        assert_eq!(actor.pack.items.belt[0], Some(bound));
        assert_eq!(actor.pack.items.bag[0], Some(Stack { count: 2, ..bound }));
        assert!(actor.pack.items.belt[1].is_none());
        assert!(actor.pack.cursor.is_none());
        for meta in [2, 1 << 16, u64::MAX] {
            actor.pack.items.belt[0] = Some(Stack { meta, ..old });
            life.act(&mut world, &mut actor, AIM, false, None);
            assert_eq!(actor.pack.items.belt[0].unwrap().meta, meta);
            assert!(actor.chart.is_empty());
            assert!(!life.atlas.contains(2));
        }
        record(
            "map",
            format!("legacy-{dim:?}"),
            json!({
                "old":old.meta,"bound":bound.meta,"extra_sheet":life.atlas.contains(2)
            }),
        );
    }
}

#[test]
fn legacy_maps_in_ender_storage_boxes_and_nested_bundles_bind_before_travel() {
    use Dimension::{End, Nether, Overworld};

    let (mut home, mut world, mut actor) = scene(Overworld);
    let (mut away, mut layer, mut resident) = scene(Nether);
    home.act(&mut world, &mut actor, AIM, false, None);
    away.act(&mut layer, &mut resident, AIM, false, None);
    let bound = actor.pack.items.belt[0].take().unwrap();
    let sheet = bound.meta as u16;
    assert_eq!(
        resident.pack.items.belt[0],
        Some(Stack::chart(sheet, Nether))
    );
    let legacy = Stack::checked(358, u64::from(sheet), 1).unwrap();
    let mut wrap = |item| {
        let mut bundle = Some(Stack::one(780));
        let mut input = Some(item);
        assert!(
            home.bundles
                .click(Overworld, &mut bundle, &mut input, false)
        );
        assert!(input.is_none());
        bundle.unwrap()
    };
    let inner = wrap(legacy);
    let outer = wrap(inner);
    actor.pack.items.bag[0] = Some(wrap(legacy));
    actor.ender[0] = Some(legacy);
    let p = [5, 110, 5];
    home.register_shulker(&world, p, Block::ShulkerBox);
    let slots = home.environment.chests.get_mut(&p).unwrap();
    slots[0] = Some(legacy);
    slots[1] = Some(outer);
    let unchanged = [
        Some(Stack::one(358)),
        Some(Stack::chart(sheet, End)),
        Stack::checked(358, 99, 1),
    ];
    slots[2..5].copy_from_slice(&unchanged);
    home.detach_shulker(p, Block::Air, p);
    let Body::Drop(packed) = home.entities.pop().unwrap().body else {
        panic!("expected a packed shulker box");
    };
    actor.ender[1] = Some(packed);

    actor.journey.teleported(Nether);
    home.depart_world(&mut world, &mut actor, AIM.feet);
    away.bring_homes(home.take_homes(&actor));
    let mut away = reload(&away);
    Life::check_custody(
        [(Overworld, &home), (Nether, &away)].into_iter(),
        [&actor].into_iter(),
    )
    .unwrap();
    assert_eq!(actor.ender[0], Some(bound));
    let mut direct = actor.pack.items.bag[0].take().unwrap();
    assert_eq!(away.bundles.pop(Nether, &mut direct), Some(bound));
    let slots = away.shulkers.take(actor.ender[1].take().unwrap()).unwrap();
    assert_eq!(slots[0], Some(bound));
    assert_eq!(slots[2..5], unchanged);
    let mut outer = slots[1].unwrap();
    let mut inner = away.bundles.pop(Nether, &mut outer).unwrap();
    actor.pack.items.belt[0] = away.bundles.pop(Nether, &mut inner);
    away.act(&mut layer, &mut actor, AIM, false, None);
    assert_eq!(actor.pack.items.belt[0], Some(bound));
    assert!(actor.chart.is_empty());
}

#[test]
fn an_offhand_map_opens_only_when_visible_and_never_reselects_its_blanks() {
    let (mut life, mut world, mut actor) = scene(Dimension::Overworld);
    let blanks = Stack::checked(358, 0, 3);
    actor.gear.offhand = blanks;
    let next = life.atlas.next_sheet();
    for id in [345, 347, 692, 819] {
        actor.pack.items.belt[0] = Some(Stack::one(id));
        life.act(&mut world, &mut actor, AIM, false, None);
        assert_eq!(actor.navigation_stack(0), actor.pack.items.belt[0]);
        assert_eq!(actor.gear.offhand, blanks);
        assert_eq!(life.atlas.next_sheet(), next);
        assert!(actor.chart.is_empty());
    }

    actor = reload(&actor);
    actor.pack.items.belt[0] = None;
    life.act(&mut world, &mut actor, AIM, false, None);
    let sheet = actor.gear.offhand.unwrap();
    assert_eq!(sheet.map_dimension(), Some(Dimension::Overworld));
    assert_eq!(sheet.count, 1);
    assert_eq!(actor.pack.items.belt[0], None);
    assert_eq!(actor.pack.items.belt[1], Stack::checked(358, 0, 2));
    assert_eq!(actor.navigation_stack(0), Some(sheet));
    assert!(!actor.chart.is_empty());

    life = reload(&life);
    actor = reload(&actor);
    life.act(&mut world, &mut actor, AIM, false, None);
    assert_eq!(actor.gear.offhand, Some(sheet));
    assert_eq!(actor.pack.items.belt[0], None);
    assert_eq!(actor.pack.items.belt[1], Stack::checked(358, 0, 2));
    assert!(!life.atlas.contains(2));
}

#[test]
fn a_held_stack_opens_one_sheet_only_if_the_unused_blanks_fit() {
    for offhand in [false, true] {
        let (mut life, mut world, mut actor) = scene(Dimension::Overworld);
        let blanks = Stack::checked(358, 0, 64);
        let full = Stack::checked(4, 0, 64);
        actor.pack.items.bag.fill(full);
        actor.pack.items.belt.fill(full);
        if offhand {
            actor.gear.offhand = blanks;
        } else {
            actor.pack.items.belt[0] = blanks;
        }
        let held = |a: &Explorer| {
            if offhand {
                a.gear.offhand
            } else {
                a.pack.items.belt[0]
            }
        };
        let next = life.atlas.next_sheet();
        life.act(&mut world, &mut actor, AIM, false, None);
        assert_eq!(held(&actor), blanks);
        assert!(actor.chart.is_empty());
        assert_eq!(life.atlas.next_sheet(), next);
        actor.pack.items.bag[1] = Some(Stack::one(358));
        life.act(&mut world, &mut actor, AIM, false, None);
        let sheet = held(&actor).unwrap();
        assert_eq!(sheet.count, 1);
        assert_eq!(sheet.map_dimension(), Some(Dimension::Overworld));
        assert_eq!(sheet.meta as u16, next.unwrap());
        assert_eq!(actor.pack.items.bag[1], blanks);
        assert!(!actor.chart.is_empty());
        let copies = Stack { count: 64, ..sheet };
        assert!(copies.valid() && !copies.matches(Stack::one(358)));
        assert!(Stack::checked(358, sheet.meta, 65).is_none());
        if offhand {
            actor.gear.offhand = Some(copies);
        } else {
            actor.pack.items.belt[0] = Some(copies);
        }
        let mut actor: Explorer =
            serde_json::from_slice(&serde_json::to_vec(&actor).unwrap()).unwrap();
        life.time += 10;
        life.act(&mut world, &mut actor, AIM, false, None);
        assert_eq!(held(&actor), Some(copies));
        assert_eq!(life.atlas.next_sheet(), Some(next.unwrap() + 1));
        assert_eq!(actor.pack.items.bag[1], blanks);
    }
}

#[test]
fn filled_maps_mark_both_banner_mounts_and_cloned_offhand_copies_can_toggle_them() {
    use rustcraft_voxel::{Banner, maps::banner_color};
    let (mut life, mut world, mut owner) = scene(Dimension::Overworld);
    let target = [-1, 117, 0];
    let aim = Aim {
        hit: Some((target, [0, 117, 0])),
        ..AIM
    };
    life.act(&mut world, &mut owner, AIM, false, None);
    let map = owner.pack.items.belt[0].unwrap();
    let mut reader = Explorer::default();
    reader.pack.items.belt[0] = Some(Stack::one(278));
    reader.gear.offhand = Some(map);
    for color in 0..16 {
        let wall = color % 2 == 0;
        let banner = Banner {
            color,
            wall,
            rotation: 4,
        }
        .block()
        .unwrap();
        world.set(-1, 117, 0, banner);
        life.act(&mut world, &mut owner, aim, false, Some(Command::Use));
        assert_eq!(banner_color(owner.chart[CENTER - 1]), Some(color));
        assert_eq!(owner.pack.items.belt[0], Some(map));
        life = reload(&life);
        life.act(&mut world, &mut reader, AIM, false, None);
        assert_eq!(banner_color(reader.chart[CENTER - 1]), Some(color));
        life.act(&mut world, &mut reader, aim, false, Some(Command::Use));
        assert_eq!(reader.gear.offhand, Some(map));
        assert_eq!(banner_color(reader.chart[CENTER - 1]), None);
        assert_eq!(world.get(-1, 117, 0), banner);
    }
}

#[test]
fn banner_use_rechecks_map_dimension_and_reach_before_editing_the_sheet() {
    let (mut life, mut w, mut owner) = scene(Dimension::Overworld);
    life.act(&mut w, &mut owner, AIM, false, None);
    w.set(1, 117, 0, Block::WhiteBanner);
    w.set(7, 117, 0, Block::WhiteBanner);
    let mut foreign = Explorer::default();
    foreign.pack.items.belt[0] = Some(Stack::chart(1, Dimension::Nether));
    for (a, x) in [(&mut foreign, 1), (&mut owner, 7)] {
        let aim = Aim {
            hit: Some(([x, 117, 0], [x, 118, 0])),
            ..AIM
        };
        life.act(&mut w, a, aim, false, Some(Command::Use));
    }
    assert!(
        life.atlas
            .preview(1)
            .unwrap()
            .2
            .into_iter()
            .all(|ink| rustcraft_voxel::maps::banner_color(ink).is_none())
    );
}
