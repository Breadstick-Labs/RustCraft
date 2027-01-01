use super::*;
use crate::{CraftGrid, Inventory, enchant::Enchantments, trim};

#[test]
fn every_player_leather_piece_can_be_dyed_and_washed_without_losing_work() {
    let (mut world, player) = scene(Generator::CURRENT);
    for mode in MODES {
        for id in 298..=301 {
            let mut piece = Stack::one(id)
                .with_trim(trim::WILD, Stack::one(654))
                .unwrap();
            piece.set_damage(17);
            piece.record_work(2);
            let mut ranks = Enchantments::default();
            ranks.add(0, 3);
            ranks.add(34, 2);
            piece.enchant(ranks);
            for dye in 0..16 {
                let mut grid = CraftGrid::default();
                grid.slots[0] = Some(piece);
                grid.slots[4] = Stack::dye(dye);
                let colored = grid.collect(false, &mut Inventory::default()).unwrap();
                assert!(grid.slots.iter().all(Option::is_none));
                let rgb = colored.leather_tint().unwrap();
                assert_eq!(trim::worn_dye(colored.worn_appearance()), Some(rgb));
                let level = 1 + dye % 3;
                let block = Block::cauldron(level);
                world.set(0, 116, -2, block);
                let mut actor = Explorer::default();
                actor.mode = mode;
                actor.pack.items.belt[player.slot] = Some(colored);
                let mut life = Life::default();
                assert_eq!(
                    cauldron_hint(block, colored, "Use").as_deref(),
                    Some("Use to wash leather armor")
                );
                assert_eq!(
                    cauldron_hint(Block::Cauldron, colored, "Use").as_deref(),
                    Some("Cauldron empty")
                );
                assert_eq!(cauldron_hint(block, piece, "Use"), None);
                assert_eq!(
                    press(&mut world, &mut life, &player, &mut actor),
                    Some(SITE)
                );
                let clean = actor.pack.items.belt[player.slot].unwrap();
                assert_eq!(clean, piece);
                assert_eq!(world.get(0, 116, -2), Block::cauldron(level - 1));
                assert_eq!(actor.pack.items.belt.iter().flatten().count(), 1);
                assert!(actor.pack.items.bag.iter().all(Option::is_none));
                assert!(life.entities.is_empty());
                record(
                    "leather",
                    format!("{mode:?}/{id}/{dye}"),
                    json!({
                        "item": colored.meta, "rgb": rgb, "word": colored.worn_appearance(),
                        "washed": clean.meta, "uses": actor.journal.used.get(&id),
                        "water": world.get(0, 116, -2).cauldron_level(),
                    }),
                );
            }
        }
    }
}

#[test]
fn creative_can_wash_a_worn_wolf_coat_and_a_single_layer_without_reapplying_color() {
    let (mut world, player) = scene(Generator::CURRENT);
    let mut coat = Stack::one(703);
    coat.set_damage(7);
    coat.record_work(1);
    let dyed = coat.with_armor_tint([0, 90, 210]).unwrap();
    let banner = Stack::ominous_banner();
    for (input, output) in [(dyed, coat), (banner, banner.wash_banner().unwrap())] {
        world.set(0, 116, -2, Block::cauldron(1));
        let mut actor = Explorer::default();
        actor.mode = Mode::Creative;
        actor.pack.items.belt[player.slot] = Some(input);
        let mut life = Life::default();
        assert_eq!(
            press(&mut world, &mut life, &player, &mut actor),
            Some(SITE)
        );
        assert_eq!(actor.pack.items.belt[player.slot], Some(output));
        assert_eq!(world.get(0, 116, -2), Block::Cauldron);
        assert_eq!(actor.pack.items.belt.iter().flatten().count(), 1);
        assert!(actor.pack.items.bag.iter().all(Option::is_none));
        assert!(life.entities.is_empty());
    }
}
