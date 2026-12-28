//! Side contact and incoming water cool the hot cell as part of the
//! accepted edit. Downward lava is different: its wave hardens the water.
use super::*;
use rustcraft_voxel::machines::{DeviceEvent, Machines};
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug)]
enum Effect {
    Cool,
    Extinguish,
}

#[derive(Clone, Debug, Default)]
pub(in crate::environment) struct Reactions(VecDeque<(u64, Cell, Effect)>);

impl Reactions {
    fn push(&mut self, t: u64, p: Cell, effect: Effect) {
        if self.0.len() == DeviceEvent::HISTORY {
            self.0.pop_front();
        }
        self.0.push_back((t, p, effect));
    }
}

pub(super) fn cooled(w: &World, p: Cell, lava: Block) -> Option<Block> {
    let mut faces = SIDES.into_iter().chain([[0, 1, 0]]);
    // A fitting retains its water even on a sealed face. This checks
    // thermal contact, not whether the fitting supplies a flow.
    if faces
        .clone()
        .any(|d| neighbor(w, add(p, d)).water_material().is_water())
    {
        return Some(if lava == Block::Lava {
            Block::Obsidian
        } else {
            Block::Cobblestone
        });
    }
    (neighbor(w, add(p, [0, -1, 0])) == Block::SoulSoil
        && faces.any(|d| neighbor(w, add(p, d)) == Block::BlueIce))
    .then_some(Block::Basalt)
}

impl Environment {
    pub(crate) fn publish_reactions(&mut self, machines: &mut Machines) {
        while let Some((t, p, effect)) = self.reactions.0.pop_front() {
            match effect {
                Effect::Cool => machines.cool_lava(t, p),
                Effect::Extinguish => machines.extinguish(t, p),
            }
        }
    }

    pub(super) fn harden(&mut self, w: &mut World, t: u64, p: Cell, old: Block, product: Block) {
        if self.replace_with_wakes(w, t, p, old, product, true) {
            self.reactions.push(t, p, Effect::Cool);
        }
    }

    fn cool_at(&mut self, w: &mut World, t: u64, p: Cell) {
        if let Some(hot) = w.loaded_block(p)
            && hot.is_lava()
            && let Some(product) = cooled(w, p, hot)
        {
            self.harden(w, t, p, hot, product);
        }
    }

    pub(in crate::environment) fn react(
        &mut self,
        w: &mut World,
        t: u64,
        p: Cell,
        old: Block,
        b: Block,
    ) {
        if b.is_lava() {
            self.cool_at(w, t, p);
        } else if b == Block::SoulSoil {
            self.cool_at(w, t, add(p, [0, 1, 0]));
        } else if b == Block::BlueIce
            || b.water_material().is_water() && !old.water_material().is_water()
        {
            if old.is_fire() && b.is_water() {
                self.reactions.push(t, p, Effect::Extinguish);
            }
            for d in SIDES.into_iter().chain([[0, -1, 0]]) {
                self.cool_at(w, t, add(p, d));
            }
        }
    }
}
