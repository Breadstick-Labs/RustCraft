//! Abandoned mine, kiln and hillside patrol.
use super::{Design::*, Face::*, *};

pub(super) fn miner(m: &mut Model<'_>) {
    // Stagger the reach: one stiff sleeve, one bent wrist with exposed
    // knuckles. Keep the upper arms tucked close to the body at the back.
    for (leg, side) in [(0, -1), (1, 1)] {
        let x = side * 4;
        let start = m.mark();
        m.part([x, 13, 0], [7, 16, 8], 0x47445d)
            .art(Front, if leg == 0 { PatchKnee } else { Trouser })
            .art(Back, Trouser);
        boot(m, x, 0x664437);
        m.part(
            [x, 7, 0],
            [8, 2, 9],
            if leg == 0 { 0x665570 } else { 0x88705a },
        );
        m.joint(start, HIP + leg);
    }
    let torso = m.mark();
    m.part([0, 29, 0], [14, 19, 9], 0x35706e)
        .art(Front, Dungarees)
        .art(Back, Braces)
        .art(NegX, Torn)
        .art(PosX, Torn);
    m.part([0, 22, 0], [15, 3, 10], 0x553836).art(Front, Belt);
    m.part([-5, 20, 5], [5, 5, 3], 0x81553e).art(Back, Pocket);
    m.part([4, 36, -4], [3, 6, 2], 0x925e3f).art(Front, Buckle);
    m.part([0, 39, -1], [9, 5, 8], 0x597348);
    m.pose(torso, [0, 20, 0], [-5, 0, 0]);

    for (arm, side) in [(0, -1), (1, 1)] {
        let x = 10 * side;
        let start = m.mark();
        m.part([x, 34, -1], [7, 10, 8], 0x377872)
            .art(Front, Torn)
            .art(if side < 0 { NegX } else { PosX }, Torn);
        m.part([x, 30, -1], [7, 3, 9], 0x285256);
        m.part([x, 24, -1], [6, 10, 6], 0x86924e)
            .art(Front, Mottle)
            .art(if side < 0 { NegX } else { PosX }, Rot);
        if arm == 1 {
            m.part([x, 25, -1], [7, 4, 7], 0xada276).art(PosX, Binding);
        }
        let hand = m.mark();
        m.part([x, 18, -1], [6, 5, 7], 0x768846).art(Bottom, Mottle);
        m.part([x - side * 3, 18, -3], [3, 4, 3], 0x9c9e5e);
        for (finger, len) in [(-2, 4), (0, 6), (2, 4)] {
            let z = finger - 1;
            m.part(
                [x, 15 - len / 2, z],
                [4, len, 2],
                if finger == 0 { 0x83904f } else { 0x64783e },
            );
        }
        m.pose(hand, [x, 20, -1], [-19, 0, 0]);
        m.pose(
            start,
            [x, 36, 0],
            if side < 0 { [58, 5, -4] } else { [82, -3, 4] },
        );
        m.joint(start, REACH + 1 - arm);
    }

    let head = m.mark();
    m.part([0, 48, -4], [16, 15, 14], 0x83954f)
        .art(Front, Miner)
        .art(Back, Thatch)
        .art(PosX, Rot)
        .art(NegX, Mottle);
    // A stepped break across the hairline and a missing corner of the jaw.
    m.part([0, 55, -3], [17, 3, 14], 0x364537)
        .art(Top, Thatch)
        .art(Front, Fringe);
    m.part([5, 53, -10], [5, 4, 3], 0x384436);
    m.part([-6, 53, -6], [5, 3, 9], 0x536342);
    m.part([-8, 47, -3], [2, 4, 3], 0x687b40);
    m.part([8, 48, -4], [2, 3, 4], 0x89914f);
    m.part([1, 42, -10], [11, 4, 4], 0x647941).art(Front, Jaw);
    m.part([-1, 46, -11], [3, 3, 2], 0x687643);
    // Deep sockets are part of the face drawing. Brow and two tiny lit
    // surfaces cast a different silhouette as the player moves past.
    for side in [-1, 1] {
        let x = side * 4;
        m.part(
            [x, 50, -11],
            [6, 2, 2],
            if side == 1 { 0x778646 } else { 0x596438 },
        );
        m.part(
            [x, 48, -11],
            [if side == 1 { 3 } else { 2 }, 2, 1],
            0xffd586,
        )
        .glow();
    }
    m.pose(head, [0, 41, -3], [-6, 4, -5]);
}

pub(super) fn boar(m: &mut Model<'_>) {
    for (leg, side) in [(0, -1), (1, 1)] {
        let start = m.mark();
        let x = side * 4;
        m.part([x, 14, 0], [7, 14, 8], 0x663e40).art(Front, Trouser);
        m.part([x, 7, 0], [7, 6, 7], 0xa66a61).art(Front, Binding);
        m.part([x, 3, -1], [7, 6, 9], 0x442d36).art(Front, Cloven);
        m.joint(start, HIP + leg);
    }
    m.part([0, 29, 0], [16, 20, 11], 0xca7861)
        .art(Front, Smith)
        .art(Back, Kiln)
        .art(PosX, Brand)
        .art(NegX, Brand);
    m.part([0, 22, 0], [17, 5, 12], 0x5e3a37).art(Front, Belt);
    m.part([-6, 20, -6], [5, 6, 3], 0xb8723f).art(Front, Pocket);
    m.part([3, 24, 6], [4, 3, 4], 0xdc8e77);
    m.part([5, 26, 7], [3, 4, 2], 0xf5a984);
    m.part([0, 39, 0], [10, 5, 9], 0x9b5748);

    for (arm, side) in [(0, -1), (1, 1)] {
        let start = m.mark();
        let x = side * 11;
        let outside = if side < 0 { NegX } else { PosX };
        m.part([x, 31, 0], [6, 14, 7], 0xca7963).art(outside, Brand);
        if side < 0 {
            m.part([x, 36, 0], [9, 7, 10], 0x775050)
                .art(Front, Pauldron)
                .art(outside, Pauldron);
            m.part([x, 33, 0], [9, 2, 11], 0xd78b48);
        } else {
            m.part([x, 32, 0], [7, 3, 8], 0x85403c);
        }
        m.part([x, 23, 0], [7, 8, 8], 0x503338).art(outside, Wrap);
        m.part([x, 19, 0], [8, 2, 9], 0xd59046);
        m.part([x, 16, 0], [6, 5, 7], 0x8c5046).art(Front, Cloven);
        m.pose(
            start,
            [x, 36, 0],
            if side < 0 { [23, 0, -5] } else { [9, 0, 5] },
        );
        m.joint(start, SHOULDER + 1 - arm);
    }
    let head = m.mark();
    m.part([0, 47, -1], [16, 15, 14], 0xcf7b65)
        .art(Front, Boar)
        .art(PosX, Brand)
        .art(NegX, Brand)
        .art(Back, Kiln);
    m.part([0, 54, 0], [6, 4, 14], 0x592e3a).art(Top, Mane);
    m.part([0, 55, 4], [4, 5, 6], 0x713944);
    m.part([0, 44, -9], [10, 7, 6], 0xe29378).art(Front, Snout);
    m.part([0, 41, -8], [9, 3, 5], 0x763e43);
    for side in [-1, 1] {
        let ear = m.mark();
        m.part([side * 9, 51, 1], [6, 6, 3], 0xd08470)
            .art(Front, Ear);
        if side < 0 {
            m.part([-11, 48, 1], [2, 4, 4], 0xffc652);
        }
        m.pose(ear, [side * 7, 51, 0], [10, side * 20, side * -20]);
        m.part([side * 6, 43, -10], [3, 4, 4], 0xdec590);
        m.part([side * 7, 46, -11], [2, 4, 3], 0xffe9b6);
        m.part([side * 5, 50, -8], [5, 2, 2], 0x6d393d);
    }
    m.pose(head, [0, 39, 0], [-3, -4, 0]);
}

pub(super) fn scout(m: &mut Model<'_>) {
    const BONE: u32 = 0xd5c39a;
    const LIGHT: u32 = 0xf1dfbc;
    const JOINT: u32 = 0x997f6a;
    for (leg, side) in [(0, -1), (1, 1)] {
        let x = 4 * side;
        let start = m.mark();
        m.part([x, 16, 0], [4, 11, 4], BONE).art(Front, Marrow);
        m.part([x, 10, 0], [5, 4, 5], JOINT);
        m.part([x, 10, -2], [3, 3, 2], LIGHT);
        m.part([x, 6, 0], [3, 8, 4], LIGHT).art(Front, Marrow);
        m.part([x, 2, -1], [5, 4, 8], BONE).art(Front, Toes);
        m.joint(start, HIP + leg);
    }
    m.part([0, 21, 0], [13, 5, 7], BONE).art(Front, Pelvis);
    m.part([0, 29, 2], [4, 16, 4], JOINT).art(Back, Vertebrae);
    m.part([0, 31, -3], [3, 12, 3], BONE);
    for (y, width) in [(27, 12), (31, 14), (35, 16)] {
        m.part([0, y, 0], [width, 2, 9], LIGHT)
            .art(Front, Rib)
            .art(Back, Rib);
    }
    // A crooked leather pack and the patrol's sunset neck cloth.
    let pack = m.mark();
    m.part([-4, 31, 6], [6, 15, 5], 0x77493d).art(Back, Satchel);
    m.part([-4, 38, 6], [7, 2, 6], 0xb3854c);
    m.pose(pack, [-4, 31, 6], [0, 0, 18]);
    m.part([0, 37, 0], [16, 5, 10], 0xab4931)
        .art(Front, Scarf)
        .art(Back, Scarf);
    m.part([-6, 32, -5], [4, 10, 2], 0xd76b3e)
        .art(Front, ScarfEnd);
    m.part([0, 40, 0], [5, 5, 5], BONE);
    for (arm, side) in [(0, -1), (1, 1)] {
        let start = m.mark();
        let x = side * 10;
        m.part([x, 36, 0], [5, 5, 6], BONE);
        m.part([x, 30, 0], [3, 10, 4], LIGHT).art(Front, Marrow);
        m.part([x, 25, 0], [4, 4, 5], JOINT);
        let elbow = m.mark();
        m.part([x, 20, 0], [3, 9, 3], BONE);
        m.part([x, 18, 0], [4, 4, 4], 0x714236).art(Front, Wrap);
        m.part([x, 14, 0], [4, 5, 5], LIGHT).art(Front, Toes);
        m.pose(elbow, [x, 25, 0], [if side < 0 { 48 } else { 14 }, 0, 0]);
        m.pose(start, [x, 36, 0], [6, 0, side * 4]);
        m.joint(start, SHOULDER + 1 - arm);
    }
    let head = m.mark();
    m.part([0, 50, -1], [15, 13, 14], LIGHT)
        .art(Front, Skull)
        .art(PosX, Temple)
        .art(NegX, Temple)
        .art(Back, Temple);
    m.part([0, 43, -3], [11, 5, 9], BONE).art(Front, Teeth);
    for side in [-1, 1] {
        m.part([side * 4, 49, -8], [2, 2, 1], 0x8ee5cf).glow();
    }
    m.pose(head, [0, 41, 0], [0, 6, 4]);
}
