use super::Block;

const FACES: [[i32; 3]; 5] = [[0, -1, 0], [0, 0, -1], [0, 0, 1], [-1, 0, 0], [1, 0, 0]];

impl Block {
    /// Orientation points to the clicked container. An underside click has
    /// no upward setting and drains down instead. Removing the target does
    /// not detach or rotate the hopper.
    pub fn hopper(face: [i32; 3], enabled: bool) -> Self {
        let direction = FACES.iter().position(|f| *f == face).unwrap_or(0);
        Self::ALL[Self::Hopper as usize + direction + usize::from(!enabled) * FACES.len()]
    }

    pub fn outlet(self) -> Option<[i32; 3]> {
        (self.launch_id() == 210)
            .then(|| FACES[(self as usize - Self::Hopper as usize) % FACES.len()])
    }

    pub const fn hopper_enabled(self) -> bool {
        self.launch_id() == 210 && (self as usize) < Self::DisabledHopper as usize
    }
}

#[test]
fn hopper_outlets_do_not_change_saved_poses_or_make_extra_item_variants() {
    use crate::{lighting, shape};
    assert_eq!(Block::hopper([0, 1, 0], true), Block::Hopper);
    assert_eq!(Block::Air.outlet(), None);
    assert!(!Block::Stone.hopper_enabled());
    let mut poses = std::collections::BTreeSet::new();
    for face in FACES {
        for enabled in [true, false] {
            let b = Block::hopper(face, enabled);
            assert_eq!(b.launch_id(), 210);
            assert!(poses.insert(b.state_id()));
            assert_eq!(b.outlet(), Some(face));
            assert_eq!(b.hopper_enabled(), enabled);
            assert_eq!(b.variant(), 0);
            assert_eq!(b.mining_state(), Block::hopper(face, true));
            assert_eq!(lighting::opacity(b), 0);
            assert!(b.is_solid() && !b.can_waterlog());
            for collide in [false, true] {
                let bounds = shape::at(b, [Block::Air; 4], collide);
                assert_eq!(bounds.parts().len(), 7);
                let spout = bounds.parts().last().unwrap();
                let d = face.iter().position(|n| *n != 0).unwrap();
                if face[d] < 0 {
                    assert_eq!(spout.min[d], 0);
                } else {
                    assert_eq!(spout.max[d], 16);
                }
                assert!(!bounds.full());
            }
            for id in [27, 28, 55, 66] {
                assert!(shape::supports_trail(b, Block::from_launch_id(id).unwrap()));
            }
            assert!(!shape::conducts_redstone(b));
        }
    }
    assert_eq!(poses.len(), 10);
    assert_eq!(Block::from_item(210, 0), Some(Block::Hopper));
    assert_eq!(Block::from_item(210, 1), None);
}
