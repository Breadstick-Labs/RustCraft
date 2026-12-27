//! Dedicated workstation offers in promotion order.
use super::*;
use crate::alchemy::TIPPED;

// The first two positions match existing brewing stand saves.
pub(super) const CLERIC: [Listing; 10] = [
    buy(367, 32, 16, 2),
    sell(331, 2, 1, 12, 1),
    buy(266, 3, 12, 10),
    Listing {
        goods: Stack {
            meta: 4,
            ..Stack::one(351)
        },
        ..sell(351, 1, 1, 12, 5)
    },
    buy(586, 2, 12, 20),
    sell(89, 1, 4, 12, 10),
    buy(589, 4, 12, 30),
    buy(374, 9, 12, 30),
    sell(368, 1, 5, 12, 15),
    buy(372, 22, 12, 30),
];

pub(super) const TOOLSMITH: [Listing; 16] = [
    buy(263, 15, 16, 2),
    sell(275, 1, 1, 12, 1),
    sell(273, 1, 1, 12, 1),
    sell(274, 1, 1, 12, 1),
    sell(291, 1, 1, 12, 1),
    buy(265, 4, 12, 10),
    sell(4288, 1, 36, 12, 5),
    buy(318, 30, 12, 20),
    enchanted(258, 1, 10),
    enchanted(256, 2, 10),
    enchanted(257, 3, 10),
    sell(293, 1, 4, 3, 10),
    enchanted(279, 12, 15),
    enchanted(277, 5, 15),
    buy(264, 1, 12, 30),
    enchanted(278, 13, 30),
];

pub(super) const ARMORER: [Listing; 18] = [
    buy(263, 15, 16, 2),
    sell(308, 1, 7, 12, 1),
    sell(309, 1, 4, 12, 1),
    sell(306, 1, 5, 12, 1),
    sell(307, 1, 9, 12, 1),
    buy(265, 4, 12, 10),
    sell(4288, 1, 36, 12, 5),
    sell(305, 1, 1, 12, 5),
    sell(304, 1, 3, 12, 5),
    buy(327, 1, 12, 20),
    buy(264, 1, 12, 20),
    sell(302, 1, 1, 12, 10),
    sell(303, 1, 4, 12, 10),
    sell(700, 1, 5, 12, 10),
    enchanted(312, 14, 15),
    enchanted(313, 8, 15),
    enchanted(310, 8, 30),
    enchanted(311, 16, 30),
];

pub(super) const FLETCHER: [Listing; 12] = [
    buy(280, 32, 16, 2),
    sell(262, 16, 1, 12, 1),
    Listing {
        ingredient: Some(stack(13, 10)),
        ..sell(318, 10, 1, 12, 1)
    },
    buy(318, 26, 12, 10),
    sell(261, 1, 2, 12, 5),
    buy(287, 14, 16, 20),
    sell(532, 1, 3, 12, 10),
    buy(288, 24, 16, 30),
    enchanted(261, 2, 15),
    buy(642, 8, 12, 30),
    enchanted(532, 3, 15),
    Listing {
        ingredient: Some(stack(262, 5)),
        ..sell(TIPPED, 5, 2, 12, 30)
    },
];

pub(in super::super) fn draw(job: Profession, id: u64, level: u8, expanded_armorer: bool) -> u32 {
    let (salt, widths) = match job {
        Profession::Leatherworker => (0x7ca5_537b_c691_7798, [3, 3, 2, 2, 2]),
        Profession::Armorer => (0x2195_3a69_2b62_5f90, [5, 4, 5, 2, 2]),
        Profession::Toolsmith => (0x5248_49ff_5d4a_d329, [5, 2, 5, 3, 1]),
        Profession::Fletcher => (0x8f16_47b8_5f06_5bde, [3, 2, 2, 2, 3]),
        Profession::Cleric => (0x74e3_ca45_ba5d_b293, [2, 2, 2, 3, 1]),
        _ => return 0,
    };
    let mut draw = mix(id ^ salt);
    let mut selected = 0;
    let mut offset = 0;
    for width in widths.into_iter().take(usize::from(level)) {
        // The old nine-sale board forced a request in tier three when
        // the first two tiers contained only sales. Keep its exact draw
        // for those residents, including indices of exhausted offers.
        let options: &[u32] = match width {
            1 => &[1],
            2 => &[3],
            3 => &[3, 5, 6],
            4 => &[3, 5, 9, 6, 10, 12],
            5 if !expanded_armorer
                && job == Profession::Armorer
                && offset == 9
                && selected & 0b100001 == 0 =>
            {
                &[3, 5, 9, 17, 6, 10, 18]
            }
            _ => &[3, 5, 9, 17, 6, 10, 18, 12, 20, 24],
        };
        selected |= options[(draw % options.len() as u64) as usize] << offset;
        draw /= options.len() as u64;
        offset += width;
    }
    selected
}
