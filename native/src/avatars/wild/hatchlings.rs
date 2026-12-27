//! Egg and hydration outcomes. Local grids follow each age's collision
//! height. The tadpole uses the swimming joints instead of the frog's legs.
use super::*;

pub(in crate::avatars) fn draw(
    vertices: &mut Vec<Vertex>,
    at: Point,
    kind: Creature,
    young: bool,
    variant: u8,
    ornate: bool,
) {
    let mut m = Model {
        vertices,
        at,
        unit: 1.,
    };
    match kind {
        Creature::HappyGhast => {
            m.unit = if young { 0.95 } else { 4. } / 32.;
            cloud(&mut m, young, ornate);
        }
        Creature::Sniffer => {
            m.unit = if young { 0.875 } else { 1.75 } / 28.;
            sniffer(&mut m, young, ornate);
        }
        Creature::Turtle => {
            m.unit = if young { 0.12 } else { 0.4 } / 12.;
            turtle(&mut m, young, ornate);
        }
        Creature::Frog if young => {
            m.unit = 1. / 64.;
            tadpole(&mut m, ornate);
        }
        Creature::Frog => {
            m.unit = 0.5 / 20.;
            frog(&mut m, variant, ornate);
        }
        _ => unreachable!("unexpected hatching species"),
    }
}

const INK: Rgb = [39, 31, 36];

fn joint(m: &mut Model, start: usize, id: u32) {
    for v in &mut m.vertices[start..] {
        v.tile = id;
    }
}

// A webbing belt, two over-the-crown straps and raised or lowered goggles.
// All pieces share the brow's hover joint. The streamers stay free.
pub(in crate::avatars) fn harness(
    vertices: &mut Vec<Vertex>,
    at: Point,
    color: u8,
    ridden: bool,
    ornate: bool,
) {
    let mut m = Model {
        vertices,
        at,
        unit: 4. / 64.,
    };
    let start = m.vertices.len();
    let fabric = crate::item_art::DYES[usize::from(color)];
    let piping = fabric.map(|v| v.saturating_sub(32));
    let leather = [87, 54, 43];
    let brass = [244, 184, 87];
    let y = if ridden { 40 } else { 54 };
    m.block([0, 54, 31], [64, 8, 3], fabric);
    m.block([0, 54, -31], [64, 8, 3], fabric);
    for s in [-1, 1] {
        m.block([33 * s, 54, 0], [3, 8, 64], fabric);
        m.block([33 * s, 49, 0], [3, 2, 64], piping);
        m.block([23 * s, 64, 0], [7, 3, 64], fabric);
        for z in [-31, 31] {
            m.block([23 * s, 61, z], [7, 6, 3], fabric);
            m.block([23 * s, 37, z], [7, 26, 3], fabric);
        }
        m.block([23 * s, 30, -33], [9, 7, 2], leather);
        m.block([23 * s, 30, -34], [7, 5, 1], brass);
        m.block([23 * s, 30, -35], [4, 2, 1], piping);
        // Side rivets and links connect the lenses in both positions.
        m.block([35 * s, 54, -13], [3, 10, 10], leather);
        m.block([37 * s, 54, -13], [2, 6, 6], brass);
        if ridden {
            m.block([35 * s, 45, -13], [2, 10, 5], leather);
            m.block([35 * s, y, -22], [2, 4, 22], leather);
        }
        m.block([29 * s, y, -34], [13, 5, 3], leather);
        m.block([13 * s, y, -34], [22, 14, 3], leather);
        m.block([13 * s, y, -36], [19, 11, 2], brass);
        m.block([13 * s, y, -37], [16, 8, 1], [41, 84, 107]);
        m.block([13 * s - 4, y + 2, -38], [5, 2, 1], [186, 238, 242]);
        if ornate {
            m.block([13 * s + 4, y - 2, -38], [5, 1, 1], [86, 160, 181]);
            for z in [-26, 0, 16, 26] {
                m.block([35 * s, 54, z], [1, 2, 3], brass);
            }
            for z in [-24, -12, 0, 12, 24] {
                m.block([23 * s, 66, z], [3, 1, 2], piping);
            }
        }
    }
    m.block([0, y, -34], [4, 4, 3], leather);
    joint(&mut m, start, 52);
}

fn cloud(m: &mut Model, young: bool, ornate: bool) {
    let start = m.vertices.len();
    let snow = if ornate {
        [244, 240, 238]
    } else {
        [245, 245, 250]
    };
    let mist = if ornate {
        [214, 209, 222]
    } else {
        [209, 212, 221]
    };
    let slate = [75, 67, 80];
    let rose = if young { [192, 113, 117] } else { mist };
    // Broad brow over a narrower, softly stepped chin.
    m.block([0, 19, 0], [32, 24, 30], snow);
    m.block([0, 31, 0], [26, 2, 26], [255, 254, 251]);
    m.block([0, 7, 0], [28, 2, 26], mist);
    m.block([0, 13, -15], [8, 2, 1], slate);
    for s in [-1, 1] {
        m.block([7 * s, 20, -15], [if young { 6 } else { 5 }, 2, 1], slate);
        m.block([5 * s, 14, -15], [2, 2, 1], slate);
        m.block(
            [10 * s, 16, -15],
            [4, 2, 1],
            if young { [238, 180, 175] } else { mist },
        );
        // Windblown scallops on each flank, rosy while still small.
        m.block([16 * s, 14, -5], [1, 2, 6], rose);
        m.block([16 * s, 16, -1], [1, 2, 4], rose);
        m.block([16 * s, 18, 2], [1, 2, 2], rose);
        if ornate {
            m.block([8 * s, 24, -15], [4, 1, 1], mist);
            m.block([8 * s, 18, -15], [2, 2, 1], mist);
            m.block([16 * s, 23, 6], [1, 2, 5], mist);
            m.block([8 * s, 13, 15], [7, 2, 1], mist);
            m.block([5 * s, 32, -2 * s], [2, 1, 10], mist);
        }
    }
    joint(m, start, 52);
    let arms = m.vertices.len();
    for x in [-10i16, 0, 10] {
        for z in [-10i16, 0, 10] {
            let tip = (x / 10 + z / 5).rem_euclid(3);
            m.block([x, 5, z], [4, 4, 4], snow);
            m.block([x, 2 + tip, z], [3, 4, 3], mist);
        }
    }
    joint(m, arms, 53);
}

fn tadpole(m: &mut Model, ornate: bool) {
    let start = m.vertices.len();
    let umber = if ornate { [116, 80, 61] } else { [101, 70, 50] };
    m.block([0, 9, -5], [16, 14, 14], umber);
    m.block([0, 3, -5], [12, 4, 12], [145, 104, 73]);
    for s in [-1, 1] {
        m.block([6 * s, 10, -11], [6, 6, 5], [29, 17, 16]);
        if ornate {
            m.block([7 * s, 11, -14], [2, 2, 1], [238, 204, 154]);
            m.block([5 * s, 16, -3], [4, 1, 5], [149, 109, 81]);
        }
    }
    joint(m, start, 40);
    let tail = m.vertices.len();
    m.block([0, 9, 7], [4, 9, 12], [72, 48, 38]);
    m.block([0, 10, 17], [2, 6, 8], umber);
    if ornate {
        m.block([0, 14, 9], [2, 2, 10], [164, 119, 88]);
    }
    // The fish shader takes the hinge in 1/1024 block units.
    joint(m, tail, 41 | (32 << 8));
}

fn frog(m: &mut Model, variant: u8, ornate: bool) {
    let start = m.vertices.len();
    let (clay, buff, rust) = match variant {
        1 => ([233, 224, 204], [241, 199, 174], [159, 119, 101]),
        2 => ([106, 152, 79], [194, 208, 129], [61, 91, 57]),
        _ => (
            if ornate {
                [201, 109, 65]
            } else {
                [213, 118, 61]
            },
            [241, 186, 125],
            [145, 71, 43],
        ),
    };
    m.block([0, 8, 2], [16, 12, 16], clay);
    m.block([0, 6, -6], [14, 8, 10], buff);
    m.block([0, 12, -5], [18, 6, 14], clay);
    m.block([0, 9, -12], [14, 1, 1], rust);
    for s in [-1, 1] {
        m.block([5 * s, 17, -7], [7, 6, 7], clay);
        m.block([5 * s, 17, -11], [6, 4, 2], [237, 176, 70]);
        m.block([5 * s, 17, -12], [5, 2, 1], INK);
        if ornate {
            m.block([5 * s, 14, 6], [4, 1, 4], rust);
            m.block([2 * s, 12, -12], [1, 1, 1], rust);
            m.block([4 * s, 6, -11], [3, 3, 1], [255, 217, 156]);
        }
    }
    joint(m, start, 59);
    for s in [-1, 1] {
        let legs = m.vertices.len();
        m.block([9 * s, 5, 6], [6, 8, 9], clay);
        m.block([9 * s, 1, 9], [8, 2, 9], rust);
        m.block([8 * s, 5, -7], [4, 8, 4], clay);
        m.block([8 * s, 1, -9], [6, 2, 6], buff);
        if ornate {
            for toe in [6, 10] {
                m.block([toe * s, 1, -13], [2, 2, 2], clay);
            }
        }
        joint(m, legs, if s < 0 { 60 } else { 61 });
    }
}

fn turtle(m: &mut Model, young: bool, ornate: bool) {
    let kelp = if young { [119, 177, 72] } else { [41, 127, 68] };
    let lime = if young {
        [173, 218, 101]
    } else {
        [81, 176, 75]
    };
    let deep = if ornate { [38, 97, 69] } else { [24, 91, 53] };
    let sand = [244, 212, 146];
    // A pale plastron under the projecting dark rim. Separate scutes
    // follow the keel and leave a continuous channel between rows.
    m.block([0, 3, 1], [24, 6, 28], sand);
    m.block([0, 6, 1], [28, 4, 32], deep);
    m.block([0, 9, 1], [26, 2, 28], kelp);
    for z in [-8, 1, 10] {
        m.block([0, 11, z], [8, 2, 8], lime);
    }
    let width = if young { 14 } else { 12 };
    m.block([0, 6, -18], [width, 10, 12], lime);
    m.block([0, 3, -19], [width - 2, 4, 12], sand);
    for s in [-1, 1] {
        m.block([(width / 2 - 1) * s, 7, -23], [3, 4, 3], INK);
        for z in [-8, 1, 10] {
            m.block(
                [9 * s, 10, z],
                [7, 2, 7],
                if young { lime } else { [68, 149, 65] },
            );
            if ornate {
                m.block([9 * s, 11, z - 1], [4, 1, 3], [140, 192, 85]);
            }
        }
        if ornate {
            m.block([3 * s, 11, -20], [3, 1, 4], kelp);
            m.block([13 * s, 5, -10], [3, 2, 4], sand);
        }
        let flippers = m.vertices.len();
        m.block([15 * s, 2, -9], [10, 2, 8], kelp);
        m.block([23 * s, 2, -7], [6, 2, 6], lime);
        m.block([13 * s, 2, 14], [10, 2, 8], kelp);
        if ornate {
            m.block([17 * s, 3, -11], [4, 1, 2], lime);
            m.block([15 * s, 3, 16], [4, 1, 2], lime);
        }
        joint(m, flippers, if s < 0 { 54 } else { 55 });
    }
}

fn sniffer(m: &mut Model, young: bool, ornate: bool) {
    let leaf = if young {
        [125, 182, 73]
    } else {
        [40, 148, 104]
    };
    let moss = if young { [83, 140, 62] } else { [27, 94, 75] };
    let tawny = if ornate { [197, 68, 49] } else { [180, 52, 38] };
    let feet = [68, 50, 55];
    let gold = [249, 194, 58];
    m.block([0, 13, 3], [26, 14, 36], tawny);
    m.block([0, 21, 3], [30, 10, 38], moss);
    m.block([0, 26, 3], [24, 2, 34], leaf);
    for z in [-9, 2, 13] {
        m.block([0, 27, z], [8, 2, 8], leaf);
    }
    for s in [-1, 1] {
        for z in [-10, 3, 15] {
            m.block([14 * s, 16, z], [2, 6, 7], moss);
            if ornate {
                m.block([15 * s, 22, z], [1, 6, 6], leaf);
                m.block(
                    [8 * s, 27, z],
                    [4, 2, 5],
                    if young {
                        [170, 205, 85]
                    } else {
                        [81, 177, 111]
                    },
                );
            }
            let legs = m.vertices.len();
            m.block([9 * s, 5, z], [7, 8, 7], [107, 52, 47]);
            m.block([9 * s, 2, z], [8, 4, 8], feet);
            if ornate {
                m.block([9 * s, 1, z - 4], [4, 2, 1], [134, 103, 84]);
            }
            joint(m, legs, if (s < 0) == (z == 3) { 56 } else { 57 });
        }
    }
    let head = m.vertices.len();
    let width = if young { 22 } else { 18 };
    m.block([0, 13, -20], [width, 14, 14], tawny);
    m.block([0, 11, -30], [width - 2, 10, 10], gold);
    m.block([0, 7, -31], [width - 4, 4, 10], [216, 136, 45]);
    for s in [-1, 1] {
        m.block([4 * s, 15, -34], [3, 4, 3], [118, 64, 31]);
        m.block([width / 2 * s, 14, -23], [1, 2, 5], INK);
        m.block([width / 2 * s, 11, -17], [3, 8, 5], [141, 46, 39]);
        if ornate {
            m.block([5 * s, 16, -30], [3, 1, 5], [255, 219, 101]);
            m.block([width / 2 * s, 17, -24], [1, 1, 5], [231, 116, 64]);
        }
    }
    joint(m, head, 58);
}

#[test]
fn frog_variants_have_distinct_cached_coats_only_after_maturation() {
    use crate::avatars::CreatureModel;
    use rustcraft_survival::life::Body;
    let mut life = crate::avatars::Cast::default();
    life.entity([0.; 3], Body::Creature(Creature::Frog), 10);
    let frog = &mut life.entities[0];
    for ornate in [false, true] {
        let mut colors = std::collections::BTreeSet::new();
        for coat in 0..3 {
            frog.fleece = coat;
            let model = CreatureModel::of(frog).unwrap();
            let mut mesh = Vec::new();
            model.append_with_style(&mut mesh, [0.; 3], ornate);
            assert!(colors.insert(mesh[0].color.map(f32::to_bits)));
        }
    }
    frog.body = Body::Young(Creature::Frog);
    let tadpole = CreatureModel::of(frog).unwrap();
    frog.fleece = 0;
    assert!(CreatureModel::of(frog) == Some(tadpole));
}
