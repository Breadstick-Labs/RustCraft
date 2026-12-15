//! A pack is a 256 × 384 RGBA PNG in the player's texturepacks directory.
//! Tiles are 16 × 16 pixels. Launch block n owns tiles 3n (side), 3n+1
//! (top) and 3n+2 (underside), from left to right in rows of sixteen.
mod workshop;
use image::{ImageReader, Rgba, RgbaImage};
use std::{
    fs, io,
    path::{Component, Path},
};

const WIDTH: u32 = 256;
const HEIGHT: u32 = 384;
pub fn installed(root: &Path) -> Vec<String> {
    let mut names = Vec::new();
    if let Ok(entries) = fs::read_dir(root.join("texturepacks")) {
        for e in entries.flatten() {
            if e.file_type().is_ok_and(|t| t.is_file())
                && let Some(name) = e.file_name().to_str()
                && name.to_ascii_lowercase().ends_with(".png")
            {
                names.push(name.to_owned());
            }
        }
    }
    names.sort();
    names
}
pub fn load(root: &Path, name: &str) -> io::Result<RgbaImage> {
    if name.is_empty() {
        return Ok(original());
    }
    let mut components = Path::new(name).components();
    if !matches!(components.next(), Some(Component::Normal(_)))
        || components.next().is_some()
        || !name.to_ascii_lowercase().ends_with(".png")
    {
        return Err(io::Error::other(
            "Choose a PNG from the texturepacks folder",
        ));
    }
    load_png(&root.join("texturepacks").join(name))
}

pub(crate) fn load_png(path: &Path) -> io::Result<RgbaImage> {
    let reader = || ImageReader::open(path)?.with_guessed_format();
    if reader()?.into_dimensions().map_err(io::Error::other)? != (WIDTH, HEIGHT) {
        return Err(io::Error::other(
            "The texture atlas must be 256 × 384 pixels",
        ));
    }
    let mut atlas = reader()?.decode().map_err(io::Error::other)?.to_rgba8();
    // Old packs end with unused transparent tiles. Fill only missing faces.
    for tile in (123 * 3)..384 {
        let (x, y) = (tile % 16 * 16, tile / 16 * 16);
        if (0..256).all(|i| atlas[(x + i % 16, y + i / 16)][3] == 0) {
            for i in 0..256 {
                atlas[(x + i % 16, y + i / 16)] = Rgba(pixel(tile / 3, tile % 3, i % 16, i / 16));
            }
        }
    }
    Ok(atlas)
}
fn grain(id: u32, x: u32, y: u32) -> u32 {
    let mut v =
        x.wrapping_mul(0x9e37_79b9) ^ y.wrapping_mul(0x85eb_ca6b) ^ id.wrapping_mul(0xc2b2_ae35);
    v ^= v >> 16;
    v = v.wrapping_mul(0x85eb_ca6b);
    v ^ (v >> 13)
}
fn soil(x: u32, y: u32, n: u32) -> [u8; 3] {
    match (grain(3, x / 2, y / 2) % 11, n % 9) {
        (0, 0..=2) => [134, 119, 103],
        (1..=3, 2..=5) => [101, 68, 48],
        (_, 0) => [158, 115, 77],
        _ => [129, 89, 57],
    }
}
fn pixel(id: u32, face: u32, x: u32, y: u32) -> [u8; 4] {
    let n = grain(id, x, y);
    let stone = [126, 131, 128];
    let dirt = [129, 89, 54];
    let grass = [90, 146, 60];
    let stone_joint =
        (y.is_multiple_of(7) && (x + y) % 9 < 6) || (x + y / 5 * 3).is_multiple_of(11) && y % 7 < 4;
    let rgb = match id {
        1 => {
            if stone_joint {
                [110, 116, 114]
            } else {
                stone
            }
        }
        2 => {
            let lip = 3 + grain(1, x / 2, 0) % 3 + grain(2, x, 0) % 2;
            if face == 1 || (face == 0 && y < lip) {
                match (grain(4, x / 2, y / 2) % 8 + n % 3) % 8 {
                    0 | 1 => [76, 132, 55],
                    2 => [108, 157, 67],
                    _ => grass,
                }
            } else if face == 0 && y == lip {
                [95, 71, 42]
            } else {
                soil(x, y, n)
            }
        }
        3 | 60 => soil(x, y, n),
        4 | 48 | 67 => {
            if y.is_multiple_of(6) || (x + (y / 6) * 5).is_multiple_of(8) {
                [68, 75, 74]
            } else if id == 48 && n % 7 < 3 {
                [90, 114, 62]
            } else {
                [119, 126, 123]
            }
        }
        5 | 53 | 85 | 107 => workshop::plank(x, y),
        24 if y == 0 || y == 13 || y == 15 => [191, 164, 112],
        23 | 29 | 33 => {
            if face == 0 && id == 23 && x.abs_diff(8).max(y.abs_diff(8)) < 4 {
                [48, 47, 51]
            } else if id == 29 && face == 1 {
                [127, 169, 72]
            } else if id != 23 && (face == 1 || y < 5) {
                [153, 104, 65]
            } else if x == 0 || y == 0 || x == 15 || y == 15 {
                [74, 73, 71]
            } else {
                stone
            }
        }
        25 => {
            if x < 2 || y < 2 || x > 13 || y > 13 {
                [80, 47, 29]
            } else if (x + y).is_multiple_of(2) {
                [176, 107, 67]
            } else {
                [119, 68, 51]
            }
        }
        12 | 24 => {
            if n % 8 < 2 {
                [206, 180, 126]
            } else {
                [224, 204, 153]
            }
        }
        14..=16 | 21 | 56 | 73 | 74 => {
            if grain(id, x / 2, y / 2).is_multiple_of(5) && !n.is_multiple_of(6) {
                match id {
                    14 => [230, 179, 54],
                    15 => [208, 161, 127],
                    16 => [49, 53, 51],
                    21 => [52, 82, 168],
                    56 => [72, 207, 202],
                    _ => [208, 48, 45],
                }
            } else {
                stone
            }
        }
        17 if face == 0 => {
            if grain(2, x, y / 6).is_multiple_of(4) {
                [82, 61, 41]
            } else {
                [126, 89, 53]
            }
        }
        17 => {
            let radius = x.abs_diff(7).max(y.abs_diff(8));
            if radius.is_multiple_of(3) {
                [132, 95, 55]
            } else {
                [182, 139, 81]
            }
        }
        18 => {
            // Offset small clusters on adjacent faces so a canopy has gaps
            // and overlapping leaves instead of repeated holes in a row.
            let cluster = grain(18 + face, (x + y % 2) / 3, y / 2);
            let fleck = grain(30 + face, x, y);
            if fleck % 7 == 1 || (cluster % 5 == 1 && fleck % 3 != 1) {
                return [0; 4];
            }
            match (cluster % 5, fleck % 5) {
                (0, _) | (1, 1) => [43, 84, 48],
                (2, 0..=2) | (3, 4) => [94, 149, 68],
                (_, 0 | 3) => [54, 102, 50],
                _ => [73, 126, 57],
            }
        }
        6 | 31 | 32 | 37..=40 | 59 | 83 | 104 | 105 | 115 => {
            let d = x.abs_diff(7);
            let stem = (7..=8).contains(&x);
            let green = [94, 151, 56];
            let leaf = [70, 126, 45];
            match id {
                6 if y < 11 && d <= 2 + y / 3 && n % 9 != 1 => leaf,
                6 if stem && y > 6 => [109, 76, 48],
                37 | 38 if d <= 3 && y.abs_diff(6) + d < 5 => {
                    if d < 2 && y.abs_diff(6) < 2 {
                        [255, 213, 73]
                    } else if id == 37 {
                        [243, 178, 43]
                    } else {
                        [208, 58, 51]
                    }
                }
                39 | 40 if (7..=10).contains(&y) && d <= y - 5 => {
                    if id == 39 {
                        [138, 84, 56]
                    } else if n % 5 == 1 {
                        [248, 231, 205]
                    } else {
                        [199, 51, 43]
                    }
                }
                39 | 40 if stem && y > 10 => [198, 173, 132],
                37 | 38 | 104 | 105 if (stem && y >= 6) || (y >= 9 && y == 10 + d) => green,
                31 | 32 | 115 if y > grain(id, x / 3, 3) % 9 + 3 && (x + y / 5) % 4 < 2 => match id
                {
                    32 => [139, 99, 53],
                    115 => [154, 44, 47],
                    _ => green,
                },
                // The bottom two rows are visible from the first crop stage.
                // The ears only appear as the plant grows through the tile.
                59 => {
                    let top = [3, 1, 4, 2][(x / 4) as usize];
                    let side = x % 4;
                    if y < top {
                        return [0; 4];
                    }
                    match (side, y - top) {
                        (1, 0..=5) | (2, 1 | 3 | 5) => [245, 200, 80],
                        (0, 2 | 4) | (2, 2 | 4) => [192, 123, 41],
                        (1, _) => [173, 134, 42],
                        (0, 8 | 12) | (2, 7 | 11) | (3, 6 | 10) => [208, 163, 53],
                        _ => return [0; 4],
                    }
                }
                83 => {
                    // Stagger the nodes on three parallel stalks. Narrow
                    // highlights keep the cuttings readable from either side.
                    let joint = (y + 3 * (x / 5)) % 8;
                    match (x % 5, joint) {
                        (1..=3, 0) => [63, 112, 45],
                        (1..=3, 1) => [180, 210, 100],
                        (1, _) => [91, 145, 59],
                        (2, _) => [156, 195, 86],
                        (3, _) => [128, 168, 70],
                        (0, 6) | (4, 7) if x < 15 => leaf,
                        _ => return [0; 4],
                    }
                }
                _ => return [0; 4],
            }
        }
        20 | 79 | 102 => {
            if (x + y) % 17 == 1 || x == 0 || x == 15 || y == 0 || y == 15 {
                [177, 221, 231]
            } else if id != 79 {
                return [0; 4];
            } else {
                [148, 193, 204]
            }
        }
        7 => {
            if n.is_multiple_of(4) {
                [42, 42, 57]
            } else {
                [75, 73, 81]
            }
        }
        13 => {
            if n.is_multiple_of(4) {
                [102, 94, 91]
            } else {
                [147, 139, 128]
            }
        }
        19 => {
            if grain(19, x / 2, y / 2).is_multiple_of(5) {
                [169, 139, 46]
            } else {
                [216, 191, 88]
            }
        }
        22 | 41 | 42 | 57 => {
            let col: [u8; 3] = match id {
                22 => [42, 81, 156],
                41 => [228, 173, 52],
                42 => [190, 195, 198],
                _ => [60, 192, 184],
            };
            if x == 0 || y == 0 || (x + y) % 19 < 2 {
                col.map(|v| v.saturating_add(38))
            } else if x == 15 || y == 15 {
                col.map(|v| v.saturating_sub(41))
            } else {
                col
            }
        }
        35 => {
            if (x + y / 2).is_multiple_of(3) {
                [226, 221, 201]
            } else {
                [243, 238, 221]
            }
        }
        43 | 44 => {
            if y.is_multiple_of(8) {
                [205, 209, 202]
            } else if y % 8 == 7 {
                [110, 115, 115]
            } else {
                [164, 168, 165]
            }
        }
        45 | 98 | 108 | 109 | 112..=114 => {
            let mortar = y.is_multiple_of(5) || (x + (y / 5) * 5).is_multiple_of(10);
            match id {
                45 | 108 => {
                    if mortar {
                        [187, 163, 140]
                    } else {
                        [162, 84, 54]
                    }
                }
                112..=114 => {
                    if mortar {
                        [59, 40, 46]
                    } else {
                        [87, 50, 51]
                    }
                }
                _ => {
                    if mortar {
                        [85, 91, 88]
                    } else {
                        [142, 145, 137]
                    }
                }
            }
        }
        46 if face == 0 => {
            if (5..11).contains(&y) {
                [226, 209, 166]
            } else if x.is_multiple_of(5) {
                [106, 45, 36]
            } else {
                [196, 78, 57]
            }
        }
        47 if face == 0 => workshop::shelf(x, y),
        49 => {
            if stone_joint {
                [75, 57, 96]
            } else {
                [47, 42, 62]
            }
        }
        84 => {
            if face == 1 && (3..13).contains(&x) && (7..9).contains(&y) {
                [27, 23, 21]
            } else if x == 0 || y == 0 || x == 15 || y == 15 {
                [87, 54, 34]
            } else if face == 0 && (3..13).contains(&x) && (3..13).contains(&y) {
                if (x + y).is_multiple_of(2) {
                    [68, 48, 40]
                } else {
                    [125, 86, 55]
                }
            } else if y == 2 || y == 13 {
                [167, 118, 61]
            } else {
                [142, 84, 48]
            }
        }
        58 => workshop::table(face, x, y),
        50 => {
            if face == 1 || y < 6 {
                [255, 226, 113]
            } else if y < 8 {
                [245, 132, 46]
            } else {
                [134, 79, 41]
            }
        }
        64 | 71 => {
            let wood = id == 64;
            if x == 0 || x == 15 || y == 0 || y == 15 || x == 3 || x == 12 || y == 12 || y == 3 {
                if wood { [88, 52, 32] } else { [78, 85, 90] }
            } else if face == 1
                && (4..=11).contains(&x)
                && (4..=11).contains(&y)
                && !matches!(x, 7 | 8)
                && !matches!(y, 7 | 8)
            {
                return [0; 4];
            } else if face == 0 && x >= 12 && (1..=3).contains(&y) {
                [234, 170, 65]
            } else if wood {
                [164, 104, 57]
            } else {
                [162, 173, 180]
            }
        }
        65 => {
            if (1..=3).contains(&x) || (12..=14).contains(&x) {
                [138, 88, 46]
            } else if (3..=12).contains(&x) && matches!(y % 4, 1 | 2) {
                [202, 148, 78]
            } else {
                return [0; 4];
            }
        }
        54 => workshop::chest(face, x, y),
        61 | 62 => workshop::furnace(id == 62, face, x, y),
        46 => {
            if (5..11).contains(&x) && (5..11).contains(&y) {
                [53, 45, 45]
            } else {
                [197, 70, 46]
            }
        }
        47 => workshop::plank(x, y),
        78 | 80 => [224, 235, 234],
        81 if face != 0 => {
            let radius = x.abs_diff(8) + y.abs_diff(8);
            if radius < 5 {
                [145, 177, 81]
            } else if radius < 8 {
                [87, 137, 55]
            } else {
                [51, 102, 57]
            }
        }
        81 => match (x % 4, (y + x / 4 * 2) % 8) {
            (1, 4) => [207, 193, 121],
            (0, _) | (1, 5) => [48, 95, 45],
            (1, _) => [103, 154, 67],
            _ => [74, 129, 62],
        },
        88 => {
            if grain(88, x / 3, y / 3).is_multiple_of(4) {
                [79, 55, 45]
            } else {
                [114, 86, 72]
            }
        }
        110 if face == 1 || y < 4 => [145, 122, 131],
        110 => dirt,
        111 => [76, 119, 52],
        116 => {
            if face == 1 {
                [156, 43, 54]
            } else if y < 4 && !(4..=11).contains(&x) {
                [70, 206, 199]
            } else {
                [46, 37, 65]
            }
        }
        82 => [146, 156, 173],
        86 | 91 | 103 => {
            if face == 0
                && id != 103
                && (((3..6).contains(&x) || (10..13).contains(&x)) && (4..7).contains(&y)
                    || (4..12).contains(&x) && y == 10)
            {
                if id == 91 {
                    [255, 229, 130]
                } else {
                    [77, 45, 33]
                }
            } else if id == 103 {
                if x % 4 == 1 {
                    [83, 123, 50]
                } else {
                    [130, 165, 52]
                }
            } else if x.is_multiple_of(4) {
                [169, 80, 31]
            } else {
                [220, 125, 41]
            }
        }
        87 => {
            if n.is_multiple_of(4) {
                [104, 55, 56]
            } else {
                [138, 71, 68]
            }
        }
        89 => {
            if grain(8, x / 3, y / 3).is_multiple_of(4) {
                [157, 99, 54]
            } else {
                [236, 189, 100]
            }
        }
        // Low-frequency bands survive the distance fade on large fluid surfaces.
        8 | 9 => {
            let band = grain(9, x / 5, y / 2) % 11;
            if band == 0 && y % 2 == 1 {
                [97, 169, 195]
            } else if band < 4 {
                [43, 113, 161]
            } else {
                [53, 131, 177]
            }
        }
        10 | 11 => {
            let pool = grain(10, x / 3, y / 3) % 11;
            if pool <= 1 {
                [186, 52, 15]
            } else if (x + 2 * y).is_multiple_of(7) || pool == 4 {
                [255, 202, 63]
            } else {
                [252, 110, 20]
            }
        }
        26 => {
            if face == 2 || (face == 0 && y > 12) {
                [101, 63, 37]
            } else if (face == 1 && (x + y).is_multiple_of(8) && x.is_multiple_of(4))
                || (face == 0 && y == 12)
            {
                [234, 222, 191]
            } else if x == 1 || x == 14 {
                [133, 33, 42]
            } else {
                [187, 51, 49]
            }
        }
        27 | 28 | 66 => {
            if matches!(x, 2 | 3 | 12 | 13) {
                if id == 27 {
                    [230, 172, 53]
                } else {
                    [178, 187, 184]
                }
            } else if (x == 4 || x == 11) && id != 66 {
                [165, 47, 32]
            } else if matches!(y % 5, 2 | 3) {
                [138, 87, 39]
            } else {
                return [0; 4];
            }
        }
        30 => {
            if x.abs_diff(y) <= 1
                || (x + y).abs_diff(15) <= 1
                || x == 8
                || y == 7
                || matches!(x.abs_diff(7) + y.abs_diff(7), 4 | 9)
            {
                [210, 221, 220]
            } else {
                return [0; 4];
            }
        }
        34 | 36 => {
            if !(2..14).contains(&x) || y.is_multiple_of(6) {
                [85, 84, 73]
            } else {
                [168, 116, 67]
            }
        }
        51 => {
            let tip = grain(51, x / 2, 0) % 11;
            if y < tip {
                return [0; 4];
            }
            if y >= tip + 5 {
                [255, 212, 67]
            } else {
                [252, 104, 22]
            }
        }
        52 => {
            if x.is_multiple_of(5) || y.is_multiple_of(5) {
                [52, 63, 75]
            } else if n % 21 == 7 {
                [218, 122, 44]
            } else {
                return [0; 4];
            }
        }
        55 => {
            if x.abs_diff(8) < 2 || y.abs_diff(8) < 2 {
                [151, 39, 25]
            } else {
                return [0; 4];
            }
        }
        63 | 68 | 72 => {
            if y % 5 == 1 {
                [117, 73, 44]
            } else {
                [182, 126, 71]
            }
        }
        69 | 70 | 77 => {
            if y == 0 || x == 0 {
                [182, 183, 167]
            } else {
                [130, 135, 128]
            }
        }
        75 | 76 => {
            if y <= 5 {
                if id == 75 {
                    [85, 28, 24]
                } else {
                    [255, 64, 37]
                }
            } else {
                [136, 82, 47]
            }
        }
        90 => {
            if (x + grain(90, y / 4, 0)) % 8 <= 1 {
                [184, 76, 234]
            } else {
                [94, 48, 158]
            }
        }
        92 => {
            if face == 1 || y < 11 {
                if grain(3, x / 2, y / 2) % 11 == 1 {
                    [186, 36, 47]
                } else {
                    [239, 228, 207]
                }
            } else {
                [171, 110, 58]
            }
        }
        93 | 94 => {
            if x.abs_diff(8) <= 1 {
                [146, 38, 29]
            } else {
                [155, 160, 149]
            }
        }
        95 => {
            if x == 0 || x == 15 || y == 6 || y == 0 {
                [83, 49, 26]
            } else {
                [165, 95, 39]
            }
        }
        96 => {
            if x % 7 >= 3 && x % 7 <= 5 && y % 7 >= 3 && y % 7 <= 5 {
                return [0; 4];
            } else {
                [167, 99, 53]
            }
        }
        97 => stone,
        99 => {
            if n.is_multiple_of(17) {
                [153, 105, 85]
            } else {
                [132, 86, 64]
            }
        }
        100 => {
            if grain(100, x / 3, y / 3).is_multiple_of(4) {
                [242, 213, 179]
            } else {
                [186, 47, 46]
            }
        }
        101 => {
            if x.is_multiple_of(4) || matches!(y, 2 | 13) {
                [140, 151, 150]
            } else {
                [79, 87, 88]
            }
        }
        106 => {
            if (x + grain(106, y / 3, 2) % 3) % 5 < 2 || n.is_multiple_of(7) {
                [74, 126, 43]
            } else {
                return [0; 4];
            }
        }
        117 => {
            if y >= 13 {
                [78, 77, 72]
            } else if y == 6 {
                [133, 37, 30]
            } else {
                [225, 166, 52]
            }
        }
        118 => {
            if matches!(y, 0 | 1 | 5 | 12 | 15) {
                [112, 119, 121]
            } else {
                [58, 65, 72]
            }
        }
        119 => {
            if n.is_multiple_of(45) {
                [151, 209, 199]
            } else {
                [18, 15, 35]
            }
        }
        120 => {
            if (face == 1 && (3..=12).contains(&x) && (3..=12).contains(&y)) || y > 10 {
                [44, 88, 79]
            } else {
                [196, 190, 129]
            }
        }
        126 | 127 => {
            let rim = x.min(15 - x).min(y.min(15 - y));
            let dx = (x * 2).abs_diff(15) / 2;
            let dy = (y * 2).abs_diff(15) / 2;
            let brass = [217, 155, 70];
            if rim == 0 {
                [49, 46, 51]
            } else if rim == 1 && (dx.min(dy) < 2 || dx.min(dy) >= 5) {
                brass
            } else if face == 2 {
                [82, 65, 63]
            } else if id == 126 {
                if (y >= 6 && dx == 4) || (y < 6 && y == 2 + dx) || (y == 12 && dx <= 4) {
                    [211, 255, 245]
                } else if dx + dy <= 2 {
                    [70, 246, 225]
                } else if dx == 5 || y == 3 + dx {
                    [22, 64, 94]
                } else {
                    [31, 123, 152]
                }
            } else if dx * dx + dy * dy <= 5 || dx == 0 || dy == 0 || (dx == dy && dx <= 4) {
                [255, 249, 185]
            } else if dx * dx + dy * dy < 20 {
                [255, 159, 43]
            } else {
                [171, 65, 35]
            }
        }
        124 => {
            // Three seed heads above bent, broad leaves.
            let blade = x.abs_diff(7) + y.abs_diff(15);
            if matches!((x, y), (2..=4, 4..=7) | (6..=8, 1..=5) | (11..=13, 3..=6)) {
                if (x + y).is_multiple_of(3) {
                    [252, 239, 157]
                } else {
                    [241, 165, 43]
                }
            } else if (x == 7 && y >= 6) || (x == 3 && y >= 8) || (x == 12 && y >= 7) {
                [194, 177, 64]
            } else if y >= 8 && (6..=9).contains(&blade) {
                [107, 158, 53]
            } else if y >= 11 && (2..=5).contains(&blade) {
                [68, 121, 49]
            } else {
                return [0; 4];
            }
        }
        125 => {
            // A sheaf and a tied band on a painted wood panel.
            let edge = x.min(15 - x).min(y.min(15 - y));
            let dx = x.abs_diff(7);
            if edge == 0 {
                [74, 43, 31]
            } else if edge == 1 {
                [184, 116, 54]
            } else if face == 2 {
                [124, 81, 47]
            } else if (9..=10).contains(&y) && dx <= 3 {
                [239, 96, 58]
            } else if (3..=12).contains(&y)
                && (dx == 0 || dx == y.abs_diff(9) / 2 + 1 || (y == 5 && dx <= 3))
            {
                [255, 214, 106]
            } else if x.is_multiple_of(4) {
                [16, 58, 63]
            } else {
                [28, 93, 97]
            }
        }
        123 => {
            // Frosted lens, cut metal rim and three etched wave marks.
            let rim = x.min(15 - x).min(y.min(15 - y));
            if rim == 0 || rim == 2 {
                [37, 60, 67]
            } else if rim == 1 {
                [189, 139, 77]
            } else if face == 2 {
                [62, 84, 91]
            } else if (y + u32::from(x % 6 < 3)).is_multiple_of(3) && (4..12).contains(&x) {
                [218, 251, 255]
            } else {
                [69, 158, 164]
            }
        }
        122 => {
            if (x + y * 3) % 9 == 1 && n.is_multiple_of(3) {
                [133, 71, 177]
            } else {
                [35, 26, 52]
            }
        }
        121 => {
            if grain(5, x / 2, y / 2).is_multiple_of(6) {
                [176, 173, 117]
            } else {
                [216, 214, 163]
            }
        }
        _ => return [0; 4],
    };
    let offset = (n % 21) as i16 - 10;
    [
        (rgb[0] as i16 + offset).clamp(0, 255) as u8,
        (rgb[1] as i16 + offset).clamp(0, 255) as u8,
        (rgb[2] as i16 + offset).clamp(0, 255) as u8,
        255,
    ]
}
pub fn original() -> RgbaImage {
    RgbaImage::from_fn(WIDTH, HEIGHT, |x, y| {
        let index = (y / 16) * 16 + x / 16;
        Rgba(pixel(index / 3, index % 3, x % 16, y % 16))
    })
}
pub fn texture(device: &wgpu::Device) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("RustCraft block faces"),
        size: extent(),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}
const fn extent() -> wgpu::Extent3d {
    wgpu::Extent3d {
        width: WIDTH,
        height: HEIGHT,
        depth_or_array_layers: 1,
    }
}
pub fn upload(queue: &wgpu::Queue, texture: &wgpu::Texture, pixels: &RgbaImage) {
    queue.write_texture(
        texture.as_image_copy(),
        pixels.as_raw(),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(WIDTH * 4),
            rows_per_image: Some(HEIGHT),
        },
        extent(),
    );
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn leaves_let_the_canopy_show_through_without_losing_its_silhouette() {
        for face in 0..3 {
            let gaps = (0..256)
                .filter(|i| pixel(18, face, i % 16, i / 16)[3] == 0)
                .count();
            assert!(
                (38..=94).contains(&gaps),
                "leaf face {face} has {gaps} gaps"
            );
        }
    }

    #[test]
    fn legacy_packs_get_only_the_missing_millwater_faces() {
        let folder = tempfile::tempdir().unwrap();
        let packs = folder.path().join("texturepacks");
        fs::create_dir(&packs).unwrap();
        let mut art = original();
        let mut expected = art.clone();
        for tile in 123 * 3..384 {
            let (x, y) = (tile % 16 * 16, tile / 16 * 16);
            for i in 0..256 {
                art[(x + i % 16, y + i / 16)] = Rgba([0; 4]);
            }
        }
        // Keep a custom face with one painted pixel and transparent gaps.
        for image in [&mut art, &mut expected] {
            for y in 368..384 {
                for x in 240..256 {
                    image[(x, y)] = Rgba([0; 4]);
                }
            }
            image[(241, 369)] = Rgba([1, 2, 3, 255]);
            image[(5, 25)] = Rgba([9, 7, 5, 255]);
        }
        art.save(packs.join("Legacy.png")).unwrap();
        assert_eq!(load(folder.path(), "Legacy.png").unwrap(), expected);
    }

    #[test]
    fn installed_atlas_replaces_original_and_guards_dimensions() {
        let folder = tempfile::tempdir().unwrap();
        let packs = folder.path().join("texturepacks");
        fs::create_dir(&packs).unwrap();
        let art = original();
        art.save(packs.join("Copper.png")).unwrap();
        assert_eq!(installed(folder.path()), ["Copper.png"]);
        assert_eq!(load(folder.path(), "Copper.png").unwrap(), art);
        RgbaImage::new(1, 1).save(packs.join("Tiny.png")).unwrap();
        assert!(load(folder.path(), "Tiny.png").is_err());
        assert!(load(folder.path(), "../Copper.png").is_err());
    }
}

#[test]
fn original_atlas_covers_every_registered_block_face() {
    let art = original();
    for block in &rustcraft_voxel::Block::ALL[1..] {
        let id = u32::from(block.launch_id());
        for face in 0..3 {
            let tile = id * 3 + face;
            let (x, y) = (tile % 16 * 16, tile / 16 * 16);
            assert!(
                (0..256).any(|i| art[(x + i % 16, y + i / 16)][3] > 0),
                "unpainted tile {id} face {face}"
            );
        }
    }
}
