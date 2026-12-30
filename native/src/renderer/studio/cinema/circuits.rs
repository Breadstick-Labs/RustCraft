//! Live Studio sets. The blueprints place only unpowered components.
//! All subsequent wiring, strokes and light levels come from Machines.
use super::*;
use Block::*;

impl Scene {
    pub(super) fn wire_device(&mut self, p: IVec3, block: Block) {
        let front = block.device_front().unwrap_or([1, 0, 0]);
        self.life.machines.edit(
            &mut self.world,
            p.to_array(),
            front.map(|c| c as f32),
            [0, -1, 0],
        );
    }

    fn component(&mut self, x: i32, y: i32, z: i32, part: Block) {
        self.set(x, y, z, part);
        self.wire_device(self.origin + IVec3::new(x, y, z), part);
    }

    fn side_relay(&mut self, x: i32, z: i32, direction: i32) {
        self.set(x, 0, z, Repeater);
        self.life.machines.edit(
            &mut self.world,
            (self.origin + IVec3::new(x, 0, z)).to_array(),
            [0., 0., direction as f32],
            [0, -1, 0],
        );
    }

    fn relay(&mut self, x: i32, z: i32, setting: u8) -> Result<()> {
        self.component(x, 0, z, Repeater);
        let p = self.origin + IVec3::new(x, 0, z);
        // A new repeater starts on setting one. Each click adds two ticks.
        for _ in 1..setting {
            ensure!(
                self.life
                    .machines
                    .interact(&mut self.world, p.to_array(), 0),
                "could not set repeater at {x},0,{z}"
            );
        }
        Ok(())
    }

    pub(super) fn build_circuit(
        &mut self,
        set: Set,
        check: &mut dyn FnMut() -> Result<()>,
    ) -> Result<()> {
        // A dry working deck above a stone-lined channel. The brass marks
        // divide the sixteen sections into groups of four.
        for x in -31_i32..=31 {
            check()?;
            for z in -18_i32..=18 {
                let rim = x.abs() == 27 || z.abs() == 14;
                let brass = (x + 24).rem_euclid(12) == 0 && z.abs() == 14;
                let deck = if x.abs() == 31 || z.abs() == 18 {
                    StoneBricks
                } else if x.abs() > 27 || z.abs() > 14 {
                    Water
                } else if brass {
                    GoldBlock
                } else if rim {
                    Log
                } else if x.abs() >= 25 || z.abs() >= 13 {
                    Planks
                } else if set == Set::Loom {
                    BlackConcrete
                } else {
                    Sandstone
                };
                for y in -10..=20 {
                    self.set(
                        x,
                        y,
                        z,
                        match y {
                            ..=-2 => StoneBricks,
                            -1 => deck,
                            _ => Air,
                        },
                    );
                }
                if brass {
                    self.set(x, 0, z, Glowstone);
                }
            }
        }
        if set == Set::Breakwater {
            // A south-facing side repeater can hold the first eastward
            // relay. The entry pair and each later relay take four ticks.
            self.component(-26, 0, 0, Lever);
            self.component(-25, 0, -2, Lever);
            self.side_relay(-25, -1, 1);
            self.relay(-25, 0, 1)?;
            self.component(-24, 0, 0, RedstoneWire);
            for i in 0..16 {
                check()?;
                let x = 3 * i - 22;
                self.relay(x - 1, 0, if i == 0 { 1 } else { 2 })?;
                self.component(x, 0, 0, RedstoneWire);
                self.component(x + 1, 0, 0, RedstoneWire);
                for z in (-9_i32..=9).filter(|&z| z != 0) {
                    // Carry each side rail on stone. The support powers its
                    // neighboring piston even where dust runs parallel to it.
                    self.set(x, 0, z, Stone);
                    self.component(x, 1, z, RedstoneWire);
                    self.component(x + 1, 0, z, StickyPistonUp);
                    let cap = match z.abs() {
                        1 | 9 => GoldBlock,
                        5 => WhiteConcrete,
                        _ if i % 2 == 0 => CyanConcrete,
                        _ => LightBlueConcrete,
                    };
                    self.set(x + 1, 1, z, cap);
                }
            }
        } else {
            // Outward-facing repeaters light two ticks after their tap.
            // Opposite rows face each other without feeding the next lane.
            for bit in 0..8 {
                check()?;
                let z = 3 * bit - 10;
                self.component(-24, 0, z, Lever);
                for i in 0..16 {
                    let x = 3 * i - 22;
                    self.relay(x - 1, z, 4)?;
                    for tap in [x, x + 1] {
                        self.component(tap, 0, z, RedstoneWire);
                        for side in [-1, 1] {
                            self.side_relay(tap, z + side, side);
                        }
                    }
                }
            }
        }
        Ok(())
    }

    pub(super) fn tick_circuit(&mut self, tick: u64) -> Result<()> {
        let machines = &mut self.life.machines;
        machines.tick(&mut self.world, tick);
        // Studio stages have no inventory, loot or live occupants.
        machines.take_effects();
        machines.take_lost_supports();
        for cell in machines.take_changes().collect::<Vec<_>>() {
            let block = self
                .world
                .loaded_block(cell)
                .context("unloaded circuit output")?;
            self.changed(IVec3::from(cell), block);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
