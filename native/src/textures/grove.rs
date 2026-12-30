//! Natural terrain. Place the shapes first, then add a few levels of grain
//! so tiny leaves and stems survive when sampled at a distance.
use super::{Tile, grain, plants};

pub(super) fn pixel(id: u32, face: u32, x: u32, y: u32) -> [u8; 4] {
    let color = match (id, face) {
        (2, 1) => TURF.sample(x, y),
        (2, 0) => Some(FRINGE.sample(x, y).unwrap_or_else(|| soil(x, y))),
        (2 | 3, _) => Some(soil(x, y)),
        (17, _) => Some(log(0, face, x, y)),
        // Translate the same seamless canopy so openings on adjacent faces
        // don't line up. The renderer shifts each block independently.
        (18, _) => return super::canopy::leaf(0, face, x, y),
        (81, 0) => CACTUS.sample(x, y),
        (81, _) => CROWN.sample(x, y),
        (99 | 100, 2) => GILLS.sample(x, y),
        (99, 1) => CHESTNUT.sample(y, x),

        (99, _) => CHESTNUT.sample(x, y),
        (100, 1) => SCARLET.sample((x + 3) % 16, (y + 7) % 16),
        (100, _) => SCARLET.sample(x, y),
        (103, 0) => RIND.sample(x, y),
        (103, _) => MELON_TOP.sample(x, y),
        _ => plants::pixel(id, 0, x, y),
    };
    let Some(rgb) = color else {
        return [0; 4];
    };
    // Grass and bare dirt share the same grains on their exposed soil.
    let material = if id == 2 { 3 } else { id };
    super::finish(rgb, grain(material, x, y))
}

// Farmland and mycelium expose this same subsoil below their own edging.
pub(super) fn soil(x: u32, y: u32) -> [u8; 3] {
    EARTH.sample(x, y).expect("solid dirt")
}

pub(super) fn log(variant: u32, face: u32, x: u32, y: u32) -> [u8; 3] {
    super::timber::log(variant, face, x, y)
}

const EARTH: Tile = Tile {
    colors: &[
        0x543525, 0x6d482e, 0x815638, 0x93633f, 0xa2714c, 0xb6855b, 0xc59569, 0x7c7370, 0xa99b88,
    ],
    rows: &[
        b"3321423355312234",
        b"1433321144324332",
        b"4225531023343213",
        b"2413442221223401",
        b"3043213475332243",
        b"3210324423553012",
        b"4523423041421734",
        b"3412133013332225",
        b"2348423410455224",
        b"5232125344235032",
        b"3200314330122144",
        b"1243231123421441",
        b"5421433235572310",
        b"4325144321433024",
        b"2104332033212353",
        b"3311421144123452",
    ],
};

const TURF: Tile = Tile {
    colors: &[0x44632b, 0x4d7130, 0x598037, 0x648d3b, 0x739c43, 0x87aa50],
    rows: &[
        b"3243122542231332",
        b"2422233213312233",
        b"3524231132344432",
        b"3312233224212341",
        b"4433024433223222",
        b"2131043134113423",
        b"2433243232145221",
        b"3442331224443122",
        b"3221145433122433",
        b"1232423313222121",
        b"3324311212243333",
        b"2142214323352324",
        b"3445132243211143",
        b"3132233442224322",
        b"1322413423313421",
        b"2134321512341233",
    ],
};

// Gaps expose the same clods as the block beneath the sod.
const FRINGE: Tile = Tile {
    colors: &[
        0x416329, 0x4d712f, 0x587e33, 0x628c3b, 0x78a046, 0x4a311e, 0x634127, 0x73472e, 0x855835,
    ],
    rows: &[
        b"3234124432132343",
        b"4123232134113342",
        b"2340213242021310",
        b"0126141251026016",
        b"50.78501651475.8",
        b"76.8.607.605.6..",
        b".7....6...78....",
        b"................",
        b"................",
        b"................",
        b"................",
        b"................",
        b"................",
        b"................",
        b"................",
        b"................",
    ],
};

// Short spines stand out from the pale notches in each rib.
const CACTUS: Tile = Tile {
    colors: &[
        0x1c4215, 0x284f16, 0x345f1e, 0x3d7023, 0x507f30, 0x659236, 0x759e3b, 0x9cac4d, 0xb4bb69,
        0xe2deab,
    ],
    rows: &[
        b"1343014533542242",
        b"1342104433552192",
        b"2253205932542021",
        b"1293214228451132",
        b"1224124531352141",
        b"1243119432452153",
        b"1243112531593143",
        b"1243114532422143",
        b"1333014532462142",
        b"0292224593452233",
        b"2223115523452142",
        b"1333119532441852",
        b"2243212532353142",
        b"1143114528452242",
        b"1133014521353152",
        b"2333114542453042",
    ],
};

// The outer texel is hidden by the inset wall. Use it for spine tips.
const CROWN: Tile = Tile {
    colors: &[
        0x1c4215, 0x284f16, 0x345f1e, 0x3d7023, 0x507f30, 0x659236, 0x759e3b, 0x9cac4d, 0xb4bb69,
        0xe2deab,
    ],
    rows: &[
        b"0090009009000900",
        b"0233213443432130",
        b"9343213543332248",
        b"0224422544345430",
        b"0213342344343210",
        b"1232344444432120",
        b"9134234575634438",
        b"0244446747543350",
        b"0253354756544340",
        b"9343244554443328",
        b"0321323343432330",
        b"0233342433354420",
        b"0344423432342220",
        b"9223323444232338",
        b"0123214433321120",
        b"0080008008000800",
    ],
};

// Low contrast on cap skin. Cream pores show through below.
const CHESTNUT: Tile = Tile {
    colors: &[0x74533e, 0x835f45, 0x89664b, 0x916e50, 0x997455, 0x9e7c59],
    rows: &[
        b"2333355323333223",
        b"3333443323333233",
        b"4434423223523333",
        b"3423313322223222",
        b"4343443333223334",
        b"4433333333223343",
        b"5423322233233414",
        b"4422332333333444",
        b"3132333333334344",
        b"3523344333242233",
        b"3322344323512332",
        b"4323334443333333",
        b"4333323354433143",
        b"3333322343333333",
        b"3344330333322343",
        b"2333333223334433",
    ],
};

const SCARLET: Tile = Tile {
    colors: &[
        0x97171d, 0xa51e1b, 0xb5211d, 0xc02b24, 0xca302a, 0xcd5843, 0xe59786, 0xf2caba, 0xfae4d5,
        0xfff6ea,
    ],
    rows: &[
        b"2222211334432332",
        b"3222222234372333",
        b"3287222334322233",
        b"3396323222422232",
        b"2353322222322233",
        b"2333333282232232",
        b"3333433873332222",
        b"3323333533333973",
        b"7333344332223653",
        b"3333333333223333",
        b"2232333333233332",
        b"2333892233332332",
        b"3232663222322333",
        b"3222223223833233",
        b"4322222233532337",
        b"2222222333423333",
    ],
};

const GILLS: Tile = Tile {
    colors: &[0xac855c, 0xc49f71, 0xd5af7f, 0xddb988, 0xe1c295, 0xefcda1],
    rows: &[
        b"2244334344432123",
        b"3023344343422223",
        b"4152340454443233",
        b"3322343445310224",
        b"4433433334424223",
        b"3433333243342232",
        b"4433433233322234",
        b"3454433033533234",
        b"2233222142333333",
        b"3222322233332033",
        b"2331333334223153",
        b"4302345333223233",
        b"3253344443222322",
        b"2333454332112222",
        b"3334343331233223",
        b"3243332434432133",
    ],
};

const RIND: Tile = Tile {
    colors: &[0x4d6930, 0x698731, 0x7a9836, 0x8ea73b, 0x9db34b],
    rows: &[
        b"0321033113421133",
        b"0330133213410133",
        b"1330134023410133",
        b"1330134002420134",
        b"1340034002400233",
        b"1340033202400233",
        b"1331033202400133",
        b"0321133202300133",
        b"0320133002301133",
        b"0330033002301133",
        b"1330034013300133",
        b"1330134013300134",
        b"1330134013420234",
        b"0331134203420233",
        b"0231133203420233",
        b"0231033113421133",
    ],
};

const MELON_TOP: Tile = Tile {
    colors: &[
        0x4d6930, 0x698731, 0x7a9836, 0x8ea73b, 0x9db34b, 0x674426, 0xa07035,
    ],
    rows: &[
        b"0331033113421133",
        b"3022033113420230",
        b"3202034113400303",
        b"0331134113410033",
        b"1332113223201234",
        b"0233213233102332",
        b"2113321441133211",
        b"0011114554221100",
        b"3211324564223321",
        b"4333213442332343",
        b"0233134013321234",
        b"1310234013420133",
        b"1320134013421033",
        b"0301133013411302",
        b"3031233113410130",
        b"0331033113421133",
    ],
};

#[cfg(test)]
mod tests {
    use super::pixel;

    #[test]
    fn solid_natural_materials_cover_the_entire_face() {
        for id in [2, 3, 17, 81, 99, 100, 103] {
            for face in 0..3 {
                for y in 0..16 {
                    for x in 0..16 {
                        assert_eq!(
                            pixel(id, face, x, y)[3],
                            255,
                            "hole in {id}:{face} at {x},{y}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn grass_blends_into_the_surrounding_soil() {
        for x in 0..16 {
            let [red, green, ..] = pixel(2, 0, x, 0);
            assert!(green > red);
            for y in 0..16 {
                let dirt = pixel(3, 0, x, y);
                assert_eq!(pixel(2, 2, x, y), dirt);
                if y >= 8 {
                    assert_eq!(pixel(2, 0, x, y), dirt);
                }
            }
        }
    }
}
