//! Millwater blocks still occur in older saves. The side emblems
//! identify the three crests, sunreed, bound sheaf, arch and sun.
//! Each column continues through its lid and recessed lower face.
use super::Sheet;

static REACH: Sheet = Sheet::new(include_bytes!("../../assets/classic/millwater.png"), 5, 3);

pub(super) fn pixel(id: u32, face: u32, x: u32, y: u32) -> Option<[u8; 3]> {
    REACH.cutout(face * 5 + (id - 123), x, y)
}

#[test]
fn only_sunreed_has_cutouts_and_it_reaches_the_ground() {
    for face in 0..3 {
        for id in 123..=127 {
            let painted = |i: u32| pixel(id, face, i % 16, i / 16).is_some();
            if id == 124 {
                assert!((240..256).any(painted));
                assert!((0..240).any(|i| !painted(i)));
            } else {
                assert!((0..256).all(painted), "hole in block {id} face {face}");
            }
        }
    }
}
