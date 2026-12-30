//! The board material, mount and water source travel with the terrain.
//! Text belongs to the individual furnishing, never to a block state.
use super::{Block, wood};
use Block::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mount {
    Post,
    Wall,
    Parallel,
    Converging,
    Bracket,
}

impl Mount {
    pub const fn hanging(self) -> bool {
        matches!(self, Self::Parallel | Self::Converging | Self::Bracket)
    }

    pub const fn side(self) -> bool {
        matches!(self, Self::Wall | Self::Bracket)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Board {
    pub kind: u8,
    pub mount: Mount,
    /// Sixteenths from south through west. For a side beam this is its
    /// direction of travel, perpendicular to the writing surface.
    pub rotation: u8,
    pub wet: bool,
}

/// Sixteenths from south facing the player. Some hanging signs snap to quarter turns.
pub fn turn(direction: [f32; 3], step: u8) -> u8 {
    assert!(matches!(step, 1 | 4));
    let [x, _, z] = direction;
    if x == 0. && z == 0. {
        return 0;
    }
    let angle = x.atan2(-z) * (8. / std::f32::consts::PI);
    let steps = (angle / f32::from(step)).round() as i8;
    (steps * step as i8).rem_euclid(16) as u8
}

pub fn side(delta: [i32; 3]) -> Option<u8> {
    match delta {
        [0, 0, 1] => Some(0),
        [-1, 0, 0] => Some(4),
        [0, 0, -1] => Some(8),
        [1, 0, 0] => Some(12),
        _ => None,
    }
}

pub fn ordinary_support(base: Block) -> bool {
    base.is_solid() || base.is_sign() || base.is_open_trapdoor() || base.is_open_door()
}

impl Board {
    pub fn block(self) -> Option<Block> {
        use Mount::*;
        let Self {
            kind,
            mount,
            rotation,
            wet,
        } = self;
        if usize::from(kind) >= wood::ALL.len()
            || rotation >= 16
            || mount.side() && rotation % 4 != 0
        {
            return None;
        }
        let turn = usize::from(rotation);
        let side = ((turn + 8) % 16) / 4;
        let wood = usize::from(kind);
        let pair = match mount {
            Post => 16 * wood + turn,
            Wall | Bracket => 4 * wood + side,
            Parallel | Converging => 32 * wood + 16 * usize::from(mount == Converging) + turn,
        };
        let index = pair * 2 + usize::from(wet);
        let start = match mount {
            Post if index == 0 => return Some(StandingSign),
            Wall if index == 0 => return Some(WallSign),
            Post => WetOakSign as usize - 1,
            Wall => WetOakWallSign as usize - 1,
            Parallel | Converging => OakHangingSign as usize,
            Bracket => OakWallHangingSign as usize,
        };
        Block::ALL.get(start + index).copied()
    }

    /// A wall sign occupies the two pixels beside its support. The
    /// writing plane passes through the center of those two pixels.
    pub fn inset(self) -> f32 {
        if self.mount == Mount::Wall {
            7. / 16.
        } else {
            0.
        }
    }

    /// The support can block the ray. A narrow support can also leave
    /// enough of the back exposed to read, write or color that face.
    pub fn back_from(self, p: [i32; 3], feet: [f32; 3]) -> bool {
        let [nx, _, nz] = self.normal();
        let side = (feet[0] - p[0] as f32 - 0.5) * nx + (feet[2] - p[2] as f32 - 0.5) * nz;
        side < -self.inset()
    }

    pub const fn item(self) -> u16 {
        if self.mount.hanging() { 600 } else { 323 }
    }

    /// Side beams run across the board, a quarter turn from its front.
    pub fn facing_rotation(self) -> u8 {
        (self.rotation + 4 * u8::from(self.mount == Mount::Bracket)) % 16
    }

    /// The front is fixed at placement. Viewing the back never changes it.
    pub fn normal(self) -> [f32; 3] {
        normal(self.facing_rotation())
    }
}

pub(super) fn normal(turn: u8) -> [f32; 3] {
    match turn {
        0 => [0., 0., 1.],
        4 => [-1., 0., 0.],
        8 => [0., 0., -1.],
        12 => [1., 0., 0.],
        _ => {
            let (sin, cos) = (f32::from(turn) * std::f32::consts::TAU / 16.).sin_cos();
            [-sin, 0., cos]
        }
    }
}

pub(super) fn plain(id: u16, kind: u8) -> Option<Block> {
    let mount = match id {
        63 | 323 => Mount::Post,
        68 => Mount::Wall,
        212 | 600 => Mount::Parallel,
        213 => Mount::Bracket,
        _ => return None,
    };
    Board {
        kind,
        mount,
        rotation: if mount.side() { 8 } else { 0 },
        wet: false,
    }
    .block()
}

impl Block {
    pub const fn is_inscription_addition(self) -> bool {
        self.state_id() >= IronChain.state_id() && self.state_id() <= WetBambooWallSignW.state_id()
    }

    pub const fn is_sign(self) -> bool {
        matches!(self.launch_id(), 63 | 68 | 212 | 213)
    }

    pub const fn sign(self) -> Option<Board> {
        let id = self.state_id();
        let (mut mount, slot, stride) = match self.launch_id() {
            63 => (
                Mount::Post,
                if matches!(self, StandingSign) {
                    0
                } else {
                    id + 1 - WetOakSign.state_id()
                },
                16,
            ),
            68 => (
                Mount::Wall,
                if matches!(self, WallSign) {
                    0
                } else {
                    id + 1 - WetOakWallSign.state_id()
                },
                4,
            ),
            212 => (Mount::Parallel, id - OakHangingSign.state_id(), 32),
            213 => (Mount::Bracket, id - OakWallHangingSign.state_id(), 4),
            _ => return None,
        };
        let pair = slot / 2;
        let turn = pair % stride;
        if turn >= 16 {
            mount = Mount::Converging;
        }
        let rotation = if mount.side() {
            (8 + 4 * turn) % 16
        } else {
            turn % 16
        };
        Some(Board {
            kind: (pair / stride) as u8,
            mount,
            rotation: rotation as u8,
            wet: slot % 2 == 1,
        })
    }

    pub const fn is_copper_chain(self) -> bool {
        self.launch_id() == 254
    }

    pub(super) const fn chain_finish(self) -> u8 {
        ((self.state_id() - CopperChain.state_id()) % 8) as u8
    }

    pub const fn chain_axis(self) -> Option<usize> {
        match self {
            IronChain | WetIronChain => Some(1),
            IronChainX | WetIronChainX => Some(0),
            IronChainZ | WetIronChainZ => Some(2),
            _ if self.is_copper_chain() => {
                let bank = (self.state_id() - CopperChain.state_id()) / 8;
                Some([1, 0, 2][bank as usize % 3])
            }
            _ => None,
        }
    }

    pub const fn chain(axis: usize, wet: bool) -> Self {
        [
            [IronChainX, WetIronChainX],
            [IronChain, WetIronChain],
            [IronChainZ, WetIronChainZ],
        ][axis][wet as usize]
    }

    /// Rotate either chain material without changing its finish or water source.
    pub fn with_chain_axis(self, axis: usize) -> Option<Self> {
        if axis > 2 || self.chain_axis().is_none() {
            return None;
        }
        Some(self.chain_pose(axis, self.is_waterlogged()))
    }

    pub(super) fn chain_pose(self, axis: usize, wet: bool) -> Self {
        if self.is_copper_chain() {
            let first = [
                [CopperChainX, WetCopperChainX],
                [CopperChain, WetCopperChain],
                [CopperChainZ, WetCopperChainZ],
            ][axis][usize::from(wet)];
            Self::ALL[first as usize + usize::from(self.chain_finish())]
        } else {
            Self::chain(axis, wet)
        }
    }

    pub(crate) const fn wet_board_or_chain(self) -> bool {
        if self.is_copper_chain() {
            return self.state_id() >= WetCopperChain.state_id();
        }
        if !self.is_inscription_addition() {
            return false;
        }
        match self.sign() {
            Some(sign) => sign.wet,
            None => matches!(self, WetIronChain | WetIronChainX | WetIronChainZ),
        }
    }
}
