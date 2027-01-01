use super::*;
use crate::life::{Body, Creature, form::DisplayPose};
use rustcraft_voxel::player::Player;

fn pen(kind: Creature, young: bool) -> (Life, World, Explorer, Aim) {
    let mut w = World::new(77);
    for x in 5..=9 {
        for z in 3..=9 {
            w.set(x, 111, z, Block::Stone);
            for y in 112..=116 {
                w.set(x, y, z, Block::Air);
            }
        }
    }
    let mut life = Life::default();
    let mut aim = AIR;
    if kind == Creature::ArmorStand {
        assert!(life.place_display(
            &mut w,
            [7, 112, 6],
            kind,
            DisplayPose::Standing,
            0.,
            std::iter::empty()
        ));
    } else {
        let body = if young {
            Body::Young(kind)
        } else {
            Body::Creature(kind)
        };
        life.entity([7.5, 112., 6.5], body, kind.species().health);
        let dy = kind.species().dimensions(young)[1] * 0.5 - 1.62;
        let distance = dy.hypot(2.);
        aim.direction = [0., dy / distance, 2. / distance];
    }
    assert_eq!(life.animal_target(&mut w, aim, None), Some(0));
    let actor = Explorer {
        owner: 7,
        ..Default::default()
    };
    (life, w, actor, aim)
}

#[test]
fn a_wild_bird_and_a_foal_can_take_a_secondary_meal() {
    for (kind, young, food) in [
        (Creature::Parrot, false, 295),
        (Creature::Horse, true, 296),
        (Creature::Llama, true, 4099),
    ] {
        let (mut life, mut w, mut a, aim) = pen(kind, young);
        a.gear.offhand = Some(Stack {
            count: 2,
            ..Stack::one(food)
        });
        life.act(&mut w, &mut a, aim, false, Some(Command::Use));
        assert_eq!(a.pack.items.belt[aim.slot], None);
        assert_eq!(a.gear.offhand, Some(Stack::one(food)), "{kind:?}");
        assert!(a.mount.is_none());
        if young {
            assert!(life.entities[0].age > 0);
        } else {
            assert!(life.pet_meals.contains_key(&life.entities[0].id));
        }
    }
}

#[test]
fn a_pet_order_and_a_valid_main_meal_keep_priority() {
    let (mut life, mut w, mut a, aim) = pen(Creature::Parrot, false);
    let id = life.entities[0].id;
    life.environment.owner.insert(id, a.owner);
    a.gear.offhand = Some(Stack::one(295));
    life.act(&mut w, &mut a, aim, false, Some(Command::Use));
    assert!(life.environment.sitting.contains(&id));
    assert_eq!(a.gear.offhand, Some(Stack::one(295)));
    let (mut life, mut w, mut a, aim) = pen(Creature::Horse, true);
    a.pack.items.belt[aim.slot] = Some(Stack::one(296));
    a.gear.offhand = Some(Stack::one(260));
    life.act(&mut w, &mut a, aim, false, Some(Command::Use));
    assert_eq!(a.pack.items.belt[aim.slot], None);
    assert_eq!(a.gear.offhand, Some(Stack::one(260)));
    assert_eq!(life.entities[0].age, 400);
}

#[test]
fn a_strider_takes_the_saddle_before_its_first_ride() {
    let (mut life, mut w, mut a, aim) = pen(Creature::Strider, false);
    let id = life.entities[0].id;
    a.gear.offhand = Some(Stack::one(329));
    life.act(&mut w, &mut a, aim, false, Some(Command::Use));
    assert_eq!(life.horse_tack(id).unwrap().saddle, Some(Stack::one(329)));
    assert!(a.mount.is_none() && a.gear.offhand.is_none());
    let fungus = Stack {
        meta: 1,
        ..Stack::one(158)
    };
    a.gear.offhand = Some(fungus);
    life.act(&mut w, &mut a, aim, false, Some(Command::Use));
    assert!(a.mount.is_some());
    assert_eq!(a.gear.offhand, Some(fungus));
}

#[test]
fn an_empty_stand_can_wear_the_offhand_helmet_but_main_removal_and_pose_win() {
    for mode in [Mode::Survival, Mode::Creative] {
        let (mut life, mut w, mut a, aim) = pen(Creature::ArmorStand, false);
        a.mode = mode;
        let helmet = Stack {
            meta: 7,
            ..Stack::one(310)
        };
        a.gear.offhand = Some(helmet);
        life.act(&mut w, &mut a, aim, false, Some(Command::Use));
        assert!(a.gear.offhand.is_none() && a.pack.items.belt[aim.slot].is_none());
        assert_eq!(life.physical_stacks().collect::<Vec<_>>(), [helmet]);
        assert_eq!(life.entities[0].form.display_pose(), DisplayPose::Standing);
        a.gear.offhand = Some(Stack::one(314));
        life.act(&mut w, &mut a, aim, false, Some(Command::Use));
        assert_eq!(a.pack.items.belt[aim.slot].take(), Some(helmet));
        assert_eq!(a.gear.offhand, Some(Stack::one(314)));
        assert!(life.physical_stacks().next().is_none());
        let mut player = Player::new(77);
        player.feet = aim.feet;
        player.sneaking = true;
        life.act_from(
            &mut w,
            &mut a,
            aim,
            false,
            Some(Command::Use),
            Some(&player),
        );
        assert_eq!(life.entities[0].form.display_pose(), DisplayPose::Crouching);
        assert_eq!(a.gear.offhand, Some(Stack::one(314)));
    }
}
