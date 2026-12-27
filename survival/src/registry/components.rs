//! Fingerprint actual component codecs. A palette entry alone cannot identify
//! old bottle aliases, item-specific rank fields or a mixed book.
use crate::{
    ComponentKind, ITEMS, Stack,
    alchemy::{BOTTLE_CODES, Delivery, Formula},
    enchant::{self, Enchantments},
};
use std::io::{self, Write};

pub(super) fn write_formulas(out: &mut impl Write) -> io::Result<()> {
    let bottles = BOTTLE_CODES.iter().map(|&meta| Stack {
        id: 373,
        meta: u64::from(meta),
        count: 1,
    });
    let indexed =
        Formula::all().flat_map(|f| [f.stack(Delivery::Lingering), f.stack(Delivery::Tipped)]);
    for stack in bottles.chain(indexed) {
        let (f, delivery) = Formula::read(stack).expect("generated formula");
        let canonical = f.stack(delivery);
        writeln!(
            out,
            "formula {} {} {} {delivery:?} {:?} {:?} {} {}",
            stack.id,
            stack.meta,
            f.index(),
            f.kind(),
            f.grade(),
            canonical.variant_key().expect("formula variant").as_str(),
            canonical.meta
        )?;
    }
    Ok(())
}

pub(super) fn write_ranks(out: &mut impl Write) -> io::Result<()> {
    let equipment = ITEMS
        .iter()
        .filter(|d| d.components == ComponentKind::Equipment);
    for def in equipment.clone() {
        for (spell, rank) in enchant::ranks() {
            let mut spells = Enchantments::default();
            spells.add(spell, rank);
            let mut stack = def.fresh();
            stack.enchant(spells);
            if stack.spells() == spells && stack.valid() {
                writeln!(out, "gear {} {} {spell} {rank}", stack.id, stack.meta)?;
            }
        }
    }

    // Boots and rods can also encode multiple ranks together in the wear
    // field. Bind those combinations to the same ranks as their source books.
    for (code, spells) in Enchantments::books() {
        let mut count = 0;
        for (spell, rank) in enchant::ranks().filter(|&(id, level)| spells.level(id) == level) {
            writeln!(out, "book {code} {spell} {rank}")?;
            count += 1;
        }
        if count < 2 {
            continue;
        }
        for def in equipment.clone() {
            let mut stack = def.fresh();
            if spells.book_for(stack) == spells {
                stack.enchant(spells);
                if stack.spells() == spells && stack.valid() {
                    writeln!(out, "mixed {} {} {code}", stack.id, stack.meta)?;
                }
            }
        }
    }
    Ok(())
}
