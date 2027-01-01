//! Regional coats share the same ears, snout and bridle clearance.
//! Keep the regional details attached when the animal turns its head.
use super::*;

impl Animal<'_> {
    fn flank(&self, coat: u8, temperate: Coat) -> Coat {
        match coat {
            1 if self.young => RussetPiglet,
            1 => Russet,
            2 => Shearling,
            _ => temperate,
        }
    }

    fn skin(&self, coat: u8, temperate: Rgb) -> Rgb {
        match (coat, self.young) {
            (1, false) => [176, 92, 55],
            (1, true) => [216, 133, 82],
            (2, false) => [218, 191, 149],
            (2, true) => [242, 219, 182],
            _ => temperate,
        }
    }

    fn ears(&mut self, coat: u8, z: i16, skin: Rgb) {
        let first = self.vertices.len();
        match coat {
            1 => {
                // Russet cheeks and broad dark-tipped ears.
                self.pair([5, 30, z + 3], [10, 34, z + 7], skin);
                self.pair([9, 29, z + 3], [11, 33, z + 6], [95, 51, 46]);
                self.pair([6, 31, z + 2], [9, 33, z + 3], [232, 147, 111]);
                if !self.young {
                    self.pair([5, 19, z - 1], [7, 22, z], [255, 223, 165]);
                }
            }
            2 => {
                // A wool cap with an uneven fringe and round ear folds.
                self.part([-8, 31, z - 1], [8, 34, z + 8], [244, 225, 185]);
                self.part([-6, 30, z - 1], [-1, 31, z + 1], [234, 207, 164]);
                self.part([1, 29, z - 1], [4, 31, z + 1], [255, 230, 187]);
                self.pair([7, 29, z + 2], [10, 33, z + 6], [156, 111, 74]);
            }

            _ => {
                // Fold each ear down and out from the crown. The pink
                // inner face is painted on the fold, flush with the skin.
                self.pair([6, 30, z + 3], [10, 33, z + 7], skin);
                for v in &mut self.vertices[first..] {
                    let outer = (v.pos[0] - self.at[0]).abs() > 8. / 32.;
                    if outer {
                        v.pos[1] -= 2. / 32.;
                        v.pos[2] -= 1. / 32.;
                    }
                }
            }
        }
        self.joint(first, 95);
    }

    pub(super) fn classic_pig(&mut self, coat: u8) {
        let skin = self.skin(
            coat,
            if self.young {
                [252, 173, 159]
            } else {
                [243, 154, 146]
            },
        );
        // The head overlaps the shoulders, leaving room to swivel.
        // Folded ear tips extend beyond the painted cheeks.
        let (back, head, hip) = if self.young {
            (14, -19, 9)
        } else {
            (21, -23, 19)
        };
        let body = self.vertices.len();
        let flank = self.flank(coat, PigFlank);
        self.part([-10, 12, -11], [10, 28, back], skin)
            .sides(flank)
            .paint(Top, PigBack)
            .paint(Back, PigCurl);
        self.joint(body, 93);
        let first = self.vertices.len();
        self.part([-8, 16, head], [8, 32, head + 16], skin)
            .paint(Front, PigEyes)
            .paint(Top, PigCrown)
            .paint(NegX, PigEar);
        paint::coat_flipped(self.vertices, PosX, PigEar as u8);
        self.part([-4, 18, head - 2], [4, 24, head], [245, 159, 151])
            .paint(Front, Nostrils);
        self.joint(first, 80);
        self.ears(coat, head, skin);
        for x in [-6, 6] {
            for z in [-5, hip] {
                let start = self.vertices.len();
                self.part([x - 4, 0, z - 4], [x + 4, 12, z + 4], skin);
                for v in &mut self.vertices[start..] {
                    v.tile = 84 + u32::from(x * z > 0);
                }
                self.sides(Trotter).paint(Back, Trotter);
                if x > 0 {
                    self.paint(Front, Trotter);
                } else {
                    paint::coat_flipped(self.vertices, Front, Trotter as u8);
                }
            }
        }
    }
}
