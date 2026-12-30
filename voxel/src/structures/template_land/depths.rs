use super::*;

mod rewards;

pub(super) fn trail(b: &mut Brush) {
    let v = b.variant();
    let tower = 1 + v % 5;
    let r = if tower <= 2 { 2 } else { 3 };
    let hall = 1 + (v >> 3) % 5;
    // Match both side hall anchors and the road to the tower's base.
    b.stamp(&format!("trail_ruins/tower/tower_{tower}"), [0, -11, 0], 0);
    b.stamp(
        &format!("trail_ruins/tower/tower_top_{tower}"),
        [0, 2, 0],
        0,
    );
    let x = -r - 1 - if hall == 1 { 3 } else { 5 };
    b.stamp(&format!("trail_ruins/tower/hall_{hall}"), [x, -11, -2], 1);
    b.stamp(
        &format!("trail_ruins/tower/large_hall_{}", 1 + (v >> 6) % 5),
        [r + 4, -11, -1],
        1,
    );
    b.stamp("trail_ruins/roads/long_road_end", [0, -11, -r - 5], 1);
    b.stamp("trail_ruins/roads/road_spacer_1", [0, -11, r + 3], 1);
    b.stamp(
        &format!("trail_ruins/roads/road_section_{}", 1 + (v >> 9) % 4),
        [0, -11, r + 8],
        1,
    );
    b.interior(0, -8, 0);
    b.focus(0, 1, 0);
}

pub(super) fn city(b: &mut Brush) {
    let v = b.variant();
    // The city pieces omit air. Excavate their shared cavern and retain
    // a continuous floor between the central arch and its four side rooms.
    b.fill([-22, 0, -22], [22, 0, 22], Deepslate);
    b.fill([-22, 1, -22], [22, 30, 22], Air);
    b.stamp(
        &format!("ancient_city/city_center/city_center_{}", 1 + v % 3),
        [0, 0, 0],
        0,
    );
    for (x, z) in [(-16, -11), (-16, 11), (16, -11), (16, 11)] {
        let room = if (x < 0) == (z < 0) { 2 } else { 3 };
        b.stamp(
            &format!("ancient_city/structures/chamber_{room}"),
            [x, 0, z],
            if x < 0 { 0 } else { 2 },
        );
    }
    for x in [-16, 16] {
        b.fill([x - 3, 0, -2], [x + 3, 0, 2], StoneBricks);
        b.fill([x - 2, 0, -1], [x + 2, 0, 1], Water);
    }
    b.interior(11, 1, 0);
    b.focus(0, 14, 0);
}

pub(super) fn trial(b: &mut Brush) {
    let v = b.variant();
    let rooms = [
        "chamber_1",
        "chamber_2",
        "chamber_4",
        "chamber_8",
        "assembly",
        "eruption",
        "pedestal",
        "slanted",
    ];
    let room = rooms[(v % 8) as usize];
    let root = format!("trial_chambers/chamber/{room}");
    b.stamp(&root, [0; 3], 0);
    let center = match room {
        "eruption" | "pedestal" => Some("center_1"),
        "slanted" => Some("center"),
        _ => None,
    };
    if let Some(piece) = center {
        let name = format!("{root}/{piece}");
        b.stamp(&name, [0, 1, 0], 0);
        if b.trials() {
            rewards::branches(b, room, &name);
        }
    }
    if b.configured_cages() {
        // Bind each pool once for the whole room. Both ranged speeds use
        // the same species, even across chunk boundaries.
        let melee = ["zombie", "husk", "spider"][((v >> 4) % 3) as usize];
        let small = ["slime", "cave_spider", "silverfish", "baby_zombie"][((v >> 8) % 4) as usize];
        let ranged = ["skeleton", "stray", "poison_skeleton"][((v >> 12) % 3) as usize];
        for (x, z, pool, species) in [
            (-6, 0, "melee", melee),
            (6, 0, "small_melee", small),
            (0, -6, "ranged", ranged),
            (0, 6, "slow_ranged", ranged),
            (0, 0, "breeze", "breeze"),
        ] {
            if b.trials() && room == "eruption" && pool == "breeze" {
                // The Breeze comes from its own slice beside the magma pedestal.
                continue;
            }
            b.stamp(
                &format!("trial_chambers/spawner/{pool}/{species}"),
                [x, 1, z],
                0,
            );
        }
    }
    let mobs = [
        "melee/zombie",
        "melee/husk",
        "melee/spider",
        "ranged/skeleton",
        "ranged/stray",
        "small_melee/cave_spider",
        "small_melee/slime",
        "small_melee/silverfish",
    ];
    for (i, x) in [-6, 6].into_iter().enumerate() {
        if !b.configured_cages() {
            let enemy = mobs[((v >> (i * 3 + 4)) % 8) as usize];
            b.stamp(&format!("trial_chambers/spawner/{enemy}"), [x, 1, 0], 0);
        }
        for z in [-4, 4] {
            // Chamber 8's two south-facing sockets occupy the old supply pads.
            let (x, z) = if b.trials() && room == "chamber_8" && z == 4 {
                (x / 2, 2)
            } else {
                (x, z)
            };
            b.stamp("trial_chambers/chests/supply", [x, 1, z], 0);
            b.set(x, 3, z, Air);
            // The outboard tile of each supply pad is outside the approach
            // to the chest. Stamp before the vaults so they retain priority.
            b.trial_pot(x + x.signum(), z);
        }
    }
    if b.trials() && center.is_none() {
        // Fit after the cage pads so their air cannot cut the vault floor.
        rewards::direct(b, room, &root);
    }
    if b.trials() {
        // Cleared cages eject rewards above their center. The surrounding
        // room and supply pieces must leave that cell open.
        for (x, z) in [(-6, 0), (6, 0), (0, -6), (0, 6)] {
            b.set(x, 3, z, Air);
        }
        if room == "eruption" {
            b.set(11, 5, 0, Air);
        } else {
            b.set(0, 3, 0, Air);
        }
    }
    if b.trials() && room == "chamber_4" {
        // The default cut shows the lower vault. Raising the cut exposes
        // the ominous vault on the upper landing in this same view.
        b.interior(-8, 3, -10);
    } else if b.trials() && room == "chamber_2" {
        // The east socket's new floor covers the original inspection point.
        b.interior(-6, 2, -1);
    } else {
        b.interior(-5, 2, 0);
    }
    b.focus(-6, 2, 0);
}

#[cfg(test)]
mod tests;
