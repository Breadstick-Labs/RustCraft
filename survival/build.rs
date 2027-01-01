mod catalog;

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
    let mut limits = BTreeMap::new();
    let mut profiles = catalog::Profiles::load();
    let mut revisions = catalog::revisions(&launch);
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
        let numeric = id.parse().unwrap();
        let update = revisions.remove(&numeric);
        let (name, limit, fuel) = if let Some(row) = update.as_ref() {
            assert_eq!(row.launch, name, "Wrong launch name for item {id}");
            (row.name.as_str(), row.limit, row.fuel)
        } else {
            (
                name,
                limit.parse::<u8>().unwrap(),
                fuel.parse::<u16>().unwrap(),
            )
        };
        limits.insert(numeric, limit);
        let profile = equipment.remove(&numeric);
        // Only surviving damage is stored. The upper bits belong to spells.
        assert!(
            (1..=64).contains(&limit) && wear <= 1 << 13 && (wear == 0 || limit == 1),
            "Invalid durability or stack limit for {id} ({name})"
        );
        assert_eq!(
            profile.is_some(),
            wear > 0,
            "Missing or unexpected equipment profile for {id} ({name})"
        );
        let profile = profile.as_deref().unwrap_or("Equipment::NONE");
        let semantics = profiles.take(numeric, wear != 0);
        writeln!(
            generated,
            "ItemDef {{ id: {id}, {semantics}, name: {name:?}, block_key: {block_key:?}, item_key: {item_key:?}, limit: {limit}, wear: {wear}, equipment: {profile}, fuel: {fuel} }},"
        )
        .unwrap();
    }
    assert!(revisions.is_empty(), "Unbound item updates");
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
    let header = "reference_row,type,width,height,output_id_meta_count,output_name,input_id_meta_count,input_names";
    for table in [&launch, &extra] {
        assert_eq!(table.lines().next(), Some(header));
        let mut keys = std::collections::BTreeSet::new();
        for line in table.lines().skip(1) {
            let (key, _) = line.split_once(',').unwrap();
            assert!(
                !key.is_empty()
                    && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                    && keys.insert(key),
                "Duplicate or invalid recipe key {key}"
            );
        }
    }
    let mut rows: Vec<_> = launch.lines().skip(1).map(|line| (line, true)).collect();
    for line in extra.lines().skip(1) {
        let key = line.split_once(',').unwrap().0;
        if let Some(row) = rows
            .iter_mut()
            .find(|(row, _)| row.split_once(',').unwrap().0 == key)
        {
            *row = (line, false);
        } else {
            rows.push((line, false));
        }
    }
    let mut smelts = Vec::new();
    let output = env::var_os("OUT_DIR").unwrap();
    let out = Path::new(&output);
    let mut groups = catalog::compile(out, &limits);
    for (line, historical) in rows {
        let [key, kind, width, height, raw_output, _, raw_inputs, _]: [&str; 8] =
            line.split(',').collect::<Vec<_>>().try_into().unwrap();
        let (id, meta, count) = token(raw_output);
        assert!(
            meta >= 0
                && limits
                    .get(&id)
                    .is_some_and(|&limit| (1..=limit).contains(&count)),
            "Unknown or oversized recipe output {raw_output}"
        );
        let output = format!("Stack {{ id:{id}, meta:{meta}, count:{count} }}");
        if kind == "furnace" {
            smelts.push(key);
            let (id, meta, count) = token(raw_inputs);
            assert!(
                limits.contains_key(&id) && meta >= -1,
                "Unknown furnace input {raw_inputs}"
            );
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
                    let (id, meta, count) = token(v);
                    assert!(
                        limits.contains_key(&id) && meta >= -1 && count > 0,
                        "Invalid ingredient {v}"
                    );
                    // Four launch compression rows repeat the total quantity
                    // in every cell. Current rows spend one piece per cell.
                    assert!(historical || count == 1, "One ingredient per cell in {key}");
                    (id, meta)
                }
            })
            .collect();
        assert!(
            inputs.iter().any(|&(id, _)| id != 0),
            "Empty recipe for {raw_output}"
        );
        if kind == "shaped" {
            assert!((1..=3).contains(&width) && (1..=3).contains(&height));
            assert_eq!(
                inputs.len(),
                usize::from(width * height),
                "Wrong recipe size for {raw_output}"
            );
        } else {
            assert!(inputs.len() <= 9, "Too many ingredients for {raw_output}");
        }
        let alternatives = groups.take(key, &inputs);
        writeln!(
            generated,
            "Recipe {{ key:RecipeKey({key:?}), width:{width}, height:{height}, inputs:&{inputs:?}, groups:&{alternatives:?}, output:{output} }},"
        )
        .unwrap();
    }
    generated.push_str("];\n");
    writeln!(
        generated,
        "pub static SMELTING_KEYS: &[&str] = &{smelts:?};"
    )
    .unwrap();
    generated.push_str(&furnace);
    generated.push_str("];\n");
    groups.finish();
    profiles.finish(&mut generated);
    fs::write(out.join("launch.rs"), generated).unwrap();
}
