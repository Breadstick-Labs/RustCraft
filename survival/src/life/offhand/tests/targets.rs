use super::*;
use crate::alchemy::{Delivery, Formula, Grade, ICE_BALL, Kind};
use rustcraft_voxel::player::Player;

fn press(life: &mut Life, w: &mut World, a: &mut Explorer, player: &Player) {
    life.act_from(w, a, FLOOR, false, Some(Command::Use), Some(player));
}

#[test]
fn crouching_with_either_hand_leaves_empty_hand_actions_for_bare_hands() {
    let mut w = World::with_generator(77, rustcraft_voxel::Generator::Void);
    w.set(7, 110, 7, Block::Stone);
    let mut player = Player::new(77);
    player.feet = FLOOR.feet;
    player.sneaking = true;
    let (_, above) = FLOOR.hit.unwrap();
    let stone = Stack::one(1);
    for block in [
        Block::Candle.ignite_candle().unwrap(),
        Block::CopperGolemStatue,
        Block::CommandBlock,
    ] {
        for mode in [Mode::Survival, Mode::Creative] {
            for hand in Hand::BOTH {
                let mut life = Life::default();
                let mut a = Explorer {
                    mode,
                    ..Default::default()
                };
                w.set(7, 111, 7, block);
                w.set(7, 112, 7, Block::Air);
                *a.stack_in_mut(hand, FLOOR.slot) = Some(stone);
                let out =
                    life.operator_action(&mut w, &mut a, FLOOR, false, Some(Command::Use), &player);
                assert_eq!(out.changed, Some(above), "{hand:?} on {block:?}");
                assert_eq!(a.interaction.hand, hand);
                assert_eq!(
                    a.stack_in(hand, FLOOR.slot),
                    (mode == Mode::Creative).then_some(stone)
                );
                assert_eq!(w.get(7, 111, 7), block);
                assert_eq!(w.get(7, 112, 7), Block::Stone);
            }
        }

        let mut life = Life::default();
        let mut a = Explorer {
            mode: Mode::Creative,
            ..Default::default()
        };
        w.set(7, 112, 7, Block::Air);
        life.operator_action(&mut w, &mut a, FLOOR, false, Some(Command::Use), &player);
        assert_ne!(w.get(7, 111, 7), block, "empty hands on {block:?}");
    }
}

#[test]
fn crouching_keeps_ignition_and_scraping_available_in_either_hand() {
    let mut w = World::with_generator(77, rustcraft_voxel::Generator::Void);
    w.set(7, 110, 7, Block::Stone);
    let mut player = Player::new(77);
    player.feet = FLOOR.feet;
    player.sneaking = true;
    for (block, tool, expected) in [
        (Block::Candle, 259, Block::Candle.ignite_candle().unwrap()),
        (
            Block::ExposedCopperGolemStatue,
            258,
            Block::CopperGolemStatue,
        ),
    ] {
        for hand in Hand::BOTH {
            w.set(7, 111, 7, block);
            let mut life = Life::default();
            let mut a = Explorer::default();
            *a.stack_in_mut(hand, FLOOR.slot) = Some(Stack::one(tool));
            press(&mut life, &mut w, &mut a, &player);
            assert_eq!(w.get(7, 111, 7), expected, "{hand:?} on {block:?}");
            assert_eq!(a.interaction.hand, hand);
            assert_eq!(a.stack_in(hand, FLOOR.slot).unwrap().damage(), 1);
        }
    }
}

#[test]
fn a_workbench_opens_before_either_hand_can_fire_throw_or_guard() {
    let mut w = World::with_generator(77, rustcraft_voxel::Generator::Void);
    w.set(7, 111, 7, Block::CraftingTable);
    let mut player = Player::new(77);
    player.feet = FLOOR.feet;
    let mut loaded = Stack::one(532);
    loaded.load_arrow(Stack::one(crate::alchemy::SPECTRAL));
    let potion = Formula::find(Kind::NightVision, Grade::Long).unwrap();
    for held in [
        Stack::one(332),
        Stack::one(344),
        Stack::one(368),
        Stack::one(ICE_BALL),
        Stack::one(723),
        Stack::one(840),
        Stack::one(841),
        potion.stack(Delivery::Splash),
        potion.stack(Delivery::Lingering),
        Stack::one(261),
        Stack::one(531),
        Stack::one(532),
        loaded,
        Stack::one(533),
        Stack::one(combat::SHIELD),
    ] {
        for hand in Hand::BOTH {
            let mut life = Life::default();
            let mut a = Explorer::default();
            let ammo = Stack::one(262);
            a.pack.items.bag[0] = Some(ammo);
            *a.stack_in_mut(hand, FLOOR.slot) = Some(held);

            player.sneaking = false;
            press(&mut life, &mut w, &mut a, &player);
            assert_eq!(a.station, Station::Table([7, 111, 7]), "{hand:?} {held:?}");
            assert_eq!(a.stack_in(hand, FLOOR.slot), Some(held));
            assert_eq!(a.pack.items.bag[0], Some(ammo));
            assert!(a.pearl_cooldown.ready() && a.wind_cooldown.ready());
            assert!(a.weapon.is_none() && life.entities.is_empty());
            assert!(!a.journal.used.contains_key(&held.id));
            life.act(&mut w, &mut a, FLOOR, false, Some(Command::Close));

            player.sneaking = true;
            press(&mut life, &mut w, &mut a, &player);
            assert_eq!(a.station, Station::Closed);
            assert_eq!(a.interaction.hand, hand, "{held:?}");
            if held == loaded {
                let tool = a.stack_in(hand, FLOOR.slot).unwrap();
                assert_eq!(tool.loaded_arrow(), None);
                assert_eq!(life.entities.len(), 1);
                assert_eq!(
                    life.alchemy.payloads[&life.entities[0].id],
                    Stack::one(crate::alchemy::SPECTRAL)
                );
            } else if combat::holdable(held.id) {
                assert!(a.weapon.is_some(), "{held:?}");
                assert!(life.entities.is_empty());
                if held.id == combat::SPYGLASS {
                    assert!(a.using_spyglass(FLOOR.slot));
                    assert_eq!(a.journal.used[&held.id], 1);
                    assert_eq!(a.stack_in(hand, FLOOR.slot), Some(held));
                }
            } else {
                assert_eq!(a.stack_in(hand, FLOOR.slot), None, "{held:?}");
                assert_eq!(life.entities.len(), 1, "{held:?}");
                assert_eq!(a.journal.used[&held.id], 1);
            }
        }
    }
}

#[test]
fn an_offhand_throw_can_bypass_signs_and_devices_while_crouching() {
    let mut w = World::with_generator(77, rustcraft_voxel::Generator::Void);
    w.set(7, 110, 7, Block::Stone);
    let mut player = Player::new(77);
    player.feet = FLOOR.feet;
    player.sneaking = true;
    for block in [
        Block::StandingSign,
        Block::Lever,
        Block::Dispenser,
        Block::Jukebox,
        Block::Cake,
    ] {
        let mut life = Life::default();
        let mut a = Explorer::default();
        a.vitals.food = 8;
        a.gear.offhand = Some(Stack::one(332));
        w.set(7, 111, 7, block);
        press(&mut life, &mut w, &mut a, &player);
        assert_eq!(a.interaction.hand, Hand::Off, "{block:?}");
        assert_eq!(a.gear.offhand, None);
        assert_eq!(a.station, Station::Closed);
        assert_eq!(a.vitals.food, 8);
        assert_eq!(w.get(7, 111, 7), block);
        assert_eq!(life.entities.len(), 1);
    }
}
