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
    let additions = Path::new("content.csv");
    let workshop = Path::new("recipes.csv");
    for path in [content.as_path(), recipes.as_path(), additions, workshop] {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    generated.push_str("pub static ITEMS: &[ItemDef] = &[\n");
    let launch = fs::read_to_string(content).unwrap();
    let extra = fs::read_to_string(additions).unwrap();
    let mut definitions: Vec<_> = launch
        .lines()
        .skip(1)
        .chain(extra.lines().skip(1))
        .collect();
    let id = |line: &&str| line.split_once(',').unwrap().0.parse::<u16>().unwrap();
    definitions.sort_by_key(id);
    assert!(
        definitions
            .windows(2)
            .all(|rows| id(&rows[0]) < id(&rows[1])),
        "Duplicate item ID"
    );
    for line in definitions {
        let cols: [&str; 7] = line.split(',').collect::<Vec<_>>().try_into().unwrap();
        let [id, name, _, _, limit, wear, fuel] = cols;
        // Two full wool blocks fire one furnace operation. The launch
        // manifest predates wool fuel and remains a save reference.
        let fuel = if id == "35" { "100" } else { fuel };
        // Keep the historical rows intact. Journals and text clients read the
        // base name directly, so distinguish these blocks before formatting.
        let name = match (id, name) {
            ("67", "Stone Stairs") => "Cobblestone Stairs",
            ("112", "Nether Brick") => "Nether Bricks",
            ("349", "Raw Fish") => "Raw Cod",
            ("350", "Cooked Fish") => "Cooked Cod",
            _ => name,
        };
        writeln!(
            generated,
            "ItemDef {{ id: {id}, name: {name:?}, limit: {limit}, wear: {wear}, fuel: {fuel} }},"
        )
        .unwrap();
    }
    generated.push_str("];\npub static RECIPES: &[Recipe] = &[\n");
    let mut furnace = String::from("pub static SMELTING: &[(Ingredient, Stack)] = &[\n");
    // Reuse a reference row to refine a launch recipe in place. For example,
    // C137 now requires oak. Keep the historical CSV and recipe order intact.
    let launch = fs::read_to_string(recipes).unwrap();
    let extra = fs::read_to_string(workshop).unwrap();
    let mut rows: Vec<_> = launch.lines().skip(1).collect();
    for line in extra.lines().skip(1) {
        let key = line.split_once(',').unwrap().0;
        if let Some(row) = rows
            .iter_mut()
            .find(|row| row.split_once(',').unwrap().0 == key)
        {
            *row = line;
        } else {
            rows.push(line);
        }
    }
    for line in rows {
        let [_, kind, width, height, raw_output, _, raw_inputs, _]: [&str; 8] =
            line.split(',').collect::<Vec<_>>().try_into().unwrap();
        let (id, meta, count) = token(raw_output);
        let output = format!("Stack {{ id:{id}, meta:{meta}, count:{count} }}");
        if kind == "furnace" {
            let (id, meta, count) = token(raw_inputs);
            assert_eq!(count, 1, "Furnaces consume one input");
            writeln!(furnace, "(Ingredient::smelting({id}, {meta}), {output}),").unwrap();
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
