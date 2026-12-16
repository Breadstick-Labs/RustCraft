//! Workshop apron, sturdy boots and a folded cap. The alternate costume
//! adds a pair of shaded glass goggles and a brass clasp.
use super::{Design::*, Face::*, *};

pub(super) fn artisan(m: &mut Model<'_>) {
    let skin = 0xd18a62;
    let sleeves = 0xe0c793;
    let leather = 0x975039;
    let hat = 0x35706d;
    for (leg, side) in [(0, -1), (1, 1)] {
        let x = side * 4;
        let start = m.mark();
        m.part([x, 14, 0], [7, 14, 8], 0x4c4b51).art(Front, Denim);
        boot(m, x, 0x6f4936);
        m.part([x, 8, 0], [8, 3, 9], 0x7b5745);
        m.joint(start, HIP + leg);
    }
    m.part([0, 29, 0], [16, 20, 11], sleeves)
        .art(Front, Waistcoat)
        .art(Back, Vest);
    m.part([0, 22, 0], [17, 3, 12], 0x5b3930).art(Front, Belt);
    m.part([0, 19, -5], [13, 9, 3], leather).art(Front, Apron);
    m.part([0, 39, 0], [9, 4, 8], 0xb97753);
    m.part([5, 23, -6], [6, 6, 3], 0x8e4932).art(Front, Pocket);
    m.part([-6, 34, -6], [3, 3, 2], 0xeaa746).art(Front, Buckle);
    m.part([0, 38, -3], [14, 4, 7], 0x296861).art(Front, Mantle);
    for (arm, side) in [(0, -1), (1, 1)] {
        let x = side * 11;
        let start = m.mark();
        m.part([x, 31, 0], [6, 14, 9], sleeves)
            .art(Front, Crease)
            .art(Back, Crease);
        m.part([x, 26, 0], [7, 4, 10], 0xc6ac7a).art(Front, Cuff);
        m.part([x, 22, 0], [6, 5, 7], skin);
        m.part([x, 18, 0], [6, 5, 7], skin).art(Bottom, Knuckle);
        m.part([x - side * 3, 19, -3], [2, 4, 3], 0xb77252);
        m.pose(
            start,
            [x, 36, 0],
            [if side > 0 { 11 } else { 7 }, 0, side * 3],
        );
        m.joint(start, SHOULDER + 1 - arm);
    }
    m.part([0, 47, -1], [16, 16, 14], skin)
        .art(Front, Artisan)
        .art(PosX, Sideburn)
        .art(NegX, Sideburn)
        .art(Back, Hair);
    m.part([0, 45, -9], [4, 4, 4], 0xd99264).art(Front, Nose);
    m.part([0, 41, -7], [11, 5, 5], 0x663628).art(Front, Beard);
    for side in [-1, 1] {
        m.part([side * 8, 46, -1], [3, 4, 4], 0xc27956);
    }
    m.part([0, 53, 0], [18, 5, 17], hat)
        .art(Front, Crease)
        .art(Back, Crease);
    m.part([0, 56, 1], [15, 3, 13], hat);
    m.part([0, 53, 0], [19, 3, 18], 0x703f32);
    for side in [-1, 1] {
        m.part([side * 4, 53, -9], [7, 6, 3], 0xc48442)
            .art(Front, Lens);
    }
    m.part([0, 53, -9], [3, 2, 2], 0x623e3a);
}
