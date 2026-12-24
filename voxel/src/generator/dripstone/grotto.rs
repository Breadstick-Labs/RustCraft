//! Decorate exposed cave floors and ceilings after landmark reservations.
//! Never excavate ore, change the water table or fill an entrance.
use crate::climate::{Habitat, field, hash, watershed};
use crate::{Block, Block::*, Column, WIDTH};

pub(super) fn place(seed: u64, col: &mut Column, [x0, z0]: [i64; 2], reserve: i64) {
    for z in 0..WIDTH {
        for x in 0..WIDTH {
            let (wx, wz) = (x0 + x as i64, z0 + z as i64);
            if wx.abs().max(wz.abs()) <= reserve {
                continue;
            }
            let region = watershed(seed, wx, wz);
            let mut layers = region.cave_layers();
            for range in &mut layers {
                range.start = range.start.max(-53);
            }
            if layers.iter().all(|band| band.is_empty()) {
                continue;
            }
            let patch = field(seed ^ 0xe4cf, wx, wz, 9);
            let mut key = |y| region.at(y);
            for y in layers.into_iter().flatten() {
                let cell = col.get_signed(x, y, z);
                if cell == Water && patch > -280 {
                    // Leave the water clear above the clay for axolotls.
                    if matches!(col.get_signed(x, y - 1, z), Deepslate | Stone | MossBlock)
                        && matches!(col.get_signed(x, y + 1, z), Water | Air)
                        && key(y) == Habitat::LushCaves
                        && key(y - 1) == Habitat::LushCaves
                    {
                        col.set_signed(x, y - 1, z, Clay);
                    }
                    continue;
                }
                if cell != Air {
                    continue;
                }
                let above = col.get_signed(x, y + 1, z);
                let below = col.get_signed(x, y - 1, z);
                let draw = hash(seed ^ 0x53fe, wx, y.into(), wz);
                if above == MossBlock
                    && patch > -190
                    && draw.is_multiple_of(4)
                    && key(y) == Habitat::LushCaves
                {
                    hanging(col, [x, z], y, draw, &mut key);
                } else if below == Sculk
                    && draw.is_multiple_of(36)
                    && col.get_signed(x, y + 1, z) == Air
                    && key(y) == Habitat::DeepDark
                {
                    let growth = match (draw >> 12) % 12 {
                        0 => SculkShrieker,
                        1..=3 => SculkCatalyst,
                        _ => SculkSensor,
                    };
                    col.set_signed(x, y, z, growth);
                } else if matches!(below, Stone | Deepslate)
                    && patch > 280
                    && draw.is_multiple_of(8)
                    && key(y) == Habitat::DeepDark
                {
                    col.set_signed(x, y, z, SculkVein);
                } else if patch >= 120 && draw.is_multiple_of(3) {
                    let floor = matches!(below, PackedIce | BlueIce | Sulfur | Cinnabar);
                    let ceiling = matches!(above, PackedIce | BlueIce | Sulfur | Cinnabar);
                    if floor || ceiling {
                        let (step, stone) = if ceiling { (-1, above) } else { (1, below) };
                        let h = if matches!(stone, PackedIce | BlueIce) {
                            Habitat::IceCaves
                        } else {
                            Habitat::SulfurCaves
                        };
                        if key(y) == h {
                            mineral(col, [x, z], y, step, draw, h, &mut key);
                        }
                    }
                }
            }
        }
    }
}

fn mineral(
    col: &mut Column,
    [x, z]: [usize; 2],
    y: i32,
    step: i32,
    bits: u64,
    habitat: Habitat,
    key: &mut impl FnMut(i32) -> Habitat,
) {
    // An opposing tip sees the first one. Leave room for a player even if
    // the roof and floor both win a draw in this column.
    let gap = (0..9)
        .take_while(|i| col.get_signed(x, y + step * i, z) == Air)
        .count();
    let room = gap.saturating_sub(2);
    if room == 0 {
        return;
    }
    let ice = habitat == Habitat::IceCaves;
    if ice && step > 0 && bits & 2 == 0 {
        col.set_signed(x, y, z, if bits & 4 == 0 { IceCrystal } else { SnowLayer });
        return;
    }
    let material = if ice { Icicle } else { SulfurSpike };
    let limit = if ice && step < 0 { 7 } else { 4 };
    let len = (0..room.min(1 + ((bits >> 23) % limit) as usize))
        .take_while(|&i| key(y + step * i as i32) == habitat)
        .count();
    super::spike(col, [x, z], y - step, step, len as i32, material);
}

fn hanging(
    col: &mut Column,
    [x, z]: [usize; 2],
    y: i32,
    bits: u64,
    key: &mut impl FnMut(i32) -> Habitat,
) {
    let gap = (0..7)
        .take_while(|i| col.get_signed(x, y - i, z) == Air)
        .count();
    let len = (0..gap.saturating_sub(2).min(1 + ((bits >> 12) % 5) as usize))
        .take_while(|&i| key(y - i as i32) == Habitat::LushCaves)
        .count();
    if len == 0 {
        return;
    }
    if (bits >> 9).is_multiple_of(9) {
        col.set_signed(x, y, z, SporeBlossom);
        return;
    }
    for i in 0..len {
        let age = (i + 1 == len).then_some(((bits >> 31) % 26) as u8);
        let fruit = (bits >> (3 * i + 16)) & 3 == 0;
        col.set_signed(x, y - i as i32, z, Block::cave_vine(age, fruit));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_opposing_growths_leave_headroom_and_stop_at_the_overlay() {
        for (habitat, base, spike) in [
            (Habitat::IceCaves, PackedIce, Icicle),
            (Habitat::SulfurCaves, Cinnabar, SulfurSpike),
        ] {
            let mut c = Column::empty_for(crate::Generator::Watersheds);
            for y in [-21, -13] {
                c.set_signed(15, y, 0, base);
            }
            let mut key = |y| if y == -18 { Habitat::DeepDark } else { habitat };
            let draw = (3 << 23) | 2;
            mineral(&mut c, [15, 0], -20, 1, draw, habitat, &mut key);
            mineral(&mut c, [15, 0], -14, -1, draw, habitat, &mut key);
            for (y, shape) in [(-20, 2), (-19, 0), (-16, 0), (-15, 2), (-14, 4)] {
                assert_eq!(
                    c.get_signed(15, y, 0),
                    spike.spike_pose(y > -18, shape, false)
                );
            }
            for y in [-18, -17] {
                assert_eq!(c.get_signed(15, y, 0), Air);
            }
            c.set_signed(15, -17, 0, Water);
            mineral(&mut c, [15, 0], -18, 1, draw, habitat, &mut key);
            assert_eq!(c.get_signed(15, -18, 0), Air);
            assert_eq!(c.get_signed(15, -17, 0), Water);
        }
    }
}
