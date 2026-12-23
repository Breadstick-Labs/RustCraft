//! A ragged curl peeled off a layer of ancient debris.
use super::Sprite;

pub(super) fn draw(c: &mut Sprite) {
    c.stamp(
        [1, 2],
        &[
            b".......654....",
            b".....6765432..",
            b"...5544333221.",
            b".67544432100..",
            b"554333210..___",
            b"4332210.___.54",
            b"32100.__665431",
            b".10..55444321.",
            b".21675433210..",
            b"..4433221.....",
            b"...2210.......",
            b"....10........",
        ],
        &[
            [43, 29, 38],
            [67, 42, 47],
            [86, 53, 54],
            [111, 69, 64],
            [139, 87, 74],
            [165, 111, 94],
            [193, 146, 126],
            [235, 201, 171],
        ],
    );
}

#[test]
fn scrap_keeps_a_torn_gap_after_outlining() {
    let mut sprite = Sprite::default();
    draw(&mut sprite);
    let mut icon = image::RgbaImage::new(16, 16);
    super::paint(&mut icon, [0, 0], &sprite, false);
    assert_eq!(icon[(10, 5)][3], 255);
    assert_eq!(icon[(10, 7)][3], 0);
    assert_eq!(icon[(10, 9)][3], 255);
}
