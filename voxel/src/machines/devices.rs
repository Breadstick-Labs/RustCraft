use super::*;

impl Machines {
    pub(super) fn transition(&mut self, w: &mut World, p: Cell, id: u16, on: bool, time: u64) {
        let toggle = |high, low| if on { high } else { low };
        let b = match id {
            55 => toggle(Block::LitWire, Block::RedstoneWire),
            69 => toggle(Block::OnLever, Block::Lever),
            70 => toggle(Block::DownStonePlate, Block::StonePlate),
            72 => toggle(Block::DownWoodPlate, Block::WoodPlate),
            77 => toggle(Block::DownButton, Block::StoneButton),
            28 => toggle(Block::ActiveDetectorRail, Block::DetectorRail),
            27 => toggle(Block::ActiveRail, Block::PoweredRail),
            76 => toggle(Block::RedstoneTorch, Block::UnlitRedstoneTorch),
            93 => toggle(Block::PoweredRepeater, Block::Repeater),
            71 => {
                self.door(w, p, id, on);
                return;
            }
            29 | 33 => {
                self.piston(w, p, on);
                return;
            }
            25 if on => {
                self.effects.push(Effect::Note {
                    at: p,
                    pitch: self.nodes[&p].setting,
                });
                return;
            }
            46 if on => {
                self.prime(w, p, time);
                return;
            }
            23 if on => {
                let n = self.nodes.get_mut(&p).unwrap();
                if let Some(slot) = n.magazine.first_mut() {
                    self.effects.push(Effect::Dispense {
                        at: offset(p, n.facing, 1),
                        item: slot.0,
                        meta: slot.1,
                        direction: n.facing,
                    });
                    slot.2 -= 1;
                    if slot.2 == 0 {
                        n.magazine.remove(0);
                    }
                }
                return;
            }
            _ => return,
        };
        self.write(w, p, b);
    }

    pub(super) fn door(&mut self, w: &mut World, p: Cell, id: u16, open: bool) {
        let b = match (id, open) {
            (64, true) => Block::OpenWoodDoor,
            (64, false) => Block::WoodDoor,
            (71, true) => Block::OpenIronDoor,
            (71, false) => Block::IronDoor,
            (96, true) => Block::OpenTrapdoor,
            _ => Block::Trapdoor,
        };
        self.write(w, p, b);
        let top = offset(p, [0, 1, 0], 1);
        if read(w, top).is_upper_door() {
            let state = match (id, open) {
                (64, true) => Block::UpperOpenWoodDoor,
                (64, false) => Block::UpperWoodDoor,
                (71, true) => Block::UpperOpenIronDoor,
                (71, false) => Block::UpperIronDoor,
                _ => return,
            };
            self.write(w, top, state);
        }
    }

    fn movable(b: Block) -> bool {
        !matches!(
            b,
            Block::Obsidian
                | Block::Bedrock
                | Block::Chest
                | Block::Furnace
                | Block::LitFurnace
                | Block::Dispenser
                | Block::Spawner
                | Block::NoteBlock
                | Block::Jukebox
                | Block::BrewingStand
                | Block::EnchantingTable
                | Block::EndPortalFrame
                | Block::EndPortal
                | Block::WoodDoor
                | Block::IronDoor
                | Block::OpenWoodDoor
                | Block::OpenIronDoor
                | Block::UpperWoodDoor
                | Block::UpperIronDoor
                | Block::UpperOpenWoodDoor
                | Block::UpperOpenIronDoor
                | Block::PistonHead
                | Block::MovingPiston
        )
    }

    fn shift(&mut self, w: &mut World, from: Cell, to: Cell) {
        let b = read(w, from);
        self.write(w, to, b);
        self.write(w, from, Block::Air);
        self.nodes.remove(&to);
        if let Some(node) = self.nodes.remove(&from) {
            if let Some((t, _)) = node.pending {
                self.due.entry(t).or_default().insert(to);
            }
            self.nodes.insert(to, node);
        }
        self.wake(from);
        self.wake(to);
    }

    fn piston(&mut self, w: &mut World, p: Cell, on: bool) {
        let d = self.nodes[&p].facing;
        let head = offset(p, d, 1);
        if on {
            let mut n = 0;
            loop {
                let q = offset(head, d, n);
                if !(0..HEIGHT as i32).contains(&q[1]) {
                    return;
                }
                let block = read(w, q);
                if block == Block::Air || block.is_fluid() {
                    break;
                }
                if n == 12
                    || !Self::movable(block)
                    || self
                        .nodes
                        .get(&q)
                        .is_some_and(|v| matches!(v.id, 29 | 33) && v.signal != 0)
                {
                    return;
                }
                n += 1;
            }
            for i in (0..n).rev() {
                let from = offset(head, d, i);
                self.shift(w, from, offset(from, d, 1));
            }
            self.write(w, head, Block::PistonHead);
        } else if read(w, head) == Block::PistonHead {
            self.write(w, head, Block::Air);
            if self.nodes[&p].id == 29 {
                let from = offset(head, d, 1);
                if Self::movable(read(w, from)) {
                    self.shift(w, from, head);
                }
            }
        }
        self.wake(head);
    }
    pub fn prime(&mut self, w: &mut World, p: Cell, time: u64) -> bool {
        if read(w, p) != Block::Tnt {
            return false;
        }
        self.nodes.remove(&p);
        self.write(w, p, Block::Air);
        self.fuses.entry(time + 80).or_default().push(p);
        self.wake(p);
        true
    }
    pub(super) fn explode(&mut self, w: &mut World, p: Cell, time: u64) {
        for x in -3..=3 {
            for y in -3..=3 {
                for z in -3..=3 {
                    if x * x + y * y + z * z > 10 {
                        continue;
                    }
                    let q = offset(p, [x, y, z], 1);
                    let b = read(w, q);
                    if b == Block::Tnt {
                        self.write(w, q, Block::Air);
                        self.nodes.remove(&q);
                        self.wake(q);
                        let delay = 10 + ((x * x + y * y + z * z) as u64 % 20);
                        self.fuses.entry(time + delay).or_default().push(q);
                        continue;
                    }
                    if !matches!(
                        b,
                        Block::Air
                            | Block::Obsidian
                            | Block::Bedrock
                            | Block::EndPortalFrame
                            | Block::EndPortal
                    ) && !b.is_fluid()
                    {
                        self.write(w, q, Block::Air);
                        self.nodes.remove(&q);
                        self.wake(q);
                    }
                }
            }
        }
        self.effects.push(Effect::Blast { at: p });
    }
}
