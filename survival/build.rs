use std::{env, fmt::Write, fs, path::Path};

fn token(raw: &str) -> (u16, i16, u8) {
    let mut fields = raw.split(':');
    let id = fields.next().unwrap().parse().unwrap();
    let meta = fields.next().unwrap().parse().unwrap();
    let count = fields.next().unwrap().parse().unwrap();
    assert!(fields.next().is_none());
    (id, meta, count)
}

fn main() {
    // The pinned reference files only contain unquoted, comma-delimited fields.
    // Reject a schema change at build time rather than misreading a recipe.
    let mut generated = String::new();
    let base = Path::new("../docs/v1/reference");
    let content = base.join("content.csv");
    let recipes = base.join("recipes.csv");
    for path in [&content, &recipes] {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    generated.push_str("pub static ITEMS: &[ItemDef] = &[\n");
    for line in fs::read_to_string(content).unwrap().lines().skip(1) {
        let cols: [&str; 7] = line.split(',').collect::<Vec<_>>().try_into().unwrap();
        let [id, name, _, _, limit, wear, fuel] = cols;
        writeln!(
            generated,
            "ItemDef {{ id: {id}, name: {name:?}, limit: {limit}, wear: {wear}, fuel: {fuel} }},"
        )
        .unwrap();
    }
    generated.push_str("];\npub static RECIPES: &[Recipe] = &[\n");
    let mut furnace = String::from("pub static SMELTING: &[(u16, Stack)] = &[\n");
    for line in fs::read_to_string(recipes).unwrap().lines().skip(1) {
        let [_, kind, width, height, raw_output, _, raw_inputs, _]: [&str; 8] =
            line.split(',').collect::<Vec<_>>().try_into().unwrap();
        let (id, meta, count) = token(raw_output);
        let output = format!("Stack {{ id:{id}, meta:{meta}, count:{count} }}");
        if kind == "furnace" {
            writeln!(furnace, "({}, {output}),", token(raw_inputs).0).unwrap();
            continue;
        }
        let (width, height) = match kind {
            "shaped" => (width.parse::<u8>().unwrap(), height.parse::<u8>().unwrap()),
            "shapeless" => (0, 0),
            _ => panic!("unknown recipe kind {kind}"),
        };
        let inputs: Vec<_> = raw_inputs
            .split_whitespace()
            .filter(|v| !matches!(*v, "|" | "/" | "+"))
            .map(|v| {
                if v == "-" {
                    (0, 0)
                } else {
                    let (id, meta, _) = token(v);
                    // The launch matcher consumes one item from each occupied grid cell.
                    (id, meta)
                }
            })
            .collect();
        writeln!(
            generated,
            "Recipe {{ width:{width}, height:{height}, inputs:&{inputs:?}, output:{output} }},"
        )
        .unwrap();
    }
    generated.push_str("];\n");
    generated.push_str(&furnace);
    generated.push_str("];\n");
    fs::write(
        Path::new(&env::var_os("OUT_DIR").unwrap()).join("launch.rs"),
        generated,
    )
    .unwrap();
}
