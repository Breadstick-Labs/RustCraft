use std::{collections::BTreeMap, env, fmt::Write, fs, path::Path};

fn token(raw: &str) -> (u16, i16, u8) {
    let mut fields = raw.split(':');
    let id = fields.next().unwrap().parse().unwrap();
    let meta = fields.next().unwrap().parse().unwrap();
    let count = fields.next().unwrap().parse().unwrap();
    assert!(fields.next().is_none());
    (id, meta, count)
}

fn profiles(path: &Path) -> BTreeMap<u16, String> {
    let text = fs::read_to_string(path).unwrap();
    let mut lines = text.lines();
    assert_eq!(
        lines.next(),
        Some("id,kind,tier,speed,block_cost,hit_cost,use_cost,armor")
    );
    let mut profiles = BTreeMap::new();
    for line in lines {
        let [id, kind, tier, speed, block, hit, action, armor]: [&str; 8] =
            line.split(',').collect::<Vec<_>>().try_into().unwrap();
        let id = id.parse::<u16>().unwrap();
        let [tier, speed, block, hit, action, armor] =
            [tier, speed, block, hit, action, armor].map(|s| s.parse::<u8>().unwrap());
        // Only a variant name goes into the generated Rust. The compiler
        // also checks it against the actual EquipmentKind enum.
        assert!(
            !kind.is_empty() && kind != "None" && kind.bytes().all(|b| b.is_ascii_alphabetic()),
            "Invalid equipment kind for {id}"
        );
        let wearable = matches!(kind, "Helmet" | "Chestplate" | "Leggings" | "Boots");
        assert!(
            speed > 0 && (armor > 0) == wearable && armor <= 20,
            "Invalid speed or protection for {id}"
        );
        let profile = format!(
            "Equipment {{ kind: EquipmentKind::{kind}, tier: {tier}, speed: {speed}, \
             block_cost: {block}, hit_cost: {hit}, use_cost: {action}, armor: {armor} }}"
        );
        assert!(
            profiles.insert(id, profile).is_none(),
            "Duplicate equipment ID {id}"
        );
    }
    profiles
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
    let gear = Path::new("equipment.csv");
    let mut equipment = profiles(gear);
    for path in [
        content.as_path(),
        recipes.as_path(),
        additions,
        workshop,
        gear,
    ] {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    generated.push_str("pub static ITEMS: &[ItemDef] = &[\n");
    let launch = fs::read_to_string(content).unwrap();
    let extra = fs::read_to_string(additions).unwrap();
    assert_eq!(
        launch.lines().next(),
        Some(
            "id,reference_name,block_key,item_key_at_metadata_zero,max_stack,max_damage_value,fuel_ticks"
        )
    );
    assert_eq!(
        extra.lines().next(),
        Some("id,name,block_key,item_key,max_stack,max_damage_value,fuel_ticks")
    );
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
        let [id, name, block, item, limit, wear, fuel] = cols;
        let block_key = (!block.is_empty()).then_some(block);
        let item_key = (!item.is_empty()).then_some(item);
        assert!(
            !name.is_empty() && (item_key.is_some() || block_key.is_some()),
            "Missing item identity for {id}"
        );
        let wear = wear.parse::<u16>().unwrap();
        // The launch file records single doors. New worlds craft three
        // portable wooden doors at once. ID 64 remains the historic block.
        let limit = if id == "324" {
            64
        } else {
            limit.parse::<u8>().unwrap()
        };
        let profile = equipment.remove(&id.parse().unwrap());
        // Only surviving damage is stored. The upper bits belong to spells.
        assert!(
            limit > 0 && wear <= 1 << 13 && (wear == 0 || limit == 1),
            "Invalid durability or stack limit for {id} ({name})"
        );
        assert_eq!(
            profile.is_some(),
            wear > 0,
            "Missing or unexpected equipment profile for {id} ({name})"
        );
        let profile = profile.as_deref().unwrap_or("Equipment::NONE");
        // Two full wool blocks fire one furnace operation. The launch
        // manifest predates wool fuel and remains a save reference.
        let fuel = match id {
            "35" => "100",
            "324" => "200",
            _ => fuel,
        };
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
            "ItemDef {{ id: {id}, name: {name:?}, block_key: {block_key:?}, item_key: {item_key:?}, limit: {limit}, wear: {wear}, equipment: {profile}, fuel: {fuel} }},"
        )
        .unwrap();
    }
    assert!(
        equipment.is_empty(),
        "Unknown equipment IDs: {:?}",
        equipment.keys()
    );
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
