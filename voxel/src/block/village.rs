use super::Block;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BellMount {
    Floor,
    Ceiling,
    SingleWall,
    DoubleWall,
}

impl Block {
    /// Quarter turns from north. A wall bell faces its primary support.
    pub const fn bell(turn: u8, mount: BellMount, powered: bool) -> Self {
        Self::ALL
            [Self::Bell as usize + (turn & 3) as usize + 4 * mount as usize + 16 * powered as usize]
    }

    pub const fn bell_state(self) -> Option<(u8, BellMount, bool)> {
        use BellMount::*;
        if self.launch_id() != 4288 {
            return None;
        }
        let pose = self as usize - Self::Bell as usize;
        Some((
            (pose & 3) as u8,
            [Floor, Ceiling, SingleWall, DoubleWall][(pose >> 2) & 3],
            pose >= 16,
        ))
    }

    /// Restrict strikes to the exposed sides of the bowl below its yoke.
    pub fn bell_strike(self, face: [i32; 3], height: f32) -> bool {
        use BellMount::*;
        let Some((turn, mount, _)) = self.bell_state() else {
            return false;
        };
        let along_z = match face {
            [0, 0, -1 | 1] => true,
            [-1 | 1, 0, 0] => false,
            _ => return false,
        };
        (0.0..=13. / 16.).contains(&height)
            && match mount {
                Ceiling => true,
                Floor => along_z == (turn & 1 == 0),
                SingleWall | DoubleWall => along_z != (turn & 1 == 0),
            }
    }

    pub const fn composter(level: u8) -> Self {
        Self::ALL[Self::Composter as usize + if level > 8 { 8 } else { level as usize }]
    }

    pub const fn compost_level(self) -> Option<u8> {
        if self.launch_id() != 4289 {
            return None;
        }
        Some((self as usize - Self::Composter as usize) as u8)
    }

    pub const fn lectern(turn: u8, book: bool, powered: bool) -> Self {
        Self::ALL[Self::Lectern as usize
            + (turn & 3) as usize
            + 4 * book as usize
            + 8 * powered as usize]
    }

    pub const fn lectern_state(self) -> Option<(u8, bool, bool)> {
        if self.launch_id() != 4290 {
            return None;
        }
        let pose = self as usize - Self::Lectern as usize;
        Some(((pose & 3) as u8, pose & 4 != 0, pose >= 8))
    }
}
