//! Air, cinder and molten rock.
use super::{Coat, Face, Model};

pub(super) fn ghast(m: &mut Model) {
    let bell = m.vertices.len();
    lantern(m);
    m.element(bell, 144);
    let wisps = m.vertices.len();
    // Wisps flow up into the bell and narrow toward their tips. The two
    // front strands curl in, the others stream back to leave a clear face.
    let (body, tip) = ([181, 201, 205], [102, 131, 160]);
    for s in [-1, 1] {
        for (root, elbow, end) in [
            (
                [12 * s, 27, -11],
                [14 * s, 11 + s, -15],
                [7 * s, 3 + s, -17],
            ),
            ([18 * s, 27, 1], [25 * s, 13 - s, 4], [22 * s, 6, 13]),
            ([8 * s, 27, 12], [7 * s, 11 - s, 15], [14 * s, 4 - s, 21]),
        ] {
            m.bend(
                [root, elbow, end],
                [7., 4.7, 1.4],
                [body, tip],
                Some(Coat::Wisp),
            );
        }
    }
    m.bend(
        [[0, 26, 2], [-1, 9, 3], [4, 2, 0]],
        [7., 4., 1.5],
        [tip, body],
        None,
    );
    m.element(wisps, 146);
}

fn lantern(m: &mut Model) {
    let bone = [235, 231, 211];
    let pearl = [252, 249, 224];
    let dusk = [102, 131, 160];
    let rain = [159, 197, 210];
    let deep = [44, 48, 77];

    // The flared hem frames the dark mask. The streaks under the eyes
    // echo the cold blue pearl the creature drops.
    m.block([0, 25, 0], [44, 5, 36], dusk);
    m.paint(Face::Bottom, Coat::Bell);
    m.block([0, 28, 0], [49, 5, 40], rain);
    m.wrap(Coat::Hem);
    m.block([0, 39, 0], [46, 25, 38], bone);
    m.wrap(Coat::Veil);
    m.block([0, 52, 1], [41, 9, 34], bone);
    m.wrap(Coat::Cloud);
    m.block([0, 56, 4], [30, 6, 22], pearl);
    m.paint(Face::Top, Coat::Cloud);

    m.block([0, 38, -19], [34, 15, 4], deep);
    m.paint(Face::Front, Coat::Storm);
    m.block([0, 46, -20], [30, 5, 4], bone);
    m.paint(Face::Front, Coat::Diadem);
    m.glow([0, 32, -21], [8, 6, 4], deep);
    m.paint(Face::Front, Coat::Ember);
    for s in [-1, 1] {
        // Swept flukes emerge from the cream hood.
        m.bend(
            [[19 * s, 42, -9], [24 * s, 47, 8], [28 * s, 51, 21]],
            [12., 9., 3.],
            [pearl, rain],
            Some(Coat::Fin),
        );
        m.wrap(Coat::Fin);
        m.taper([20 * s, 36, -2], [27 * s, 36, 19], [10., 5.], rain);
        m.wrap(Coat::Mist);
        m.glow([9 * s, 39, -21], [7, 5, 3], deep);
        m.paint(Face::Front, Coat::Sun);
        m.block([10 * s, 33, -21], [3, 7, 2], rain);
        m.block([10 * s, 29, -21], [4, 4, 3], [203, 234, 243]);
        m.taper([18 * s, 29, -16], [19 * s, 23, -15], [6., 3.], bone);
    }
}

pub(super) fn magma_cube(m: &mut Model) {
    let crust = [65, 40, 54];
    let ash = [38, 29, 43];
    let ore = [105, 46, 44];
    let melt = [250, 104, 17];
    let hot = [255, 207, 38];

    // A single molten interior shows through the gaps between the
    // plates. The fissure continues over the top and down the back.
    let core = m.vertices.len();
    m.glow([0, 14, 0], [25, 22, 24], melt);
    m.wrap(Coat::Lava);
    m.element(core, 164);
    let foot = m.vertices.len();
    m.block([0, 2, 0], [28, 4, 26], ash);
    m.wrap(Coat::Coal);
    m.block([0, 8, 0], [30, 5, 28], crust);
    m.wrap(Coat::Clinker);
    m.element(foot, 162);
    let lid = m.vertices.len();
    m.block([0, 18, 0], [29, 10, 27], ash);
    m.sides(Coat::Basalt);
    m.paint(Face::Back, Coat::Basalt);
    m.paint(Face::Front, Coat::Furnace);
    m.block([0, 26, 0], [30, 4, 29], crust);
    m.wrap(Coat::Clinker);
    m.paint(Face::Top, Coat::Cracks);
    m.block([6, 29, 2], [11, 2, 20], ore);
    m.paint(Face::Top, Coat::Cracks);
    m.block([-7, 29, -3], [10, 2, 15], crust);
    m.paint(Face::Top, Coat::Cracks);
    m.block([-9, 28, 9], [7, 3, 6], ash);
    for s in [-1, 1] {
        m.glow([6 * s, 18, -14], [6, 4, 2], hot);
        m.paint(Face::Front, Coat::FlameEye);
        m.block([9 * s, 21, -14], [8, 3, 3], ore);
        m.block([4 * s, 20, -14], [4, 2, 4], crust);
        m.block([10 * s, 12, -13], [6, 6, 3], ash);
        m.paint(Face::Front, Coat::Basalt);
        m.block([14 * s, 13, 6 * s], [3, 7, 6], ore);
        m.sides(Coat::Clinker);
        m.block([7 * s, 23, 13], [8, 5, 4], ash);
    }
    m.glow([0, 12, -13], [9, 2, 2], melt);
    m.paint(Face::Front, Coat::Kiln);
    m.element(lid, 166);
    let chin = m.vertices.len();
    m.block([0, 9, -14], [5, 4, 3], ash);
    m.element(chin, 162);
}

pub(super) fn blaze(m: &mut Model) {
    let iron = [74, 37, 42];
    let copper = [168, 61, 19];
    let bronze = [217, 97, 18];
    let gold = [249, 158, 19];
    let heat = [255, 211, 56];
    let white = [255, 255, 166];

    // A single furnace eye, a flame crest and two banks of articulated
    // vanes surrounding the descending fire.
    let mask = m.vertices.len();
    m.block([0, 33, 0], [14, 12, 12], iron);
    m.paint(Face::Front, Coat::Vizor);
    m.sides(Coat::Brass);
    m.paint(Face::Back, Coat::Brass);
    m.block([0, 39, 0], [16, 5, 15], gold);
    m.wrap(Coat::Filigree);
    m.glow([0, 33, -6], [8, 6, 2], iron);
    m.paint(Face::Front, Coat::Iris);
    m.block([0, 26, 0], [12, 4, 11], bronze);
    m.paint(Face::Front, Coat::Filigree);
    m.paint(Face::Back, Coat::Filigree);
    m.glow([0, 43, 0], [9, 5, 7], gold);
    m.wrap(Coat::Fire);
    m.glow([-1, 46, 0], [5, 4, 5], heat);
    m.glow([-3, 49, 1], [2, 3, 2], white);

    m.element(mask, 148);
    let heart = m.vertices.len();
    m.glow([0, 20, 0], [8, 11, 8], heat);
    m.wrap(Coat::Fire);
    m.block([0, 15, 0], [10, 3, 10], copper);
    m.wrap(Coat::Filigree);
    m.glow([0, 11, 0], [6, 6, 6], gold);
    m.glow([1, 6, 1], [3, 4, 3], heat);
    m.glow([-1, 2, 0], [2, 2, 2], gold);

    m.element(heart, 152);
    for s in [-1, 1] {
        let upper = m.vertices.len();
        m.taper([7 * s, 33, 0], [11 * s, 41, 2], [5., 3.], gold);
        m.wrap(Coat::Rod);
        m.glow([11 * s, 42, 2], [3, 5, 3], heat);
        for z in [-1, 1] {
            m.taper([5 * s, 33, 7 * z], [6 * s, 40, 11 * z], [3., 2.], gold);
            m.wrap(Coat::Rod);
        }
        m.element(upper, 150);
        let lower = m.vertices.len();
        m.taper([5 * s, 27, 0], [12 * s, 21, -3], [5., 4.], bronze);
        m.wrap(Coat::Rod);
        m.block([12 * s, 21, -3], [6, 6, 6], iron);
        m.wrap(Coat::Brass);
        m.taper([12 * s, 20, -3], [10 * s, 11, -6], [4., 2.8], gold);
        m.wrap(Coat::Rod);
        m.glow([10 * s, 10, -6], [3, 4, 3], heat);
        m.bend(
            [[5 * s, 26, 3], [8 * s, 29, 9], [12 * s, 18, 10]],
            [5., 4., 2.9],
            [copper, gold],
            None,
        );
        m.wrap(Coat::Rod);
        m.glow([12 * s, 17, 10], [3, 4, 3], heat);
        m.element(lower, 154);
    }
}

pub(super) fn breeze(m: &mut Model, ornate: bool) {
    let cloud = [216, 244, 255];
    let sky = [106, 168, 218];
    let dusk = [82, 80, 159];
    let mask = m.vertices.len();
    m.block([0, 33, 0], [15, 14, 15], [46, 42, 90]);
    m.block([0, 40, 1], [17, 5, 17], dusk);
    m.block([0, 43, 4], [14, 4, 15], sky);
    m.taper([0, 44, 4], [5, 48, 13], [7., 2.], cloud);

    // Two opposing currents narrow around a floating spindle.
    m.taper([0, 26, 0], [0, 3, 0], [11., 2.], dusk);
    m.element(mask, 148);
    for s in [-1, 1] {
        let eye = m.vertices.len();
        m.glow([4 * s, 33, -8], [4, 3, 1], [255, 212, 106]);
        m.block([5 * s, 36, -8], [6, 2, 2], sky);
        m.element(eye, 148);
        let high = m.vertices.len();
        m.bend(
            [[-10 * s, 25, 0], [0, 22, -11 * s], [12 * s, 19, 0]],
            [6., 5., 1.],
            [cloud, sky],
            None,
        );
        m.element(high, 156);
        let low = m.vertices.len();
        m.bend(
            [[-7 * s, 16, 0], [0, 13, -8 * s], [7 * s, 9, 0]],
            [5., 4., 1.],
            [sky, cloud],
            None,
        );
        m.element(low, 158);
        if ornate {
            let crest = m.vertices.len();
            m.bend(
                [[7 * s, 37, -5], [10 * s, 40, 3], [9 * s, 45, 12]],
                [5., 4., 1.],
                [sky, cloud],
                Some(Coat::Mist),
            );
            m.element(crest, 148);
            let fleck = m.vertices.len();
            m.taper([10 * s, 17, 3 * s], [3 * s, 15, 11 * s], [2., 1.], cloud);
            m.element(fleck, 156);
        }
    }
}
