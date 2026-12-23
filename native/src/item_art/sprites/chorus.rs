//! Chorus fruit has a crown of papery sepals. Heating splits the skin
//! and turns the inside out into a pale, angular rosette.
use super::Sprite;

pub(super) fn draw(c: &mut Sprite, id: u16) {
    match id {
        // Clusters of glossy fruit around the cream-coloured stem.
        650 => c.stamp(
            [1, 1],
            &[
                b".......77.....",
                b"......786...8.",
                b"..68..765..87.",
                b"...875546675..",
                b"...543553214..",
                b"..46754433221.",
                b".575445664322.",
                b"4653314754321.",
                b"3542123553210.",
                b"134545233210..",
                b".25764311310..",
                b".1354323220...",
                b"..01221210....",
                b"....1000......",
            ],
            &[
                [55, 27, 65],
                [78, 37, 89],
                [114, 56, 117],
                [142, 76, 143],
                [175, 98, 169],
                [208, 133, 191],
                [239, 170, 214],
                [226, 198, 192],
                [255, 238, 205],
            ],
        ),
        // Keep the purple rind on the tips and unlit underside.
        651 => c.stamp(
            [1, 1],
            &[
                b"....8.....88..",
                b"...987...987..",
                b"...9754.975...",
                b"..765657765.8.",
                b"88.6789985497.",
                b"7988789866564.",
                b".678966788653.",
                b"..46777886643.",
                b"...4398677564.",
                b"..67765456632.",
                b"..88544343572.",
                b".873202225584.",
                b"..3...01...5..",
                b".......2......",
            ],
            &[
                [61, 39, 72],
                [81, 57, 92],
                [107, 80, 117],
                [144, 102, 143],
                [171, 129, 161],
                [188, 157, 179],
                [211, 183, 193],
                [230, 203, 200],
                [252, 227, 203],
                [255, 249, 223],
            ],
        ),
        _ => unreachable!(),
    }
}

#[test]
fn roasting_opens_the_fruit_and_keeps_room_for_an_outline() {
    let [raw, popped] = [650, 651].map(|id| {
        let mut image = Sprite::default();
        draw(&mut image, id);
        let mask = image.pixels.map(|row| row.map(|p| p.is_some()));
        for i in 0..16 {
            assert!(!mask[i][0] && !mask[i][15]);
            assert!(!mask[0][i] && !mask[15][i]);
        }
        mask
    });
    assert!(raw[1][8] && !popped[1][8]);
    assert!(popped[1][5] && !raw[1][5]);
}
