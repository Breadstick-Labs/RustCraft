//! Simulation state and deterministic tick order.
use crate::worldgen::Terrain;
#[cfg(target_arch = "wasm32")]
use std::rc::Rc as Shared;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Arc as Shared;

pub(crate) const W: usize = 640;
pub(crate) const H: usize = 256;
pub(crate) const DAY_TICKS: u32 = 3600;
pub(crate) const CELL_COUNT: usize = W * H;

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct World {
    pub(crate) cells: Vec<u8>,
    pub(crate) erosion: Vec<u8>,
    pub(crate) bonds: Vec<u8>,
    pub(crate) heat: Vec<u8>,
    pub(crate) tick: u32,
    pub(crate) rng: u32,
    pub(crate) terrain: Shared<Terrain>,
}

#[cfg(test)]
#[derive(Clone, Copy)]
pub(crate) struct Stroke {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) radius: i32,
    pub(crate) kind: u8,
}

impl World {
    pub(crate) fn random(&mut self) -> u32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        x
    }

    #[cfg(test)]
    pub(crate) fn paint(&mut self, stroke: Stroke) {
        let r = stroke.radius;
        for y in (stroke.y - r).max(0)..=(stroke.y + r).min(H as i32 - 1) {
            for x in (stroke.x - r).max(0)..=(stroke.x + r).min(W as i32 - 1) {
                if (x - stroke.x).pow(2) + (y - stroke.y).pow(2) <= r * r {
                    let index = y as usize * W + x as usize;
                    self.replace_material(index, stroke.kind);
                }
            }
        }
    }

    pub(crate) fn advance(&mut self, touched: &mut [bool]) {
        self.move_parcels(touched);
        self.resolve_structure();
        self.diffuse_heat();
        self.tick += 1;
    }
}
