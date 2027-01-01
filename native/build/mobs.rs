//! Bind named box nets to stable, disjoint pages. Textures are packaged
//! in the executable for desktop, Studio and wasm. No runtime file lookup
//! is needed for a built-in look.
use crate::{
    address::{BoxKey, STRIDE},
    codec,
};
use image::RgbaImage;
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    fmt::Write,
    fs,
    path::{Path, PathBuf},
    str::FromStr,
};

struct Part {
    name: String,
    key: BoxKey,
    uv: [u16; 2],
    size: [u8; 3],
    tint: bool,
}

const HEADER: &str = "skin,part,joint,cx,cy,cz,sx,sy,sz,marks,u,v,width,height,depth,mode";

fn number<T: FromStr>(v: &str) -> Result<T, String> {
    v.parse().map_err(|_| format!("bad number {v}"))
}

fn ident(v: &str) -> bool {
    v.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
        && v.len() <= 64
        && v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn parse(line: &str) -> Result<(&str, Part), String> {
    let values = line.split(',').collect::<Vec<_>>();
    let [
        skin,
        name,
        joint,
        cx,
        cy,
        cz,
        sx,
        sy,
        sz,
        marks,
        u,
        v,
        w,
        h,
        d,
        mode,
    ] = values.as_slice()
    else {
        return Err("expected 16 fields".into());
    };
    if !ident(skin) || !ident(name) {
        return Err("expected ASCII part and skin identifiers".into());
    }
    let mut faces = [0; 6];
    if marks.len() != 12 || !marks.bytes().all(|v| v.is_ascii_hexdigit()) {
        return Err("expected six marking bytes".into());
    }
    for (i, m) in faces.iter_mut().enumerate() {
        *m = u8::from_str_radix(&marks[2 * i..2 * i + 2], 16).unwrap();
    }
    let part = Part {
        name: (*name).to_owned(),
        key: BoxKey {
            center: [number(cx)?, number(cy)?, number(cz)?],
            extent: [number(sx)?, number(sy)?, number(sz)?],
            joint: number(joint)?,
            faces,
        },
        uv: [number(u)?, number(v)?],
        size: [number(w)?, number(h)?, number(d)?],
        tint: match *mode {
            "fixed" => false,
            "tint" => true,
            _ => return Err("expected fixed or tint".into()),
        },
    };
    if part.size.contains(&0) || part.key.extent.contains(&0) {
        return Err("zero width, height or depth".into());
    }
    Ok((skin, part))
}

fn layout(path: &Path) -> Result<BTreeMap<String, Vec<Part>>, String> {
    let data = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut lines = data.lines();
    if lines.next() != Some(HEADER) {
        return Err(format!("expected header {HEADER}"));
    }
    let mut skins = BTreeMap::<String, Vec<Part>>::new();
    for (index, line) in lines.enumerate() {
        if index >= 16384 {
            return Err("too many parts".into());
        }
        let (key, part) = parse(line).map_err(|e| format!("line {}: {e}", index + 2))?;
        skins.entry(key.into()).or_default().push(part);
    }
    if skins.is_empty() || skins.len() > 256 {
        return Err("expected 1..256 skins".into());
    }
    Ok(skins)
}

fn check(skin: &RgbaImage, parts: &[Part], dragon: bool) -> Result<bool, String> {
    let mut cutouts = false;
    let (width, height) = skin.dimensions();
    let mut used = vec![false; (width * height) as usize];
    let mut names = BTreeSet::new();
    let mut keys = BTreeSet::new();
    for p in parts {
        if !names.insert(&p.name) || !keys.insert(p.key) {
            return Err(format!("duplicate part or address {}", p.name));
        }
        let [x, y] = p.uv.map(u32::from);
        let [w, h, d] = p.size.map(u32::from);
        let right = x + 2 * (w + d);
        let bottom = y + d + h;
        if right > width || bottom > height {
            return Err(format!("{} extends outside {width}×{height}", p.name));
        }
        let sail = dragon && p.key.center[1] == 2;
        let mut covered = false;
        let mut tinted = false;
        for j in y..bottom {
            for i in x..right {
                if std::mem::replace(&mut used[(j * width + i) as usize], true) {
                    return Err(format!("overlap at ({i},{j}) in {}", p.name));
                }
                if codec::mapped([i - x, j - y], [w, h, d], sail) {
                    let material = skin[(i, j)][3];
                    let opaque = material != 0;
                    tinted |= material & codec::TINT != 0;
                    covered |= opaque;
                    cutouts |= !opaque;
                }
            }
        }
        if !covered {
            return Err(format!("{} is fully transparent", p.name));
        }
        // A dyeable part can mix fixed and tinted paint. A shifted mask
        // must not spill onto fixed parts or miss a dyeable part entirely.
        if p.tint != tinted {
            let reason = if p.tint {
                "tint part has no tinted paint"
            } else {
                "fixed part has tinted paint"
            };
            return Err(format!("{}: {reason}", p.name));
        }
    }
    Ok(cutouts)
}

struct Sheet {
    cutouts: bool,
    key: String,
    parts: Vec<Part>,
    pixels: RgbaImage,
    origin: [u32; 2],
}

fn collect(source: &Path) -> Result<Vec<Sheet>, String> {
    let mut expected = BTreeSet::from([source.join("parts.csv")]);
    let mut sheets = Vec::new();
    for (key, mut parts) in layout(&source.join("parts.csv"))? {
        let mut pixels = None::<RgbaImage>;
        for &layer in codec::MATERIALS {
            let path = source.join(format!("{key}{layer}.png"));
            if (layer == ".coat" || layer == ".mask" && !parts.iter().any(|p| p.tint))
                && !path.exists()
            {
                continue;
            }
            let data = codec::read(&path, pixels.as_ref().map(RgbaImage::dimensions))
                .map_err(|e| format!("{}: {e}", path.display()))?;
            let page = pixels.get_or_insert_with(|| RgbaImage::new(data.width(), data.height()));
            codec::apply(page, [0, 0], layer, &data)
                .map_err(|e| format!("{}: {e}", path.display()))?;
            expected.insert(path);
        }
        let pixels = pixels.unwrap();
        let cutouts = check(&pixels, &parts, key == "Dragon").map_err(|e| format!("{key}: {e}"))?;
        parts.sort_by_key(|p| p.key.bytes());
        if key == "Dragon" {
            for (i, p) in parts.iter().enumerate() {
                let [ordinal, shape, reserved] = p.key.center;
                if i > 254
                    || ordinal != i as i16 + 1
                    || !(0..=2).contains(&shape)
                    || reserved != 0
                    || p.key.joint > 7
                {
                    return Err(format!(
                        "{}: expected ordered dragon part 1..255, shape 0..2 and group 0..7",
                        p.name
                    ));
                }
            }
        }
        sheets.push(Sheet {
            cutouts,
            key,
            parts,
            pixels,
            origin: [0, 0],
        });
    }
    for entry in fs::read_dir(source).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path
            .file_name()
            .is_some_and(|v| v.to_string_lossy().starts_with('.'))
        {
            continue;
        }
        if !expected.contains(&path) {
            return Err(format!("unclaimed source {}", path.display()));
        }
    }
    Ok(sheets)
}

// Stable skyline packing with a name tie-break for equal-sized pages.
// Reserve a single row for the shared palette and projectile ink.
fn pack(sheets: &mut [Sheet]) -> Result<u32, String> {
    sheets.sort_by_key(|s| std::cmp::Reverse((s.pixels.height(), s.pixels.width())));
    let mut skyline = [1; codec::SIDE as usize];
    for sheet in sheets.iter_mut() {
        let (w, h) = sheet.pixels.dimensions();
        let (v, u) = (0..=codec::SIDE - w)
            .step_by(8)
            .map(|x| {
                let y = *skyline[x as usize..(x + w) as usize].iter().max().unwrap();
                (y, x)
            })
            .min()
            .unwrap();
        if v + h > codec::SIDE {
            return Err(format!("{} exceeds the 2048² page budget", sheet.key));
        }
        sheet.origin = [u, v];
        skyline[u as usize..(u + w) as usize].fill(v + h);
    }
    sheets.sort_by(|a, b| a.key.cmp(&b.key));
    Ok(*skyline.iter().max().unwrap())
}

fn bake_one(source: &Path, out: &Path, name: &str) -> Result<(String, u32, Vec<String>), String> {
    let mut sheets = collect(&source.join(name))?;
    let height = pack(&mut sheets)?;
    let mut atlas = RgbaImage::new(codec::SIDE, height);
    for (i, &ink) in crate::reef::INKS.iter().enumerate() {
        let [_, r, g, b] = ink.to_be_bytes();
        atlas.put_pixel(i as u32, 0, image::Rgba([r, g, b, 255]));
    }
    let mut slots = Vec::new();
    let mut index = String::new();
    let mut keys = Vec::new();
    writeln!(index,"static {}: Catalog = Catalog {{ png:include_bytes!(\"{name}.png\"), slots:OnceLock::new(), compressed:include_bytes!(\"{name}.bin\"), skins:&[",name.to_uppercase()).unwrap();
    for sheet in sheets {
        let [u, v] = sheet.origin;
        let (width, height) = sheet.pixels.dimensions();
        image::imageops::replace(&mut atlas, &sheet.pixels, u.into(), v.into());
        let begin = slots.len();
        for part in sheet.parts {
            slots.extend(part.key.bytes());
            for coord in [part.uv[0] + u as u16, part.uv[1] + v as u16] {
                slots.extend(coord.to_le_bytes());
            }
            slots.extend(part.size);
            slots.push(u8::from(part.tint));
        }
        assert_eq!(slots.len() % STRIDE, 0);
        writeln!(
            index,
            "Skin {{ name:\"{}\", origin:[{u},{v}], size:({width},{height}), cutouts:{}, slots:{begin}..{} }},",
            sheet.key,
            sheet.cutouts,
            slots.len()
        )
        .unwrap();
        keys.push(sheet.key);
    }
    index.push_str("]};\n");
    // Static box records have long repeated fields. Keep them compressed in
    // the executable and decode once per selected look.
    use std::io::Write as _;
    let output = fs::File::create(out.join(format!("{name}.bin"))).map_err(|e| e.to_string())?;
    let mut compressed = flate2::write::ZlibEncoder::new(output, flate2::Compression::best());
    compressed.write_all(&slots).map_err(|e| e.to_string())?;
    compressed.finish().map_err(|e| e.to_string())?;
    use image::{
        ImageEncoder,
        codecs::png::{CompressionType, FilterType, PngEncoder},
    };
    let file = fs::File::create(out.join(format!("{name}.png"))).map_err(|e| e.to_string())?;
    PngEncoder::new_with_quality(file, CompressionType::Best, FilterType::NoFilter)
        .write_image(
            atlas.as_raw(),
            atlas.width(),
            atlas.height(),
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|e| e.to_string())?;
    Ok((index, height, keys))
}

pub fn bake() -> Result<(), String> {
    let source = Path::new("assets/mobs");
    println!("cargo:rerun-if-changed={}", source.display());
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let (classic, height, inventory) = bake_one(source, &out, "classic")?;
    validate_manifest(source, &inventory)?;
    fs::write(
        out.join("mobs.rs"),
        format!("pub(crate) const PAGE_HEIGHT:u32={};\n{classic}", height),
    )
    .map_err(|e| e.to_string())
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    schema: u32,
    units_per_block: u32,
    uv_fraction: u32,
    page_width: u32,
    looks: Vec<String>,
    layers: Vec<String>,
    families: Vec<Family>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Family {
    classic: u8,
    skins: Vec<String>,
}

fn validate_manifest(source: &Path, inventory: &[String]) -> Result<(), String> {
    let path = source.join("manifest.json");
    let text = fs::read(&path).map_err(|e| e.to_string())?;
    let manifest: Manifest =
        serde_json::from_slice(&text).map_err(|e| format!("manifest.json: {e}"))?;
    if manifest.schema != 1
        || manifest.units_per_block != 32
        || manifest.uv_fraction != 16
        || manifest.page_width != codec::SIDE
        || manifest.looks != ["classic"]
        || manifest.layers.as_slice() != codec::MATERIALS
    {
        return Err(
            "unsupported mob manifest, expected schema 1, 32 units per block and 1/16 texels"
                .into(),
        );
    }
    let mut skins = BTreeSet::new();
    for family in manifest.families {
        if !(1..=64).contains(&family.classic) || family.skins.is_empty() {
            return Err(
                "each mob family needs skins and a density of 1..64 texels per block".into(),
            );
        }
        for name in family.skins {
            if !skins.insert(name.clone()) {
                return Err(format!("duplicate mob skin {name}"));
            }
        }
    }
    let source = inventory.iter().cloned().collect::<BTreeSet<_>>();
    if skins != source {
        return Err(format!(
            "mob skin inventory differs from manifest: {:?}",
            skins.symmetric_difference(&source).collect::<Vec<_>>()
        ));
    }
    Ok(())
}
