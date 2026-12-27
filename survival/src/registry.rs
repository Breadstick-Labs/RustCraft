//! Compatibility is determined by what a number means. Labels, menu sorting,
//! model choices and the release version have no bearing on decoding a packet.
use crate::{ITEMS, RECIPE_KEYS, RECIPES, SMELTING, SMELTING_KEYS, creative, eggs, life::Creature};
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
    for &b in Block::ALL {
        writeln!(
            out,
            "state {} {b:?} {} {} {}",
            b.state_id(),
            b.launch_id(),
            b.variant(),
            u8::from(Block::from_launch_id(b.launch_id()) == Some(b))
        )?;
    }
    for item in ITEMS {
        writeln!(
            out,
            "item {} {} {} {} {} {:?}",
            item.id,
            item.block_key.unwrap_or("-"),
            item.item_key.unwrap_or("-"),
            item.limit,
            item.wear,
            item.equipment.kind
        )?;
    }
    for &(key, (id, meta)) in creative::VARIANTS {
        writeln!(out, "variant {key} {id} {meta}")?;
    }
    for (index, &(id, meta)) in creative::PALETTE.iter().enumerate() {
        writeln!(
            out,
            "slot {index} {id} {meta} {}",
            u8::from(creative::stack(index).is_some())
        )?;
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
    for (index, (key, r)) in RECIPE_KEYS.iter().zip(RECIPES).enumerate() {
        writeln!(
            out,
            "craft {index} {key} {} {} {}",
            r.output.id, r.output.meta, r.output.count
        )?;
    }
    for (index, (key, (_, result))) in SMELTING_KEYS.iter().zip(SMELTING).enumerate() {
        writeln!(
            out,
            "smelt {index} {key} {} {} {}",
            result.id, result.meta, result.count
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
            "5247ec78a720060d9a73e82ced83a401a9f5c02907dbbd68661b140a232dcb1f"
        );
    }

    #[test]
    fn equal_length_remap_changes_the_handshake() {
        let mut rows = Vec::new();
        write_manifest(&mut rows).unwrap();
        assert_eq!(wire_fingerprint(), <[u8; 32]>::from(Sha256::digest(&rows)));
        let rows = String::from_utf8(rows).unwrap();
        let changed = rows
            .replace("slot 73 35 0 ", "slot 73 35 1 ")
            .replace("slot 74 35 1 ", "slot 74 35 0 ");
        assert_eq!(rows.len(), changed.len());
        assert_ne!(
            wire_fingerprint(),
            <[u8; 32]>::from(Sha256::digest(changed))
        );
        assert_eq!(RECIPE_KEYS.len(), RECIPES.len());
        assert_eq!(SMELTING_KEYS.len(), SMELTING.len());
    }
}
