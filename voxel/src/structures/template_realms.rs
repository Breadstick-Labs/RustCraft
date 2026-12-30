//! Destination structures for newly created worlds. The earlier dimensions
//! keep their original plans, including previously unexplored columns.
use super::{Block, Brush, Kind};

pub(super) fn build(b: &mut Brush, kind: Kind) -> bool {
    match kind {
        Kind::NetherFossil => {
            let n = b.variant() % 14 + 1;
            b.stamp(&format!("nether_fossils/fossil_{n}"), [0, 1, 0], 0);
            b.interior(0, 2, 0);
            b.focus(0, 2, 0);
        }
        Kind::NetherRuinedPortal => super::template_land::portal(b),
        Kind::BastionRemnant => treasure(b),
        Kind::EndCity => city(b),
        _ => return false,
    }
    true
}

fn treasure(b: &mut Brush) {
    b.fill([-12, -3, -12], [11, 0, 11], Block::Air);
    treasure_pieces(b.variant(), |name, offset, turn| {
        b.stamp(name, offset, turn)
    });
    b.interior(-1, 0, 2);
    b.focus(-1, 0, -2);
}

fn treasure_pieces(v: u64, mut stamp: impl FnMut(&str, [i32; 3], u64)) {
    // The basin spans -12..=11 along both axes. Mate each inner wall
    // connector with its basin socket, rotating around the half-block center.
    stamp("bastion/treasure/bases/lava_basin", [0, -5, 0], 0);
    let wall = [[-15, -5, 0], [-1, -5, -15], [14, -5, -1], [0, -5, 14]];
    let corner = [[-15, -5, -15], [14, -5, -15], [14, -5, 14], [-15, -5, 14]];
    for turn in 0..4 {
        let index = turn as usize;
        let w = (v >> (turn * 2)) % 4;
        let c = (v >> (turn + 8)) % 2;
        stamp(
            &format!("bastion/treasure/walls/bottom/wall_{w}"),
            wall[index],
            turn,
        );
        stamp(
            &format!("bastion/treasure/corners/bottom/corner_{c}"),
            corner[index],
            turn,
        );
    }
    let center = (v >> 12) % 4;
    stamp(
        &format!("bastion/treasure/bases/centers/center_{center}"),
        [-1, -4, 0],
        0,
    );
    stamp("bastion/treasure/stairs/lower_stairs", [0, 6, -8], 0);
}

/// Eligibility of the resident socket, before the survival equipment draw.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BastionPool {
    Brute,
    Melee,
    General,
}

impl super::Site {
    pub(super) fn bastion_posts(self, posts: &mut Vec<([i32; 3], BastionPool)>) {
        let v = self.variant.rotate_right(2);
        treasure_pieces(v, |name, offset, turn| {
            if !name.contains("/bases/") && !name.contains("/walls/") {
                return;
            }
            let room = crate::templates::get(name).unwrap();
            let [w, _, d] = room.size();
            let basin = name.ends_with("/lava_basin");
            room.source(v, |[x, y, z], key, marker| {
                if !key.starts_with("rustcraft:jigsaw[orientation=up_") {
                    return;
                }
                // Only the north-facing brick socket takes a melee guard.
                // The other basin connectors join the stair and central room.
                let pool = match marker {
                    "rustcraft:blackstone" => BastionPool::Brute,
                    "rustcraft:polished_blackstone_bricks" if basin && key.ends_with("_north]") => {
                        BastionPool::Melee
                    }
                    "rustcraft:basalt" | "rustcraft:air" if !basin => BastionPool::General,
                    _ => return,
                };
                let feet = y + i32::from(marker != "rustcraft:air");
                let p = Brush::turn_point([x - w / 2, feet, z - d / 2], turn);
                let p = Brush::turn_point(std::array::from_fn(|i| p[i] + offset[i]), self.variant);
                posts.push((std::array::from_fn(|i| self.origin[i] + p[i]), pool));
            });
        });
    }
}

fn city(b: &mut Brush) {
    // The stair runs occupy the lower four layers of the *next* piece.
    // Empty cells in these layers leave the floor and facade below intact.
    b.stamp("end_city/base_floor", [-6, 0, 0], 0);
    b.stamp("end_city/second_floor_1", [-6, 0, 0], 0);
    b.stamp("end_city/third_floor_2", [-6, 4, 0], 0);
    b.stamp("end_city/third_roof", [-6, 12, 0], 0);
    b.stamp("end_city/tower_base", [-6, 9, 0], 0);
    b.stamp("end_city/tower_piece", [-6, 16, 0], 0);
    b.stamp("end_city/tower_floor", [-6, 20, 0], 0);
    b.stamp("end_city/tower_top", [-6, 24, 0], 0);
    b.stamp("end_city/bridge_piece", [2, 7, 0], 1);
    b.stamp("end_city/bridge_end", [5, 7, 0], 1);
    b.fill([-1, 9, -1], [0, 11, 0], Block::Air);
    if b.variant() & 1 == 0 {
        b.stamp("end_city/ship", [14, 8, 0], 0);
        b.focus(14, 12, -7);
    } else {
        b.stamp("end_city/fat_tower_base", [13, 5, 0], 0);
        b.stamp("end_city/fat_tower_middle", [13, 9, 0], 0);
        b.stamp("end_city/fat_tower_top", [13, 17, 0], 0);
        b.focus(13, 18, 0);
    }
    b.interior(-7, 9, -4);
}

impl super::Site {
    /// The ship's display marker sits between its two chests. Rotate both
    /// the display cell and the face away from the purpur bulkhead.
    pub fn ship_frame(self) -> Option<([i32; 3], [i8; 3])> {
        if self.kind != Kind::EndCity
            || !self.generator.has_furnished_end()
            || self.variant.rotate_right(2) & 1 != 0
        {
            return None;
        }
        let p = Brush::turn_point([14, 13, -7], self.variant);
        let normal = Brush::turn_point([0, 0, 1], self.variant);
        Some((
            std::array::from_fn(|i| self.origin[i] + p[i]),
            normal.map(|n| n as i8),
        ))
    }

    /// Positions for the one-time residents of this city's actual pieces.
    /// Sentry markers carry no terrain state. Keep the placement independent
    /// of which column (or which order of columns) first reveals the city.
    pub fn sentries(self) -> Vec<[i32; 3]> {
        if self.kind != Kind::EndCity || !self.generator.has_furnished_end() {
            return Vec::new();
        }
        let mut cells = Vec::with_capacity(9);
        // All five pieces containing sentries are stamped at local turn 0.
        let mut piece = |name: &str, [cx, cy, cz]: [i32; 3], markers: &[[i32; 3]]| {
            let [w, _, d] = crate::templates::get(name).unwrap().size();
            for &[x, y, z] in markers {
                let local = [cx + x - w / 2, cy + y, cz + z - d / 2];
                let rotated = Brush::turn_point(local, self.variant);
                cells.push(std::array::from_fn(|i| self.origin[i] + rotated[i]));
            }
        };
        piece("end_city/base_floor", [-6, 0, 0], &[[3, 2, 9], [6, 2, 9]]);
        piece(
            "end_city/third_floor_2",
            [-6, 4, 0],
            &[[2, 5, 2], [11, 5, 2]],
        );
        piece("end_city/tower_top", [-6, 24, 0], &[[4, 3, 4]]);
        if self.variant.rotate_right(2) & 1 == 0 {
            piece(
                "end_city/ship",
                [14, 8, 0],
                &[[6, 4, 8], [8, 6, 27], [4, 11, 27]],
            );
        } else {
            piece(
                "end_city/fat_tower_middle",
                [13, 9, 0],
                &[[2, 2, 6], [10, 2, 6], [6, 6, 2], [6, 6, 10]],
            );
        }
        cells
    }
}

#[test]
fn treasure_posts_follow_piece_turns_and_reject_unbuilt_layouts() {
    use super::bastion_posts;
    use crate::Generator::*;
    use BastionPool::*;
    let seed = 3_905_553;
    let center = [-72, -200];
    let posts = bastion_posts(RegionalNether, seed, center);
    assert_eq!(
        posts,
        [
            ([-68, 49, -200], Brute),
            ([-80, 49, -200], Melee),
            ([-63, 44, -216], General),
            ([-65, 44, -216], General),
            ([-56, 44, -192], General),
            ([-56, 44, -194], General),
            ([-77, 44, -185], General),
            ([-68, 44, -186], General),
            ([-63, 44, -185], General),
            ([-86, 44, -209], Brute),
            ([-86, 43, -190], General),
            ([-74, 41, -203], Brute),
        ]
    );
    for g in [
        NaturalNether,
        CagesNether,
        TallNether,
        NetherOres,
        RegionalNether,
    ] {
        assert_eq!(bastion_posts(g, seed, [-110, -225]), posts);
    }
    for g in [
        NetherLandmarks,
        NetherOresWilderness,
        RegionalNetherWilderness,
        Watersheds,
        RegionalEnd,
    ] {
        assert!(bastion_posts(g, seed, center).is_empty());
    }
    assert!(bastion_posts(RegionalNether, seed, [i32::MAX, i32::MIN]).is_empty());
    for (center, count, post) in [
        ([536, -168], 14, [533, 48, -171]),
        ([-328, 696], 14, [-325, 34, 699]),
        ([216, -248], 13, [215, 34, -249]),
        ([-568, -248], 13, [-567, 46, -245]),
    ] {
        let batch = bastion_posts(RegionalNether, seed, center);
        assert_eq!(batch.len(), count, "{batch:?}");
        assert!(batch.contains(&(post, Brute)), "{batch:?}");
    }
}
