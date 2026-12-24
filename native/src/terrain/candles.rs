//! Wax, thread and flame share one model across terrain and held meshes.
//! The outline for picking remains the single cluster in voxel::shape.
use super::{face_tile, pack_tile};
use crate::textures::candles as art;
use rustcraft_voxel::{Block, shape::Bounds};

// Put the optional flames last. Lighting or extinguishing a cluster
// leaves both the wax and the thread in exactly the same places.
const fn model<const N: usize>(block: Block) -> [Bounds; N] {
    let mut parts = [Bounds {
        min: [1, 0, 1],
        max: [15, 8, 15],
    }; N];
    let cake = block.cake_candle().is_some() as usize;
    let wicks = block.candle_wicks();
    let count = wicks.len();
    assert!(count * 3 + cake == N);
    let mut i = 0;
    while i < count {
        let (x, y, z) = wicks[i];
        parts[cake + i] = Bounds {
            min: [x - 1, 8 * cake as u8, z - 1],
            max: [x + 1, y, z + 1],
        };
        parts[cake + count + i] = Bounds {
            min: [x - 1, y, z - 1],
            max: [x, y + 1, z],
        };
        parts[cake + count * 2 + i] = Bounds {
            min: [x - 1, y + 1, z - 1],
            max: [x, y + 3, z],
        };
        i += 1;
    }
    parts
}

pub(super) fn parts(block: Block) -> &'static [Bounds] {
    const ONE: [Bounds; 3] = model(Block::Candle);
    const TWO: [Bounds; 6] = model(Block::TwoCandle);
    const THREE: [Bounds; 9] = model(Block::ThreeCandle);
    const FOUR: [Bounds; 12] = model(Block::FourCandle);
    const CAKE: [Bounds; 4] = model(Block::CandleCake);
    if let Some((_, lit)) = block.cake_candle() {
        return &CAKE[..3 + usize::from(lit)];
    }
    let (count, lit) = block.candle().unwrap();
    let all: &[Bounds] = match count {
        1 => &ONE,
        2 => &TWO,
        3 => &THREE,
        _ => &FOUR,
    };
    &all[..usize::from(count) * (2 + usize::from(lit))]
}

pub(crate) fn part_tile(material: Block, part: &Bounds, face: u32) -> u32 {
    if material.is_campfire() {
        return super::hearth::tile(material, part, face);
    }
    if material.candle().is_none() {
        return face_tile(material, face);
    }
    pack_tile(match part.max[1] - part.min[1] {
        1 => art::WICK,
        2 => art::FLAME,
        height => art::selector(material.launch_id(), face, height).expect("wax height"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::{part_material, tile_index};

    #[test]
    fn candle_models_keep_the_exact_wax_palette_and_light_each_wick_once() {
        let mut seen = 0;
        for &block in Block::ALL {
            let (id, lit, cake) = if let Some((id, lit)) = block.cake_candle() {
                (id, lit, 1)
            } else if let Some((_, lit)) = block.candle() {
                (block.launch_id(), lit, 0)
            } else {
                continue;
            };
            let ps = parts(block);
            let wicks = block.candle_wicks();
            let n = wicks.len();
            assert_eq!(ps.len(), cake + n * if lit { 3 } else { 2 });
            if cake == 1 {
                assert_eq!(ps[0].max, [15, 8, 15]);
                assert_eq!(part_material(block, &ps[0]).launch_id(), 92);
            }
            let tile =
                |part: &Bounds, face| tile_index(part_tile(part_material(block, part), part, face));
            for (i, &(x, y, z)) in wicks.iter().enumerate() {
                let part = &ps[cake + i];
                assert_eq!(part.max, [x + 1, y, z + 1]);
                for face in 0..3 {
                    assert_eq!(
                        tile(part, face),
                        art::selector(id, face, y - 8 * cake as u8).unwrap()
                    );
                    assert_eq!(tile(&ps[cake + n + i], face), art::WICK);
                    if lit {
                        assert_eq!(tile(&ps[cake + 2 * n + i], face), art::FLAME);
                    }
                }
            }
            seen += 1;
        }
        assert_eq!(seen, 17 * (12 + 2));
    }
}
