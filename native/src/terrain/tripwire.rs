//! A hinged wooden arm and an open iron eye. Local lengths are sixteenths,
//! measured from the floor at the cell center, with +Z pointing into the room.
use super::{Block, ColumnVertex, color, face_tile};

type Point = [f32; 3];
type Cell = [i32; 3];
const SIDES: [Cell; 4] = [[0, 0, -1], [1, 0, 0], [0, 0, 1], [-1, 0, 0]];

struct Model<'a> {
    mesh: &'a mut Vec<ColumnVertex>,
    base: Cell,
    light: u8,
    out: Cell,
}

impl Model<'_> {
    fn quad(&mut self, points: [Point; 4], tint: Point, tile: u32, shade: u8) {
        let [dx, _, dz] = self.out.map(|v| v as f32);
        for [x, y, z] in points {
            let local = [8. + dz * x + dx * z, y, 8. + dz * z - dx * x];
            let pos = std::array::from_fn(|i| self.base[i] as f32 + local[i] / 16.);
            self.mesh
                .push(ColumnVertex::new(pos, tint, tile, self.light, shade));
        }
    }

    fn piece(&mut self, lo: Point, hi: Point, material: Block, pose: impl Fn(Point) -> Point) {
        for axis in 0..3 {
            let u = (axis + 1) % 3;
            let v = (axis + 2) % 3;
            for positive in [false, true] {
                let order = if positive { [0, 1, 2, 3] } else { [0, 3, 2, 1] };
                let points = order.map(|i| {
                    let mut p = lo;
                    if positive {
                        p[axis] = hi[axis];
                    }
                    if i == 1 || i == 2 {
                        p[u] = hi[u];
                    }
                    if i >= 2 {
                        p[v] = hi[v];
                    }
                    pose(p)
                });
                let (face, shade) = match (axis, positive) {
                    (1, true) => (1, 0),
                    (1, false) => (2, 3),
                    (0, _) => (0, 2),
                    _ => (0, 1),
                };
                self.quad(
                    points,
                    color(material, axis, positive),
                    face_tile(material, face),
                    shade,
                );
            }
        }
    }

    // Four facets keep a fine light edge above a charcoal underside, even
    // when viewed edge-on against pale stone or in front of a dark wall.
    fn thread(&mut self, from: Point, to: Point) {
        // Keep the bright facet on the same world side as the next cell.
        let tones = if self.out[0] + self.out[2] > 0 {
            [0.24, 0.34, 0.72, 0.54]
        } else {
            [0.34, 0.24, 0.54, 0.72]
        };
        // The fine upper glint breaks near each twist. Meet the same
        // diamond section at both ends, including across column seams.
        let knot = std::array::from_fn(|i| from[i] + (to[i] - from[i]) * 0.6);
        let mut twist = section(knot);
        twist[0][0] += 0.0625;
        twist[2][0] -= 0.0625;
        for (a, b, gain) in [(section(from), twist, 0.82), (twist, section(to), 1.)] {
            for (i, value) in tones.into_iter().enumerate() {
                let j = (i + 1) % 4;
                let value = value * gain;
                self.quad(
                    [a[i], a[j], b[j], b[i]],
                    [value, value, value + 0.025],
                    509,
                    0,
                );
            }
        }
    }

    fn hook(&mut self, hook: Block, wire: Block) {
        self.piece([-2., 1., -8.], [2., 9., -6.], Block::Planks, |p| p);
        // The shaft pivots about a steel pin in the plate. The eye folds
        // independently so its hole is visible from the front when idle.
        let (arm, eye): (f32, f32) = if hook.tripwire_powered() {
            (-23., -25.)
        } else if hook.tripwire_attached() {
            (0., -14.)
        } else {
            (39., -57.)
        };
        let (rise, reach) = arm.to_radians().sin_cos();
        let shaft = |[x, y, z]: Point| [x, 5. + y * reach + z * rise, -6. + z * reach - y * rise];
        self.piece([-1., -1., -1.], [1., 1., 4.], Block::Planks, shaft);
        self.piece(
            [-1.875, 4.375, -6.],
            [1.875, 5.625, -5.25],
            Block::GrayConcrete,
            |p| p,
        );
        self.piece(
            [-1.5, 4.625, -5.25],
            [1.5, 5.375, -4.9],
            Block::IronBlock,
            |p| p,
        );

        let [_, pivot_y, pivot_z] = shaft([0., 0., 3.75]);
        let (rise, reach) = eye.to_radians().sin_cos();
        let ring = |[x, y, z]: Point| {
            [
                x,
                pivot_y + y * reach + z * rise,
                pivot_z + z * reach - y * rise,
            ]
        };
        for (x, z, width, length) in [
            (-2., 0., 4., 0.875),
            (-2., 3.25, 4., 0.75),
            (-2., 0.875, 0.875, 2.375),
            (1.125, 0.875, 0.875, 2.375),
        ] {
            let metal = if z == 0. {
                Block::GrayConcrete
            } else {
                Block::IronBlock
            };
            self.piece([x, -0.375, z], [x + width, 0.375, z + length], metal, ring);
        }
        if hook.tripwire_attached() || wire.launch_id() == 248 {
            let tip = ring([0., 0., 3.5]);
            let end = [0., seam(hook, wire), 8.];
            if hook.tripwire_attached() {
                self.thread(tip, end);
            } else {
                let bend = [0.625, 0.5, 3.];
                self.thread(tip, bend);
                self.thread(bend, end);
            }
        }
    }
}

fn section([x, y, z]: Point) -> [Point; 4] {
    [
        [x - 0.1875, y, z],
        [x, y - 0.1875, z],
        [x + 0.1875, y, z],
        [x, y + 0.1875, z],
    ]
}

// Both cells choose the same profile even if one is a slack side branch
// of a taut circuit, or a hook has just changed state on a column border.
fn seam(a: Block, b: Block) -> f32 {
    if a.tripwire_attached() || b.tripwire_attached() {
        2.
    } else {
        1.25
    }
}

pub(super) fn append(
    mesh: &mut Vec<ColumnVertex>,
    base: Cell,
    block: Block,
    light: u8,
    p: Cell,
    read: &impl Fn(Cell) -> Block,
) {
    let neighbor = |d: Cell| read(std::array::from_fn(|i| p[i] + d[i]));
    let mut model = Model {
        mesh,
        base,
        light,
        out: [0, 0, 1],
    };
    if block.launch_id() == 247 {
        model.out = block.support().unwrap().map(|v| -v);
        model.hook(block, neighbor(model.out));
        return;
    }

    let sides = SIDES.map(neighbor);
    let connected = |i: usize| match sides[i].launch_id() {
        248 => true,
        247 => sides[i].support() == Some(SIDES[i]),
        _ => false,
    };
    let isolated = !(0..4).any(connected);
    let taut = block.tripwire_attached();
    let height = if taut { 2. } else { 0.875 } - if block.tripwire_powered() { 0.375 } else { 0. };
    for (i, out) in SIDES.into_iter().enumerate() {
        if !isolated && !connected(i) {
            continue;
        }
        model.out = out;
        let start = [0., height, 0.];
        let end = [0., seam(block, sides[i]), if isolated { 3. } else { 8. }];
        if isolated {
            model.quad(section(end), [0.45; 3], 509, 0);
        } else if !connected((i + 2) % 4) {
            let mut cap = section(start);
            cap.reverse();
            model.quad(cap, [0.45; 3], 509, 0);
        }
        if taut || isolated {
            model.thread(start, end);
        } else {
            let bend = [0.75, 0.5, 4.];
            model.thread(start, bend);
            model.thread(bend, end);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draw(block: Block, sides: [Block; 4]) -> Vec<ColumnVertex> {
        let mut mesh = vec![];
        append(
            &mut mesh,
            [-1, 42, 16],
            block,
            0xd2,
            [15, 42, 0],
            &|[x, y, z]| {
                sides[SIDES
                    .iter()
                    .position(|&d| d == [x - 15, y - 42, z])
                    .unwrap()]
            },
        );
        assert!(!mesh.is_empty() && mesh.len().is_multiple_of(4));
        for v in &mesh {
            assert_eq!(v.color_light[3], 0xd2);
            assert!(!v.translucent());
            let [x, y, z] = v.position();
            assert!(
                (-1.0..=0.).contains(&x) && (42.0..43.).contains(&y) && (16.0..=17.).contains(&z)
            );
        }
        mesh
    }

    fn edge(mesh: &[ColumnVertex], side: Cell) -> Vec<(u16, i32, u8)> {
        let [dx, _, dz] = side.map(|v| v as f32);
        let mut profile = vec![];
        for v in mesh {
            let [x, z] = [v.xz[0] + 0.5, v.xz[1] - 16.5];
            if dx * x + dz * z == 0.5 {
                profile.push((
                    v.height,
                    ((dz.abs() * x - dx.abs() * z) * 256.) as i32,
                    v.color_light[0],
                ));
            }
        }
        profile.sort_unstable();
        profile
    }

    #[test]
    fn all_sixteen_wire_masks_reach_only_their_neighbors() {
        for mask in 0..16 {
            let sides = std::array::from_fn(|i| {
                if mask & (1 << i) == 0 {
                    Block::TripwireHook.attached(SIDES[i].map(|v| -v)).unwrap()
                } else {
                    Block::Tripwire
                }
            });
            for wire in [
                Block::Tripwire,
                Block::PoweredTripwire,
                Block::AttachedTripwire,
                Block::PoweredAttachedTripwire,
            ] {
                let mesh = draw(wire, sides);
                for (i, side) in SIDES.into_iter().enumerate() {
                    assert_eq!(!edge(&mesh, side).is_empty(), mask & (1 << i) != 0);
                }
            }
        }
    }

    #[test]
    fn loose_branch_and_taut_crossing_share_the_same_seam() {
        let crossing = draw(Block::AttachedTripwire, [Block::Tripwire; 4]);
        let branch = draw(Block::Tripwire, [Block::AttachedTripwire; 4]);
        for side in SIDES {
            assert_eq!(edge(&crossing, side), edge(&branch, side.map(|v| -v)));
        }
    }

    #[test]
    fn wall_plate_stays_fixed_while_the_eye_drops_and_the_cord_matches_across_seams() {
        for wall in SIDES {
            let out = wall.map(|v| -v);
            let mut last = u16::MAX;
            for block in [Block::TripwireHook, Block::AttachedHook, Block::PoweredHook] {
                let hook = block.attached(wall).unwrap();
                let mesh = draw(hook, [Block::Tripwire; 4]);
                assert!(!edge(&mesh, wall).is_empty());
                let plate = draw(Block::TripwireHook.attached(wall).unwrap(), [Block::Air; 4]);
                assert_eq!(edge(&mesh, wall), edge(&plate, wall));
                assert!(edge(&plate, out).is_empty());
                let iron = mesh
                    .iter()
                    .filter(|v| u32::from(v.material & 511) / 3 == 42);
                let low = iron.map(|v| v.height).min().unwrap();
                assert!(low < last);
                last = low;
                let wire = draw(Block::Tripwire, [hook; 4]);
                assert!(!edge(&wire, wall).is_empty());
                assert_eq!(edge(&mesh, out), edge(&wire, wall));
            }
        }
    }
}
