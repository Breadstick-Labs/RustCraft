//! Heat diffusion, ambient temperature, freezing, and melting.
use crate::geology::{EMPTY, ICE, LAVA, STEAM, WATER};
use crate::world::{CELL_COUNT, DAY_TICKS, H, W, World};

pub(crate) const HOT: u8 = 240;
const MELT: u8 = 65;
const FREEZE: u8 = 12;
pub(crate) const DAWN_HEAT: u8 = 28;

// Surface air warms after sunrise and reaches its minimum just before dawn.
// All temperatures use the sandbox heat scale, including nearby lava.
fn air_heat(tick: u32) -> i32 {
    const CURVE: [(u32, i32); 9] = [
        (0, DAWN_HEAT as i32),
        (450, 48),
        (900, 83),
        (1200, 110),
        (1800, 40),
        (2550, 20),
        (3200, 3),
        (3420, 5),
        (DAY_TICKS, DAWN_HEAT as i32),
    ];
    let now = tick % DAY_TICKS;
    let end = CURVE.partition_point(|&(time, _)| time <= now);
    let (a, start) = CURVE[end - 1];
    let (b, finish) = CURVE[end];
    start + (finish - start) * (now - a) as i32 / (b - a) as i32
}

impl World {
    pub(crate) fn diffuse_heat(&mut self) {
        let old = &self.heat;
        let mut next = vec![0; CELL_COUNT];
        let air = air_heat(self.tick);
        let mut sky_open = [true; W];
        let mut freezing = Vec::new();
        let mut melting = Vec::new();
        for y in 0..H {
            for (x, open) in sky_open.iter_mut().enumerate() {
                let i = y * W + x;
                let kind = self.cells[i];
                let exposed = *open && !matches!(kind, EMPTY | STEAM);
                if exposed {
                    *open = false;
                }
                if kind == LAVA {
                    next[i] = HOT;
                    continue;
                }
                let center = old[i] as u16;
                let left = old[if x > 0 { i - 1 } else { i }] as u16;
                let right = old[if x + 1 < W { i + 1 } else { i }] as u16;
                let up = old[if y > 0 { i - W } else { i }] as u16;
                let down = old[if y + 1 < H { i + W } else { i }] as u16;
                next[i] = ((center * 4 + left + right + up + down + 2) / 8) as u8;
                if exposed {
                    // Higher elevations stay cooler than the basin floor.
                    let target = (air - (72 - y as i32).max(0) / 2).max(0);
                    let temperature = i32::from(next[i]);
                    next[i] = (temperature + (target - temperature) / 5) as u8;
                }
                if kind == WATER
                    && air <= 10
                    && next[i] <= FREEZE
                    && (self.tick % DAY_TICKS + x as u32 * 59).is_multiple_of(193)
                    && (y == 0 || matches!(self.cells[i - W], EMPTY | STEAM))
                    && y + 1 < H
                    && self.cells[i + W] == WATER
                    && ((x > 0 && matches!(self.cells[i - 1], WATER | ICE))
                        || (x + 1 < W && matches!(self.cells[i + 1], WATER | ICE)))
                {
                    freezing.push(i);
                }
                if kind == ICE && next[i] >= MELT {
                    melting.push(i);
                }
            }
        }
        self.heat = next;
        for i in freezing {
            self.replace_material(i, ICE);
            self.heat[i] = FREEZE + 8; // Heat released by solidification.
        }
        for i in melting {
            self.replace_material(i, WATER);
            self.heat[i] -= MELT;
        }
    }
}
