//! Packed counters are too large for a Cartesian product. Exercise each bit
//! separately, with edge cases and asymmetric combinations. Record the raw
//! input, the decoded fields and what the real producer writes. A round trip
//! alone cannot detect two fields swapped in both directions.
use super::{ITEMS, Kind, Stack, Value, cargo};
use crate::{PayloadId, inventory::POND_TICKET_LIMIT, life::Body, travel::Dimension};
use std::io::{self, Write};

fn bits(max: u64) -> impl Iterator<Item = u64> {
    (0..=max.ilog2()).map(|n| 1_u64 << n)
}

pub(super) fn write(out: &mut impl Write) -> io::Result<()> {
    for def in ITEMS {
        let base = def.fresh();
        let kind = def.components;
        match kind {
            Kind::Pond => {
                amphibians(out, base)?;
                // The same nonzero display word is valid for both species.
                let hurt = Stack {
                    meta: 3_071_912,
                    ..base
                };
                references(out, hurt, kind)?;
            }
            Kind::FishBucket => references(out, Stack { meta: 8193, ..base }, kind)?,
            Kind::Hive => {
                hive(out, base)?;
                references(out, base, kind)?;
            }
            Kind::Book | Kind::NameTag | Kind::Shulker | Kind::Bundle => {
                references(out, base, kind)?
            }
            Kind::Equipment | Kind::Tack => gear(out, base, def.wear)?,
            Kind::SulfurBucket => {
                for health in 1..=8 {
                    let cube = Stack::filled_sulfur_bucket(health, None);
                    let (hp, _) = cube.sulfur_cube().expect("cube health");
                    writeln!(out, "cube {} {health} {hp}", cube.meta)?;
                }
            }
            Kind::Map => maps(out, base)?,
            Kind::Compass => compasses(out)?,
            _ => {}
        }
    }
    Ok(())
}

fn amphibians(out: &mut impl Write, base: Stack) -> io::Result<()> {
    // Old bucket words include independent feeding and hunting delays,
    // the last growth tick, a locked newborn and both health boundaries.
    let old = [
        0,
        137_447_342_080_044,
        2_415_248_015_404,
        137_438_953_472_044,
        10_066_329_644,
        (6000 << 23) + (2400 << 36) + 108,
        (24000 << 7) + (1 << 22) + 4,
        (23999 << 7) + 40,
        (15300 << 7) + 59,
        (1700 << 7) + 24,
    ];
    let ticket = issue(43);
    for meta in bits(u64::MAX).chain(old) {
        let bucket = Stack { meta, ..base };
        let Some(s) = bucket.stored_amphibian() else {
            continue;
        };
        let (kind, young) = match s.body {
            Body::Creature(c) => (c, 0),
            Body::Young(c) => (c, 1),
            _ => unreachable!(),
        };
        let saved = s.bucket().expect("stored amphibian");
        let named = saved.with_pond_ticket(ticket);
        writeln!(
            out,
            "amphibian {} {meta} {} {young} {} {} {} {} {} {} {} {} {} {} {}",
            base.id,
            kind.species().key,
            s.coat,
            s.health,
            s.age,
            u8::from(s.locked),
            s.breeding,
            s.hunting,
            saved.id,
            saved.meta,
            named.meta,
            named.pond_display().meta,
            named.pond_ticket().expect("named occupant")
        )?;
    }
    Ok(())
}

fn issue(serial: u64) -> u64 {
    let mut issued = serial - 1;
    PayloadId::issue(&mut issued, Dimension::End)
        .expect("issued reference")
        .raw()
}

fn references(out: &mut impl Write, base: Stack, kind: Kind) -> io::Result<()> {
    let limit = match kind {
        Kind::FishBucket | Kind::Pond => (POND_TICKET_LIMIT >> 2) - 1,
        Kind::Hive => PayloadId::MAX_HIVE_SERIAL,
        Kind::Bundle => PayloadId::MAX_BUNDLE_SERIAL,
        _ => PayloadId::MAX_SERIAL,
    };
    for serial in bits(limit).chain([limit]) {
        cargo::payload(out, base, kind, issue(serial))?;
    }
    Ok(())
}

fn hive(out: &mut impl Write, base: Stack) -> io::Result<()> {
    for residents in 0..=3 {
        let ticket = if residents == 0 { 0 } else { issue(43) };
        for level in 0..=5 {
            let home = Stack::carried_hive(base.id, level, residents, ticket);
            let Some(Value::Hive {
                honey,
                residents: bees,
                ..
            }) = home.components()
            else {
                unreachable!()
            };
            writeln!(
                out,
                "hive {} {} {level} {residents} {honey} {bees}",
                home.id, home.meta
            )?;
        }
    }
    Ok(())
}

fn gear(out: &mut impl Write, mut base: Stack, wear: u16) -> io::Result<()> {
    if wear > 1 {
        for n in bits(u64::from(wear - 1)) {
            base.set_damage(n as u16);
            writeln!(
                out,
                "damage {} {n} {} {}",
                base.id,
                base.meta,
                base.damage()
            )?;
        }
        base.set_damage(wear - 1);
    }
    if base.with_armor_tint([0; 3]).is_none() {
        return Ok(());
    }
    // Probe the same sequence of RGB values for each storage layout.
    for code in bits(1 << 24) {
        let [_, r, g, b] = ((code - 1) as u32).to_be_bytes();
        let item = base.with_armor_tint([r, g, b]).expect("dyed armor");
        let rgb = match item.components() {
            Some(Value::Tack { dye, .. }) => dye,
            _ => item.wolf_tint().or_else(|| item.leather_tint()),
        }
        .expect("armor color");
        writeln!(
            out,
            "paint {} {code} {} {rgb:?} {}",
            item.id,
            item.meta,
            item.damage()
        )?;
    }
    Ok(())
}

fn maps(out: &mut impl Write, base: Stack) -> io::Result<()> {
    let last = u64::from(u16::MAX);
    for meta in bits(last).chain([last]).skip(1) {
        for map in [
            Stack { meta, ..base },
            Stack::chart(meta as u16, Dimension::End),
        ] {
            let Some(Value::Map { sheet, dimension }) = map.components() else {
                unreachable!()
            };
            writeln!(out, "sheet {meta} {} {sheet} {dimension:?}", map.meta)?;
        }
    }
    Ok(())
}

fn compasses(out: &mut impl Write) -> io::Result<()> {
    // Probe one axis at a time in the biased coordinate system.
    for (axis, offset, last) in [
        (0, 16_000_000, 31_999_999),
        (1, 64, 383),
        (2, 16_000_000, 31_999_999),
    ] {
        for code in bits(last).chain([last]) {
            let mut cell = [0; 3];
            cell[axis] = code as i32 - offset;
            let compass = Stack::bind_lodestone(cell, Dimension::End).expect("bound target");
            let (target, layer) = compass.lodestone_binding().expect("lodestone");
            writeln!(out, "target {cell:?} {} {target:?} {layer:?}", compass.meta)?;
        }
    }
    Ok(())
}
