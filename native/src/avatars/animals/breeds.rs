//! Regional plumage and hides. Both drawing grids use the same coat
//! codes. Voices never change the model, and collars sit over the ruff.
use super::*;

impl Animal<'_> {
    pub(super) fn plumage(&self, coat: u8, down: Rgb, wing: Rgb) -> (Rgb, Rgb) {
        match (coat & 15, self.young) {
            (1, false) => ([236, 147, 69], [172, 77, 39]),
            (1, true) => ([255, 183, 89], [211, 118, 54]),
            (2, false) => ([123, 105, 134], [79, 73, 101]),
            (2, true) => ([177, 163, 184], [118, 103, 145]),
            _ => (down, wing),
        }
    }

    pub(super) fn cow_hide(&self, fungal: bool, coat: u8, base: Rgb) -> Rgb {
        match (fungal, coat & 15, self.young) {
            (true, 1, false) => [131, 84, 57],
            (true, 1, true) => [167, 119, 84],
            (false, 1, false) => [161, 65, 46],
            (false, 1, true) => [202, 101, 72],
            (false, 2, false) => [178, 97, 39],
            (false, 2, true) => [217, 139, 65],
            _ => base,
        }
    }
}

/// Guard hair, undercoat, muzzle and ears. Keep the warm highlights
/// of Storybook and lighter sides of Classic on the pale coat.
pub(super) fn wolf_fur(coat: u8, pale: [Rgb; 4]) -> [Rgb; 4] {
    match coat & 15 {
        1 => [
            [110, 110, 133],
            [152, 153, 174],
            [238, 239, 240],
            [61, 54, 79],
        ],
        2 => [[38, 35, 46], [57, 52, 61], [93, 86, 95], [28, 24, 34]],
        3 => [
            [117, 74, 60],
            [170, 124, 102],
            [222, 189, 163],
            [67, 40, 39],
        ],
        4 => [[140, 56, 31], [180, 78, 45], [238, 170, 116], [86, 42, 36]],
        5 => [
            [204, 213, 219],
            [238, 243, 245],
            [253, 252, 247],
            [119, 127, 135],
        ],
        6 => [[137, 81, 51], [178, 124, 76], [245, 199, 165], [55, 39, 42]],
        7 => [
            [189, 148, 74],
            [219, 179, 115],
            [246, 212, 169],
            [71, 48, 45],
        ],
        8 => [[80, 57, 43], [129, 94, 61], [228, 178, 121], [63, 46, 44]],
        _ => pale,
    }
}

pub(super) fn wolf_pattern(coat: u8, base: Coat) -> Coat {
    match coat & 15 {
        6 => Dapple,
        7 => Bars,
        _ => base,
    }
}
