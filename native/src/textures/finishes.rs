//! Contiguous 16-pixel rows after the animated ocean faces. Shape variants
//! share a finish, and both the atlas and inventory use the same slices.
use super::logic;
use super::test_blocks;
use super::{
    RgbaImage, amber, ancient, automation, bulb, candles, channel, crafts, currents, earthen,
    effigy, fixtures, forge, frost, geodes, heads, hearth, incubation, kilns, meadow, ocean,
    orchard, pale, passage, pennants, powder, power, prism, purpur, relic, rime, sculk, sediment,
    sensors, shelves, shulker, staves, straw, sulfur, village, volcanic, wild_growth,
};
use super::{indicators, scaffolding};

const _: () = {
    assert!(test_blocks::TOP - prism::TOP == test_blocks::FIRST - prism::FIRST);
    assert!(earthen::EXTRA_TOP == test_blocks::TOP + test_blocks::HEIGHT);
    assert!(earthen::EXTRA == test_blocks::FIRST + test_blocks::HEIGHT);
    assert!(earthen::EXTRA + earthen::EXTRA_HEIGHT <= 4095);
    assert!(volcanic::TOP == prism::TOP + prism::HEIGHT);
    assert!(volcanic::FIRST == prism::FIRST + prism::HEIGHT);
    assert!(purpur::TOP == volcanic::TOP + volcanic::HEIGHT);
    assert!(purpur::FIRST == volcanic::FIRST + volcanic::HEIGHT);
    assert!(frost::TOP == purpur::TOP + purpur::HEIGHT);
    assert!(frost::FIRST == purpur::FIRST + purpur::HEIGHT);
    assert!(bulb::TOP == frost::TOP + frost::HEIGHT);
    assert!(bulb::FIRST == frost::FIRST + frost::HEIGHT);
    assert!(straw::TOP == bulb::TOP + bulb::HEIGHT);
    assert!(straw::FIRST == bulb::FIRST + bulb::HEIGHT);
    assert!(fixtures::TOP == straw::TOP + straw::HEIGHT);
    assert!(fixtures::FIRST == straw::FIRST + straw::HEIGHT);
    assert!(powder::TOP == fixtures::TOP + fixtures::HEIGHT);
    assert!(powder::FIRST == fixtures::FIRST + fixtures::HEIGHT);
    assert!(meadow::FIRST == powder::FIRST + powder::HEIGHT);
    assert!(meadow::TOP == powder::TOP + powder::HEIGHT);
    assert!(candles::FIRST == meadow::FIRST + meadow::HEIGHT);
    assert!(candles::TOP == meadow::TOP + meadow::HEIGHT);
    assert!(amber::FIRST == candles::FIRST + candles::HEIGHT);
    assert!(amber::TOP == candles::TOP + candles::HEIGHT);
    assert!(currents::FIRST == amber::FIRST + amber::HEIGHT);
    assert!(currents::TOP == amber::TOP + amber::HEIGHT);
    assert!(geodes::FIRST == currents::FIRST + currents::HEIGHT);
    assert!(geodes::TOP == currents::TOP + currents::HEIGHT);
    assert!(hearth::FIRST == geodes::FIRST + geodes::HEIGHT);
    assert!(hearth::TOP == geodes::TOP + geodes::HEIGHT);
    assert!(sulfur::FIRST == hearth::FIRST + hearth::HEIGHT);
    assert!(sulfur::TOP == hearth::TOP + hearth::HEIGHT);
    assert!(staves::FIRST == sulfur::FIRST + sulfur::HEIGHT);
    assert!(staves::TOP == sulfur::TOP + sulfur::HEIGHT);
    assert!(orchard::FIRST == staves::FIRST + staves::HEIGHT);
    assert!(pennants::TOP == orchard::TOP + orchard::HEIGHT);
    assert!(pennants::FIRST == orchard::FIRST + orchard::HEIGHT);
    assert!(test_blocks::TOP == logic::TOP + logic::HEIGHT);
    assert!(test_blocks::FIRST == logic::FIRST + logic::HEIGHT);
    assert!(logic::TOP == indicators::TOP + indicators::HEIGHT);
    assert!(logic::FIRST == indicators::FIRST + indicators::HEIGHT);
    assert!(indicators::TOP == rime::TOP + rime::HEIGHT);
    assert!(indicators::FIRST == rime::FIRST + rime::HEIGHT);
    assert!(rime::TOP == passage::TOP + passage::HEIGHT);
    assert!(rime::FIRST == passage::FIRST + passage::HEIGHT);
    assert!(passage::TOP == channel::TOP + channel::HEIGHT);
    assert!(passage::FIRST == channel::FIRST + channel::HEIGHT);
    assert!(channel::TOP == scaffolding::TOP + scaffolding::HEIGHT);
    assert!(channel::FIRST == scaffolding::FIRST + scaffolding::HEIGHT);
    assert!(scaffolding::TOP == automation::TOP + automation::HEIGHT);
    assert!(scaffolding::FIRST == automation::FIRST + automation::HEIGHT);
    assert!(automation::TOP == incubation::TOP + incubation::HEIGHT);
    assert!(automation::FIRST == incubation::FIRST + incubation::HEIGHT);
    assert!(incubation::TOP == ancient::TOP + ancient::HEIGHT);
    assert!(incubation::FIRST == ancient::FIRST + ancient::HEIGHT);
    assert!(ancient::TOP == shelves::TOP + shelves::HEIGHT);
    assert!(ancient::FIRST == shelves::FIRST + shelves::HEIGHT);
    assert!(shelves::TOP == shulker::TOP + shulker::HEIGHT);
    assert!(shelves::FIRST == shulker::FIRST + shulker::HEIGHT);
    assert!(shulker::TOP == sediment::TOP + sediment::HEIGHT);
    assert!(shulker::FIRST == sediment::FIRST + sediment::HEIGHT);
    assert!(sediment::TOP == sculk::TOP + sculk::HEIGHT);
    assert!(sediment::FIRST == sculk::FIRST + sculk::HEIGHT);
    assert!(sculk::TOP == earthen::TOP + earthen::HEIGHT);
    assert!(sculk::FIRST == earthen::FIRST + earthen::HEIGHT);
    assert!(earthen::TOP == heads::TOP + heads::HEIGHT);
    assert!(earthen::FIRST == heads::FIRST + heads::HEIGHT);
    assert!(heads::TOP == relic::TOP + relic::HEIGHT);
    assert!(heads::FIRST == relic::FIRST + relic::HEIGHT);
    assert!(relic::TOP == effigy::TOP + effigy::HEIGHT);
    assert!(relic::FIRST == effigy::FIRST + effigy::HEIGHT);
    assert!(effigy::TOP == pale::TOP + pale::HEIGHT);
    assert!(effigy::FIRST == pale::FIRST + pale::HEIGHT);
    assert!(pale::TOP == wild_growth::TOP + wild_growth::HEIGHT);
    assert!(pale::FIRST == wild_growth::FIRST + wild_growth::HEIGHT);
    assert!(wild_growth::TOP == forge::TOP + forge::HEIGHT);
    assert!(wild_growth::FIRST == forge::FIRST + forge::HEIGHT);
    assert!(forge::TOP == kilns::TOP + kilns::HEIGHT);
    assert!(forge::FIRST == kilns::FIRST + kilns::HEIGHT);
    assert!(kilns::TOP == crafts::TOP + crafts::HEIGHT);
    assert!(kilns::FIRST == crafts::FIRST + crafts::HEIGHT);
    assert!(crafts::TOP == village::TOP + village::HEIGHT);
    assert!(crafts::FIRST == village::FIRST + village::HEIGHT);
    assert!(village::TOP == sensors::TOP + sensors::HEIGHT);
    assert!(village::FIRST == sensors::FIRST + sensors::HEIGHT);
    assert!(sensors::TOP == ocean::TOP + ocean::HEIGHT);
    assert!(sensors::FIRST == ocean::FIRST + ocean::HEIGHT);
    assert!(ocean::TOP == power::TOP + power::HEIGHT);
    assert!(ocean::FIRST == power::FIRST + power::HEIGHT);
    assert!(power::TOP == pennants::TOP + pennants::HEIGHT);
    assert!(power::FIRST == pennants::FIRST + pennants::HEIGHT);
    assert!(orchard::TOP == staves::TOP + staves::HEIGHT);
};
pub(crate) const END: u32 = earthen::EXTRA_TOP + earthen::EXTRA_HEIGHT;

pub(crate) fn sheets(pack: &RgbaImage) -> [(u32, RgbaImage); 45] {
    [
        (volcanic::TOP, volcanic::sheet(pack)),
        (purpur::TOP, purpur::sheet(pack)),
        (frost::TOP, frost::sheet(pack)),
        (bulb::TOP, bulb::sheet(pack)),
        (straw::TOP, straw::sheet(pack)),
        (fixtures::TOP, fixtures::sheet(pack)),
        (powder::TOP, powder::sheet(pack)),
        (meadow::TOP, meadow::sheet(pack)),
        (candles::TOP, candles::sheet(pack)),
        (amber::TOP, amber::sheet(pack)),
        (currents::TOP, currents::sheet(pack)),
        (geodes::TOP, geodes::sheet(pack)),
        (hearth::TOP, hearth::sheet(pack)),
        (sulfur::TOP, sulfur::sheet(pack)),
        (staves::TOP, staves::sheet(pack)),
        (orchard::TOP, orchard::sheet(pack)),
        (pennants::TOP, pennants::sheet(pack)),
        (power::TOP, power::sheet(pack)),
        (ocean::TOP, ocean::sheet(pack)),
        (sensors::TOP, sensors::sheet(pack)),
        (village::TOP, village::sheet(pack)),
        (crafts::TOP, crafts::sheet(pack)),
        (kilns::TOP, kilns::sheet(pack)),
        (forge::TOP, forge::sheet(pack)),
        (wild_growth::TOP, wild_growth::sheet(pack)),
        (pale::TOP, pale::sheet(pack)),
        (effigy::TOP, effigy::sheet(pack)),
        (relic::TOP, relic::sheet(pack)),
        (heads::TOP, heads::sheet(pack)),
        (earthen::TOP, earthen::sheet(pack)),
        (sculk::TOP, sculk::sheet(pack)),
        (sediment::TOP, sediment::sheet(pack)),
        (shulker::TOP, shulker::sheet(pack)),
        (shelves::TOP, shelves::sheet(pack)),
        (ancient::TOP, ancient::sheet(pack)),
        (incubation::TOP, incubation::sheet(pack)),
        (automation::TOP, automation::sheet(pack)),
        (scaffolding::TOP, scaffolding::sheet(pack)),
        (channel::TOP, channel::sheet(pack)),
        (passage::TOP, passage::sheet(pack)),
        (rime::TOP, rime::sheet(pack)),
        (indicators::TOP, indicators::sheet(pack)),
        (logic::TOP, logic::sheet(pack)),
        (test_blocks::TOP, test_blocks::sheet(pack)),
        (earthen::EXTRA_TOP, earthen::extra_sheet(pack)),
    ]
}

pub(crate) fn index(tile: u32) -> Option<(usize, u32)> {
    volcanic::index(tile)
        .map(|slot| (0, slot))
        .or_else(|| purpur::index(tile).map(|slot| (1, slot)))
        .or_else(|| frost::index(tile).map(|slot| (2, slot)))
        .or_else(|| bulb::index(tile).map(|slot| (3, slot)))
        .or_else(|| straw::index(tile).map(|slot| (4, slot)))
        .or_else(|| fixtures::index(tile).map(|slot| (5, slot)))
        .or_else(|| powder::index(tile).map(|slot| (6, slot)))
        .or_else(|| meadow::index(tile).map(|slot| (7, slot)))
        .or_else(|| candles::index(tile).map(|slot| (8, slot)))
        .or_else(|| amber::index(tile).map(|slot| (9, slot)))
        .or_else(|| currents::index(tile).map(|slot| (10, slot)))
        .or_else(|| geodes::index(tile).map(|slot| (11, slot)))
        .or_else(|| hearth::index(tile).map(|slot| (12, slot)))
        .or_else(|| sulfur::index(tile).map(|slot| (13, slot)))
        .or_else(|| staves::index(tile).map(|slot| (14, slot)))
        .or_else(|| orchard::index(tile).map(|slot| (15, slot)))
        .or_else(|| pennants::index(tile).map(|slot| (16, slot)))
        .or_else(|| power::index(tile).map(|slot| (17, slot)))
        .or_else(|| ocean::index(tile).map(|slot| (18, slot)))
        .or_else(|| sensors::index(tile).map(|slot| (19, slot)))
        .or_else(|| village::index(tile).map(|slot| (20, slot)))
        .or_else(|| crafts::index(tile).map(|slot| (21, slot)))
        .or_else(|| kilns::index(tile).map(|slot| (22, slot)))
        .or_else(|| forge::index(tile).map(|slot| (23, slot)))
        .or_else(|| wild_growth::index(tile).map(|slot| (24, slot)))
        .or_else(|| pale::index(tile).map(|slot| (25, slot)))
        .or_else(|| effigy::index(tile).map(|slot| (26, slot)))
        .or_else(|| relic::index(tile).map(|slot| (27, slot)))
        .or_else(|| heads::index(tile).map(|slot| (28, slot)))
        .or_else(|| earthen::index(tile).map(|slot| (29, slot)))
        .or_else(|| sculk::index(tile).map(|slot| (30, slot)))
        .or_else(|| sediment::index(tile).map(|slot| (31, slot)))
        .or_else(|| shulker::index(tile).map(|slot| (32, slot)))
        .or_else(|| shelves::index(tile).map(|slot| (33, slot)))
        .or_else(|| ancient::index(tile).map(|slot| (34, slot)))
        .or_else(|| incubation::index(tile).map(|slot| (35, slot)))
        .or_else(|| automation::index(tile).map(|slot| (36, slot)))
        .or_else(|| scaffolding::index(tile).map(|slot| (37, slot)))
        .or_else(|| channel::index(tile).map(|slot| (38, slot)))
        .or_else(|| passage::index(tile).map(|slot| (39, slot)))
        .or_else(|| rime::index(tile).map(|slot| (40, slot)))
        .or_else(|| indicators::index(tile).map(|slot| (41, slot)))
        .or_else(|| logic::index(tile).map(|slot| (42, slot)))
        .or_else(|| test_blocks::index(tile).map(|slot| (43, slot)))
        .or_else(|| earthen::extra_index(tile).map(|slot| (44, slot)))
}

pub(crate) fn selector(id: u16, face: u32) -> Option<u32> {
    volcanic::selector(id, face)
        .or_else(|| purpur::selector(id, face))
        .or_else(|| frost::selector(id, face))
        .or_else(|| fixtures::selector(id, face))
        .or_else(|| powder::selector(id, face))
        .or_else(|| candles::selector(id, face, 6))
        .or_else(|| amber::selector(id, face))
        .or_else(|| currents::selector(id, face))
        .or_else(|| geodes::selector(id, face))
        .or_else(|| sulfur::selector(id, face))
        .or_else(|| staves::selector(id, face))
        .or_else(|| shelves::selector(id, face))
        .or_else(|| {
            hearth::icon(id)
                .map(|_| [hearth::BARK, hearth::ALONG_X, hearth::END][face.min(2) as usize])
        })
}

pub(crate) fn source(id: u16, face: u32) -> u32 {
    match id {
        4122..=4147 => volcanic::source(id, face),
        4148..=4152 => purpur::source(id, face),
        4154..=4162 | 4171 | 4172 => frost::source(id, face),
        4174..=4177 | 4179..=4186 => fixtures::source(id, face),
        4178 => powder::source(face),
        4200..=4216 => candles::source(id, face),
        4217..=4228 => amber::source(id, face),
        4229..=4233 => currents::source(id, face),
        4234..=4239 => geodes::source(id, face),
        4246 | 4247 => hearth::source(id, face),
        4248..=4249 => sulfur::source(id, face),
        4354..=4366 => shelves::source(face),
        4250..=4252 => staves::source(id, face),
        4373..=4376 => incubation::source(id, face),
        4377 | 4378 => automation::source(id, face),
        4385..=4388 => rime::SOURCE,
        _ => unreachable!(),
    }
}

pub(crate) fn pigment(id: u16) -> [u8; 3] {
    match id {
        4122..=4147 => volcanic::pigment(id),
        4148..=4152 => purpur::pigment(id),
        4154..=4162 | 4171 | 4172 => frost::pigment(id),
        4174..=4177 | 4179..=4186 => fixtures::pigment(id),
        4178 => powder::PIGMENT,
        4200..=4216 => candles::pigment(id),
        4217..=4228 => amber::pigment(id),
        4229..=4233 => currents::pigment(id),
        4234..=4239 => geodes::pigment(id),
        4246 | 4247 => [134, 86, 53],
        4248..=4249 => sulfur::pigment(id),
        4354..=4366 => shelves::pigment(id),
        4250..=4252 => staves::pigment(id),
        4373..=4376 => incubation::pigment(id),
        4377 | 4378 => automation::pigment(id),
        4385..=4388 => rime::pigment(id),
        _ => unreachable!(),
    }
}
