//! Grooves in the raised keratin catch the light along the shell's rim.
use super::*;

pub(super) fn draw(c: &mut Sprite) {
    c.stamp(
        [2, 2],
        &[
            b".....56652..",
            b"...56546552.",
            b"..5645434521",
            b".56354323452",
            b"564543212342",
            b"645432323321",
            b"554323443211",
            b"45234432111.",
            b"3424321121..",
            b".32111321...",
            b"..13221.....",
            b"...11.......",
        ],
        &[
            [55, 32, 42],
            [93, 47, 50],
            [141, 73, 63],
            [181, 98, 77],
            [207, 132, 94],
            [237, 168, 112],
            [255, 212, 149],
        ],
    );
}

// Overlapping scutes on the back, a cutout for the collar, and a pair of
// brass fasteners on the leather breastband. Dye only touches the scutes.
pub(super) fn armor(c: &mut Sprite, stack: Stack) {
    let plate = stack.wolf_tint().unwrap_or([216, 128, 103]);
    c.open.fill(u16::MAX);
    c.stamp(
        [0, 0],
        &[
            b".....000........",
            b"....04430.......",
            b"...043230.......",
            b"..043333100000..",
            b".043201244343300",
            b".0320.0432332330",
            b".032003232322320",
            b".02343222221210.",
            b".02752321232210.",
            b".0165622322120..",
            b"..05520111100...",
            b"...0720.5750....",
            b"...065000560....",
            b"....0566650.....",
            b".....00000......",
            b"................",
        ],
        &[
            [57, 35, 42],
            shade(plate, 56),
            shade(plate, 83),
            plate,
            light(plate, 73),
            [139, 68, 51],
            [102, 47, 43],
            [255, 216, 126],
        ],
    );
}

#[test]
fn permanent_fastenings_survive_wear_and_dye() {
    let plain = Stack::one(703);
    let [x, y] = origin(plain);
    assert_eq!(y + x / 16, 960);
    assert!(dyed_tack(plain).is_none());
    let dye = |rgb: u64, wear| {
        let stack = Stack {
            meta: ((rgb + 1) << 13) | wear,
            ..plain
        };
        dyed_tack(stack).unwrap()
    };
    let blue = dye(0x2048de, 0u64);
    let green = dye(0x18d498, 63);
    assert_eq!(blue, dye(0x2048de, 63));
    assert_eq!(blue[(5, 3)].0, [32, 72, 222, 255]);
    assert_eq!(green[(5, 3)].0, [24, 212, 152, 255]);
    for (i, j) in [(3, 8), (9, 11)] {
        assert_eq!(blue[(i, j)].0, [255, 216, 126, 255]);
        assert_eq!(green[(i, j)], sheet()[(x + i, y + j)]);
    }
    assert_ne!(origin(plain), origin(Stack::one(702)));
}
