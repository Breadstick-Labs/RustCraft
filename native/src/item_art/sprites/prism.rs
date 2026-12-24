//! Sea glass and pearl. Shared by both terrain looks.
use super::Sprite;

pub(super) fn draw(c: &mut Sprite, id: u16) {
    match id {
        // The outside edge is glassy. A hooked fracture takes a bite out
        // of the inner edge before the thick, violet foot.
        648 => c.stamp(
            [1, 1],
            &[
                b"............65",
                b"..........6753",
                b"........567542",
                b"......45665431",
                b".....36554332.",
                b"....57544321..",
                b"..467543321...",
                b".356543221....",
                b"..235432110...",
                b".554342100....",
                b"45323310......",
                b"2322110.......",
                b".1010.........",
                b"..0...........",
            ],
            &[
                [46, 56, 87],
                [36, 84, 95],
                [38, 114, 115],
                [50, 146, 139],
                [79, 174, 152],
                [121, 210, 178],
                [170, 236, 198],
                [227, 255, 221],
            ],
        ),
        // Three blunt crystal tips with a milky core and a blue cut edge.
        649 => c.stamp(
            [1, 1],
            &[
                b"......65......",
                b".....7754.....",
                b"....675532....",
                b"....756432..54",
                b".65.665431.675",
                b"77645654315754",
                b"56643453246543",
                b"45653243155432",
                b".346423135321.",
                b".23432465321..",
                b"..124677541...",
                b"...2355542....",
                b"....13431.....",
                b".....021......",
            ],
            &[
                [54, 79, 105],
                [77, 113, 131],
                [104, 148, 160],
                [132, 178, 184],
                [161, 207, 203],
                [191, 228, 215],
                [223, 246, 225],
                [255, 255, 245],
            ],
        ),
        _ => unreachable!(),
    }
}

#[test]
fn shard_and_crystals_leave_a_pixel_for_the_outline() {
    let [shard, crystals] = [648, 649].map(|id| {
        let mut c = Sprite::default();
        draw(&mut c, id);
        let mask = c.pixels.map(|row| row.map(|p| p.is_some()));
        for i in 0..16 {
            assert!(!mask[i][0] && !mask[i][15]);
            assert!(!mask[0][i] && !mask[15][i]);
        }
        mask
    });
    assert!(shard[1][14] && !crystals[1][14]);
    assert!(crystals[1][7] && !shard[1][7]);
}
