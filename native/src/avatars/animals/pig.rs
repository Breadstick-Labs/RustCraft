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

    fn ears(&mut self, coat: u8, z: i16, skin: Rgb, ornate: bool) {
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
            _ if ornate => {
                self.pair([4, 32, z + 3], [8, 35, z + 8], skin);
                self.pair([5, 32, z + 2], [8, 34, z + 3], [204, 99, 92]);
                self.pair([8, 30, z + 2], [10, 34, z + 5], [177, 78, 82]);
            }
            _ => {
                self.pair([6, 31, z + 4], [9, 33, z + 8], skin);
                self.pair([7, 30, z + 3], [9, 32, z + 4], [191, 94, 91]);
            }
        }
        self.joint(first, if ornate { 82 } else { 95 });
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
        paint::coat_flipped(self.vertices, PosX, PigEar as usize);
        self.part([-4, 18, head - 2], [4, 24, head], [245, 159, 151])
            .paint(Front, Nostrils);
        self.joint(first, 80);
        self.ears(coat, head, skin, false);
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
                    paint::coat_flipped(self.vertices, Front, Trotter as usize);
                }
            }
        }
    }

    pub(super) fn pig(&mut self, coat: u8) {
        let skin = self.skin(
            coat,
            if self.young {
                [243, 165, 119]
            } else {
                [235, 151, 135]
            },
        );
        let back = if self.young { PigletSpine } else { Freckles };
        let flank = self.flank(coat, if self.young { Piglet } else { Freckles });
        let body = self.vertices.len();
        self.part([-11, 10, -14], [11, 27, 14], skin)
            .sides(flank)
            .paint(Back, Freckles)
            .paint(Front, Jowls);
        self.part([-10, 27, -12], [10, 29, 12], skin)
            .paint(Top, back);
        self.part([-9, 8, -10], [9, 10, 10], [245, 181, 149]);
        self.joint(body, 93);
        let legs = self.vertices.len();
        self.legs(7, 6, skin, self.skin(coat, [211, 124, 111]), [106, 65, 58]);
        for v in &mut self.vertices[legs..] {
            v.tile += 84;
        }
        let face = self.vertices.len();
        self.part([-8, 19, -20], [8, 32, -10], skin)
            .eyes(PigFace, PigProfile);
        self.part([-5, 21, -24], [5, 25, -20], [216, 109, 104])
            .paint(Front, PigNose);
        self.part([-4, 20, -21], [4, 21, -20], [174, 82, 76]);
        self.joint(face, 81);
        self.ears(coat, -20, skin, true);
        let tail = self.vertices.len();
        // Curled tail, open below the tip.
        self.part([-2, 18, 14], [0, 23, 18], [173, 83, 84]);
        self.part([-2, 23, 16], [4, 25, 18], [255, 192, 152]);
        self.part([2, 20, 16], [4, 23, 18], [225, 118, 101]);
        self.joint(tail, 83);
    }
}
