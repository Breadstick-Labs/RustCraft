//! Older graphical peers can still play on an older landscape. The
//! compatibility view is created after replication, on the recipient's
//! private frame. Never change the saved world, stacks or the other peers.
use super::*;
use rustcraft_survival::{Furnace, Stack, creative, life::Body};
use rustcraft_voxel::{Block, machines::Instrument};

const UPDATE: &str =
    "Update RustCraft to join. This world or your saved inventory requires emerald support.";

fn carrying(a: &Explorer) -> bool {
    let pack = &a.pack;
    pack.items
        .belt
        .iter()
        .chain(&pack.items.bag)
        .chain(&pack.grid.slots)
        .chain([&pack.cursor])
        .chain(&a.gear.armor)
        .flatten()
        .any(|s| s.is_emerald())
}

fn smelting(f: &Furnace) -> bool {
    [f.input, f.output, f.fuel]
        .into_iter()
        .flatten()
        .any(Stack::is_emerald)
}

fn locked_chest(life: &Life, cell: [i32; 3]) -> bool {
    life.chest_view(cell)
        .into_iter()
        .flatten()
        .flatten()
        .any(Stack::is_emerald)
}

fn restricted(block: Block) -> bool {
    matches!(
        block,
        Block::EmeraldOre | Block::DeepslateEmeraldOre | Block::EmeraldBlock
    )
}

impl Realm {
    pub(crate) fn check_legacy(&self, id: &Id) -> Result<()> {
        ensure!(
            !self.settings().generator.has_emeralds()
                && !self.explorers.get(id).is_some_and(carrying),
            UPDATE
        );
        Ok(())
    }

    pub(crate) fn set_legacy(&mut self, id: Id, legacy: bool) {
        self.explorers
            .get_mut(&id)
            .expect("admitted explorer")
            .legacy_items = legacy;
    }
}

/// Check the authoritative station at action time, even if a co-player
/// changed its contents after the older player opened the window.
pub(super) fn action(
    life: &Life,
    a: &Explorer,
    world: &World,
    aim: &Aim,
    mine: bool,
    cmd: Option<Command>,
) -> (bool, Option<Command>) {
    use Command::*;
    let protected = (mine || matches!(cmd, Some(PickBlock)))
        && aim.hit.is_some_and(|(cell, _)| {
            world.loaded_block(cell).is_some_and(|block| {
                restricted(block)
                    || (block == Block::Chest && locked_chest(life, cell))
                    || (block.is_furnace() && life.furnace_at(cell).is_some_and(smelting))
            })
        });
    let cmd = cmd.filter(|&action| match action {
        PickBlock => !protected,
        CreativeSlot(i)
        | CreativeAssign(i, _)
        | CreativePick(i, _)
        | CatalogSlot { index: Some(i), .. } => {
            !creative::stack(usize::from(i)).is_some_and(Stack::is_emerald)
        }
        Click(..) | QuickMove(_) | MoveStack(..) | SwapBelt(..) | TakeOutput(_) | Spread(_) => {
            match a.station {
                Station::Chest(p) => !locked_chest(life, p),
                Station::Furnace(p) => !life.furnace_at(p).is_some_and(smelting),
                _ => true,
            }
        }
        _ => true,
    });
    (mine && !protected, cmd)
}

impl Frame {
    pub(crate) fn legacy_view(&mut self, warned: &mut bool) {
        let mut affected = false;
        for patch in &mut self.patches {
            for (_, state) in &mut patch.cells {
                if Block::from_state_id(*state).is_some_and(restricted) {
                    *state = Block::Stone.state_id();
                    affected = true;
                }
            }
        }
        for note in &mut self.notes {
            if note.instrument == Instrument::Bit {
                note.instrument = Instrument::Harp;
                affected = true;
            }
        }
        // A stack ID is numeric on every version. Preserve it as an
        // unknown item instead of showing the price or name of a proxy.
        if !*warned
            && (affected
                || self
                    .peers
                    .iter()
                    .any(|p| p.held.is_some_and(Stack::is_emerald))
                || self
                    .entities
                    .iter()
                    .any(|e| matches!(e.body, Body::Drop(s) if s.is_emerald()))
                || self
                    .chest
                    .iter()
                    .flatten()
                    .flatten()
                    .any(|s| s.is_emerald())
                || self.furnace.as_ref().is_some_and(smelting))
        {
            self.chat.push("Update RustCraft for emeralds. Blocks appear as stone and Bit notes as harp. Emerald items and containers holding them are read-only.".into());
            *warned = true;
        }
    }
}
