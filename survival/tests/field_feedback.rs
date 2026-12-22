//! Final action receipts must follow successful transactions, never block guesses.
use rustcraft_survival::{
    Stack,
    life::{Aim, Command, Explorer, FieldAction, Life},
    progress::Mode,
};
use rustcraft_voxel::{Block, Generator, World};

const SITE: [i32; 3] = [0, 116, -2];
const AIM: Aim = Aim {
    feet: [0.5, 116., 0.5],
    direction: [0., -0.45, -0.89],
    slot: 0,
    hit: Some((SITE, [0, 117, -2])),
    can_place: true,
};

#[test]
fn field_feedback_ice_reports_the_mined_material_only_on_completion() {
    for (mode, generator, support, after) in [
        (
            Mode::Survival,
            Generator::CURRENT,
            Block::Stone,
            Block::Water,
        ),
        (
            Mode::Survival,
            Generator::CURRENT,
            Block::Water,
            Block::Water,
        ),
        (Mode::Survival, Generator::CURRENT, Block::Air, Block::Air),
        (Mode::Survival, Generator::Nether, Block::Stone, Block::Air),
        (Mode::Creative, Generator::CURRENT, Block::Stone, Block::Air),
    ] {
        let mut world = World::with_generator(49, generator);
        let mut life = Life::default();
        let mut actor = Explorer::default();
        actor.mode = mode;
        actor.pack.items.belt[0] = Some(Stack::one(278));
        world.set(0, 115, -2, support);
        world.set(0, 116, -2, Block::Ice);
        for _ in 0..32 {
            let result = life.act(&mut world, &mut actor, AIM, true, None);
            if result.changed.is_some() {
                assert_eq!(result.changed, Some(SITE));
                assert_eq!(result.field_action, Some(FieldAction::BreakIce(SITE)));
                break;
            }
            assert_eq!(result.field_action, None);
        }
        assert_eq!(world.get(0, 116, -2), after);
        assert_eq!(
            life.act(&mut world, &mut actor, AIM, false, None)
                .field_action,
            None
        );
    }
}

#[test]
fn field_feedback_till_and_fertilize_once_even_for_metadata_only_stems() {
    for crop in [Block::PumpkinStem, Block::MelonStem, Block::Wheat0] {
        let mut world = World::new(49);
        let mut life = Life::default();
        let mut actor = Explorer::default();
        let use_on = |life: &mut Life, world: &mut World, actor: &mut Explorer, aim| {
            life.act(world, actor, aim, false, Some(Command::Use))
                .field_action
        };
        world.set(0, 116, -2, Block::Dirt);
        world.set(0, 117, -2, Block::Stone);
        actor.pack.items.belt[0] = Some(Stack::one(290));
        assert_eq!(use_on(&mut life, &mut world, &mut actor, AIM), None);
        world.set(0, 117, -2, Block::Air);
        assert_eq!(
            use_on(&mut life, &mut world, &mut actor, AIM),
            Some(FieldAction::Till)
        );
        assert_eq!(world.get(0, 116, -2), Block::Farmland);
        assert_eq!(use_on(&mut life, &mut world, &mut actor, AIM), None);
        let plant = [0, 117, -2];
        assert!(life.environment.plant(&mut world, 0, plant, crop));
        let aim = Aim {
            hit: Some((plant, [0, 118, -2])),
            ..AIM
        };
        let mut meals = if crop == Block::Wheat0 { 5 } else { 2 };
        actor.pack.items.belt[0] = Some(Stack {
            meta: 15,
            count: meals,
            ..Stack::one(351)
        });
        for _ in 0..4 {
            assert_eq!(
                use_on(&mut life, &mut world, &mut actor, aim),
                Some(FieldAction::Grow)
            );
            meals -= 1;
            assert_eq!(actor.pack.items.belt[0].unwrap().count, meals);
            if crop != Block::Wheat0 || world.get(0, 117, -2) == Block::Wheat {
                break;
            }
        }
        assert_eq!(
            world.get(0, 117, -2),
            if crop == Block::Wheat0 {
                Block::Wheat
            } else {
                crop
            }
        );
        assert_eq!(use_on(&mut life, &mut world, &mut actor, aim), None);
        assert_eq!(actor.pack.items.belt[0].unwrap().count, meals);
    }
}
