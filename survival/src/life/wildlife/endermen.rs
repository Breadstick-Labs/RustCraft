//! Custody follows the creature itself, so travelling, saving and visibility
//! share one state. Zero means empty. These save and scene codes are append-only.
use super::*;
use rustcraft_voxel::machines::PressureBody;

const HAND: &[Block] = {
    use Block::*;
    &[
        Allium,
        AzureBluet,
        BlueOrchid,
        BrownMushroom,
        Cactus,
        CactusFlower,
        CarvedPumpkin,
        Clay,
        ClosedEyeblossom,
        CoarseDirt,
        Cornflower,
        CrimsonFungus,
        CrimsonNylium,
        CrimsonRoots,
        Flower,
        Dirt,
        GoldenDandelion,
        Grass,
        Gravel,
        LilyOfTheValley,
        Melon,
        MossBlock,
        Mud,
        MuddyMangroveRoots,
        Mycelium,
        OpenEyeblossom,
        OrangeTulip,
        OxeyeDaisy,
        PaleMossBlock,
        PinkTulip,
        Podzol,
        Poppy,
        Pumpkin,
        RedMushroom,
        RedSand,
        RedTulip,
        RootedDirt,
        Sand,
        Tnt,
        Torchflower,
        WarpedFungus,
        WarpedNylium,
        WarpedRoots,
        WhiteTulip,
        WitherRose,
        Rose,
    ]
};

impl Creature {
    pub fn held_block(self, code: u8) -> Option<Block> {
        if self != Creature::Enderman {
            return None;
        }
        HAND.get(usize::from(code.checked_sub(1)?)).copied()
    }
}

impl crate::life::Actor {
    pub fn enderman_block(&self) -> Option<Block> {
        match self.body {
            Body::Creature(Creature::Enderman) => {
                Creature::Enderman.held_block(self.form.block_slot())
            }
            _ => None,
        }
    }

    pub fn valid_enderman_hand(&self) -> bool {
        match self.body {
            Body::Creature(Creature::Enderman) => usize::from(self.form.block_slot()) <= HAND.len(),
            // A legacy juvenile may grow up, but cannot take a block.
            Body::Young(Creature::Enderman) => self.form.block_slot() == 0,
            _ => true,
        }
    }

    // Draw from the starting position. Recheck the live site and all bodies
    // after movement so two claimants can never take or deposit the same block.
    pub(super) fn enderman_site(&self, seed: u64, now: u64) -> Option<Cell> {
        let draw = mix(seed ^ self.id.rotate_left(17) ^ now.rotate_left(31) ^ 0xeb10);
        let (interval, radius, height) = if self.form.block_slot() == 0 {
            (20, 2., 3.)
        } else {
            (2000, 1., 2.)
        };
        if !draw.is_multiple_of(interval) {
            return None;
        }
        let r = draw / interval;
        let unit = |shift: u32| ((r >> shift) & 65535) as f32 / 65536.;
        let [x, y, z] = self.at;
        Some(cell([
            x + radius * (2. * unit(0) - 1.),
            y + height * unit(16),
            z + radius * (2. * unit(32) - 1.),
        ]))
    }
}

fn pickup_code(block: Block) -> Option<u8> {
    // Carry the base state of directional blocks.
    let base = match block {
        Block::MuddyMangroveRootsX | Block::MuddyMangroveRootsZ => Block::MuddyMangroveRoots,
        Block::CarvedPumpkinEast | Block::CarvedPumpkinSouth | Block::CarvedPumpkinWest => {
            Block::CarvedPumpkin
        }
        _ => block,
    };
    HAND.iter().position(|&b| b == base).map(|i| (i + 1) as u8)
}

impl Life {
    pub(super) fn move_block(
        &mut self,
        w: &mut World,
        id: u64,
        start: Point,
        p: Cell,
        players: &[Observer],
    ) {
        let Some(i) = self.entities.iter().position(|e| {
            e.id == id && e.health > 0 && matches!(e.body, Body::Creature(Creature::Enderman))
        }) else {
            return;
        };
        let [x, y, z] = p;
        // Edits notify neighbouring cells, and plants can check the same
        // neighbours for support. Defer a draw across an unstreamed seam.
        if !w.contains_y(y)
            || [-1, 1].into_iter().any(|d| {
                w.loaded_block([x + d, y, z]).is_none() || w.loaded_block([x, y, z + d]).is_none()
            })
        {
            return;
        }
        let Some(old) = w.loaded_block(p) else { return };
        let (block, code) = if let Some(b) = self.entities[i].enderman_block() {
            let Some(base) = w.loaded_block([x, y - 1, z]) else {
                return;
            };
            if old != Block::Air
                || base == Block::Bedrock
                || !base.is_solid()
                || !rustcraft_voxel::shape::at(base, [Block::Air; 4], true).full()
                || !crate::environment::plant_supported(w, p, b)
                || players
                    .iter()
                    .any(|a| PressureBody::Player.intersects(a.feet, p, Block::Stone))
                || self
                    .entities
                    .iter()
                    .any(|e| e.pressure_body().intersects(e.at, p, Block::Stone))
                || self.fleet.views().any(|v| {
                    let body = if v.kind.boat() {
                        PressureBody::Boat
                    } else {
                        PressureBody::Cart
                    };
                    body.intersects(v.at, p, Block::Stone)
                })
            {
                return;
            }
            (b, 0)
        } else {
            let Some(code) = pickup_code(old) else { return };
            let [sx, _, sz] = cell(start);
            if !terrain::sees_loaded_device(w, center([sx, y, sz]), center(p)) {
                return;
            }
            (Block::Air, code)
        };
        if self.change(w, p, block) {
            self.entities[i].form = if code == 0 {
                Form::Natural
            } else {
                Form::CarriedBlock { slot: code }
            };
        }
    }
}
