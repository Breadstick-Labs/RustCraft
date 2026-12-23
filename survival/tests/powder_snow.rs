//! Real use, movement and save boundaries for loose and contained snow.
use rustcraft_survival::{
    ItemSet, Stack, creative, harvest, item,
    life::{Aim, Body, Command, Explorer, Life},
    placement,
    progress::Mode,
};
use rustcraft_voxel::{
    Block::{self, *},
    Generator, World,
    player::{Player, contact},
};

const FEET: [f32; 3] = [0.5, 110., 0.5];

fn scene(generator: Generator) -> (World, Life, Explorer) {
    let mut world = World::with_generator(64, generator);
    for z in -2..=2 {
        world.set(0, 109, z, Stone);
        for y in 110..=126 {
            world.set(0, y, z, Air);
        }
    }
    let mut life = Life::default();
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    (world, life, Explorer::default())
}

fn press(w: &mut World, life: &mut Life, a: &mut Explorer, z: i32) -> Option<[i32; 3]> {
    let aim = Aim {
        feet: [0.5, 110., 2.5],
        direction: [0., -0.5, -0.866],
        slot: 0,
        hit: Some(([0, 110, z], [0, 110, z + 1])),
        can_place: false,
    };
    life.act(w, a, aim, false, Some(Command::Use)).changed
}

#[test]
fn only_buckets_travel_and_old_vessels_stay_water() {
    assert_eq!(Block::from_launch_id(4178), Some(PowderSnow));
    assert_eq!(Block::from_item(4178, 0), None);
    assert_eq!(placement::pick(PowderSnow), Some(Stack::one(652)));
    assert!(item(4178).is_none());
    for tool in [0, 256, 277, 278, 359] {
        let result = harvest(4178, tool, false, true).unwrap();
        assert_eq!((result.ticks, result.drop), (8, None));
    }
    let hand = Stack::one(652);
    assert!(hand.valid());
    assert_eq!(placement::block(hand), None);
    assert!(!ItemSet::Chest.allows(hand));
    assert!(ItemSet::Current.allows(hand));
    assert_eq!(item(652).unwrap().item_key, Some("powder_snow_bucket"));
    assert!(creative::search("powder_snow_bucket").any(|(_, s, _)| s == hand));
    for bad in [Stack { meta: 1, ..hand }, Stack { count: 2, ..hand }] {
        assert!(!bad.valid());
        assert!(serde_json::from_value::<Stack>(serde_json::to_value(bad).unwrap()).is_err());
    }
    let (mut w, _, _) = scene(Generator::Launch);
    for (n, id) in [(0, 118), (1, 312), (2, 313), (3, 314)] {
        let b = Block::from_state_id(id).unwrap();
        assert_eq!(b.cauldron_level(), Some(n));
        assert_eq!(b.powder_level(), None);
        w.set(n.into(), 110, 0, b);
        w.set(n.into(), 110, 1, Block::powder_cauldron(n));
    }
    w.set(4, 110, 0, PowderSnow);
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    let mut w = World::from_bytes(&bytes).unwrap();
    for n in 0u8..=3 {
        assert_eq!(w.get(n.into(), 110, 0), Block::cauldron(n));
        assert_eq!(w.get(n.into(), 110, 1), Block::powder_cauldron(n));
    }
    assert_eq!(w.get(4, 110, 0), PowderSnow);
}

#[test]
fn buckets_cycle_in_both_dimensions_and_reject_illegal_transfers() {
    for generator in [Generator::CURRENT, Generator::Nether] {
        for mode in [Mode::Survival, Mode::Creative] {
            let (mut w, mut life, mut a) = scene(generator);
            a.mode = mode;
            w.set(0, 110, -1, Stone);
            a.pack.items.belt[0] = Some(Stack::one(652));
            assert_eq!(press(&mut w, &mut life, &mut a, -1), Some([0, 110, 0]));
            assert_eq!(w.get(0, 110, 0), PowderSnow);
            assert_eq!(
                a.pack.items.belt[0],
                Some(Stack::one(if mode == Mode::Creative { 652 } else { 325 }))
            );
            a.pack.items.belt[0] = Some(Stack::one(325));
            assert_eq!(press(&mut w, &mut life, &mut a, 0), Some([0, 110, 0]));
            assert_eq!(w.get(0, 110, 0), Air);
            assert_eq!(
                a.pack.items.belt[0],
                Some(Stack::one(if mode == Mode::Creative { 325 } else { 652 }))
            );
        }
    }
    let (mut w, mut life, mut a) = scene(Generator::CURRENT);
    for (target, hand, items) in [
        (Stone, Stack::one(652), ItemSet::Current),
        (
            Air,
            Stack {
                meta: 1,
                ..Stack::one(652)
            },
            ItemSet::Current,
        ),
        (Air, Stack::one(652), ItemSet::Chest),
        (PowderSnow, Stack::one(325), ItemSet::Chest),
        (PowderCauldronFull, Stack::one(325), ItemSet::Chest),
    ] {
        w.set(0, 110, -1, Stone);
        w.set(0, 110, 0, target);
        a.item_set = items;
        a.pack.items.belt[0] = Some(hand);
        assert_eq!(
            press(
                &mut w,
                &mut life,
                &mut a,
                if hand.id == 325 { 0 } else { -1 }
            ),
            None
        );
        assert_eq!(w.get(0, 110, 0), target);
        assert_eq!(a.pack.items.belt[0], Some(hand));
    }
}

#[test]
fn pouring_against_partial_powder_leaves_the_basin_alone() {
    for level in 0..=3 {
        let (mut w, mut life, mut a) = scene(Generator::CURRENT);
        let b = Block::powder_cauldron(level);
        w.set(0, 110, 0, b);
        a.pack.items.belt[0] = Some(Stack::one(652));
        assert_eq!(
            press(&mut w, &mut life, &mut a, 0),
            Some([0, 110, i32::from(level != 0)])
        );
        assert_eq!(
            w.get(0, 110, 0),
            if level == 0 { PowderCauldronFull } else { b }
        );
        assert_eq!(w.get(0, 110, 1), if level == 0 { Air } else { PowderSnow });
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(325)));
        let full = level == 0 || level == 3;
        assert_eq!(
            press(&mut w, &mut life, &mut a, 0),
            full.then_some([0, 110, 0])
        );
        assert_eq!(w.get(0, 110, 0), if full { Cauldron } else { b });
        assert_eq!(
            a.pack.items.belt[0],
            Some(Stack::one(if full { 652 } else { 325 }))
        );
    }
}

#[test]
fn powder_freezes_thaws_and_quenches_without_turning_into_drinking_water() {
    let (mut w, mut life, mut a) = scene(Generator::CURRENT);
    w.set(0, 110, 0, PowderSnow);
    a.vitals.food = 12;
    for t in 1..=220 {
        life.time = t;
        life.tick_actor(&mut w, &mut a, FEET, false);
        assert_eq!(a.gear.frost(), t.min(140) as u8);
        if t == 179 {
            a = serde_json::from_slice(&serde_json::to_vec(&a).unwrap()).unwrap();
        }
        assert_eq!(
            a.vitals.health,
            20 - u8::from(t >= 180) - u8::from(t >= 220)
        );
    }
    for i in 0..4 {
        a.gear.armor[i] = Some(Stack::one(298 + i as u16));
        life.tick_actor(&mut w, &mut a, FEET, false);
        assert_eq!(a.gear.frost(), 138 - i as u8 * 2);
        a.gear.armor[i] = None;
    }
    for _ in 0..66 {
        life.tick_actor(&mut w, &mut a, [0.5, 110., 1.5], false);
    }
    assert_eq!(a.gear.frost(), 0);
    for (block, after) in [
        (PowderSnow, Air),
        (PowderCauldronOne, Cauldron),
        (PowderCauldronFull, Block::cauldron(2)),
    ] {
        w.set(0, 110, 0, block);
        let feet = [0.5, 110.3125, 0.5];
        let body = contact(&mut w, feet);
        assert_eq!(body.breaks_fall(), block == PowderSnow);
        assert!(!body.water && body.cauldron_water == 0);
        a.vitals.fire_ticks = 20;
        life.tick_actor(&mut w, &mut a, feet, false);
        assert_eq!((a.vitals.fire_ticks, a.gear.frost()), (0, 0));
        assert_eq!(w.get(0, 110, 0), after);
    }
}

#[test]
fn creatures_take_natural_cold_damage_without_a_potion() {
    use rustcraft_survival::life::Creature;
    for (kind, damage) in [
        (Creature::Cow, 1),
        (Creature::Blaze, 5),
        (Creature::SnowGolem, 0),
    ] {
        let (mut w, mut life, _) = scene(Generator::CURRENT);
        for x in -1..=1 {
            for z in -1..=1 {
                for y in 109..=113 {
                    w.set(
                        x,
                        y,
                        z,
                        if x == 0 && z == 0 && (110..=112).contains(&y) {
                            PowderSnow
                        } else {
                            Stone
                        },
                    );
                }
            }
        }
        life.entity(FEET, Body::Creature(kind), 20);
        for _ in 0..180 {
            life.tick(&mut w, &[[0.5, 110., 3.5]]);
        }
        assert_eq!(life.entities[0].health, 20 - damage, "{kind:?}");
    }
}

#[test]
fn boots_walk_descend_and_climb_and_a_long_fall_is_safe() {
    let (mut w, mut life, mut a) = scene(Generator::CURRENT);
    let mut p = Player::in_world(&w);
    w.set(0, 110, 0, PowderSnow);
    w.set(0, 111, 0, PowderSnow);
    p.relocate([0.5, 112., 0.5]);
    a.gear.armor[3] = Some(Stack::one(301));
    for _ in 0..20 {
        a.move_player(&mut w, &mut p, [0.; 2], false, false, false);
    }
    assert_eq!(p.feet[1], 112.);
    for _ in 0..30 {
        a.move_player(&mut w, &mut p, [0.; 2], false, true, false);
    }
    assert!(p.feet[1] < 111.9);
    for _ in 0..30 {
        a.move_player(&mut w, &mut p, [0.; 2], true, false, false);
    }
    assert!(p.feet[1] >= 112.);
    for boots in [None, Some(Stack::one(301))] {
        a.gear.armor[3] = boots;
        p.relocate([0.5, 123., 0.5]);
        for _ in 0..70 {
            for _ in 0..3 {
                a.move_player(&mut w, &mut p, [0.; 2], false, false, false);
            }
            life.tick_avatar(&mut w, &mut a, &mut p, false);
        }
        assert!(p.feet[1] < 112.);
        assert_eq!(a.vitals.health, 20);
    }
}

#[test]
fn dispensers_exchange_loose_snow_but_never_draw_from_or_fill_vessels() {
    for (bucket, target, next, result) in [
        (652, Air, PowderSnow, 325),
        (325, PowderSnow, Air, 652),
        (652, Cauldron, Cauldron, 652),
        (325, PowderCauldronFull, PowderCauldronFull, 325),
    ] {
        let (mut w, mut life, _) = scene(Generator::CURRENT);
        let device = [0, 110, -1];
        let button = [0, 110, -2];
        for (p, b) in [(device, Dispenser), (button, StoneButton)] {
            life.change(&mut w, p, b);
            life.machines.edit(&mut w, p, [0., 0., 1.], [0, -1, 0]);
        }
        w.set(0, 110, 0, target);
        assert!(life.machines.load_dispenser(&mut w, device, bucket, 0, 1));
        assert!(life.machines.interact(&mut w, button, 0));
        for _ in 0..6 {
            life.tick(&mut w, &[FEET]);
        }
        assert_eq!(w.get(0, 110, 0), next);
        life.change(&mut w, device, Air);
        life.machines.edit(&mut w, device, [0., 0., 1.], [0, -1, 0]);
        life.tick(&mut w, &[FEET]);
        let drops: Vec<_> = life
            .entities
            .iter()
            .filter_map(|e| {
                if let Body::Drop(s) = e.body {
                    Some(s)
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(drops, vec![Stack::one(result)]);
    }
}

#[test]
fn creative_draws_only_one_sample_and_fluid_replacement_never_yields_a_bucket() {
    let (mut w, mut life, mut a) = scene(Generator::CURRENT);
    a.mode = Mode::Creative;
    a.pack.items.belt[0] = Some(Stack::one(325));
    for b in [PowderSnow, PowderCauldronFull, PowderSnow] {
        w.set(0, 110, 0, b);
        assert_eq!(press(&mut w, &mut life, &mut a, 0), Some([0, 110, 0]));
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(325)));
        let items = &a.pack.items;
        assert_eq!(
            items
                .belt
                .iter()
                .chain(&items.bag)
                .flatten()
                .filter(|s| s.id == 652)
                .count(),
            1
        );
    }
    a.mode = Mode::Survival;
    w.set(0, 110, -1, Stone);
    for (id, old, next) in [
        (652, Water, Water),
        (326, PowderSnow, Water),
        (327, PowderSnow, Lava),
    ] {
        w.set(0, 110, 0, old);
        a.pack.items.belt[0] = Some(Stack::one(id));
        assert_eq!(press(&mut w, &mut life, &mut a, -1), Some([0, 110, 0]));
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(325)));
        assert_eq!(w.get(0, 110, 0), next);
        assert!(life.entities.is_empty());
    }
}

#[test]
fn powder_moves_with_a_sticky_piston_and_cushions_through_a_carpet() {
    let (mut w, mut life, mut a) = scene(Generator::CURRENT);
    let lever = [0, 110, -2];
    for (p, b) in [
        ([0, 110, 0], PowderSnow),
        ([0, 110, -1], StickyPiston),
        (lever, Lever),
    ] {
        life.change(&mut w, p, b);
        life.machines.edit(&mut w, p, [0., 0., 1.], [0, -1, 0]);
    }
    for (middle, end) in [(PistonHeadSouth, PowderSnow), (PowderSnow, Air)] {
        assert!(life.machines.interact(&mut w, lever, life.time));
        for _ in 0..8 {
            life.tick(&mut w, &[FEET]);
        }
        assert_eq!(w.get(0, 110, 0), middle);
        assert_eq!(w.get(0, 110, 1), end);
    }
    life.change(&mut w, [0, 111, 0], RedCarpet);
    let mut p = Player::in_world(&w);
    p.relocate([0.5, 123., 0.5]);
    for _ in 0..50 {
        for _ in 0..3 {
            a.move_player(&mut w, &mut p, [0.; 2], false, false, false);
        }
        life.tick_avatar(&mut w, &mut a, &mut p, false);
    }
    assert_eq!(w.get(0, 111, 0), RedCarpet);
    assert!((111.0..111.1).contains(&p.feet[1]));
    assert_eq!((a.gear.frost(), a.vitals.health), (0, 20));
}
