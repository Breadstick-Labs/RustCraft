//! Dimension codes, world-issued references and captured occupants. Bind
//! each finite choice directly. For independent counters use asymmetric
//! witnesses so a swapped field or shifted tag changes the same stream.
use crate::{
    ComponentKind as Kind, Components as Value, ITEMS, Payload, PayloadId, Stack, fish::Fish,
    life::Swallowed, travel::Dimension,
};
use std::io::{self, Write};

const LAYERS: [Dimension; 3] = [Dimension::Overworld, Dimension::Nether, Dimension::End];

pub(super) fn write(out: &mut impl Write, base: Stack, kind: Kind) -> io::Result<()> {
    match kind {
        Kind::ExplorerMap => {
            let kind = base.explorer_landmark().expect("explorer map");
            for target in [
                [-15_999_999, 1],
                [0, 0],
                [239, -151],
                [15_999_999, -15_999_999],
            ] {
                let stack = base.mark_map(target).expect("mark map");
                let Some(Value::ExplorerMap(Some(pos))) = stack.components() else {
                    unreachable!()
                };
                writeln!(
                    out,
                    "route {} {kind:?} {} {} {}",
                    stack.id, stack.meta, pos[0], pos[1]
                )?;
            }
        }
        Kind::Map => {
            for map in [base, Stack { meta: 1, ..base }]
                .into_iter()
                .chain(LAYERS.map(|d| Stack::chart(1, d)))
            {
                let Some(Value::Map { sheet, dimension }) = map.components() else {
                    unreachable!()
                };
                writeln!(out, "map {} {} {sheet} {dimension:?}", map.id, map.meta)?;
            }
        }
        Kind::Compass => {
            for d in LAYERS {
                let stack = Stack::bind_lodestone([-17, -35, 149], d).expect("lodestone");
                let (cell, layer) = stack.lodestone_binding().expect("bound compass");
                writeln!(out, "bound {} {} {cell:?} {layer:?}", stack.id, stack.meta)?;
            }
        }
        Kind::SulfurBucket => sulfur(out)?,
        Kind::FishBucket => {
            fish(out, base)?;
            tickets(out, Stack { meta: 1, ..base }, kind)?;
        }
        Kind::Pond => {
            for meta in 0..256 {
                let stack = Stack { meta, ..base };
                if let Some(Value::Pond {
                    coat,
                    young,
                    health,
                    ..
                }) = stack.components()
                {
                    writeln!(
                        out,
                        "pond {} {meta} {coat} {} {health}",
                        stack.id,
                        u8::from(young)
                    )?;
                }
            }
            tickets(out, Stack { meta: 8, ..base }, kind)?;
        }
        Kind::Bundle => {
            tickets(out, base, kind)?;
            let ticket = PayloadId::issue(&mut 0, Dimension::Nether).unwrap();
            for used in 1..=64 {
                let bundle = Stack::packed_bundle(base.id, ticket, used);
                writeln!(
                    out,
                    "bundle {} {used} {} {}",
                    bundle.id,
                    bundle.meta,
                    bundle.bundle_weight().unwrap()
                )?;
            }
        }
        Kind::Book | Kind::NameTag | Kind::Shulker | Kind::Hive => tickets(out, base, kind)?,
        _ => unreachable!(),
    }
    Ok(())
}

fn tickets(out: &mut impl Write, base: Stack, kind: Kind) -> io::Result<()> {
    for layer in LAYERS {
        let mut issued = 42;
        let ticket = PayloadId::issue(&mut issued, layer)
            .expect("new payload")
            .raw();
        payload(out, base, kind, ticket)?;
    }
    Ok(())
}

pub(super) fn payload(
    out: &mut impl Write,
    base: Stack,
    kind: Kind,
    ticket: u64,
) -> io::Result<()> {
    let stack = match kind {
        Kind::Bundle => Stack::packed_bundle(base.id, PayloadId::read(ticket).unwrap(), 39),
        Kind::Hive => Stack::carried_hive(base.id, 3, 2, ticket),
        Kind::FishBucket | Kind::Pond => base.with_pond_ticket(ticket),
        _ => Stack {
            meta: ticket,
            ..base
        },
    };
    let value = stack.components().expect("carried payload");
    let (issuer, id) = match value.payload().expect("issued payload") {
        Payload::Library(id) => ("library", id),
        Payload::Apiary(id) => ("apiary", id),
        Payload::Shulker(id) => ("shulker", id),
        Payload::Bundle(id) => ("bundle", id),
    };
    write!(
        out,
        "payload {} {} {issuer} {ticket} {} {}",
        stack.id,
        stack.meta,
        id.origin().file_prefix(),
        id.serial()
    )?;
    if let Value::Hive {
        honey, residents, ..
    } = value
    {
        write!(out, " {honey} {residents}")?;
    } else if stack.is_named_pond() {
        write!(out, " {}", stack.pond_display().meta)?;
    }
    writeln!(out)
}

fn fish(out: &mut impl Write, base: Stack) -> io::Result<()> {
    for bucket in Fish::assigned_buckets(base) {
        let meta = bucket.meta;
        let Some(Value::Fish {
            occupant: Some((fish, hp)),
            ..
        }) = bucket.components()
        else {
            unreachable!()
        };
        let encoded = fish.bucket(hp).expect("captured fish");
        write!(
            out,
            "fish {} {meta} {} {} {hp} {} ",
            bucket.id,
            encoded.id,
            encoded.meta,
            fish.appearance()
        )?;
        match fish {
            Fish::Tropical(t) => {
                writeln!(out, "tropical {:?} {} {}", t.pattern, t.base(), t.detail())?
            }
            Fish::Salmon(size) => writeln!(out, "salmon {size:?}")?,
            Fish::Cod => writeln!(out, "cod")?,
            Fish::Pufferfish(puff) => writeln!(out, "pufferfish {puff:?}")?,
        }
        if meta == 1 {
            for health in [1, 2] {
                let hurt = fish.bucket(health).expect("injured fish");
                let (_, decoded) = Fish::release(hurt, 0).expect("fish health");
                writeln!(out, "health {} {} {decoded}", hurt.id, hurt.meta)?;
            }
        }
    }
    Ok(())
}

fn sulfur(out: &mut impl Write) -> io::Result<()> {
    for def in ITEMS {
        for meta in 0..16 {
            let item = Stack {
                id: def.id,
                meta,
                count: 1,
            };
            if let Some(material) = Swallowed::of(item) {
                let bucket = Stack::filled_sulfur_bucket(5, Some(item));
                let (hp, decoded) = bucket.sulfur_cube().expect("carried cube");
                let block = decoded.expect("swallowed block");
                writeln!(
                    out,
                    "sulfur {} {} {hp} {} {} {material:?} {}",
                    bucket.id, bucket.meta, block.id, block.meta, material as u8
                )?;
            }
        }
    }
    Ok(())
}
