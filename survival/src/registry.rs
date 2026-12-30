//! Compatibility is determined by what a number means. Labels, menu sorting,
//! model choices and the release version have no bearing on decoding a packet.
use crate::{ITEMS, RECIPES, SMELTING, SMELTING_KEYS, creative, eggs, life::Creature};
use rustcraft_voxel::Block;
use sha2::{Digest, Sha256};
use std::{
    io::{self, Write},
    sync::OnceLock,
};
mod components;
mod values;

/// Stream the same canonical rows to the compatibility check and the diff tool.
/// Keys are validated identifiers. Numeric fields use decimal ASCII on all targets.
pub fn write_manifest(mut out: impl Write) -> io::Result<()> {
    writeln!(
        out,
        "stack id:u16 components:u64 count:u8 wear:0..13 enchant:13..64 bow:19..26"
    )?;
    for (spell, bit, cap) in crate::enchant::stored_ranks() {
        writeln!(out, "rank {spell} {bit} {cap}")?;
    }
    components::write_formulas(&mut out)?;
    components::write_ranks(&mut out)?;
    values::write_values(&mut out)?;
    for &b in Block::ALL {
        writeln!(
            out,
            "state {} {b:?} {} {} {}",
            b.state_id(),
            b.launch_id(),
            b.variant(),
            u8::from(Block::from_launch_id(b.launch_id()) == Some(b))
        )?;
        if let Some(stack) = crate::placement::pick(b) {
            writeln!(out, "pick {} {} {}", b.state_id(), stack.id, stack.meta)?;
        }
        if let Some((selector, ominous, phase)) = b.trial_state() {
            writeln!(
                out,
                "trial {} {} {} {phase}",
                b.state_id(),
                selector.state_id(),
                u8::from(ominous)
            )?;
        }
        if (b.configured_spawner() || b.trial_state().is_some())
            && let Some(egg) = eggs::configured(b)
        {
            writeln!(
                out,
                "cage {} {} {}",
                b.state_id(),
                egg.meta,
                egg.kind.species().key
            )?;
        }
    }
    for item in ITEMS {
        writeln!(
            out,
            "item {} {} {} {} {} {} {:?} {:?}",
            item.id,
            item.key.as_str(),
            item.block_key.unwrap_or("-"),
            item.item_key.unwrap_or("-"),
            item.limit,
            item.wear,
            item.equipment.kind,
            item.components,
        )?;
        let tool = item.equipment;
        writeln!(
            out,
            "profile {} {} {} {} {} {} {} {} {}",
            item.id,
            item.fresh().meta,
            item.fuel,
            tool.tier,
            tool.speed,
            tool.block_cost,
            tool.hit_cost,
            tool.use_cost,
            tool.armor
        )?;
    }
    for &(key, (id, meta)) in creative::VARIANTS {
        writeln!(out, "variant {key} {id} {meta}")?;
        let stack = creative::resolve(id, meta);
        if stack.meta != u64::from(meta) {
            writeln!(out, "expansion {key} {}", stack.meta)?;
        }
        if let Some(fresh) = crate::placement::block(stack) {
            writeln!(out, "place {key} {}", fresh.state_id())?;
        }
        for (index, result) in crate::stonecutting::choices(stack).enumerate() {
            writeln!(
                out,
                "cut {key} {index} {} {} {}",
                result.id, result.meta, result.count
            )?;
        }
    }
    for (index, &(id, meta)) in creative::PALETTE.iter().enumerate() {
        writeln!(
            out,
            "slot {index} {id} {meta} {}",
            u8::from(creative::stack(index).is_some())
        )?;
    }
    for group in crate::INGREDIENT_GROUPS {
        for &(id, meta) in group.members {
            writeln!(out, "member {} {id} {meta}", group.key)?;
        }
    }
    for &kind in Creature::ALL {
        writeln!(
            out,
            "species {} {} {} {} {}",
            kind as u16,
            kind.species().key,
            kind.symbol(),
            kind.coats().join(","),
            kind.voices().join(",")
        )?;
    }
    let mut eggs = eggs::all().collect::<Vec<_>>();
    eggs.sort_unstable_by_key(|egg| egg.meta);
    for egg in eggs {
        writeln!(
            out,
            "egg {} {} {} {} {}",
            egg.meta,
            egg.kind.species().key,
            u8::from(egg.tadpole()),
            u8::from(egg.infected()),
            u8::from(eggs::command_only(u64::from(egg.meta)))
        )?;
    }
    writeln!(
        out,
        "encounter {} dragon {}",
        eggs::DRAGON,
        u8::from(eggs::command_only(u64::from(eggs::DRAGON)))
    )?;
    for (index, r) in RECIPES.iter().enumerate() {
        let key = r.key.as_str();
        writeln!(
            out,
            "craft {index} {key} {} {} {}",
            r.output.id, r.output.meta, r.output.count
        )?;
        writeln!(out, "shape {key} {} {}", r.width, r.height)?;
        for (cell, &(id, meta)) in r.inputs.iter().enumerate() {
            let input = r.example(cell);
            let group = input.group().map_or("-", |g| g.key);
            writeln!(
                out,
                "input {key} {cell} {id} {meta} {group} {}",
                input.rule()
            )?;
        }
    }
    for (index, (key, (source, result))) in SMELTING_KEYS.iter().zip(SMELTING).enumerate() {
        writeln!(
            out,
            "smelt {index} {key} {} {} {}",
            result.id, result.meta, result.count
        )?;
        writeln!(
            out,
            "heat {key} {} {} {}",
            source.stack.id,
            source.stack.meta,
            source.rule()
        )?;
    }
    Ok(())
}

/// Compute once per process, outside the simulation and frame loops.
pub fn wire_fingerprint() -> [u8; 32] {
    static FINGERPRINT: OnceLock<[u8; 32]> = OnceLock::new();
    *FINGERPRINT.get_or_init(|| {
        let mut hash = Sha256::new();
        write_manifest(&mut hash).expect("writing the mapping digest cannot fail");
        hash.finalize().into()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_accepted_bottle_has_a_negotiated_meaning() {
        use crate::{Stack, alchemy::Formula};
        let mut bytes = Vec::new();
        write_manifest(&mut bytes).unwrap();
        let rows = String::from_utf8(bytes).unwrap();
        let bottles: std::collections::BTreeSet<_> = rows
            .lines()
            .filter(|r| r.starts_with("formula 373 "))
            .collect();
        let mut aliases = Vec::new();
        for raw in 0..=u16::MAX {
            let stack = Stack {
                id: 373,
                meta: u64::from(raw),
                count: 1,
            };
            let Some((formula, delivery)) = Formula::read(stack) else {
                continue;
            };
            let canonical = formula.stack(delivery);
            if stack != canonical {
                aliases.push((raw, canonical.meta));
            }
            let expected = format!(
                "formula 373 {raw} {} {delivery:?} {:?} {:?} {} {}",
                formula.index(),
                formula.kind(),
                formula.grade(),
                canonical.variant_key().unwrap().as_str(),
                canonical.meta,
            );
            assert!(bottles.contains(expected.as_str()), "{expected}");
        }
        assert_eq!(bottles.len(), 2 * Formula::all().len() + aliases.len());
        // Independently read from historical stacks, including non-Creative codes.
        assert_eq!(
            aliases,
            [
                (8192, 64),
                (8227, 8195),
                (8232, 8200),
                (8234, 8202),
                (8261, 8197),
                (8268, 8204),
                (16419, 16387),
                (16424, 16392),
                (16426, 16394),
                (16453, 16389),
                (16460, 16396),
                (24584, 16392),
                (24586, 16394),
                (24588, 16396),
                (24616, 16392),
                (24618, 16394),
                (24620, 16428),
                (24648, 16456),
                (24650, 16458),
                (24652, 16396),
            ]
        );
    }

    #[test]
    fn negotiated_mapping_has_an_explicit_revision() {
        // Inspect the complete example output on change. Update the protocol
        // and this expectation together for incompatible meanings.
        let mut rows = Vec::new();
        write_manifest(&mut rows).unwrap();
        assert_eq!(
            format!("{:x}", Sha256::digest(&rows)),
            "551cfe34df60ca9bf2930ad52ecf1eb0010d2b7a1682d9e376e41beacfb1e6aa"
        );
    }

    #[test]
    fn equal_length_remap_changes_the_handshake() {
        let mut rows = Vec::new();
        write_manifest(&mut rows).unwrap();
        assert_eq!(wire_fingerprint(), <[u8; 32]>::from(Sha256::digest(&rows)));
        let rows = String::from_utf8(rows).unwrap();
        for (original, remapped) in [
            ("species 88 lantern_moth", "species 89 lantern_moth"),
            ("species 89 mannequin", "species 90 mannequin"),
            ("state 11786 SnowLayer2 78", "state 11786 SnowLayer3 78"),
            (
                "state 12110 RepeaterNorth 93",
                "state 12110 RepeaterSouth 93",
            ),
            ("slot 1902 844 0 1", "slot 1902 843 0 1"),
            ("bundle 780 1 320 1", "bundle 780 1 321 1"),
            ("lesson 846 17234434 C001", "lesson 846 17234434 C002"),
            ("item 845 written_book", "item 845 writable_log"),
            ("route 820 AbandonedCamp", "route 821 AbandonedCamp"),
            ("stencil 773 43", "stencil 773 42"),
            ("pot 79 4328 1349830", "pot 79 4328 1349831"),
            ("rocket 844 4536159765660", "rocket 844 4536159765661"),
            ("star 843 141754992676", "star 843 141754992677"),
            (
                "leather 298 0 10268207166043201536",
                "leather 298 0 10268207166043201537",
            ),
            (
                "gear 842 288230376151711744 34 1",
                "gear 842 288230376151711744 34 2",
            ),
            ("egg 192 lantern_moth", "egg 193 lantern_moth"),
            ("slot 73 35 0 ", "slot 73 35 1 "),
            ("rank 34 58 3", "rank 34 58 4"),
            ("formula 373 8261 22", "formula 373 8261 24"),
            ("formula 373 16453 22", "formula 373 16453 24"),
            ("Drink Healing Base", "Drink Harming Base"),
            ("gear 261 524288 48 1", "gear 261 524288 49 1"),
            ("gear 533 524288 41 1", "gear 533 524288 41 2"),
            ("mixed 313 1024 336", "mixed 313 1024 337"),
            ("book 261 61 1", "book 261 62 1"),
            ("gear 346 5184 61 1", "gear 346 5184 62 1"),
            ("cut stone 1 44 0 2", "cut stone 1 44 0 1"),
            ("cage 448 51 skeleton", "cage 448 50 skeleton"),
            ("trial 9797 7469 1 1", "trial 9797 7469 0 1"),
            ("egg 190 wither 0 0 1", "egg 190 wither 0 0 0"),
            ("profile 383 90 ", "profile 383 91 "),
            ("shape CAMP002 3 3", "shape CAMP002 2 3"),
            ("heat F01 4 0 ", "heat F01 5 0 "),
            (
                "expansion ominous_banner 7250917969934442969",
                "expansion ominous_banner 7250917969934442968",
            ),
        ] {
            let changed = rows.replace(original, remapped);
            assert_eq!(rows.len(), changed.len(), "{original} -> {remapped}");
            assert_ne!(
                wire_fingerprint(),
                <[u8; 32]>::from(Sha256::digest(changed)),
                "{original}"
            );
        }
        for r in RECIPES {
            assert!(std::ptr::eq(
                crate::recipe_by_key(r.key.as_str()).unwrap(),
                r
            ));
        }
        assert_eq!(SMELTING_KEYS.len(), SMELTING.len());
    }
}
