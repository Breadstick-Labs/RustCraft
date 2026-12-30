use rustcraft_survival::{
    Stack,
    life::{Aim, Body, Collected, Command, Explorer, Life, Point},
    progress::{Goal, Mode},
};
use rustcraft_voxel::{Block, World};

const FEET: Point = [0.5, 110., 0.5];

fn field() -> (World, Life, Explorer) {
    let mut world = World::new(64);
    for x in -2..=2 {
        for z in -5..=2 {
            world.set(x, 109, z, Block::Stone);
            for y in 110..=114 {
                world.set(x, y, z, Block::Air);
            }
        }
    }
    (world, Life::default(), Explorer::default())
}

fn toss(world: &mut World, life: &mut Life, actor: &mut Explorer, feet: Point, direction: Point) {
    actor.pack.items.belt[0] = Some(Stack::one(17));
    toss_held(world, life, actor, feet, direction);
    assert!(actor.pack.items.belt[0].is_none());
}

fn toss_held(
    world: &mut World,
    life: &mut Life,
    actor: &mut Explorer,
    feet: Point,
    direction: Point,
) {
    life.act(
        world,
        actor,
        Aim {
            feet,
            direction,
            slot: 0,
            hit: None,
            can_place: false,
        },
        false,
        Some(Command::Toss),
    );
}

fn advance(world: &mut World, life: &mut Life, actor: &mut Explorer, feet: Point, ticks: usize) {
    for _ in 0..ticks {
        life.tick(world, &[feet]);
        life.tick_actor(world, actor, feet, false);
    }
}

fn log(life: &Life) -> Point {
    life.entities
        .iter()
        .find(|e| matches!(e.body, Body::Drop(s) if s.id == 17))
        .expect("Expected a dropped log")
        .at
}

#[test]
fn a_drop_dampens_its_own_landing_or_lands_on_a_quiet_surface() {
    use Block::*;
    let sensor = [-2, 110, -3];
    for (item, base, surface, x, height, frequency) in [
        (Stone, Stone, Air, 0.5, 110., 2),
        (WhiteWoolSlab, Stone, Air, 0.5, 110., 0),
        (BlackWoolStairs, Stone, Air, 0.5, 110., 0),
        (Stone, Stone, WhiteCarpet, 0.5, 110.0625, 0),
        (Stone, Stone, BlackWoolSlab, 0.5, 110.5, 0),
        (Stone, BlackWool, Slab, 0.5, 110.5, 2),
        // For equal-height contacts, choose the closest support, then the higher x.
        (Stone, BlackWool, Air, -0.0625, 110., 2),
        (Stone, BlackWool, Air, 0., 110., 0),
        (Stone, BlackWool, Air, 0.0625, 110., 0),
        // The edge of a stack touches the carpet up to 1/8 block away.
        (Stone, Stone, WhiteCarpet, -0.0625, 110.0625, 0),
        (Stone, Stone, WhiteCarpet, -0.1875, 110., 2),
    ] {
        let (mut world, mut life, _) = field();
        world.set(sensor[0], sensor[1], sensor[2], SculkSensor);
        world.set(0, 109, -3, base);
        world.set(0, 110, -3, surface);
        let stack = rustcraft_survival::placement::pick(item).unwrap();
        life.drop_stack([x, 112., -2.5], stack);
        for _ in 0..16 {
            life.tick(&mut world, &[FEET]);
        }
        let drop = life
            .entities
            .iter()
            .find(|e| matches!(e.body, Body::Drop(s) if s == stack))
            .unwrap();
        assert_eq!(
            (drop.at[1], life.machines.sculk_frequency(sensor)),
            (height, frequency),
            "{item:?} on {surface:?} over {base:?} at x={x}"
        );
    }
}

#[test]
fn submerged_touchdown_on_a_waterlogged_slab_is_quiet() {
    use Block::*;
    let (mut world, mut life, _) = field();
    world.set(-2, 110, -3, SculkSensor);
    world.set(0, 110, -3, WetSlab);
    life.drop_stack([0.5, 112., -2.5], Stack::one(17));
    let mut touched = false;
    for _ in 0..16 {
        life.tick(&mut world, &[FEET]);
        touched |= log(&life)[1] == 110.5;
    }
    assert!(touched);
    assert_eq!(life.machines.sculk_frequency([-2, 110, -3]), 0);
}

#[test]
fn a_toss_can_slide_to_another_surface_or_off_the_edge_on_touchdown() {
    use Block::*;
    use rustcraft_voxel::player::{move_pickup, pickup_support};
    let (mut world, _, _) = field();
    for (from, to, expected) in [
        (Stone, BlackWool, BlackWool),
        (BlackWool, Stone, Stone),
        (BlackWool, Air, BlackWool),
    ] {
        world.set(-1, 109, -3, from);
        world.set(0, 109, -3, to);
        let start = [-0.25, 110.125, -2.5];
        let mut at = start;
        let mut velocity = [0.5, -0.25, 0.];
        move_pickup(&mut world, &mut at, &mut velocity);
        assert_eq!(at, [0.25, 110., -2.5]);
        assert_eq!(pickup_support(&mut world, at, start), Some(expected));
    }
}

#[test]
fn a_log_on_top_of_an_adjacent_stump_is_reachable_at_chest_height() {
    let (mut world, mut life, mut actor) = field();
    world.set(0, 110, -1, Block::Log);
    life.drop_stack([0.5, 111.3, -0.5], Stack::one(17));
    advance(&mut world, &mut life, &mut actor, FEET, 9);
    assert!(actor.pack.items.belt[0].is_none());
    advance(&mut world, &mut life, &mut actor, FEET, 1);
    assert_eq!(actor.pack.items.belt[0], Some(Stack::one(17)));
}

#[test]
fn a_toss_while_looking_down_stays_out_of_the_pack() {
    let (mut world, mut life, mut actor) = field();
    toss(&mut world, &mut life, &mut actor, FEET, [0., -0.6, -0.8]);
    advance(&mut world, &mut life, &mut actor, FEET, 15);
    assert!(
        actor.pack.items.belt[0].is_none(),
        "Drop immediately returned the item"
    );
    assert!(log(&life)[1] >= 110.);
}

#[test]
fn creative_spends_one_item_and_can_recover_it_after_two_seconds() {
    let (mut world, mut life, mut actor) = field();
    actor.mode = Mode::Creative;
    let full = Some(Stack {
        count: 64,
        ..Stack::one(17)
    });
    actor.pack.items.belt[0] = full;
    toss_held(&mut world, &mut life, &mut actor, FEET, [0., -1., 0.]);
    assert_eq!(actor.pack.items.belt[0].unwrap().count, 63);
    advance(&mut world, &mut life, &mut actor, FEET, 39);
    assert!(actor.pack.items.belt[1].is_none());
    assert_eq!(log(&life)[1], 110.);
    advance(&mut world, &mut life, &mut actor, FEET, 1);
    assert_eq!(actor.pack.items.belt[0], full);
    assert!(actor.pack.items.belt[1].is_none());
    assert!(
        !life
            .entities
            .iter()
            .any(|e| matches!(e.body, Body::Drop(_)))
    );
}

#[test]
fn a_wall_stops_a_toss_before_it_reaches_the_far_side() {
    let (mut world, mut life, mut actor) = field();
    for y in 110..=113 {
        world.set(0, y, -1, Block::Stone);
    }
    let feet = [0.5, 110., 0.31];
    toss(&mut world, &mut life, &mut actor, feet, [0., 0., -1.]);
    assert!(
        log(&life)[2] >= 0.,
        "Item crossed the wall on the first frame"
    );
    advance(&mut world, &mut life, &mut actor, feet, 20);
    assert_eq!(log(&life), [0.5, 110., 0.125]);
    advance(&mut world, &mut life, &mut actor, feet, 19);
    assert!(actor.pack.items.belt[0].is_none());
    advance(&mut world, &mut life, &mut actor, feet, 1);
    assert_eq!(actor.pack.items.belt[0], Some(Stack::one(17)));
}

#[test]
fn another_player_can_collect_a_saved_toss_once_when_the_delay_expires() {
    let (mut world, mut life, mut sender) = field();
    let mut receiver = Explorer::default();
    let destination = [0.5, 110., -2.5];
    toss(&mut world, &mut life, &mut sender, FEET, [0., 0., -1.]);
    advance(&mut world, &mut life, &mut sender, FEET, 3);
    let before = log(&life);
    assert!(before[1] > 111.25 && before[2] < FEET[2]);
    let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    advance(&mut world, &mut life, &mut receiver, destination, 36);
    assert_eq!(log(&life)[1], 110.);
    assert!(log(&life)[2] < -1.5);
    assert!(receiver.pack.items.belt[0].is_none());
    advance(&mut world, &mut life, &mut receiver, destination, 1);
    life.tick_actor(&mut world, &mut sender, destination, false);
    assert_eq!(receiver.pack.items.belt[0], Some(Stack::one(17)));
    assert!(sender.pack.items.belt[0].is_none());
    assert!(
        !life
            .entities
            .iter()
            .any(|e| matches!(e.body, Body::Drop(_)))
    );
}

#[test]
fn an_old_drop_lands_on_a_half_slab_then_falls_when_support_is_removed() {
    let (mut world, mut life, mut actor) = field();
    world.set(-1, 110, -3, Block::Slab);
    life.drop_stack([-0.5, 113.3, -2.5], Stack::one(17));
    let mut legacy = serde_json::to_value(&life).unwrap();
    legacy.as_object_mut().unwrap().remove("pickups");
    let mut life: Life = serde_json::from_value(legacy).unwrap();
    advance(&mut world, &mut life, &mut actor, FEET, 18);
    assert_eq!(log(&life), [-0.5, 110.5, -2.5]);
    world.set(-1, 110, -3, Block::Air);
    advance(&mut world, &mut life, &mut actor, FEET, 8);
    assert_eq!(log(&life), [-0.5, 110., -2.5]);
}

#[test]
fn a_partial_pickup_leaves_the_rest_for_the_next_player() {
    for mode in [Mode::Survival, Mode::Hardcore, Mode::Creative] {
        check_partial_pickup(mode);
    }
}

fn check_partial_pickup(mode: Mode) {
    let (mut world, mut life, mut actor) = field();
    actor.mode = mode;
    actor.journal.award(Goal::Pack);
    // Start the player with empty hands. The full stacks below are test
    // fixtures, not evidence of a log collected before joining the world.
    life.tick_actor(&mut world, &mut actor, FEET, false);
    let logs = |count| {
        Some(Stack {
            count,
            ..Stack::one(17)
        })
    };
    actor.pack.items.belt.fill(logs(64));
    actor.pack.items.bag.fill(logs(64));
    life.drop_stack(FEET, logs(5).unwrap());
    advance(&mut world, &mut life, &mut actor, FEET, 10);
    assert_eq!(log(&life), FEET);
    assert!(!actor.journal.has(Goal::Wood));
    assert!(life.collections(&actor, FEET).is_empty());
    actor.pack.items.belt[2] = logs(62);
    advance(&mut world, &mut life, &mut actor, FEET, 1);
    assert_eq!(actor.pack.items.belt[2], logs(64), "{mode:?}");
    assert!(actor.journal.has(Goal::Wood));
    let mut other = Explorer::default();
    other.owner = actor.owner.wrapping_add(1);
    life.tick_actor(&mut world, &mut other, FEET, false);
    assert_eq!(other.pack.items.belt[0], logs(3));
    let events = life.collections(&actor, FEET);
    assert_eq!(events.len(), 2);
    let mut total = 0;
    for (i, receipt) in events.iter().enumerate() {
        let Collected::Item {
            entity,
            stack,
            complete,
        } = receipt.kind
        else {
            panic!("expected an item");
        };
        assert_eq!(entity, 1);
        assert_eq!(Some(stack), logs([2, 3][i]));
        assert_eq!(complete, i == 1);
        assert_eq!(receipt.local, i == 0);
        total += stack.count;
    }
    assert_eq!(total, 5);
    assert!(life.collections(&actor, [21., 110., 0.]).is_empty());
    let restored: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    assert!(restored.collections(&actor, FEET).is_empty());
    assert!(
        !life
            .entities
            .iter()
            .any(|e| matches!(e.body, Body::Drop(_)))
    );
}

#[test]
fn approaching_a_pile_uses_the_current_body_and_does_not_move_the_item() {
    for sneak in [false, true] {
        let (mut world, mut life, mut actor) = field();
        let mut player = rustcraft_voxel::player::Player::in_world(&world);
        let at = [0.5, 110., -1.];
        life.drop_stack(
            at,
            Stack {
                count: 5,
                ..Stack::one(17)
            },
        );
        player.relocate(FEET);
        player.sneaking = sneak;
        for _ in 0..15 {
            life.tick_players(&mut world, [(&actor, &player)]);
            life.tick_avatar(&mut world, &mut actor, &mut player, false);
            assert_eq!(log(&life), at);
            assert!(life.collections(&actor, player.feet).is_empty());
        }
        player.feet[2] -= 0.1;
        life.tick_players(&mut world, [(&actor, &player)]);
        life.tick_avatar(&mut world, &mut actor, &mut player, true);
        assert_eq!(actor.pack.items.belt[0].unwrap().count, 5);
        let receipts = life.collections(&actor, player.feet);
        assert_eq!(receipts.len(), 1);
        let e = receipts[0];
        assert_eq!((e.at, e.feet, e.tick, e.local), (at, player.feet, 16, true));
        assert!(matches!(e.kind, Collected::Item {stack, complete: true, ..} if stack.count == 5));
        advance(&mut world, &mut life, &mut actor, FEET, 8);
        assert!(life.collections(&actor, player.feet).is_empty());
    }
}

#[test]
fn the_pickup_volume_uses_body_height_but_does_not_reach_the_next_floor() {
    use rustcraft_voxel::player::can_collect;
    assert!(can_collect(FEET, [1.8, 111.6, -0.8]));
    assert!(!can_collect(FEET, [0.5, 109., 0.5]));
    assert!(!can_collect(FEET, [0.5, 112.5, 0.5]));
    assert!(!can_collect(FEET, [1.99, 111.3, 0.5]));
}

#[test]
fn a_slightly_low_drop_stays_on_the_floor_and_slides_across_a_seam() {
    let (mut world, _, _) = field();
    let mut at = [0.1, 109.99999, -0.5];
    let mut velocity = [-0.2, -0.04, 0.];
    rustcraft_voxel::player::move_pickup(&mut world, &mut at, &mut velocity);
    assert_eq!(at, [-0.1, 110., -0.5]);
    assert_eq!(velocity, [-0.2, 0., 0.]);
}

#[test]
fn a_toss_clips_to_the_ceiling_and_the_connected_arm_of_a_thin_pane() {
    let (mut world, _, _) = field();
    world.set(-1, 112, 0, Block::Stone);
    world.set(-1, 111, -1, Block::GlassPane);
    world.set(0, 111, -1, Block::GlassPane);
    let mut at = [-0.125, 111.625, 0.25];
    let mut velocity = [0., 0.35, -0.9];
    rustcraft_voxel::player::move_pickup(&mut world, &mut at, &mut velocity);
    assert_eq!(at, [-0.125, 111.75, -0.3125]);
    assert_eq!(velocity, [0.; 3]);
}

#[test]
fn creative_cannot_toss_a_sixth_arrow_after_looting_five() {
    let (mut world, mut life, mut actor) = field();
    actor.mode = Mode::Creative;
    life.drop_stack(
        FEET,
        Stack {
            count: 5,
            ..Stack::one(262)
        },
    );
    advance(&mut world, &mut life, &mut actor, FEET, 10);
    assert_eq!(actor.pack.items.belt[0].unwrap().count, 5);
    for _ in 0..6 {
        toss_held(&mut world, &mut life, &mut actor, FEET, [0., 0., -1.]);
    }
    assert!(actor.pack.items.belt[0].is_none());
    assert_eq!(
        life.entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(s) if s.id == 262 => Some(s.count),
                _ => None,
            })
            .sum::<u8>(),
        5
    );
}

#[test]
fn lava_destroys_ordinary_drops_but_protected_gear_can_be_recovered_once() {
    for fluid in [Block::Air, Block::Lava, Block::FlowingLava] {
        let (mut world, mut life, mut actor) = field();
        let pen = [0.5, 110., -3.5];
        for x in -1..=1 {
            for z in -5..=-3 {
                world.set(x, 110, z, Block::Stone);
            }
        }
        if fluid == Block::FlowingLava {
            world.set(-1, 110, -4, Block::Lava);
        }
        world.set(0, 110, -4, fluid);
        for id in [3, 276, 644, 539] {
            life.drop_stack(pen, Stack::one(id));
        }
        advance(&mut world, &mut life, &mut actor, FEET, 5);
        let mut snapshot = Vec::new();
        world.snapshot().write_to(&mut snapshot).unwrap();
        world = World::from_bytes(&snapshot).unwrap();
        life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        advance(&mut world, &mut life, &mut actor, FEET, 95);
        let expected = if fluid == Block::Air {
            vec![3, 276, 539, 644]
        } else {
            vec![539, 644]
        };
        let mut live: Vec<_> = life
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(s) => Some(s.id),
                _ => None,
            })
            .collect();
        live.sort();
        assert_eq!(live, expected, "{fluid:?}");
        world.set(-1, 110, -4, Block::Stone);
        world.set(0, 110, -4, Block::Air);
        advance(&mut world, &mut life, &mut actor, pen, 10);
        let mut recovered: Vec<_> = actor
            .pack
            .items
            .belt
            .iter()
            .flatten()
            .map(|s| {
                assert_eq!(s.count, 1);
                s.id
            })
            .collect();
        recovered.sort();
        assert_eq!(recovered, expected);
        assert!(
            !life
                .entities
                .iter()
                .any(|e| matches!(e.body, Body::Drop(_)))
        );
    }
}
