//! One bit per loom choice at each point on a 16 by 32 bolt. The
//! inventory and terrain shader sample the same masks and dyed fabric.
use rustcraft_survival::Stack;

pub(crate) const MASKS: [u32; 512] = masks();

const fn masks() -> [u32; 512] {
    let mut table = [0; 512];
    let mut i = 0;
    while i < table.len() {
        let x = (i % 16) as i32;
        let y = (i / 16) as i32;
        let dx = (2 * x - 15).abs();
        let dy = (2 * y - 31).abs();
        let bend = 2 * x - y;
        let sinister = 30 - 2 * x - y;
        let tooth = (2 * (x % 8) - 7).abs();
        // A little ordered hatching lets the dye taper into the ground.
        let threshold = [0, 4, 1, 5, 6, 2, 7, 3][(i % 4) + (i / 16 % 2) * 4] * 4 + 2;
        let marks = [
            y >= 23,
            y < 9,
            x < 4,
            x >= 12,
            dx < 4,
            dy < 8,
            bend.abs() <= 4,
            sinister.abs() <= 4,
            x % 4 < 2,
            bend.abs() <= 3 || sinister.abs() <= 3,
            dx < 4 || dy < 6,
            sinister >= 0,
            bend >= 0,
            bend < 0,
            sinister < 0,
            x < 8,
            x >= 8,
            y < 16,
            y >= 16,
            x < 7 && y >= 21,
            x >= 9 && y >= 21,
            x < 7 && y < 11,
            x >= 9 && y < 11,
            y >= 15 + dx,
            y <= 16 - dx,
            y >= 21 + tooth,
            y < 11 - tooth,
            dx * dx + dy * dy <= 100,
            2 * dx + dy <= 25,
            dx >= 13 || dy >= 27,
            y < threshold,
            31 - y < threshold,
        ];
        let mut n = 0;
        while n < marks.len() {
            table[i] |= (marks[n] as u32) << n;
            n += 1;
        }
        i += 1;
    }
    table
}

/// Both the camera and portable meshes have 60 bits for six loom layers.
/// The only longer designs have a fixed prefix. Codes 33 and 34 in the last
/// slot tell voxel.wgsl to expand its per-fess into two or three layers.
/// Never pass the item-name bits into the base dye or a float vertex.
pub(crate) fn packed(stack: Stack) -> u64 {
    let mut layers = stack.banner_layers();
    let mut bits = 0;
    for (slot, (pattern, dye)) in layers.by_ref().take(6).enumerate() {
        bits |= (u64::from(pattern) << 4 | u64::from(dye)) << (10 * slot);
    }
    let pattern = match layers.count() {
        1 => 33,
        2 => 34,
        _ => return bits,
    };
    (bits & ((1 << 54) - 1)) | (pattern << 54)
}

pub(crate) fn colors(stack: Stack) -> [u8; 512] {
    let mut result = [(stack.id - 4257) as u8; 512];
    for (pattern, dye) in stack.banner_layers() {
        let bit = 1 << (pattern - 1);
        for (pixel, mask) in result.iter_mut().zip(&MASKS) {
            if mask & bit != 0 {
                *pixel = dye;
            }
        }
    }
    result
}
