//! The reward paths of the eight supported chamber roots. Keep connector
//! coordinates in the source piece's frame, before site rotation and clipping.
use super::*;

const NORTH: u64 = 0;
const EAST: u64 = 1;
const SOUTH: u64 = 2;
const WEST: u64 = 3;

struct Piece {
    origin: [i32; 3],
    turn: u64,
    size: [i32; 3],
}

impl Piece {
    fn centered(name: &str, y: i32) -> Self {
        let size @ [w, _, d] = templates::get(name).unwrap().size();
        Self {
            size,
            origin: [-w / 2, y, -d / 2],
            turn: 0,
        }
    }

    fn at(&self, p: [i32; 3]) -> [i32; 3] {
        let offset = Brush::turn_point(p, self.turn);
        std::array::from_fn(|i| self.origin[i] + offset[i])
    }

    // All horizontal children on these paths have a north-facing input.
    // Put it one cell beyond the parent socket, facing back towards it.
    fn join(
        &self,
        b: &mut Brush,
        socket: [i32; 3],
        side: u64,
        name: &str,
        input: [i32; 3],
    ) -> Self {
        let anchor = self.at(socket);
        let turn = (self.turn + side + 2) % 4;
        let offset = Brush::turn_point([input[0], input[1], input[2] - 1], turn);
        let size @ [w, _, d] = templates::get(name).unwrap().size();
        let child = Self {
            size,
            origin: std::array::from_fn(|i| anchor[i] - offset[i]),
            turn,
        };
        b.stamp(name, child.at([w / 2, 0, d / 2]), turn);
        child
    }

    // A socket facing into its own piece must fit the entire child inside
    // that piece. Check in the parent's local frame, before site rotation
    // or column clipping. A socket pointing out can add an exterior piece.
    fn fits(&self, socket: [i32; 3], side: u64, name: &str, input: [i32; 3]) -> bool {
        let forward = Brush::turn_point([0, 0, -1], side);
        let anchor: [i32; 3] = std::array::from_fn(|i| socket[i] + forward[i]);
        let inside = |p: [i32; 3]| (0..3).all(|i| (0..self.size[i]).contains(&p[i]));
        if !inside(anchor) {
            return true;
        }
        let far = templates::get(name).unwrap().size().map(|n| n - 1);
        [[0; 3], far].into_iter().all(|corner| {
            let delta = Brush::turn_point(std::array::from_fn(|i| corner[i] - input[i]), side + 2);
            inside(std::array::from_fn(|i| anchor[i] + delta[i]))
        })
    }

    // Each pool has exactly one weight-one match. Brush::stamp resolves
    // the jigsaw final states as well as the vault's facing and mode.
    fn ordinary(&self, b: &mut Brush, socket: [i32; 3], side: u64) {
        let name = "trial_chambers/reward/vault";
        let input = [1, 2, 0];
        if self.fits(socket, side, name, input) {
            self.join(b, socket, side, name, input);
        }
    }

    fn ominous(&self, b: &mut Brush, socket: [i32; 3], side: u64) {
        let name = "trial_chambers/reward/ominous_vault";
        let input = [1, 1, 0];
        if self.fits(socket, side, name, input) {
            self.join(b, socket, side, name, input);
        }
    }
}

pub(super) fn direct(b: &mut Brush, room: &str, name: &str) {
    let root = Piece::centered(name, 0);
    match room {
        "chamber_1" => root.ominous(b, [3, 4, 14], WEST),
        "chamber_2" => root.ominous(b, [6, 3, 14], EAST),
        "chamber_4" => {
            root.ordinary(b, [4, 3, 4], WEST);
            root.ordinary(b, [19, 8, 19], EAST);
            root.ominous(b, [4, 9, 3], NORTH);
        }
        "chamber_8" => {
            root.ordinary(b, [4, 3, 9], SOUTH);
            root.ordinary(b, [14, 3, 9], SOUTH);
            root.ordinary(b, [9, 18, 4], NORTH);
            root.ominous(b, [3, 19, 9], WEST);
        }
        "assembly" => {
            root.ordinary(b, [29, 3, 12], NORTH);
            root.ordinary(b, [13, 8, 14], WEST);
            root.ordinary(b, [4, 10, 9], WEST);
            root.ordinary(b, [4, 10, 19], WEST);
            root.ominous(b, [19, 14, 4], NORTH);
        }
        _ => unreachable!(),
    }
}

pub(super) fn branches(b: &mut Brush, room: &str, name: &str) {
    // The aligned upward sockets already put each center at [0, 1, 0].
    // Slanted's rollable joint keeps the center's original quarter turn.
    let center = Piece::centered(name, 1);
    match room {
        "eruption" => {
            // The ordinary socket is present, but its child extends one
            // block below the center. Keep the magma bed intact.
            center.ordinary(b, [3, 1, 2], WEST);
            let slice = center.join(
                b,
                [4, 5, 2],
                EAST,
                "trial_chambers/chamber/eruption/breeze_slice_1",
                [2, 5, 0],
            );
            slice.ominous(b, [2, 8, 7], SOUTH);
            let connector = slice.join(
                b,
                [2, 4, 8],
                NORTH,
                "trial_chambers/spawner/connectors/breeze",
                [1, 0, 2],
            );
            // The aligned down_north socket [1,0,0] meets up_north [1,1,0].
            b.stamp(
                "trial_chambers/spawner/breeze/breeze",
                connector.at([1, -2, 1]),
                connector.turn,
            );
        }
        "pedestal" => {
            let slice = center.join(
                b,
                [7, 2, 9],
                SOUTH,
                "trial_chambers/chamber/pedestal/ominous_slice_1",
                [2, 2, 0],
            );
            slice.ominous(b, [2, 7, 7], SOUTH);
        }
        "slanted" => {
            let arm = center.join(
                b,
                [2, 7, 4],
                SOUTH,
                "trial_chambers/chamber/slanted/ominous_upper_arm_1",
                [2, 2, 0],
            );
            arm.ominous(b, [2, 2, 3], NORTH);
        }
        _ => unreachable!(),
    }
}
