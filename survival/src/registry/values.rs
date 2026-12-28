//! Saved selectors that are independent of the Creative list. Send the
//! *meaning* of each selector to the digest, including selectors that can
//! only be produced in play. Only machine identities belong here.
use crate::{
    ComponentKind as Kind, Components as Value, ITEMS, Stack, crafting, life::GoatHorn, stations,
    trim,
};
use std::io::{self, Write};

mod cargo;
mod layout;

#[cfg(test)]
mod tests;

pub(super) fn write_values(out: &mut impl Write) -> io::Result<()> {
    for def in ITEMS {
        let base = def.fresh();
        match def.components {
            // The catalog, formula, rank and egg rows already identify these.
            Kind::Plain | Kind::Variant | Kind::Elixir | Kind::SpawnEgg => {}
            Kind::Equipment | Kind::EnchantedBook => equipment(out, base, def.wear)?,
            Kind::Book
            | Kind::NameTag
            | Kind::Shulker
            | Kind::Hive
            | Kind::Pond
            | Kind::FishBucket
            | Kind::Compass
            | Kind::Map
            | Kind::SulfurBucket => cargo::write(out, base, def.components)?,
            Kind::Stew => {
                for stack in Stack::stews() {
                    let Some(Value::Stew(Some(dose))) = stack.components() else {
                        unreachable!()
                    };
                    let saved = Stack::stew_with(dose.effect, dose.ticks).expect("serving");
                    writeln!(
                        out,
                        "stew {} {} {:?} {} {} {} {}",
                        stack.id,
                        stack.meta,
                        dose.effect,
                        dose.ticks,
                        dose.amplifier,
                        u8::from(dose.splash),
                        saved.meta
                    )?;
                }
            }
            Kind::Horn => {
                for horn in GoatHorn::ALL {
                    let stack = horn.stack();
                    let decoded = GoatHorn::from_stack(stack).expect("instrument");
                    let Some(Value::Horn(code)) = stack.components() else {
                        unreachable!()
                    };
                    writeln!(
                        out,
                        "horn {} {} {horn:?} {decoded:?} {code}",
                        stack.id, stack.meta
                    )?;
                }
            }
            Kind::Pot => {
                for (index, pot) in crafting::pot_designs().enumerate() {
                    let Some(Value::Pot(sides)) = pot.components() else {
                        unreachable!()
                    };
                    let faces = pot.pot_faces(0).expect("pot faces");
                    writeln!(
                        out,
                        "pot {index} {} {} {sides:?} {faces:?}",
                        pot.id, pot.meta
                    )?;
                }
            }
            Kind::Banner => banners(out, base)?,
            Kind::Tack => {
                for item in [Some(base), base.with_armor_tint([1, 59, 241])]
                    .into_iter()
                    .flatten()
                {
                    let Some(Value::Tack { slot, dye }) = item.components() else {
                        unreachable!()
                    };
                    writeln!(out, "tack {} {} {slot:?} {dye:?}", item.id, item.meta)?;
                }
            }
            Kind::Pigment
            | Kind::Wool
            | Kind::Omen
            | Kind::Harness
            | Kind::Light
            | Kind::Statue => {
                // Single-byte selections. Bone meal and an unassigned light
                // block have distinct meanings from colour 15 and level zero.
                for meta in 0..=u8::MAX {
                    let item = Stack {
                        meta: u64::from(meta),
                        ..base
                    };
                    let Some(value) = item.components() else {
                        continue;
                    };
                    let (key, code) = match value {
                        Value::Wool(n) => ("wool", n),
                        Value::Dye(n) => ("dye", n),
                        Value::BoneMeal => ("bone_meal", 0),
                        Value::Omen(n) => ("omen", n),
                        Value::Harness(n) => ("harness", n),
                        Value::Light(Some(n)) => ("light", n),
                        Value::Light(None) => ("default_light", 0),
                        Value::Statue { pose } => ("pose", pose),
                        _ => unreachable!(),
                    };
                    writeln!(out, "value {} {meta} {key} {code}", item.id)?;
                }
            }
        }
    }
    layout::write(out)
}

fn equipment(out: &mut impl Write, base: Stack, wear: u16) -> io::Result<()> {
    if wear > 0 {
        let mut stack = base;
        stack.set_damage(wear - 1);
        writeln!(out, "wear {} {} {}", stack.id, stack.meta, stack.damage())?;
    }
    for prior in 0..7 {
        let mut stack = base;
        stack.record_work(prior);
        writeln!(
            out,
            "work {} {} {prior} {}",
            stack.id,
            stack.meta,
            stack.previous_work()
        )?;
    }
    if let Some(tinted) = base.with_armor_tint([1, 59, 241]) {
        writeln!(
            out,
            "tint {} {} {:?}",
            tinted.id,
            tinted.meta,
            tinted.wolf_tint()
        )?;
    }
    if base.trimmable() {
        for addition in trim::Trim::materials() {
            let gear = base.with_trim(addition).expect("trimmable armor");
            let word = gear.worn_appearance();
            let material = gear.trim().expect("saved trim").material();
            let (piece, worn) = trim::worn_piece(word);
            let peer = worn.expect("worn trim").material();
            writeln!(
                out,
                "trim {} {} {} {} {} {} {} {word} {piece} {} {}",
                gear.id,
                gear.meta,
                trim::TIDE,
                addition.id,
                addition.meta,
                material.id,
                material.meta,
                peer.id,
                peer.meta
            )?;
        }
    }
    if base.id == 532 {
        for arrow in Stack::projectiles() {
            let mut bow = base;
            bow.load_arrow(arrow);
            let loaded = bow.loaded_arrow().expect("loaded crossbow");
            writeln!(
                out,
                "bolt {} {} {} {} {} {}",
                bow.id, bow.meta, arrow.id, arrow.meta, loaded.id, loaded.meta
            )?;
        }
    }
    Ok(())
}

fn design(out: &mut impl Write, stack: Stack) -> io::Result<()> {
    write!(
        out,
        "banner {} {} {}",
        stack.id,
        stack.meta,
        u8::from(stack.is_ominous_banner())
    )?;
    for (pattern, color) in stack.banner_layers() {
        write!(out, " {pattern} {color}")?;
    }
    writeln!(out)
}

fn banners(out: &mut impl Write, base: Stack) -> io::Result<()> {
    let mut banner = base;
    for i in 0..stations::PATTERNS.len() {
        let dye = Stack::dye((i % 16) as u8).expect("banner color");
        banner = stations::preview([banner, dye], i as u8 + 1).expect("banner design");
        design(out, banner)?;
        if i % 6 == 5 {
            banner = base;
        }
    }
    let mut special = Stack::ominous_banner();
    if base.id == special.id {
        while let Some(washed) = special.wash_banner() {
            design(out, special)?;
            special = washed;
        }
    }
    Ok(())
}
