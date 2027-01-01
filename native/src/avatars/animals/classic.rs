//! Classic livestock. One painted pixel spans two grid units.
use super::*;

impl Animal<'_> {
    // Calves keep the shorter shared hip pivot. Taller adults swing from
    // the belly at 20/32 so the knees never detach on a long stride.
    fn stockings(&mut self, spread: i16, radius: i16, top: i16, color: Rgb, sock: Coat) {
        for x in [-spread, spread] {
            for z in [-10, 10] {
                let first = self.vertices.len();
                self.part(
                    [x - radius, 0, z - radius],
                    [x + radius, top, z + radius],
                    color,
                );
                for v in &mut self.vertices[first..] {
                    v.tile = if self.young { 0 } else { 26 } + u32::from(x * z > 0);
                }
                self.paint(Bottom, Sole);
                for side in [Front, Back, NegX, PosX] {
                    if (x < 0) ^ (z < 0) {
                        paint::coat_flipped(self.vertices, side, sock as u8);
                    } else {
                        self.paint(side, sock);
                    }
                }
            }
        }
    }

    pub(super) fn classic_cow(&mut self, fungal: bool, coat: u8) {
        let hide = match (fungal, self.young) {
            (false, false) => [85, 59, 47],
            (false, true) => [123, 80, 58],
            (true, false) => [188, 55, 40],
            (true, true) => [217, 93, 65],
        };
        let hide = self.cow_hide(fungal, coat, hide);
        let shaggy = !fungal && coat == 2;
        let flank = if shaggy { Shag } else { Saddleback };
        let (bottom, top, length, head, chin) = if self.young {
            (11, 28, 13, 9, 16)
        } else {
            // Keep the back one unit below the crown. Otherwise patches
            // of the coat can show through the head between the horns.
            (19, 39, 16, 8, 24)
        };
        // Dark hide carries a few broad patches across the spine and flanks.
        self.part([-12, bottom, 1 - length], [12, top, 1 + length], hide)
            .paint(NegX, flank)
            .paint(Top, Withers)
            .paint(Front, Bib)
            .paint(Back, Hip);
        paint::coat_flipped(self.vertices, PosX, flank as u8);
        if self.young {
            self.stockings(6, 3, 16, hide, CowLeg);
        } else {
            self.stockings(7, 4, 22, hide, CowLeg);
            self.part([-4, bottom - 3, 6], [4, bottom, 13], [192, 130, 118]);
        }
        let crown = chin + 16;
        let front = if self.young { -19 } else { -24 };
        self.part([-head, chin, front], [head, crown, front + 12], hide)
            .paint(Front, CowEyes)
            .sides(CowTemple)
            .paint(Top, CowCrown);
        self.part([-6, chin, front - 2], [6, chin + 6, front], [175, 158, 149])
            .paint(Front, Muzzle)
            .paint(Bottom, Chin);
        self.pair(
            [head, crown - 5, front + 3],
            [head + 5, crown - 2, front + 7],
            hide,
        );
        if !self.young {
            let horns = self.vertices.len();
            self.pair(
                [5, crown, front + 6],
                [8, crown + 4, front + 9],
                [228, 211, 175],
            );
            for v in &mut self.vertices[horns..] {
                if v.pos[1] > self.at[1] + f32::from(crown) / 32. {
                    v.pos[0] += (v.pos[0] - self.at[0]).signum() * 2. / 32.;
                }
            }
        }
        if shaggy {
            self.part(
                [-head - 1, crown - 5, front - 1],
                [head + 1, crown + 2, front + 5],
                hide,
            )
            .paint(Front, Shag);
            let horn = [232, 207, 163];
            self.pair([6, crown, front + 5], [13, crown + 2, front + 8], horn);
            self.pair([12, crown + 2, front + 5], [14, crown + 5, front + 8], horn);
        }
        if fungal {
            let cap = if coat == 1 {
                [155, 97, 63]
            } else {
                [215, 51, 37]
            };
            if self.young {
                self.mushroom(3, 6, top, 4, cap);
            } else {
                self.mushroom(4, 9, top, 6, cap);
                self.mushroom(-5, -4, top, 5, cap);
                // Tuck the smallest cap between the horns.
                self.mushroom(0, front + 5, crown, 4, cap);
            }
        }
    }

    fn mushroom(&mut self, x: i16, z: i16, y: i16, r: i16, cap: Rgb) {
        self.part([x - 1, y, z - 1], [x + 1, y + 2, z + 1], [248, 218, 167]);
        self.part([x - r, y + 2, z - r], [x + r, y + 4, z + r], cap)
            .paint(Top, CapSpots);
        let r = r - 2;
        self.part([x - r, y + 4, z - r], [x + r, y + 5, z + r], cap)
            .paint(Top, CapSpots);
    }

    // The sheep and wolf share a small drawing grid. Keep fractional
    // offsets for fleece thickness and ensure the same poses work shorn.
    fn section(&mut self, lo: Point, hi: Point, color: impl Into<Tint>) -> &mut Self {
        debug_assert!((0..3).all(|i| hi[i] > lo[i]));
        cuboid(
            self.vertices,
            self.at,
            0.,
            std::array::from_fn(|i| (lo[i] + hi[i]) / 35.),
            std::array::from_fn(|i| (hi[i] - lo[i]) / 35.),
            color.into().channels(),
        );
        self
    }

    fn wrap(&mut self, coat: Coat) -> &mut Self {
        self.sides(coat).paint(Front, coat).paint(Back, coat)
    }

    fn wool(&mut self, lo: Point, hi: Point, color: Tint) -> &mut Self {
        let (side, end, top) = if hi[0] - lo[0] > 8. {
            (WoolSide, WoolEnd, Fleece)
        } else {
            (WoolFold, WoolFringe, WoolEdge)
        };
        self.section(lo, hi, color)
            .sides(side)
            .paint(Front, end)
            .paint(Back, end)
            .paint(Top, top)
    }

    pub(super) fn classic_sheep(&mut self, fleece: u8) {
        let full = fleece & 16 == 0;
        let wool = self.wool_tint(fleece);
        // Head, trunk and all four legs remain in place under the fleece.
        // The lamb has a shorter trunk and legs but keeps the flat face.
        let (front, chin, belly, back, hips, radius) = if self.young {
            (-10., 11., 8., 7., [-3., 5.], 1.5)
        } else {
            (-13., 16., 12., 9., [-4., 8.], 2.)
        };
        let crown = chin + 6.;
        let shoulder = front + 6.;
        let bone = [215, 211, 210];
        if full {
            // Leave a little of the forehead clear of the hood.
            self.wool(
                [-5.75, belly - 1.75, shoulder - 1.75],
                [5.75, belly + 7.75, back + 1.75],
                wool,
            );
            self.wool(
                [-3.5, chin - 0.25, front + 1.8],
                [3.5, crown + 0.65, front + 8.5],
                wool,
            );
            // Short locks interrupt the hem between the moving cuffs.
            let mid = (hips[0] + hips[1]) * 0.5;
            for s in [-1., 1.] {
                let x = s * 4.8;
                self.wool(
                    [x - 0.8, belly - 2.8, mid - 2.3],
                    [x + 0.8, belly - 1.2, mid + 1.3],
                    wool,
                );
                self.wool(
                    [x - 0.8, belly - 2.45, mid + 2.],
                    [x + 0.8, belly - 1.2, mid + 3.5],
                    wool,
                );
            }
        } else {
            self.section([-4., belly, shoulder], [4., belly + 6., back], wool)
                .sides(Shorn)
                .paint(Top, ShornBack)
                .paint(Front, ShornEnd)
                .paint(Back, ShornEnd);
        }
        self.section([-3., chin, front], [3., crown, front + 8.], bone)
            .paint(Front, EweEyes)
            .paint(Top, EweCrown)
            .paint(NegX, EweEar);
        paint::coat_flipped(self.vertices, PosX, EweEar as u8);
        for x in [-3., 3.] {
            for z in hips {
                let first = self.vertices.len();
                self.section(
                    [x - radius, 0., z - radius],
                    [x + radius, belly, z + radius],
                    bone,
                )
                .wrap(Hoof)
                .paint(Top, EweCrown)
                .paint(Bottom, Sole);
                if full {
                    let r = radius + 0.5;
                    self.wool(
                        [x - r, belly * 0.5 - 0.5, z - r],
                        [x + r, belly + 0.5, z + r],
                        wool,
                    );
                }
                self.joint(first, 22 + u32::from(x * z > 0.));
            }
        }
    }

    pub(super) fn classic_wolf(&mut self, code: u8, collar: Rgb) {
        let seated = code & 32 != 0;
        let torso = self.vertices.len();
        let [back_coat, coat, muzzle, tips] = wolf_fur(
            code,
            [
                [206, 202, 201],
                [206, 202, 201],
                [192, 169, 154],
                [57, 54, 52],
            ],
        );
        // In profile the shoulders stand half a pixel above the brow
        // and a full pixel above the back. The ears sit behind the eyes.
        let (front, belly, back, hips, tail) = if self.young {
            (-11., 5., 6., [-3., 4.], 5.)
        } else {
            (-13.5, 7., 7.5, [-5.5, 5.5], 8.)
        };
        let chin = belly + 0.5;
        let brow = chin + 6.;
        let seat = if self.young { 3. } else { 4. };
        self.section(
            [-3., if seated { seat } else { belly }, front + 9.],
            [3., belly + 6., if seated { back - 3. } else { back }],
            back_coat,
        )
        .sides(wolf_pattern(code, Pelt))
        .paint(Top, WolfBack)
        .paint(Back, Cheeks);
        if seated {
            self.section([-3., 1., 0.5], [3., seat + 5., back], back_coat)
                .sides(Pelt)
                .paint(Back, Cheeks);
        }
        self.section(
            [-4., belly, front + 6.],
            [4., belly + 7., front + 12.],
            coat,
        )
        .sides(RuffEdge)
        .paint(Front, WolfChest)
        .paint(Back, WolfChest)
        .paint(Top, RuffCrown);
        // The lower ruff steps into the brisket, ahead of the forelegs.
        self.section(
            [-3.4, belly - 1.1, front + 6.35],
            [3.4, belly + 1.4, front + 9.75],
            coat,
        )
        .sides(RuffEdge)
        .paint(Front, WolfChest);
        if code & 16 != 0 {
            self.section(
                [-4.2, belly - 0.2, front + 7.],
                [4.2, belly + 7.2, front + 8.5],
                collar,
            );
        }
        self.joint(torso, 170);
        let head = self.vertices.len();
        self.section([-3., chin, front + 3.], [3., brow, front + 7.], coat)
            .paint(Front, if code & 64 != 0 { AngryEyes } else { Eyes })
            .sides(Cheeks)
            .paint(Top, WolfBrow);
        let snout = self.vertices.len();
        self.section([-1.5, chin, front], [1.5, chin + 3., front + 3.], muzzle)
            .paint(Front, Nose)
            .paint(Top, SnoutTop)
            .sides(SnoutSide)
            .paint(Bottom, Jaw);
        for v in &mut self.vertices[snout..] {
            if v.pos[2] < self.at[2] + (front + 1.) / 17.5 {
                v.pos[0] = self.at[0] + (v.pos[0] - self.at[0]) * 0.78;
                if v.pos[1] < self.at[1] + (chin + 1.) / 17.5 {
                    v.pos[1] += 0.45 / 17.5;
                }
            }
        }
        for side in [-1., 1.] {
            let ear = side * 2.;
            self.section(
                [ear - 1., brow, front + 5.],
                [ear + 1., brow + 2., front + 6.],
                tips,
            )
            .paint(Front, Ear);
        }
        self.joint(head, 168);
        for side in [-1., 1.] {
            let x = side * 1.5;
            for z in hips {
                let first = self.vertices.len();
                if seated && z > 0. {
                    let h = side * 2.5;
                    self.section([h - 1.5, 1., 0.], [h + 1.5, seat + 3., back - 1.], coat)
                        .sides(Pelt);
                    self.section([h - 1.2, 0., -1.], [h + 1.2, 2., back - 1.], muzzle)
                        .wrap(Paws);
                } else {
                    self.section([x - 1., 0., z - 1.], [x + 1., belly + 0.5, z + 1.], coat)
                        .wrap(Paws);
                }
                self.joint(
                    first,
                    if seated {
                        170
                    } else {
                        172 + u32::from(x * z > 0.)
                    },
                );
            }
        }
        if seated {
            let first = self.vertices.len();
            self.section([-1., 1., back - 0.5], [1., 3., back + tail], coat)
                .wrap(Brush);
            self.joint(first, 181);
            return;
        }
        // A single, low, sloping brush, pivoting under the back.
        let start = self.vertices.len();
        let root_y = belly + 5.;
        let root_z = back - 1.;
        self.section(
            [-1., root_y - tail, root_z - 1.],
            [1., root_y, root_z + 1.],
            coat,
        )
        .wrap(Brush);
        self.joint(start, 174);
        let (s, c) = (-36_f32).to_radians().sin_cos();
        let anchor_y = self.at[1] + root_y / 17.5;
        let anchor_z = self.at[2] + root_z / 17.5;
        for v in &mut self.vertices[start..] {
            let y = v.pos[1] - anchor_y;
            let z = v.pos[2] - anchor_z;
            v.pos[1] = anchor_y + y * c - z * s;
            v.pos[2] = anchor_z + y * s + z * c;
        }
    }

    pub(super) fn joint(&mut self, first: usize, id: u32) {
        for v in &mut self.vertices[first..] {
            v.tile = id;
        }
    }

    pub(super) fn classic_chicken(&mut self, coat: u8) {
        let bill = [241, 167, 56];
        if self.young {
            let (butter, wing) = self.plumage(coat, [255, 220, 110], [238, 179, 76]);
            self.part([-5, 5, -4], [5, 14, 8], butter);
            self.pair([5, 7, 1], [7, 12, 8], wing);
            self.part([-7, 10, -9], [7, 22, 1], butter)
                .paint(Front, Chick);
            self.part([-3, 12, -12], [3, 15, -9], bill);
        } else {
            let (down, wing) = self.plumage(coat, [242, 240, 226], [228, 228, 215]);
            self.part([-5, 8, -7], [5, 18, 7], down)
                .paint(Back, Feathers);
            self.part([-7, 9, -5], [7, 17, 6], wing).sides(Feathers);
            self.part([-4, 14, -10], [4, 26, -2], down)
                .paint(Front, HenEyes);
            self.part([-4, 17, -14], [4, 19, -10], bill);
            self.part([-3, 16, -13], [3, 17, -10], [202, 103, 37]);
            // The upturned tail clears the wing tips from the side.
            self.part([-3, 13, 6], [3, 19, 10], down);
            self.part([-2, 17, 9], [2, 21, 12], wing);
            self.part([-2, 12, -12], [2, 16, -9], [204, 60, 48]);
        }
        for x in [-3, 3] {
            let start = self.vertices.len();
            let hip = if self.young { 7 } else { 9 };
            self.part([x - 1, 1, -1], [x + 1, hip, 1], bill);
            // A pad, then three toes with daylight between their tips.
            self.part([x - 2, 0, -1], [x + 2, 1, 2], bill);
            for offset in [-2, 0, 2] {
                let tip = if offset == 0 { -5 } else { -4 };
                let toe = x + offset;
                self.part([toe, 0, tip], [toe + 1, 1, 0], [241, 184, 69]);
                for v in self.vertices.iter_mut().rev().take(36) {
                    v.pos[0] -= 0.5 / 32.;
                }
            }
            for v in &mut self.vertices[start..] {
                v.tile = 12 + u32::from(x > 0);
            }
        }
    }
}
