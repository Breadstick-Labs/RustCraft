//! Bind Creative placements and stonecutter recipes to exact stack variants.
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    fs,
    path::Path,
};

type Pair = (u16, u16);

pub(super) fn compile(out: &Path, limits: &BTreeMap<u16, u8>) {
    println!("cargo:rerun-if-changed=variants.csv");
    println!("cargo:rerun-if-changed=stonecutting.csv");
    let source = fs::read_to_string("variants.csv").unwrap();
    let mut rows = source.lines();
    assert_eq!(rows.next(), Some("slot,id,meta,key,variant_name"));
    let mut stacks = BTreeMap::new();
    let mut seen = BTreeSet::new();
    let mut palette = Vec::new();
    let mut keys = Vec::new();
    let mut labels = String::new();
    let mut identity = String::new();
    for row in rows {
        let [slot, id, meta, key, name]: [&str; 5] =
            row.split(',').collect::<Vec<_>>().try_into().unwrap();
        let stack: Pair = (id.parse().unwrap(), meta.parse().unwrap());
        assert!(limits.contains_key(&stack.0), "Unknown item {id} for {key}");
        assert!(
            !key.is_empty()
                && key
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'),
            "Invalid variant key in slot {slot}"
        );
        assert!(seen.insert(stack), "Duplicate variant {stack:?}");
        assert!(stacks.insert(key, stack).is_none(), "Duplicate key {key}");
        // Blank slots describe nonselectable variants. CreativeSlot travels
        // over the wire, so check every occupied index in source order.
        if !slot.is_empty() {
            assert_eq!(
                usize::from(slot.parse::<u16>().unwrap()),
                palette.len(),
                "Unexpected Creative slot for {key}"
            );
            palette.push(stack);
            keys.push(key);
        }
        writeln!(identity, "{stack:?} => Some({key:?}),").unwrap();
        if !name.is_empty() {
            assert_eq!(name.trim(), name, "Extra whitespace in the name of {key}");
            writeln!(labels, "{stack:?} => Some({name:?}),").unwrap();
        }
    }
    assert!(!palette.is_empty());
    // Include non-menu forms. Their keys still identify items on disk and on the wire.
    let variants: Vec<_> = stacks.iter().map(|(&k, &v)| (k, v)).collect();
    let data = format!(
        "pub const VARIANTS: &[(&str, (u16,u16))] = &{variants:?};\n\
         pub const PALETTE: &[(u16,u16)] = &{palette:?};\n\
         const KEYS: &[&str] = &{keys:?};\n\
         pub(crate) fn variant_key(id: u16, meta: u64) -> Option<&'static str> {{\n\
         match (id,meta) {{\n{identity}_ => None }}\n}}\n\
         pub(crate) fn variant(id: u16, meta: u64) -> Option<&'static str> {{\n\
         match (id,meta) {{\n{labels}_ => None }}\n}}\n"
    );
    fs::write(out.join("creative.rs"), data).unwrap();

    formulas(out, &stacks);
    let cuts = fs::read_to_string("stonecutting.csv").unwrap();
    let mut rows = cuts.lines();
    assert_eq!(rows.next(), Some("input,output,count"));
    let mut recipes: BTreeMap<Pair, Vec<(Pair, u8)>> = BTreeMap::new();
    let resolve = |key: &str| {
        *stacks
            .get(key)
            .unwrap_or_else(|| panic!("Unknown stonecutter key {key}"))
    };
    for line in rows {
        let [input, output, count]: [&str; 3] =
            line.split(',').collect::<Vec<_>>().try_into().unwrap();
        let from = resolve(input);
        let to = resolve(output);
        let count = count.parse::<u8>().unwrap();
        assert!(
            from != to && (1..=limits[&to.0]).contains(&count),
            "Invalid cut {line}"
        );
        let choices = recipes.entry(from).or_default();
        assert!(
            !choices.iter().any(|&(key, _)| key == to),
            "Duplicate cut {line}"
        );
        choices.push((to, count));
    }
    assert!(!recipes.is_empty());
    let mut table =
        String::from("fn cuts(id: u16, meta: u64) -> &'static [Stack] {\nmatch (id, meta) {\n");
    // Keep choices in menu order. The game, server and Studio use a static
    // slice with no CSV parsing or string matching on the interaction path.
    for (from, choices) in recipes {
        writeln!(table, "{from:?} => &[").unwrap();
        for ((id, meta), count) in choices {
            writeln!(table, "Stack {{ id: {id}, meta: {meta}, count: {count} }},").unwrap();
        }
        table.push_str("],\n");
    }
    table.push_str("_ => &[] } }\n");
    fs::write(out.join("cuts.rs"), table).unwrap();
}

// Each bottle has one primary Creative slot. A saved stack may also use
// a historical spelling of that slot's metadata, but never a different form.
fn formulas(out: &Path, stacks: &BTreeMap<&str, Pair>) {
    println!("cargo:rerun-if-changed=formulas.csv");
    let source = fs::read_to_string("formulas.csv").unwrap();
    let mut rows = source.lines();
    assert_eq!(
        rows.next(),
        Some("index,key,kind,grade,ticks,amplifier,drink_aliases,splash_aliases")
    );
    let mut table = String::new();
    let mut keys = BTreeSet::new();
    let mut grades = BTreeSet::new();
    let mut codes = BTreeSet::new();
    let mut ids = Vec::new();
    let mut reader = String::new();

    for (index, line) in rows.enumerate() {
        let [position, key, kind, grade, ticks, amp, drink, splash]: [&str; 8] =
            line.split(',').collect::<Vec<_>>().try_into().unwrap();
        assert_eq!(
            position.parse::<usize>().unwrap(),
            index,
            "Unexpected formula index for {key}"
        );
        assert!(
            index < usize::from(u8::MAX),
            "Too many persisted formula IDs"
        );
        assert!(
            keys.insert(key) && grades.insert((kind, grade)),
            "Duplicate formula {line}"
        );
        // Kind and Grade are Rust identifiers. Restrict their syntax before
        // generating the typed table. Their enums reject unknown spellings.
        assert!(
            !kind.is_empty()
                && kind.bytes().all(|c| c.is_ascii_alphabetic())
                && matches!(grade, "Base" | "Long" | "Strong"),
            "Invalid kind or grade for {key}"
        );
        let ticks = ticks.parse::<u16>().unwrap();
        let amp = amp.parse::<u8>().unwrap();
        let empty = matches!(
            kind,
            "Water" | "Awkward" | "Mundane" | "Thick" | "Uncraftable"
        );
        assert_eq!(ticks == 0, empty, "Invalid duration for {key}");
        assert!(
            !empty || amp == 0 && grade == "Base",
            "Invalid empty formula {key}"
        );
        assert_eq!(
            ticks == 1,
            matches!(kind, "Healing" | "Harming"),
            "Invalid instant dose for {key}"
        );
        writeln!(table, "(Kind::{kind}, Grade::{grade}, {ticks}, {amp}),").unwrap();
        let get = |form: &str| {
            let id = format!("{form}_{key}");
            *stacks
                .get(id.as_str())
                .unwrap_or_else(|| panic!("Missing stack {id}"))
        };
        assert_eq!(
            get("lingering_potion"),
            (580, index as u16),
            "Bad lingering formula {key}"
        );
        assert_eq!(
            get("tipped_arrow"),
            (581, index as u16),
            "Bad tipped formula {key}"
        );
        let mut pair = [0; 2];
        for (pos, prefix, delivery, aliases) in [
            (0, "potion", "Drink", drink),
            (1, "splash_potion", "Splash", splash),
        ] {
            let (id, meta) = get(prefix);
            assert_eq!(id, 373, "Wrong bottle for {key}");
            pair[pos] = meta;
            let mut values = vec![meta];
            if !aliases.is_empty() {
                values.extend(aliases.split('|').map(|v| v.parse::<u16>().unwrap()));
            }
            for m in values {
                assert_eq!(m & 0x4000 != 0, pos == 1, "Wrong delivery for {m}");
                assert!(codes.insert(m), "Duplicate bottle metadata {m}");
                writeln!(
                    reader,
                    "{m} => Some((Formula({index}), Delivery::{delivery})),"
                )
                .unwrap();
            }
        }
        ids.push(pair);
    }
    let total = stacks
        .values()
        .filter(|(id, _)| matches!(id, 373 | 580 | 581))
        .count();
    assert!(
        !ids.is_empty() && total == ids.len() * 4,
        "Formula coverage of bottle and arrow variants"
    );
    let gen_table = format!(
        "const TABLE: &[(Kind, Grade, u16, u8)] = &[\n{table}];\n\
         const BOTTLES: &[[u16; 2]] = &{ids:?};\n\
         fn bottle(meta: u16) -> Option<(Formula, Delivery)> {{\n\
         match meta {{\n{reader}_ => None }}\n}}\n"
    );
    fs::write(out.join("formulas.rs"), gen_table).unwrap();
}

// The original item manifest also identifies old saves. Keep it immutable
// and bind current names, stack limits and fuel to a checked launch row.
pub(super) struct Revision {
    pub(super) launch: String,
    pub(super) name: String,
    pub(super) limit: u8,
    pub(super) fuel: u16,
}

pub(super) fn revisions(launch: &str) -> BTreeMap<u16, Revision> {
    println!("cargo:rerun-if-changed=current.csv");
    let data = fs::read_to_string("current.csv").unwrap();
    let originals: BTreeSet<u16> = launch
        .lines()
        .skip(1)
        .map(|r| r.split_once(',').unwrap().0.parse().unwrap())
        .collect();
    let mut rows = data.lines();
    assert_eq!(
        rows.next(),
        Some("id,launch_name,name,max_stack,fuel_ticks")
    );
    let mut entries = BTreeMap::new();
    for row in rows {
        let [id, launch, name, limit, fuel]: [&str; 5] =
            row.split(',').collect::<Vec<_>>().try_into().unwrap();
        let id = id.parse().unwrap();
        assert!(originals.contains(&id), "Unknown launch item {id}");
        let limit = limit.parse().unwrap();
        assert!(
            !name.is_empty() && name.trim() == name && (1..=64).contains(&limit),
            "Invalid revision for {id}"
        );
        let record = Revision {
            launch: launch.to_owned(),
            name: name.to_owned(),
            limit,
            fuel: fuel.parse().unwrap(),
        };
        assert!(
            entries.insert(id, record).is_none(),
            "Duplicate revision for {id}"
        );
    }
    entries
}
