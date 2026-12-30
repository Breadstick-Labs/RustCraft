//! Cast miniatures. Keep the block's stable picking and collision boxes
//! while letting the arms, toes and head finial describe the pose.
use super::details::{piece, rotate};
use rustcraft_voxel::{CopperStatue, shape::Bounds};

pub(super) fn cast(s: CopperStatue) -> &'static [Bounds] {
    &FIGURES[usize::from(s.pose)][usize::from(s.turn)]
}

const FIGURES: [[[Bounds; 15]; 4]; 4] = [poses(0), poses(1), poses(2), poses(3)];

const fn poses(pose: u8) -> [[Bounds; 15]; 4] {
    let mut result = [north(pose); 4];
    let mut i = 1;
    while i < 4 {
        let mut j = 0;
        while j < 15 {
            result[i][j] = rotate(result[0][j], i as u8);
            j += 1;
        }
        i += 1;
    }
    result
}

const fn north(pose: u8) -> [Bounds; 15] {
    // Heel and toe, haunch and shoulders, then upper arm and fist.
    // The seated and running castings lean over the leading foot.
    let [
        left,
        right,
        left_foot,
        right_foot,
        belt,
        chest,
        left_arm,
        left_hand,
        right_arm,
        right_hand,
    ] = match pose {
        1 => [
            piece([5, 1, 4], [7, 3, 7]),
            piece([9, 1, 4], [11, 3, 7]),
            piece([5, 1, 2], [7, 3, 4]),
            piece([9, 1, 2], [11, 3, 4]),
            piece([5, 1, 7], [11, 3, 11]),
            piece([5, 3, 5], [11, 5, 10]),
            piece([3, 2, 6], [5, 5, 8]),
            piece([3, 2, 4], [5, 4, 6]),
            piece([11, 2, 6], [13, 5, 8]),
            piece([11, 2, 4], [13, 4, 6]),
        ],
        2 => [
            piece([5, 2, 5], [7, 4, 8]),
            piece([9, 3, 9], [11, 4, 12]),
            piece([5, 1, 3], [7, 3, 5]),
            piece([9, 2, 12], [11, 4, 14]),
            piece([5, 4, 6], [11, 5, 11]),
            piece([5, 5, 5], [11, 7, 10]),
            piece([3, 5, 7], [5, 7, 11]),
            piece([3, 4, 11], [5, 6, 14]),
            piece([11, 4, 5], [13, 7, 8]),
            piece([11, 5, 2], [13, 7, 5]),
        ],
        3 => [
            piece([4, 2, 7], [7, 4, 9]),
            piece([9, 2, 7], [12, 4, 9]),
            piece([3, 1, 6], [5, 2, 9]),
            piece([11, 1, 6], [13, 2, 9]),
            piece([5, 4, 6], [11, 5, 10]),
            piece([5, 5, 6], [11, 7, 10]),
            piece([2, 5, 7], [5, 7, 9]),
            piece([0, 6, 7], [2, 9, 9]),
            piece([11, 5, 7], [14, 7, 9]),
            piece([14, 6, 7], [16, 9, 9]),
        ],
        _ => [
            piece([5, 2, 7], [7, 4, 9]),
            piece([9, 2, 7], [11, 4, 9]),
            piece([5, 1, 6], [7, 2, 10]),
            piece([9, 1, 6], [11, 2, 10]),
            piece([5, 4, 6], [11, 5, 10]),
            piece([5, 5, 6], [11, 7, 10]),
            piece([3, 4, 7], [5, 7, 9]),
            piece([3, 3, 6], [5, 4, 9]),
            piece([11, 4, 7], [13, 7, 9]),
            piece([11, 3, 6], [13, 4, 9]),
        ],
    };
    let y = if pose == 1 { 5 } else { 7 };
    let front = if pose == 1 || pose == 2 { 4 } else { 5 };
    [
        piece([3, 0, 3], [13, 1, 13]),
        left,
        right,
        left_foot,
        right_foot,
        belt,
        chest,
        right_arm,
        right_hand,
        left_arm,
        left_hand,
        piece([4, y, front], [12, y + 5, front + 6]),
        piece([7, y, front - 2], [9, y + 3, front]),
        piece([7, y + 5, front + 2], [9, y + 7, front + 4]),
        piece([6, y + 7, front + 1], [10, y + 9, front + 5]),
    ]
}

#[test]
fn every_pose_forms_a_single_carving_with_a_raised_finial() {
    for (pose, faces) in FIGURES.iter().enumerate() {
        for parts in faces {
            let mut pixels = std::collections::HashSet::new();
            for p in parts {
                assert!((0..3).all(|i| p.min[i] < p.max[i] && p.max[i] <= 16));
                for x in p.min[0]..p.max[0] {
                    for y in p.min[1]..p.max[1] {
                        for z in p.min[2]..p.max[2] {
                            assert!(pixels.insert([x, y, z]), "{pose} {x},{y},{z}");
                        }
                    }
                }
            }
            assert_eq!(pixels.iter().filter(|p| p[1] == 0).count(), 100);
            let crown = if pose == 1 { 13 } else { 15 };
            assert_eq!(pixels.iter().filter(|p| p[1] == crown).count(), 16);
            assert_eq!(pixels.iter().filter(|p| p[1] == crown - 2).count(), 4);
            let mut todo = vec![[8, 0, 8]];
            while let Some(p) = todo.pop() {
                if pixels.remove(&p) {
                    for axis in 0..3 {
                        for step in [-1, 1] {
                            let mut next = p;
                            next[axis] = next[axis].wrapping_add_signed(step);
                            todo.push(next);
                        }
                    }
                }
            }
            assert!(pixels.is_empty(), "Detached piece on pose {pose}");
        }
    }
}
