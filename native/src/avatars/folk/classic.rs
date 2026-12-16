//! The everyday cast uses a player-sized pixel grid and long, clean limbs.
//! A single face painting carries the expression even from across a field.
use super::{Design::*, Face::*, *};

pub(super) fn draw(m: &mut Model<'_>, kind: Creature) {
    match kind {
        Creature::Zombie => lost(m),
        Creature::Skeleton => skeleton(m),
        Creature::Pigman => boar(m),
        Creature::Villager => villager(m),
        Creature::Enderman => watcher(m),
        Creature::SnowGolem => porter(m),
        _ => unreachable!("unexpected biped {kind:?}"),
    }
}

// Pairs of joints on the player grid. See the creature shader.
const HIP: u32 = 14;
const SHOULDER: u32 = 16;
const REACH: u32 = 18;

// Sleeves and shoes live on the limbs, keeping the silhouette square.
fn lost(m: &mut Model<'_>) {
    let skin = 0x4a6935;
    let cloth = 0x0a9698;
    m.part([0, 28, 0], [8, 8, 8], skin)
        .art(Front, Lost)
        .art(Back, Patina)
        .art(Top, Patina)
        .art(NegX, Patina)
        .art(PosX, Patina);
    m.part([0, 18, 0], [8, 12, 4], cloth)
        .art(Front, WorkShirt)
        .art(Back, WorkBack);
    for (leg, side) in [(0, -1), (1, 1)] {
        let start = m.mark();
        m.part([side * 2, 6, 0], [4, 12, 4], 0x383682)
            .art(Front, Blue)
            .art(Back, Blue)
            .art(NegX, Blue)
            .art(PosX, Blue);
        m.joint(start, HIP + leg);
        let arm = m.mark();
        let x = side * 6;
        m.part([x, 18, 0], [4, 12, 4], skin)
            .art(Front, Sleeve)
            .art(Back, Arm)
            .art(NegX, Arm)
            .art(PosX, Arm);
        m.pose(arm, [x, 22, 0], [74, 0, 0]);
        m.joint(arm, REACH + 1 - leg);
    }
}

fn skeleton(m: &mut Model<'_>) {
    let bone = 0xd5d4c4;
    m.part([0, 28, 0], [8, 8, 8], bone).art(Front, Pale);
    m.part([0, 18, 0], [2, 12, 3], 0xb7b7ae);
    for y in [13, 17, 20, 23] {
        m.part([0, y, 0], [8, 2, 4], bone);
    }
    for (leg, side) in [(0, -1), (1, 1)] {
        let start = m.mark();
        m.part([side * 2, 6, 0], [2, 12, 2], bone);
        m.joint(start, HIP + leg);
        let arm = m.mark();
        m.part([side * 5, 18, 0], [2, 12, 2], bone);
        m.pose(arm, [side * 5, 22, 0], [30 + 5 * side, 0, 0]);
        m.joint(arm, SHOULDER + 1 - leg);
    }
}

fn breeches(m: &mut Model<'_>) {
    for (leg, side) in [(0, -1), (1, 1)] {
        let start = m.mark();
        m.part([side * 2, 6, 0], [4, 12, 4], 0x5f4743)
            .art(Front, Breeches)
            .art(Back, Breeches)
            .art(NegX, Breeches)
            .art(PosX, Breeches);
        m.joint(start, HIP + leg);
    }
}

fn boar(m: &mut Model<'_>) {
    let rose = 0xd68b76;
    breeches(m);
    m.part([0, 18, 0], [8, 12, 4], rose)
        .art(Front, Bristle)
        .art(Back, Bristle);
    m.part([0, 28, 0], [8, 8, 8], rose).art(Front, Hide);
    m.part([0, 26, -5], [4, 3, 2], 0xe39581).art(Front, Snout);
    for (arm, side) in [(0, -1), (1, 1)] {
        let ear = m.mark();
        m.part([side * 5, 30, 1], [3, 4, 2], 0xb77065);
        m.pose(ear, [side * 4, 31, 1], [0, 0, 15 * side]);
        let start = m.mark();
        m.part([side * 6, 18, 0], [4, 12, 4], rose)
            .art(Front, Bristle);
        m.pose(start, [side * 6, 22, 0], [40 + 15 * side, 0, 0]);
        m.joint(start, SHOULDER + 1 - arm);
    }
}

fn villager(m: &mut Model<'_>) {
    breeches(m);
    m.part([0, 16, 0], [9, 16, 6], 0x855138).art(Front, Robe);
    m.part([0, 29, 0], [8, 10, 8], 0xc8835e)
        .art(Front, Keeper)
        .art(Back, Hair)
        .art(Top, Hair)
        .art(NegX, Sideburn)
        .art(PosX, Sideburn);
    m.part([0, 26, -5], [2, 3, 2], 0xb97651);
    // The merchant rests both hands at the waist, even during a stride.
    for side in [-1, 1] {
        let start = m.mark();
        m.part([side * 6, 19, 0], [4, 8, 4], 0x91583e);
        m.pose(start, [side * 6, 22, 0], [36, 0, 0]);
        m.part([side * 5, 17, -5], [6, 4, 4], 0x79472f);
    }
    m.part([0, 17, -5], [4, 3, 3], 0xbf7b56);
}

fn porter(m: &mut Model<'_>) {
    m.part([0, 6, 0], [12, 12, 12], 0xe3ebec)
        .art(Front, Coalface);
    m.part([0, 17, 0], [10, 10, 10], 0xeaf1f2)
        .art(Front, Coalface);
    m.part([0, 27, 0], [11, 10, 11], 0xdf792a)
        .art(Front, Jack)
        .art(Back, Rind)
        .art(PosX, Rind)
        .art(NegX, Rind)
        .art(Top, Cap);
    for side in [-1, 1] {
        let start = m.mark();
        m.part([side * 9, 18, 0], [10, 1, 1], 0x81533b)
            .art(Front, Twig);
        m.pose(start, [side * 4, 18, 0], [0, 0, -side * 63]);
    }
}

fn watcher(m: &mut Model<'_>) {
    // A cooler edge on the limbs separates them from the trunk
    // in shade, without adding another layer around the silhouette.
    let shade = 0x342d49;
    m.part([0, 54, 0], [15, 26, 8], shade);
    m.part([0, 76, 0], [16, 18, 16], shade).art(Front, Midnight);
    for (leg, side) in [(0, -1), (1, 1)] {
        let start = m.mark();
        m.part([side * 4, 21, 0], [5, 42, 5], 0x2b2840);
        m.joint(start, HIGH_HIP + leg);
        let arm = m.mark();
        m.part([side * 10, 43, 0], [5, 46, 5], 0x3b3651);
        m.joint(arm, HIGH_SHOULDER + 1 - leg);
        m.part([side * 5, 75, -8], [6, 2, 1], 0xd1a0f8).glow();
    }
}
