//! Current overworld layouts. Every piece is positioned in the same local
//! coordinate system as the site reservation, before the final quarter turn.
use super::{Brush, Kind::*, Site};
use crate::{
    Block::*,
    climate::{Biome, Habitat, SEA_LEVEL},
    templates,
};

mod depths;
mod estates;

pub(super) use estates::abandoned;

pub(super) fn build(b: &mut Brush, site: Site, seed: u64) -> bool {
    let [x, y, z] = site.origin;
    let biome = || site.generator.base_surface(seed, x.into(), z.into()).biome;
    match site.kind {
        k if k.village() => estates::village(b, site, biome()),
        WoodlandMansion => estates::mansion(b, site.has_jail()),
        AbandonedCamp => {
            let habitat = site
                .generator
                .has_watersheds()
                .then(|| site.generator.habitat(seed, x, y, z))
                .filter(|&h| super::plan::camp_habitat(h));
            camp(b, biome(), habitat);
        }
        PillagerOutpost => outpost(b),
        Igloo => igloo(b),
        DesertWell => {
            b.stamp("desert_well/well", [0, -2, 0], 0);
            if site.generator.has_watersheds() {
                // Sample each layer independently from the five cells
                // under the water. The two deposits can line up.
                let basin = [(-1, 0), (0, 0), (1, 0), (0, -1), (0, 1)];
                let mut draw = b.variant();
                for level in [-1, -2] {
                    let (dx, dz) = basin[(draw % 5) as usize];
                    b.set(dx, level, dz, DesertWellSand);
                    draw /= 5;
                }
            } else {
                b.stamp("desert_well/suspicious_sand", [0, -1, 0], 0);
            }
            b.interior(0, 1, 0);
            b.focus(0, 0, 0);
        }
        RuinedPortal => portal(b),
        Shipwreck => wreck(b),
        WarmOceanRuins | ColdOceanRuins => ruins(b, site),
        AncientCity => depths::city(b),
        TrialChambers => depths::trial(b),
        TrailRuins => depths::trail(b),
        Fossil => {
            let v = b.variant();
            let shape = if v & 4 == 0 { "spine" } else { "skull" };
            b.stamp(&format!("fossil/{shape}_{}", 1 + v % 4), [0; 3], 0);
            b.interior(0, 1, 0);
            b.focus(0, 2, 0);
        }
        _ => return false,
    }
    true
}

fn igloo(b: &mut Brush) {
    b.stamp("igloo/top", [0; 3], 0);
    b.interior(0, 1, 0);
    b.focus(-2, 1, -1);
    if b.variant() & 4 == 0 {
        b.set(0, 0, 1, Snow);
        return;
    }
    // The trapdoor, every middle ladder, and the lower landing line up.
    let depth = 3 * (4 + (b.variant() >> 3) % 6) as i32;
    for i in (3..=depth).step_by(3) {
        b.stamp("igloo/middle", [0, -i, 1], 0);
    }
    b.stamp("igloo/bottom", [0, -depth - 6, -2], 0);
    b.focus(-2, -depth - 5, 0);
}

const CAGE: [i32; 3] = [-11, 1, -5];
const CAGE_TURN: u64 = 3;
const JAIL: [i32; 3] = [11, 0, 8];
const JAIL_TURN: u64 = 2;

fn outpost_cage(v: u64) -> &'static str {
    ["cage1", "cage2", "cage_with_allays"][((v >> 2) % 3) as usize]
}

/// A one-time group. Its marker is the stable identity across loads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AllayHome {
    pub cell: [i32; 3],
    pub count: u8,
}

/// A resident's fixed marker, independent of terrain edits or later movement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MansionResident {
    Evoker([i32; 3]),
    Vindicator([i32; 3]),
}

impl Site {
    fn has_jail(self) -> bool {
        self.generator.has_watershed_structures() && (self.variant.rotate_right(2) >> 10) % 4 == 2
    }

    /// Lowest corner of the two-by-two pocket inside an occupied iron cage.
    /// Use both diagonally opposite cells so this corner remains the minimum
    /// in world coordinates through the cage and outpost turns.
    pub fn iron_prisoner(self) -> Option<[i32; 3]> {
        if !self.generator.has_watershed_structures()
            || self.kind != PillagerOutpost
            || outpost_cage(self.variant.rotate_right(2)) != "cage1"
        {
            return None;
        }
        let corner = |d| {
            let p = Brush::turn_point([d, 1, d], CAGE_TURN);
            Brush::turn_point(std::array::from_fn(|i| CAGE[i] + p[i]), self.variant)
        };
        let (a, b) = (corner(0), corner(1));
        Some(std::array::from_fn(|i| self.origin[i] + a[i].min(b[i])))
    }

    pub(super) fn ruin_residents(self, residents: &mut Vec<[i32; 3]>) {
        let v = self.variant.rotate_right(2);
        ruin_pieces(v, self, |name, offset, turn| {
            let room = templates::get(name).unwrap();
            let [w, _, d] = room.size();
            room.source(v, |[x, y, z], _, marker| {
                if marker != "drowned" {
                    return;
                }
                let p = Brush::turn_point([x - w / 2, y, z - d / 2], turn);
                let p = Brush::turn_point(std::array::from_fn(|i| p[i] + offset[i]), self.variant);
                residents.push(std::array::from_fn(|i| self.origin[i] + p[i]));
            });
        });
    }

    pub(super) fn mansion_residents(self, residents: &mut Vec<MansionResident>) {
        let v = self.variant.rotate_right(2);
        let mut visit = |name: &str, offset: [i32; 3], turn| {
            let room = templates::get(name).unwrap();
            let [w, _, d] = room.size();
            room.source(v, |[x, y, z], _, marker| {
                let kind = match marker {
                    "Mage" => MansionResident::Evoker,
                    "Warrior" => MansionResident::Vindicator,
                    _ => return,
                };
                let p = Brush::turn_point([x - w / 2, y, z - d / 2], turn);
                let p = Brush::turn_point(std::array::from_fn(|i| p[i] + offset[i]), self.variant);
                residents.push(kind(std::array::from_fn(|i| self.origin[i] + p[i])));
            });
        };
        for floor in [0, 8] {
            estates::storey(
                v,
                floor,
                self.has_jail(),
                self.generator.has_configured_cages(),
                &mut visit,
            );
        }
        if self.has_jail() {
            visit("woodland_mansion/2x2_a1", JAIL, JAIL_TURN);
        }
    }

    pub(super) fn allay_homes(self, homes: &mut Vec<AllayHome>) {
        let v = self.variant.rotate_right(2);
        let mut group = |offset: [i32; 3], turn, p: [i32; 3], count| {
            let pos = Brush::turn_point(p, turn);
            let rotated =
                Brush::turn_point(std::array::from_fn(|i| pos[i] + offset[i]), self.variant);
            homes.push(AllayHome {
                cell: std::array::from_fn(|i| self.origin[i] + rotated[i]),
                count,
            });
        };
        if self.kind == PillagerOutpost && outpost_cage(v) == "cage_with_allays" {
            // A pair shares the same column of the cage, at different heights.
            group(CAGE, CAGE_TURN, [1, 1, 1], 2);
        } else if self.kind == WoodlandMansion && self.has_jail() {
            let room = templates::get("woodland_mansion/2x2_a1").unwrap();
            let [w, _, d] = room.size();
            room.source(v, |[x, y, z], _, marker| {
                if marker == "Group of Allays" {
                    let roll = crate::climate::hash(v, x.into(), y.into(), z.into());
                    group(
                        JAIL,
                        JAIL_TURN,
                        [x - w / 2, y, z - d / 2],
                        1 + (roll % 3) as u8,
                    );
                }
            });
        }
    }
}

fn outpost(b: &mut Brush) {
    let v = b.variant();
    b.stamp("pillager_outpost/watchtower", [0; 3], 0);
    b.stamp("pillager_outpost/watchtower_overgrown", [0; 3], 0);
    for (name, x, z, turn) in [
        (outpost_cage(v), CAGE[0], CAGE[2], CAGE_TURN),
        (if v & 2 == 0 { "tent1" } else { "tent2" }, 11, -5, 1),
        ("targets", -11, 6, 3),
        ("logs", 11, 6, 1),
    ] {
        b.stamp(&format!("pillager_outpost/feature_{name}"), [x, 1, z], turn);
    }
    b.interior(0, 2, 0);
    b.focus(2, 14, 3);
}

fn camp(b: &mut Brush, biome: Biome, habitat: Option<Habitat>) {
    // Camp east connector and tent west connector share a ground level.
    // Offsets are measured from the unrotated lower NW corners.
    let v = b.variant();
    let i = (v % 4) as usize;
    let (legacy, y, z) = match biome {
        Biome::Taiga => ("taiga", 0, [4, 5, 4, 4][i]),
        Biome::BirchGrove => ("birch_forest", 0, [4, 4, 5, 4][i]),
        Biome::Jungle => ("sparse_jungle", 0, [4, 4, 5, 4][i]),
        Biome::CherryGrove => ("cherry_grove", [0, 0, 0, 1][i], [8, 6, 5, 5][i]),
        Biome::PaleGarden => ("pale_garden", 0, 4),
        Biome::DappledForest => ("dappled_forest", 0, 4),
        Biome::Savanna => ("savanna", 0, [4, 4, 6, 4][i]),
        _ => ("forest", [1, 0, 0, 2][i], 4),
    };
    let style = habitat.map_or(legacy, Habitat::key);
    // Each pool has 45 shared and four biome-specific camps. Shared
    // campsites put the connector three blocks below the top of their box.
    let pick = v % 49;
    let (base, y, z) = if pick < 45 {
        let loot = ["barrel", "chest", "special"][(pick / 15) as usize];
        let name = format!(
            "abandoned_camp/camp/default/campsite_default_{loot}_{}",
            1 + pick % 15
        );
        let level = templates::get(&name).unwrap().size()[1] - 3;
        (name, level, 4)
    } else {
        let name = format!("abandoned_camp/camp/{style}/campsite_{style}_{}", 1 + i);
        // New regional camps have different slopes and entrance positions.
        // Read the east-facing connector before rotating or clipping either
        // piece. Retain the fixed offsets for pre-regional layouts.
        let mut joint = [y, z];
        if habitat.is_some() {
            templates::get(&name)
                .unwrap()
                .source(v, |[_, y, z], state, _| {
                    if state == "rustcraft:jigsaw[orientation=east_up]" {
                        joint = [y, z];
                    }
                });
        }
        (name, joint[0], joint[1])
    };
    let tent = format!(
        "abandoned_camp/tent/{style}/tent_{style}_{}",
        1 + (v >> 8) % 10
    );
    let [w, _, d] = templates::get(&base).unwrap().size();
    let [t, _, _] = templates::get(&tent).unwrap().size();
    let start = -(w + t) / 2;
    b.stamp(&base, [start + w / 2, -y, d / 2 - z], 0);
    b.stamp(&tent, [start + w + t / 2, 0, 1], 0);
    b.interior(start + w + 2, 1, 0);
    b.focus(start + w / 2, 2, 0);
}

/// Anchor the repairable lower pair at x=0..1 in either dimension. Large
/// frames and fallen fragments need extra obsidian for the launch-sized gate.
pub(super) fn portal(b: &mut Brush) {
    let frames = [
        [3, 2, 2],
        [5, 4, 3],
        [4, 3, 3],
        [4, 3, 3],
        [2, 3, 2],
        [2, 1, 1],
        [3, 0, 3],
        [5, 3, 3],
        [4, 1, 4],
        [3, 1, 4],
    ];
    let v = b.variant();
    let (name, [x, y, z]) = if v.is_multiple_of(20) {
        (
            format!("ruined_portal/giant_portal_{}", 1 + (v / 20) % 3),
            [5, 3, 5],
        )
    } else {
        let i = ((v >> 1) % 10) as usize;
        (format!("ruined_portal/portal_{}", i + 1), frames[i])
    };
    let [w, _, d] = templates::get(&name).unwrap().size();
    b.stamp(&name, [d / 2 - z, -y, x - w / 2], 3);
    b.fill([0, 1, 0], [1, 3, 0], if b.submerged { Water } else { Air });
    b.interior(0, 1, 0);
    b.focus(0, 0, 0);
}

fn wreck_piece(v: u64) -> String {
    let hull = ["rightsideup", "sideways", "upsidedown"];
    let section = ["full", "fronthalf", "backhalf"];
    let i = (v % 10) as usize;
    let kind = if i == 9 {
        "with_mast".to_owned()
    } else {
        format!("{}_{}", hull[i / 3], section[i % 3])
    };
    let wear = if (v / 10) & 1 == 0 { "" } else { "_degraded" };
    format!("shipwreck/{kind}{wear}")
}

impl Site {
    /// Deep sites can stamp one large building in place of two small ones.
    /// Use the same depth and piece selection when opening their chests.
    pub fn is_large_ocean_ruin(self) -> bool {
        let heights = match self.kind {
            WarmOceanRuins => [9, 6, 6, 7],
            ColdOceanRuins => [6, 8, 12, 4],
            _ => return false,
        };
        let v = self.variant.rotate_right(2);
        (v >> 10) % 10 < 3 && SEA_LEVEL - self.origin[1] > heights[(v % 4) as usize]
    }

    /// The supply marker sits directly above a real chest. Partial hulls
    /// can omit it while retaining a map or treasure chest.
    pub fn shipwreck_supply(self) -> Option<[i32; 3]> {
        self.shipwreck_marker("supply_chest")
    }

    /// A map chest can survive even if the other holds are missing.
    pub fn shipwreck_map(self) -> Option<[i32; 3]> {
        self.shipwreck_marker("map_chest")
    }

    fn shipwreck_marker(self, name: &str) -> Option<[i32; 3]> {
        if self.kind != Shipwreck || !self.generator.has_furnished_overworld() {
            return None;
        }
        let variant = self.variant.rotate_right(2);
        let piece = templates::get(&wreck_piece(variant))?;
        let [w, _, d] = piece.size();
        let mut chest = None;
        piece.source(variant, |[x, y, z], _, marker| {
            if marker == name {
                let local = [x - w / 2, y - 4 - 1, z - d / 2];
                let pos = Brush::turn_point(local, self.variant);
                chest = Some(std::array::from_fn(|i| self.origin[i] + pos[i]));
            }
        });
        chest
    }
}

fn wreck(b: &mut Brush) {
    b.stamp(&wreck_piece(b.variant()), [0, -4, 0], 0);
    b.interior(0, 0, 0);
    b.focus(0, 0, 2);
}

fn ruin_pieces(v: u64, site: Site, mut visit: impl FnMut(&str, [i32; 3], u64)) -> bool {
    let warm = site.kind == WarmOceanRuins;
    let material = if warm {
        "warm"
    } else {
        ["brick", "mossy", "cracked"][((v >> 4) % 3) as usize]
    };
    let i = (v % 4) as usize;
    let large = if warm { [4, 5, 6, 7] } else { [1, 2, 3, 8] };
    let big = site.is_large_ocean_ruin();
    if big {
        visit(
            &format!("underwater_ruin/big_{material}_{}", large[i]),
            [0; 3],
            0,
        );
    } else {
        for (j, x) in [-5, 5].into_iter().enumerate() {
            let number = 1 + (v % 8 + j as u64 * 3) % 8;
            visit(
                &format!("underwater_ruin/{material}_{number}"),
                [x, 0, 0],
                j as u64 * 2,
            );
        }
    }
    big
}

fn ruins(b: &mut Brush, site: Site) {
    let big = ruin_pieces(b.variant(), site, |name, offset, turn| {
        b.stamp(name, offset, turn)
    });
    b.interior(0, 1, 0);
    b.focus(if big { 0 } else { -5 }, 1, 0);
}

#[cfg(test)]
mod tests;
