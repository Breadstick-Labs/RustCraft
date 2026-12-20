//! Bind the material data to the voxel registry during compilation.
use std::{env, fmt::Write, fs, path::PathBuf};

fn main() {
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
