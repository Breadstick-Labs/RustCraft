use super::Block;

type Face = [i32; 3];
const UP: Face = [0, 1, 0];
const DOWN: Face = [0, -1, 0];
const SIDES: [Face; 4] = [[0, 0, -1], [1, 0, 0], [0, 0, 1], [-1, 0, 0]];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Automation {
    pub front: Face,
    pub top: Face,
    pub triggered: bool,
    pub crafting: bool,
}

impl Block {
    pub fn automation(self) -> Option<Automation> {
        let (offset, count) = match self.launch_id() {
            4377 => (self as usize - Self::Dropper as usize, 6),
            4378 => (self as usize - Self::Crafter as usize, 12),
            _ => return None,
        };
        let pose = offset % count;
        let (front, top) = if pose < 4 {
            (SIDES[pose], UP)
        } else if count == 6 {
            ([UP, DOWN][pose - 4], SIDES[0])
        } else {
            (if pose < 8 { UP } else { DOWN }, SIDES[pose % 4])
        };
        Some(Automation {
            front,
            top,
            triggered: (offset / count) & 1 != 0,
            crafting: offset >= count * 2,
        })
    }

    pub fn automation_pose(self, front: Face, top: Face, triggered: bool, crafting: bool) -> Self {
        let face = |v| SIDES.iter().position(|&d| d == v).unwrap_or(0);
        let side = face(front);
        match self.launch_id() {
            4377 => {
                let pose = match front {
                    UP => 4,
                    DOWN => 5,
                    _ => side,
                };
                Self::ALL[Self::Dropper as usize + pose + 6 * usize::from(triggered)]
            }
            4378 => {
                let pose = match front {
                    UP => 4 + face(top),
                    DOWN => 8 + face(top),
                    _ => side,
                };
                Self::ALL[Self::Crafter as usize
                    + pose
                    + 12 * usize::from(triggered)
                    + 24 * usize::from(crafting)]
            }
            _ => self,
        }
    }
}
