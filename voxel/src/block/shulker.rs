use super::Block;

// The canonical item faces up. Each subsequent bank of five poses
// follows the same dye order as the seventeen canonical items.
const FACES: [[i32; 3]; 6] = [
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, -1],
    [1, 0, 0],
    [0, 0, 1],
    [-1, 0, 0],
];

impl Block {
    pub const fn is_shulker_box(self) -> bool {
        matches!(self.launch_id(), 4337..=4353)
    }

    pub fn shulker_face(self) -> [i32; 3] {
        assert!(self.is_shulker_box());
        let Some(i) = (self as usize).checked_sub(Self::ShulkerBoxDown as usize) else {
            return FACES[0];
        };
        FACES[1 + i % 5]
    }

    pub fn shulker_pose(self, face: [i32; 3]) -> Self {
        assert!(self.is_shulker_box());
        let color = usize::from(self.launch_id() - Self::ShulkerBox.launch_id());
        let pose = FACES.iter().position(|&f| f == face).unwrap_or(0);
        if pose == 0 {
            Self::ALL[Self::ShulkerBox as usize + color]
        } else {
            Self::ALL[Self::ShulkerBoxDown as usize + 5 * color + pose - 1]
        }
    }
}
