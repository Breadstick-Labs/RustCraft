//! Compatibility is determined by what a number means. Labels, menu sorting,
//! model choices and the release version have no bearing on decoding a packet.
use crate::{ITEMS, RECIPES, SMELTING, SMELTING_KEYS, creative, eggs, life::Creature};
use rustcraft_voxel::Block;
use sha2::{Digest, Sha256};
use std::{
    io::{self, Write},
    sync::OnceLock,
};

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
            "egg {} {} {} {}",
            egg.meta,
            egg.kind.species().key,
            u8::from(egg.tadpole()),
            u8::from(egg.infected())
        )?;
    }
    writeln!(out, "encounter {} dragon", eggs::DRAGON)?;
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
    fn negotiated_mapping_has_an_explicit_revision() {
        // Inspect the complete example output on change. Update the protocol
        // and this expectation together for incompatible meanings.
        let mut rows = Vec::new();
        write_manifest(&mut rows).unwrap();
        assert_eq!(
            format!("{:x}", Sha256::digest(&rows)),
            "f402905c0846794d2cfea58625048cca374846832074f1c1c2a100b0ebb93630"
        );
    }

    #[test]
    fn equal_length_remap_changes_the_handshake() {
        let mut rows = Vec::new();
        write_manifest(&mut rows).unwrap();
        assert_eq!(wire_fingerprint(), <[u8; 32]>::from(Sha256::digest(&rows)));
        let rows = String::from_utf8(rows).unwrap();
        for (original, remapped) in [
            ("slot 73 35 0 ", "slot 73 35 1 "),
            ("rank 34 58 3", "rank 34 58 4"),
            ("profile 383 90 ", "profile 383 91 "),
            ("shape CAMP002 3 3", "shape CAMP002 2 3"),
            ("heat F01 4 0 ", "heat F01 5 0 "),
            (
                "expansion ominous_banner 7250917969934442969",
                "expansion ominous_banner 7250917969934442968",
            ),
        ] {
            let changed = rows.replace(original, remapped);
            assert_eq!(rows.len(), changed.len());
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
