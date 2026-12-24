//! Raw sap, fired resin and a broken crystal. Shared by both terrain looks.
use super::Sprite;

pub(super) fn draw(c: &mut Sprite, id: u16) {
    match id {
        // Round beads at different depths, joined by a thin neck of sap.
        653 => c.stamp(
            [1, 2],
            &[
                b"........652...",
                b".......69641..",
                b".....4556531..",
                b"....585421245.",
                b"..656542113862",
                b".6844343323551",
                b"6853421553221.",
                b"654213798531..",
                b"343124756532..",
                b".21013544541..",
                b".....124651...",
                b".......110....",
            ],
            &RESIN,
        ),
        // A honey-colored top bevel over a translucent burnt orange edge.
        654 => c.stamp(
            [1, 3],
            &[
                b"........76....",
                b"......775564..",
                b"....7855544563",
                b"..775566455764",
                b"79554445576322",
                b"48755577632341",
                b"34577763234421",
                b"234554344321..",
                b".124433321....",
                b"...12321......",
                b".....0........",
            ],
            &RESIN,
        ),
        // Three long facets meet at the cap. Leave a notch at the broken end.
        655 => c.stamp(
            [1, 1],
            &[
                b".............6",
                b"..........7785",
                b"........579864",
                b".......5776543",
                b"......57644852",
                b".....575347751",
                b"....565346751.",
                b"...565346751..",
                b"..565346741...",
                b".475347641....",
                b"376447641.....",
                b"25457831......",
                b"14531.0.......",
                b".21...........",
            ],
            &[
                [56, 35, 91],
                [79, 46, 133],
                [99, 60, 167],
                [122, 78, 193],
                [151, 100, 211],
                [180, 135, 230],
                [200, 171, 251],
                [227, 205, 255],
                [255, 224, 255],
                [255, 251, 242],
            ],
        ),
        _ => unreachable!(),
    }
}

const RESIN: [[u8; 3]; 10] = [
    [99, 33, 25],
    [143, 44, 19],
    [183, 57, 12],
    [211, 68, 10],
    [239, 91, 11],
    [255, 127, 14],
    [255, 153, 24],
    [255, 182, 53],
    [255, 214, 96],
    [255, 245, 188],
];

#[test]
fn ingredients_leave_room_for_the_outline() {
    let [clump, brick, shard] = [653, 654, 655].map(|id| {
        let mut c = Sprite::default();
        draw(&mut c, id);
        let mask = c.pixels.map(|row| row.map(|p| p.is_some()));
        for i in 0..16 {
            assert!(!mask[i][0] && !mask[i][15]);
            assert!(!mask[0][i] && !mask[15][i]);
        }
        mask
    });
    assert!(clump[2][9] && !brick[2][9]);
    assert!(brick[9][14] && !clump[9][14]);
    assert!(shard[1][14] && shard[14][2]);
}
