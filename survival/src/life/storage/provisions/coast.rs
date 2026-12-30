use super::*;

// Only recover cargo when every original slot held generic bread.
// Supply stew and crops have already claimed their slots.
pub(super) fn wreck(slots: &mut Chest, seed: u64, p: Cell, site: u64) {
    let replaced_all = remove_generic(slots, &[297]) && slots.iter().all(Option::is_none);
    let sites = sites_in(Generator::Fields, seed, ChunkPos::at(p[0], p[2]));
    let map_chest = sites.iter().any(|s| s.shipwreck_map() == Some(p));
    if map_chest && let Some(slot) = slots.iter_mut().find(|s| s.is_none()) {
        *slot = Some(Stack::one(823));
    }
    let supplies = sites.iter().any(|s| s.shipwreck_supply() == Some(p));
    if !map_chest && !supplies && sites.iter().any(|s| s.kind == Kind::Shipwreck) {
        draw(slots, mix(site ^ 841), (3, 6), 150, |t| {
            (t >= 145).then_some((841, 1, 1))
        });
    }
    if !replaced_all {
        return;
    }
    if supplies {
        keep_one(
            slots,
            true,
            tickets(mix(site ^ 682), (3, 10), 84),
            |t| match t {
                40..=47 => Some((339, 0, 1, 12)),
                48..=54 => Some((186, 0, 1, 4)),
                55..=57 => Some((289, 0, 1, 5)),
                58 => Some((46, 0, 1, 2)),
                64..=69 => Some((263, 0, 2, 8)),
                70..=71 => Some((203, 0, 1, 3)),
                _ => None,
            },
        );
    } else if map_chest {
        keep_one(slots, true, tickets(site, (3, 3), 38), |t| {
            Some(match t {
                0 => (345, 0, 1, 1),
                1 => (358, 0, 1, 1),
                2 => (347, 0, 1, 1),
                3..=22 => (339, 0, 1, 10),
                23..=32 => (288, 0, 1, 5),
                _ => (340, 0, 1, 5),
            })
        });
    } else {
        // The treasure hold's nugget pool has the same 2–5 draws.
        keep_one(slots, true, tickets(site, (2, 5), 80), |t| {
            Some(match t {
                0..=49 => (452, 0, 1, 10),
                50..=59 => (371, 0, 1, 10),
                _ => (775, 0, 1, 10),
            })
        });
    }
}

pub(super) fn ruins(slots: &mut Chest, seed: u64, p: Cell, kind: Kind, site: u64, roll: u64) {
    let sites = sites_in(Generator::Fields, seed, ChunkPos::at(p[0], p[2]));
    if let Some(ruins) = sites.iter().find(|s| {
        s.kind == kind
            && p[0].abs_diff(s.origin[0]).max(p[2].abs_diff(s.origin[2])) <= s.radius() as u32
    }) {
        let large = ruins.is_large_ocean_ruin();
        let treasure = mix(site ^ 346);
        ruin(slots, treasure, large);
        // The separate supply pool never moves a rod from its slot.
        draw(
            slots,
            roll,
            (2, 8),
            if large { 33 } else { 30 },
            |t| match (large, t) {
                (true, 23..=32) | (false, 20..=29) => Some((296, 2, 3)),
                (false, 14..=18) => Some((367, 1, 1)),
                _ => None,
            },
        );

        let removed = remove_generic(slots, &[297]);
        keep_one(
            slots,
            removed,
            tickets(roll, (2, 8), if large { 33 } else { 30 }),
            |t| match (large, t) {
                (_, 0..=9) => Some((263, 0, 1, 4)),
                (true, 10..=19) => Some((371, 0, 1, 3)),
                (false, 10..=11) => Some((275, 0, 1, 1)),
                (true, 20) | (false, 19) => Some((388, 0, 1, 1)),
                _ => None,
            },
        );
        if large {
            books::large_ruin(slots, treasure);
        }
    } else {
        remove_generic(slots, &[297]);
    }
}
