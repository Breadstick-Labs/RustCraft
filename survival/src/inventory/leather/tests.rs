use super::*;
use crate::{
    CraftGrid, Inventory,
    enchant::{FROST_WALKER, SOUL_SPEED},
    labels::tooltip,
    life::{Explorer, Station},
    progress::Mode,
    trim::{TEMPLATES, Trim},
    workshop::Kind,
};

#[test]
fn every_legal_rank_and_anvil_history_returns_to_the_original_save_word() {
    let mut count: usize = 0;
    let materials: Vec<_> = Trim::materials().collect();
    for (id, extras) in [(298, 8), (299, 1), (300, 1), (301, 60)] {
        let wear = Stack::one(id).durability().unwrap().total;
        for protection in 0..=16 {
            for extra in 0..extras {
                for unbreaking in 0..=3 {
                    let mut ranks = Enchantments::default();
                    if protection != 0 {
                        ranks.add(
                            PROTECTIONS[(protection - 1) / 4],
                            ((protection - 1) % 4 + 1) as u8,
                        );
                    }
                    ranks.add(34, unbreaking);
                    if id == 298 {
                        ranks.add(5, extra % 4);
                        ranks.add(6, extra / 4);
                    }
                    if id == 301 {
                        ranks.add(2, extra % 5);
                        ranks.add(FROST_WALKER, extra / 5 % 3);
                        ranks.add(SOUL_SPEED, extra / 15);
                    }
                    for work in 0..=7 {
                        let mut original = Stack::one(id);
                        original.set_damage((count % usize::from(wear)) as u16);
                        if work != 0 {
                            original.record_work(work - 1);
                        }
                        original.enchant(ranks);
                        if let Some(style) = (count % 199).checked_sub(1) {
                            original = original
                                .with_trim(TEMPLATES[style / 11], materials[style % 11])
                                .unwrap();
                        }
                        let rgb = [(count >> 8) as u8, count as u8, !(count as u8)];
                        let dyed = original.with_armor_tint(rgb).unwrap();
                        assert!(dyed.valid_for_transfer());
                        assert_eq!(dyed.spells(), ranks);
                        assert_eq!(dyed.damage(), original.damage());
                        assert_eq!(dyed.previous_work(), work);
                        assert_eq!(dyed.trim(), original.trim());
                        assert_eq!(dyed.leather_tint(), Some(rgb));
                        assert_eq!(dyed.without_leather_tint(), Some(original));
                        count += 1;
                    }
                }
            }
        }
    }
    assert_eq!(count, 38_080);
}

#[test]
fn every_rgb_bit_survives_reload_and_repainting_keeps_boot_ranks() {
    let mut boots = Stack::one(301);
    boots.set_damage(64);
    boots.record_work(6);
    let mut ranks = Enchantments::default();
    ranks.add(34, 3);
    ranks.add(FROST_WALKER, 2);
    ranks.add(SOUL_SPEED, 3);
    boots.enchant(ranks);
    let mut item = boots;
    for rgb in (0..24).map(|i| 1u32 << i).chain([0, 0xff_ffff, 0x12_3456]) {
        let [_, r, g, b] = rgb.to_be_bytes();
        item = item.with_armor_tint([r, g, b]).unwrap();
        let encoded = serde_json::to_vec(&item).unwrap();
        let loaded: Stack = serde_json::from_slice(&encoded).unwrap();
        assert_eq!(loaded, item);
        assert_eq!(loaded.without_leather_tint(), Some(boots));
        assert_eq!(loaded.leather_tint(), Some([r, g, b]));
        assert_eq!(
            (loaded.frost_walker_boots(), loaded.soul_speed_boots()),
            (2, 3)
        );
    }
    let view = tooltip::View {
        advanced: true,
        ..Default::default()
    };
    assert!(tooltip::describe(item, view).plain().contains("#123456"));
    assert!(
        tooltip::describe(item, Default::default())
            .plain()
            .contains("Dyed")
    );
}

#[test]
fn malformed_markers_and_impossible_slot_fields_cannot_become_wear_or_spells() {
    let bare = DYED | (1 << 13);
    for (id, meta) in [
        (298, DYED),
        (298, DYED | 18 << 13),
        (298, bare | 1 << 9),
        (298, bare | 55),
        (299, bare | 1 << 18),
        (300, bare | 7 << 34),
        (301, bare | 11 << 9),
        (301, bare | 5 << 18),
        (301, bare | 7 << 40),
        (301, u64::MAX),
        (302, bare),
    ] {
        assert_eq!(Stack::checked(id, meta, 1), None);
        let stack = Stack { id, meta, count: 1 };
        assert!(stack.with_armor_tint([0; 3]).is_none());
        assert!(serde_json::from_slice::<Stack>(&serde_json::to_vec(&stack).unwrap()).is_err());
    }
    // Inclusive wear belongs only to old, untagged equipment.
    assert_eq!(Stack::restore_wear(298, 55, 1), 54);
    assert_eq!(Stack::restore_wear(298, bare | 55, 1), bare | 55);
}

#[test]
fn personal_and_table_mixing_consume_one_of_each_pigment_and_keep_the_gear() {
    for id in 298..=301 {
        let mut grid = CraftGrid::default();
        let mut inv = Inventory::default();
        let mut base = Stack::one(id);
        base.set_damage(25);
        base.record_work(3);
        grid.slots[0] = Some(base);
        grid.slots[1] = Some(Stack {
            count: 2,
            ..Stack::dye(1).unwrap()
        });
        let red = grid.collect(false, &mut inv).unwrap();
        assert_eq!(grid.slots[1], Stack::dye(1));
        assert_eq!(red.leather_tint(), Some([176, 46, 38]));
        assert_eq!(red.without_leather_tint(), Some(base));
        grid.slots[0] = Some(base);
        grid.slots[3] = Stack::dye(4);
        let purple = grid.collect(false, &mut inv).unwrap();
        grid.slots[0] = Some(red);
        grid.slots[1] = Stack::dye(4);
        assert_eq!(grid.collect(false, &mut inv), Some(purple));
        assert_ne!(purple, red);
        assert_eq!(purple.without_leather_tint(), Some(base));

        grid.slots[0] = Some(purple);
        for (i, slot) in grid.slots.iter_mut().enumerate().skip(1) {
            *slot = Stack::dye(i as u8);
        }
        assert_eq!(grid.result(false), None);
        let mixed = grid.collect(true, &mut inv).unwrap();
        assert_eq!(mixed.without_leather_tint(), Some(base));
        assert!(grid.slots.iter().all(Option::is_none));

        for foreign in [
            base,
            Stack::one(302),
            Stack::one(775),
            Stack {
                meta: 15,
                ..Stack::one(351)
            },
        ] {
            grid.slots[0] = Some(base);
            grid.slots[1] = Some(foreign);
            grid.slots[3] = Stack::dye(4);
            assert_eq!(grid.result(true), None);
        }
    }
}

#[test]
fn enchant_smith_repair_and_grind_preserve_the_exact_color() {
    for id in 298..=301 {
        let rgb = [33, 12, 249];
        let mut gear = Stack::one(id).with_armor_tint(rgb).unwrap();
        gear.set_damage(49);
        let mut ranks = Enchantments::default();
        ranks.add(3, 4);
        ranks.add(34, 3);
        gear.enchant(ranks);
        let mut actor = Explorer::default();
        actor.mode = Mode::Creative;
        actor.station = Station::Workshop([0; 3], Kind::Smithing);
        actor.pack.grid.slots[..3].copy_from_slice(&[
            Some(Stack::one(760)),
            Some(gear),
            Some(Stack::one(775)),
        ]);
        let patterned = actor.workshop().unwrap().result;
        assert_eq!(patterned.leather_tint(), Some(rgb));
        assert_eq!(patterned.spells(), ranks);
        assert_eq!(patterned.trim().unwrap().template(), 760);
        actor.station = Station::Workshop([0; 3], Kind::Anvil);
        actor.pack.grid.slots[..3].copy_from_slice(&[Some(patterned), Some(Stack::one(334)), None]);
        let mended = actor.workshop().unwrap().result;
        assert_eq!(mended.damage(), 49 - gear.durability().unwrap().total / 4);
        assert_eq!(mended.previous_work(), 1);
        assert_eq!(mended.spells(), ranks);
        assert_eq!(mended.trim(), patterned.trim());
        assert_eq!(mended.leather_tint(), Some(rgb));
        actor.station = Station::Workshop([0; 3], Kind::Grindstone);
        actor.pack.grid.slots[..2].copy_from_slice(&[Some(mended), None]);
        let clean = actor.workshop().unwrap().result;
        assert_eq!(clean.damage(), mended.damage());
        assert_eq!(clean.previous_work(), 0);
        assert_eq!(clean.spells(), Enchantments::default());
        assert_eq!(clean.trim(), patterned.trim());
        assert_eq!(clean.leather_tint(), Some(rgb));
    }
}
