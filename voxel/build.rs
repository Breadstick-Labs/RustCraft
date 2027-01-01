//! Bind the material data to the voxel registry during compilation.
use std::{env, fmt::Write, fs, path::PathBuf};

fn main() {
    write_boards();
    write_saved_states();
    println!("cargo:rerun-if-changed=garden.csv");
    let data = fs::read_to_string("garden.csv").expect("read garden materials");
    let mut lines = data.lines();
    assert_eq!(
        lines.next(),
        Some("id,block,hardness_x100,tool,burns,drop,map_color,sound")
    );
    let mut checks = String::new();
    let mut table = String::new();
    for (index, line) in lines.enumerate() {
        let fields: Vec<_> = line.split(',').collect();
        let [id, block, hardness, tool, burns, drop, color, sound] = fields.as_slice() else {
            panic!("garden.csv row {} must have eight fields", index + 2)
        };
        let id: u16 = id.parse().expect("garden id");
        let hardness: u16 = hardness.parse().expect("garden hardness");
        let burns: bool = burns.parse().expect("garden flammability");
        for name in [block, tool, drop, color, sound] {
            assert!(
                !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphabetic()),
                "invalid garden symbol {name}"
            );
        }
        // Rust also checks each spelling, ID, and position against the saved block enum.
        writeln!(
            checks,
            "assert!({id} - FIRST == {index}); assert!(Block::{block}.launch_id() == {id});"
        )
        .unwrap();
        writeln!(table, "GardenMaterial {{ base: Block::{block}, hardness: {hardness}, tool: GardenTool::{tool}, burns: {burns}, drop: GardenDrop::{drop}, map_color: crate::maps::GardenColor::{color}, sound: GardenSound::{sound} }},").unwrap();
    }
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("garden.rs");
    fs::write(
        output,
        format!(
            "const _: () = {{ {checks} }};\nstatic MATERIALS: [GardenMaterial; COUNT] = [{table}];"
        ),
    )
    .expect("write garden materials");
}

// One slot per saved pose. These lists are a file format: never reorder,
// and put later materials after the entire group in block.rs.

const WOODS: [&str; 13] = [
    "Oak", "Spruce", "Birch", "Jungle", "Acacia", "DarkOak", "Mangrove", "Cherry", "PaleOak",
    "Poplar", "Crimson", "Warped", "Bamboo",
];
const TURNS: [&str; 16] = [
    "S", "Ssw", "Sw", "Wsw", "W", "Wnw", "Nw", "Nnw", "N", "Nne", "Ne", "Ene", "E", "Ese", "Se",
    "Sse",
];
const WALL: [&str; 4] = ["N", "E", "S", "W"];

// The first dry block is also the canonical material. The oak post and
// oak wall board already have IDs, so only emit their other poses here.
fn append(out: &mut String, name: &str, id: Option<u16>, mounts: &[&str], directions: &[&str]) {
    let mut names = Vec::new();
    for kind in WOODS {
        for mount in mounts {
            for (i, turn) in directions.iter().enumerate() {
                let angle = if i == 0 { "" } else { turn };
                let pose = format!("{kind}{mount}{angle}");
                names.push(pose.clone());
                names.push(format!("Wet{pose}"));
            }
        }
    }
    if let Some(id) = id {
        assert_eq!(names[0], name);
        writeln!(out, "{name} = {id} => [];").unwrap();
    }
    write!(out, "{} = {name} => [{}]", names[1], names[2..].join(",")).unwrap();
}

// Low bits select the eight finishes. Then come swing, half, horizontal
// facing, hinge/power and power/water. Keep this order when adding families.
fn append_hinges(out: &mut String) {
    const FINISH: [&str; 8] = [
        "",
        "Exposed",
        "Weathered",
        "Oxidized",
        "Waxed",
        "WaxedExposed",
        "WaxedWeathered",
        "WaxedOxidized",
    ];
    for (id, family) in [(228, "CopperDoor"), (229, "CopperTrapdoor")] {
        let mut poses = Vec::new();
        for column in 0..64 {
            let mut prefix = String::new();
            if id == 229 && column & 32 != 0 {
                prefix.push_str("Wet");
            }
            if column & (if id == 228 { 32 } else { 16 }) != 0 {
                prefix.push_str("Powered");
            }
            if id == 228 && column & 16 != 0 {
                prefix.push_str("Right");
            }
            if column & 2 != 0 {
                prefix.push_str("Upper");
            }
            if column & 1 != 0 {
                prefix.push_str("Open");
            }
            let turn = ["", "East", "South", "West"][column / 4 % 4];
            let names = FINISH.map(|finish| format!("{prefix}{finish}{family}{turn}"));
            if column == 0 {
                assert_eq!(names[0], family);
                writeln!(out, "{family} = {id} => [{}];", names[1..].join(",")).unwrap();
            } else {
                poses.push(format!(
                    "{} = {family} => [{}]",
                    names[0],
                    names[1..].join(",")
                ));
            }
        }
        writeln!(out, "{};", poses.join(",")).unwrap();
    }
}

// Each banner has one item and twenty consecutive terrain states. The
// canonical state faces south, then fifteen turns, then four wall mounts.
fn append_banners(out: &mut String) {
    const COLORS: [&str; 16] = [
        "White",
        "Orange",
        "Magenta",
        "LightBlue",
        "Yellow",
        "Lime",
        "Pink",
        "Gray",
        "LightGray",
        "Cyan",
        "Purple",
        "Blue",
        "Brown",
        "Green",
        "Red",
        "Black",
    ];
    for (color, name) in COLORS.iter().enumerate() {
        let poses = TURNS[1..]
            .iter()
            .map(|turn| format!("{name}Banner{turn}"))
            .chain(WALL.map(|turn| format!("{name}WallBanner{turn}")))
            .collect::<Vec<_>>();
        writeln!(out, "{name}Banner = {} => [];", 4257 + color).unwrap();
        writeln!(
            out,
            "{} = {name}Banner => [{}];",
            poses[0],
            poses[1..].join(",")
        )
        .unwrap();
    }
}

fn write_boards() {
    println!("cargo:rerun-if-changed=build.rs");
    let mut out = String::from(
        "macro_rules! with_boards {
            ({ $($prior:tt)* } { $($after_boards:tt)* } { $($after_hinges:tt)* } { $($after_banners:tt)* } { $($after_pots:tt)* } $($later:tt)*) => { materials! { $($prior)*
              IronChain = 214 => [];
              WetIronChain = IronChain => [IronChainX, WetIronChainX, IronChainZ, WetIronChainZ];",
    );
    append(
        &mut out,
        "OakHangingSign",
        Some(212),
        &["HangingSign", "TiedHangingSign"],
        &TURNS,
    );
    out.push(';');
    append(
        &mut out,
        "OakWallHangingSign",
        Some(213),
        &["WallHangingSign"],
        &WALL,
    );
    out.push(',');
    append(&mut out, "StandingSign", None, &["Sign"], &TURNS);
    out.push(',');
    append(&mut out, "WallSign", None, &["WallSign"], &WALL);
    out.push_str("; $($after_boards)*");
    append_hinges(&mut out);
    out.push_str(" $($after_hinges)*");
    append_banners(&mut out);
    out.push_str(" $($after_banners)*");
    // Runtime storage poses follow the entire historical palette. Only
    // the empty, north-facing item belongs in the inventory palette.
    for (family, id, count) in [("ChiseledBookshelf", 4327, 256), ("DecoratedPot", 4328, 16)] {
        writeln!(out, "{family} = {id} => [];").unwrap();
        let rest = (2..count)
            .map(|i| format!("{family}Pose{i}"))
            .collect::<Vec<_>>();
        writeln!(out, "{family}Pose1 = {family} => [{}];", rest.join(",")).unwrap();
    }
    out.push_str(" $($after_pots)*");
    // Each species has four turns, five chain poses, then the same wet.
    for (i, wood) in WOODS.iter().enumerate() {
        let family = format!("{wood}Shelf");
        writeln!(out, "{family} = {} => [];", 4354 + i).unwrap();
        let rest = (2..40)
            .map(|i| format!("{family}Pose{i}"))
            .collect::<Vec<_>>();
        writeln!(out, "{family}Pose1 = {family} => [{}];", rest.join(",")).unwrap();
    }
    out.push_str(" $($later)* } }; }");
    fs::write(
        std::path::Path::new(&env::var_os("OUT_DIR").unwrap()).join("boards.rs"),
        out,
    )
    .unwrap();
}

// The row number in this table is the RCVOXEL state number. Extend the
// table at the end. Never derive old IDs from today's enum discriminants.
fn write_saved_states() {
    const FILE: &str = "registry/states-v1.txt";
    println!("cargo:rerun-if-changed={FILE}");
    let source = fs::read_to_string(FILE).expect("read saved state registry");
    let mut names = std::collections::BTreeSet::new();
    let mut table = String::from("const BY_ID: &[Block] = &[");
    for name in source.lines() {
        assert!(
            !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'),
            "invalid saved state key {name}"
        );
        assert!(names.insert(name), "duplicate saved state {name}");
        writeln!(table, "Block::{name},").unwrap();
    }
    table.push_str("];");
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("saved_states.rs"),
        table,
    )
    .expect("write saved state registry");
}
