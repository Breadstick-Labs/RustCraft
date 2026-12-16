//! Opaque 16×16 designs for the built-in pack. Natural surfaces wrap
//! across all four edges. Dressed blocks keep their bevels at the border.
mod minerals;
mod rock;

use minerals::*;
use rock::*;

struct Tile {
    colors: &'static [u32],
    rows: [&'static [u8; 16]; 16],
}

impl Tile {
    // A dot exposes the underlying stone. The map never punches a hole
    // through a solid block, even when two layers share the same seams.
    fn layer(&self, x: usize, y: usize) -> Option<u32> {
        match self.rows[y][x] {
            b'.' => None,
            index => Some(self.colors[usize::from(index - b'0')]),
        }
    }

    fn solid(&self, x: usize, y: usize) -> u32 {
        self.layer(x, y).expect("an opaque base in every cell")
    }
}

pub(super) fn pixel(id: u32, face: u32, x: u32, y: u32) -> [u8; 4] {
    let (x, y) = (x as usize, y as usize);
    // Shift the cuts through a boulder. Only the matrix wraps on ore
    // faces, so a crystal near an edge stays intact on an isolated block.
    let (u, v) = match face {
        1 => ((x + 5) % 16, (y + 9) % 16),
        2 => ((x + 11) % 16, (y + 4) % 16),
        _ => (x, y),
    };
    let deposit = |tile: &Tile| {
        let (i, j) = match face {
            1 => (y, x),
            2 => (15 - x, y),
            _ => (x, y),
        };
        tile.layer(i, j).unwrap_or_else(|| STONE.solid(u, v))
    };
    let rgb = match id {
        1 | 97 => STONE.solid(u, v),
        4 | 67 => COBBLE.solid(u, v),
        7 => BEDROCK.solid(u, v),
        12 => SAND.solid(u, v),
        13 => GRAVEL.solid(u, v),
        14 => deposit(&GOLD),
        15 => deposit(&IRON),
        16 => deposit(&COAL),
        19 => SPONGE.solid(u, v),
        21 => deposit(&LAPIS),
        22 => LAPIS_BLOCK.solid(x, y),
        24 if face == 0 => SANDSTONE.solid(x, y),
        24 => PAVING.solid(x, y),
        41 => GOLD_BLOCK.solid(x, y),
        42 => IRON_BLOCK.solid(x, y),
        48 => MOSS.layer(u, v).unwrap_or_else(|| COBBLE.solid(u, v)),
        49 => OBSIDIAN.solid(u, v),
        56 => deposit(&DIAMOND),
        57 => DIAMOND_BLOCK.solid(x, y),
        73 => deposit(&REDSTONE),
        74 => deposit(&LIT_REDSTONE),
        78 | 80 => SNOW.solid(u, v),
        82 => CLAY.solid(u, v),
        87 => NETHERRACK.solid(u, v),
        88 => SOUL_SAND.solid(u, v),
        89 => GLOWSTONE.solid(u, v),
        121 => END.solid(u, v),
        _ => unreachable!("unhandled geological material {id}"),
    };
    let [_, r, g, b] = rgb.to_be_bytes();
    [r, g, b, 255]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disguise_steps_and_layers_share_their_parent_surface() {
        for (block, parent) in [(97, 1), (67, 4), (78, 80)] {
            for face in 0..3 {
                for p in 0..256 {
                    assert_eq!(
                        pixel(block, face, p % 16, p / 16),
                        pixel(parent, face, p % 16, p / 16)
                    );
                }
            }
        }
    }

    #[test]
    fn ore_preserves_the_host_rock_and_ignition_preserves_the_vein() {
        for face in 0..3 {
            for ore in [14, 15, 16, 21, 56, 73, 74] {
                let mut size = 0;
                let mut hot = 0;
                for p in 0..256 {
                    let sample = |id| pixel(id, face, p % 16, p / 16);
                    let color = sample(ore);
                    let host = sample(1);
                    size += u32::from(color != host);
                    if ore == 74 {
                        let cold = sample(73);
                        assert_eq!(color == host, cold == host);
                        if color != cold {
                            assert!(color[0] >= cold[0] && color[1] > cold[1]);
                            hot += 1;
                        }
                    }
                }
                assert!(
                    (48..=90).contains(&size),
                    "ore {ore} has {size} visible pixels"
                );
                if ore == 74 {
                    assert!(hot >= 48, "only {hot} heated pixels");
                }
            }
        }
    }
}
