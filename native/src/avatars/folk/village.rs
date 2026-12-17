//! Hand-me-down clothes show where a family settled. A second layer of
//! occupational equipment changes separately when a worker takes a job.
//! Both packs use the same 32-unit loom and walking pivots.
use super::{Design::*, Face::*, *};
use rustcraft_survival::life::villagers::{Origin, Outfit, Profession};

pub(super) fn resident(
    m: &mut Model<'_>,
    code: u8,
    young: bool,
    ornate: bool,
    infected: bool,
    helmeted: bool,
) {
    let Outfit { origin, profession } = Outfit::from_code(code, young);
    let (coat, trim) = match origin {
        Origin::Plains => (0x865139, 0xe0b251),
        Origin::Desert => (0xebd29d, 0xc04426),
        Origin::Jungle => (0x3d7257, 0xead24c),
        Origin::Savanna => (0xb44b37, 0x293f5b),
        Origin::Snowy => (0x51849c, 0xfff5db),
        Origin::Swamp => (0x684e85, 0x8bcf9d),
        Origin::Taiga => (0x324960, 0xc94739),
    };
    let skin = if infected {
        if ornate { 0x77954b } else { 0x769a59 }
    } else {
        0xd18a62
    };
    if infected {
        m.seam = 0.003;
    }
    for (leg, side) in [(0, -1), (1, 1)] {
        let x = side * 4;
        let start = m.mark();
        m.part([x, 12, 0], [7, 16, 8], 0x4c4b51).art(Front, Denim);
        if ornate {
            boot(m, x, 0x6f4936);
            m.part([x, 8, 0], [8, 3, 9], trim);
        } else {
            m.part([x, 3, -1], [7, 6, 10], 0x553932);
        }
        m.joint(start, HIP + leg);
    }
    m.part([0, 27, 0], [16, 24, 11], coat)
        .art(Front, if ornate { Waistcoat } else { Robe })
        .art(Back, Vest);
    m.part([0, 22, 0], [17, 3, 12], 0x5b3930).art(Front, Belt);
    m.part([0, 15, 0], [18, 4, 12], trim);
    m.part(
        [0, 39, 0],
        [9, 4, 8],
        if infected { skin } else { 0xb97753 },
    );
    if infected {
        // A torn hem and a mossy patch show even from behind.
        for (x, y) in [(-7, 12), (-3, 11), (1, 13), (6, 12)] {
            m.part([x, y, 0], [3, 4, 11], coat);
        }
        m.part([-4, 28, 6], [6, 6, 2], 0x414c32);
        m.part([-2, 30, 7], [4, 3, 2], skin);
    }
    for (arm, side) in [(0, -1), (1, 1)] {
        let x = side * 11;
        let start = m.mark();
        m.part([x, 31, 0], [6, 14, 9], coat);
        if infected {
            if ornate {
                m.art(Front, Crease).art(Back, Crease);
            }
            m.part([x, 26, 0], [7, 4, 10], trim);
            m.part([x, 19, 0], [6, 11, 7], skin).art(Bottom, Knuckle);
            m.part([x - side * 3, 17, -2], [2, 4, 3], 0x4f6539);
            m.part([x + side * 2, 22, 3], [3, 5, 2], coat);
            m.pose(start, [x, 36, 0], [if side > 0 { 78 } else { 84 }, 0, 0]);
            m.joint(start, REACH + 1 - arm);
        } else if ornate {
            m.art(Front, Crease).art(Back, Crease);
            m.part([x, 26, 0], [7, 4, 10], trim).art(Front, Cuff);
            m.part([x, 19, 0], [6, 10, 7], skin).art(Bottom, Knuckle);
            m.part([x - side * 3, 19, -3], [2, 4, 3], 0xb77252);
            m.pose(
                start,
                [x, 36, 0],
                [if side > 0 { 11 } else { 7 }, 0, side * 3],
            );
            m.joint(start, SHOULDER + 1 - arm);
        } else {
            // Classic keeps the hands folded above the belt.
            m.pose(start, [x, 36, 0], [36, 0, 0]);
            m.part([side * 7, 27, -8], [10, 6, 6], coat);
            m.part([side * 4, 27, -8], [3, 7, 7], trim);
        }
    }
    if !ornate && !infected {
        m.part([0, 27, -9], [6, 4, 4], skin);
    }
    if infected {
        let width = if young { 20 } else { 16 };
        m.part([0, 47, -1], [width, 16, 14], skin);
        m.part([0, 49, -8], [width - 1, 3, 1], 0x394830);
        for side in [-1, 1] {
            let x = side * 4;
            m.part([x, 47, -8], [5, 4, 2], 0x2b2927);
            m.part(
                [x - side, 47, -9],
                [2, if young { 3 } else { 2 }, 1],
                0xffaa43,
            )
            .glow();
        }
        m.part([0, 42, -8], [8, 2, 2], 0x394530);
        m.part([0, 45, -10], [4, if young { 4 } else { 6 }, 5], 0x668341);
        if ornate {
            m.part([5, 51, -8], [3, 2, 3], 0xb2bf64);
            m.part([-6, 44, -8], [2, 3, 2], 0x4c652d);
            m.part([width / 2, 48, -3], [2, 4, 3], 0x5e783e);
            m.part([-width / 2, 45, 0], [2, 3, 4], 0x53653e);
            for side in [-1, 1] {
                m.part([side * 3, 42, -9], [2, 2, 1], 0xd4d4a7);
            }
        }
    } else if young {
        // A rounder head, open eyes and smooth cheeks. The brim and scarf
        // below still carry the local colors, even at a distance.
        m.part([0, 47, -1], [20, 18, 15], skin).art(Back, Hair);
        m.part([0, 52, -9], [19, 3, 2], 0x79402c);
        for side in [-1, 1] {
            m.part([side * 5, 47, -9], [5, 4, 2], 0xffebc9);
            m.part(
                [side * 4, 47, -10],
                [3, 4, 1],
                if ornate { 0x294843 } else { 0x3c282e },
            );
        }
        m.part([0, 45, -9], [3, 3, 4], 0xe79d74);
        m.part([0, 42, -9], [5, 1, 2], 0x954937);
    } else {
        m.part([0, 47, -1], [16, 16, 14], skin)
            .art(Front, if ornate { Artisan } else { Keeper })
            .art(PosX, Sideburn)
            .art(NegX, Sideburn)
            .art(Top, Hair)
            .art(Back, Hair);
        m.part([0, 44, -9], [4, 5, 4], 0xd99264).art(Front, Nose);
        if ornate {
            m.part([0, 41, -7], [11, 5, 5], 0x663628).art(Front, Beard);
            for side in [-1, 1] {
                m.part([side * 8, 46, -1], [3, 4, 4], 0xc27956);
            }
        }
    }
    m.part([0, 37, 0], [17, 4, 13], trim);
    match origin {
        Origin::Plains => {
            m.part([-5, 36, -7], [4, 4, 2], 0xefd588).art(Front, Buckle);
        }
        Origin::Desert => {
            m.part([0, 52, 0], [20, 4, 17], coat);
            m.part([0, 43, 8], [18, 18, 2], coat);
        }
        Origin::Jungle => {
            for (x, y) in [(-5, 35), (0, 33), (5, 35)] {
                m.part([x, y, -7], [4, 4, 2], trim);
            }
            m.part([0, 52, 0], [20, 2, 17], 0x688c42);
        }
        Origin::Savanna => {
            for y in [17, 20] {
                m.part([0, y, 0], [19, 1, 13], 0xeec277);
            }
        }
        Origin::Snowy => {
            m.part([0, 37, 0], [24, 5, 16], trim).art(Front, Mantle);
            for side in [-1, 1] {
                m.part([side * 9, 48, 0], [4, 8, 8], coat);
            }
        }
        Origin::Swamp => {
            m.part([0, 41, 8], [18, 21, 4], coat);
            m.part([-5, 33, -7], [5, 7, 2], trim).art(Front, Crease);
        }
        Origin::Taiga => {
            m.part([0, 37, 0], [21, 5, 14], trim);
            m.part([6, 32, -7], [4, 10, 2], trim);
            for y in [29, 32] {
                m.part([6, y, -8], [5, 1, 1], coat);
            }
        }
    }
    if young {
        if helmeted {
            return;
        }
        m.part([0, 55, 0], [22, 5, 19], coat);
        m.part([0, 58, 1], [6, 4, 6], trim);
    } else {
        uniform(m, profession, helmeted);
    }
}

fn uniform(m: &mut Model<'_>, job: Profession, helmeted: bool) {
    use Profession::*;
    const LINEN: u32 = 0xf8ebc5;
    const IRON: u32 = 0x778594;
    const HIDE: u32 = 0x994628;
    const BRASS: u32 = 0xe1a543;
    const INK: u32 = 0x302a36;
    let apron = |m: &mut Model<'_>, color| {
        m.part([0, 22, -6], [13, 13, 3], color).art(Front, Apron);
    };
    let brim = |m: &mut Model<'_>, color| {
        if helmeted {
            return;
        }
        m.part([0, 54, 0], [25, 2, 23], color);
    };
    let cap = |m: &mut Model<'_>, color| {
        if helmeted {
            return;
        }
        m.part([0, 56, 0], [17, 4, 16], color).art(Front, Crease);
    };
    match job {
        Unemployed => {}
        Nitwit => {
            m.part([0, 31, 0], [17, 12, 12], 0x50993a);
            if !helmeted {
                m.part([0, 55, 0], [19, 6, 18], 0x50993a);
                m.part([6, 58, 3], [8, 3, 9], 0x336a35);
            }
        }
        Armorer => {
            cap(m, IRON);
            if !helmeted {
                m.part([0, 53, -9], [18, 4, 3], 0x434d60);
            }
            m.part([0, 32, -6], [14, 9, 3], IRON);
            if !helmeted {
                for side in [-1, 1] {
                    m.part([side * 10, 49, 0], [3, 10, 11], IRON);
                }
            }
        }
        Butcher => {
            apron(m, LINEN);
            if !helmeted {
                m.part([0, 55, 0], [17, 4, 17], 0xb13739);
                m.part([0, 59, 0], [20, 5, 18], LINEN);
            }
        }
        Cartographer => {
            cap(m, 0x397578);
            m.part([4, 47, -9], [6, 6, 3], BRASS).art(Front, Lens);
            m.part([-6, 27, 8], [5, 22, 5], LINEN);
            m.part([-6, 27, 8], [6, 4, 6], HIDE);
        }
        Cleric => {
            m.part([0, 33, 0], [20, 5, 18], 0x7138a2);
            if !helmeted {
                m.part([0, 54, 0], [19, 4, 18], 0x7138a2);
                m.part([0, 54, -9], [5, 6, 2], BRASS).art(Front, Buckle);
            }
            for x in [-5, 5] {
                m.part([x, 25, -8], [4, 19, 3], 0x7138a2);
            }
        }
        Farmer => {
            brim(m, 0xd9a134);
            cap(m, 0xffda75);
            if !helmeted {
                m.part([0, 56, 0], [18, 2, 17], 0xb15c2c);
            }
        }
        Fisherman => {
            brim(m, 0x254c67);
            cap(m, 0x457895);
            m.part([0, 35, 0], [22, 5, 18], 0xe79244);
            m.part([5, 20, -7], [6, 6, 3], 0x254c67).art(Front, Pocket);
        }
        Fletcher => {
            cap(m, 0x473c35);
            if !helmeted {
                let feather = m.mark();
                m.part([-9, 57, -4], [3, 12, 2], LINEN);
                m.part([-9, 61, -4], [5, 4, 3], 0xb52c37);
                m.pose(feather, [-8, 53, -4], [0, 0, 28]);
            }
        }
        Leatherworker => {
            apron(m, HIDE);
            m.part([0, 32, -6], [14, 9, 3], HIDE).art(Front, Crease);
            m.part([5, 22, -8], [7, 6, 3], 0x6b3827).art(Front, Pocket);
            m.part([-4, 34, -8], [3, 4, 2], BRASS).art(Front, Buckle);
        }
        Librarian => {
            cap(m, 0x9d2743);
            if !helmeted {
                m.part([0, 55, 0], [18, 2, 17], LINEN);
            }
            spectacles(m, 47, INK);
            m.part([0, 22, -6], [11, 8, 5], 0x9d2743);
            m.part([0, 22, -9], [9, 5, 2], LINEN);
        }
        Mason => {
            if !helmeted {
                m.part([0, 53, 0], [21, 3, 19], LINEN);
                m.part([9, 51, 7], [5, 8, 5], LINEN);
            }
            apron(m, 0x797576);
            m.part([0, 20, -8], [10, 3, 1], 0xd38c64);
        }
        Shepherd => {
            if !helmeted {
                m.part([0, 55, 0], [22, 6, 19], 0x754230);
                for x in [-6, 0, 6] {
                    m.part([x, 58, 0], [7, 5, 15], 0x925b3a);
                }
            }
            m.part([0, 34, 0], [23, 6, 18], LINEN);
        }
        Toolsmith => {
            cap(m, 0x35706d);
            if !helmeted {
                spectacles(m, 53, BRASS);
            }
            apron(m, 0x543930);
        }
        Weaponsmith => {
            apron(m, INK);
            m.part([0, 50, 0], [20, 2, 18], INK);
            m.part([-4, 47, -9], [7, 6, 3], INK);
            m.part([5, 34, -8], [4, 5, 2], IRON).art(Front, Buckle);
        }
    }
}

fn spectacles(m: &mut Model<'_>, y: i16, color: u32) {
    for x in [-4, 4] {
        m.part([x, y, -9], [7, 6, 3], color).art(Front, Lens);
    }
    m.part([0, y, -9], [3, 2, 2], color);
}
