use rustcraft_survival::{
    Stack,
    life::{Aim, Command, Explorer, FieldAction, Life},
};
use rustcraft_voxel::{Block, Generator, World};

const SITE: [i32; 3] = [15, 110, 0];
const AIM: Aim = Aim {
    feet: [15.5, 110., 2.5],
    direction: [0., -0.6, -0.8],
    slot: 0,
    hit: Some(([15, 109, 0], SITE)),
    can_place: true,
};

#[test]
fn seeds_and_direct_legacy_wheat_stacks_require_light_eight_to_plant() {
    for id in [295, 59] {
        let mut w = World::with_generator(64, Generator::End);
        let mut life = Life::default();
        let mut actor = Explorer::default();
        actor.pack.items.belt[0] = Some(Stack::one(id));
        w.set(15, 109, 0, Block::Farmland);
        w.set(15, 110, 0, Block::Air);
        w.set(22, 110, 0, Block::Torch);
        assert_eq!(w.light_at(SITE, 0), 7);
        let out = life.act(&mut w, &mut actor, AIM, false, Some(Command::Use));
        assert_eq!(out.changed, None);
        assert_eq!(w.get(15, 110, 0), Block::Air);
        assert_eq!(actor.pack.items.belt[0], Some(Stack::one(id)));

        w.set(21, 110, 0, Block::Torch);
        assert_eq!(w.light_at(SITE, 0), 8);
        let out = life.act(&mut w, &mut actor, AIM, false, Some(Command::Use));
        assert_eq!(out.changed, Some(SITE));
        assert_eq!(w.get(15, 110, 0), Block::Wheat0);
        assert_eq!(actor.pack.items.belt[0], None);
    }
}

#[test]
fn wheat_meal_matches_carrot_rolls_and_requires_supported_unripe_plants() {
    let mut w = World::new(64);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    let aim = Aim {
        hit: Some((SITE, [15, 111, 0])),
        ..AIM
    };
    let meal = Stack {
        meta: 15,
        ..Stack::one(351)
    };
    let mut seen = [false; 4];
    w.set(15, 109, 0, Block::Farmland);
    w.set(15, 110, 0, Block::Wheat0);
    actor.pack.items.belt[0] = Stack::dye(15);
    let out = life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
    assert_eq!(out.changed, None);
    assert_eq!(w.get(15, 110, 0), Block::Wheat0);
    assert_eq!(actor.pack.items.belt[0], Stack::dye(15));
    for t in 0..32 {
        life.time = t;
        for age in [0, 3, 6] {
            w.set(15, 110, 0, Block::carrots(age));
            actor.pack.items.belt[0] = Some(meal);
            life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
            let expected = w.get(15, 110, 0).carrot_age().unwrap();
            assert!(((age + 2).min(7)..=(age + 5).min(7)).contains(&expected));
            w.set(15, 110, 0, Block::wheat(age));
            actor.pack.items.belt[0] = Some(meal);
            let out = life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
            assert_eq!(out.field_action, Some(FieldAction::Grow));
            assert_eq!(actor.pack.items.belt[0], None);
            assert_eq!(w.get(15, 110, 0), Block::wheat(expected));
            if age == 0 {
                seen[usize::from(expected - 2)] = true;
            }
        }
    }
    assert_eq!(seen, [true; 4]);
    for (soil, crop) in [
        (Block::Farmland, Block::Wheat),
        (Block::Dirt, Block::Wheat0),
    ] {
        w.set(15, 109, 0, soil);
        w.set(15, 110, 0, crop);
        actor.pack.items.belt[0] = Some(meal);
        let out = life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
        assert_eq!((out.changed, out.field_action), (None, None));
        assert_eq!(w.get(15, 110, 0), crop);
        assert_eq!(actor.pack.items.belt[0], Some(meal));
    }
}
