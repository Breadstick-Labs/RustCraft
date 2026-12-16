//! Animal geometry and the joint tags used by the creature vertex shader.
use super::{Vertex, cuboid};
use rustcraft_survival::life::{Creature, Point};

const INK: [f32; 3] = [0.095, 0.068, 0.095];

pub(super) fn draw(vertices: &mut Vec<Vertex>, at: Point, kind: Creature, fleece: u8) {
    if kind == Creature::Chicken {
        chicken(vertices, at);
    } else {
        quadruped(vertices, at, kind, fleece);
    }
}

fn chicken(vertices: &mut Vec<Vertex>, at: Point) {
    let mut part = |offset, half, color| cuboid(vertices, at, 0., offset, half, color);
    let col = [0.9, 0.86, 0.74];
    let gold = [0.97, 0.61, 0.16];
    part([0., 0.36, 0.], [0.20, 0.16, 0.25], col);
    part([0., 0.59, -0.18], [0.14, 0.17, 0.14], col);
    part([0., 0.56, -0.36], [0.11, 0.04, 0.055], gold);
    part([0., 0.46, -0.34], [0.05, 0.06, 0.03], [0.8, 0.18, 0.1]);
    part([0., 0.79, -0.16], [0.035, 0.05, 0.10], [0.84, 0.22, 0.15]);
    for side in [-1., 1.] {
        part([side * 0.08, 0.64, -0.322], [0.025, 0.026, 0.008], INK);
        part(
            [side * 0.2, 0.36, 0.02],
            [0.044, 0.13, 0.18],
            [0.8, 0.77, 0.64],
        );
        part([side * 0.094, 0.11, 0.], [0.026, 0.11, 0.034], gold);
    }
}

fn quadruped(vertices: &mut Vec<Vertex>, at: Point, kind: Creature, fleece: u8) {
    let col = match kind {
        Creature::Sheep if fleece & 16 != 0 => [0.68, 0.62, 0.57],
        Creature::Sheep => {
            crate::item_art::DYES[usize::from(fleece & 15)].map(|v| f32::from(v) / 255.)
        }
        Creature::Mooshroom => [0.75, 0.09, 0.07],
        Creature::Pig => [0.94, 0.57, 0.55],

        Creature::Wolf => [0.65, 0.65, 0.61],
        _ => [0.45, 0.30, 0.21],
    };
    let mut part = |offset, half, color| cuboid(vertices, at, 0., offset, half, color);
    let wool = kind == Creature::Sheep && fleece & 16 == 0;
    let wolf = kind == Creature::Wolf;
    let cow = matches!(kind, Creature::Cow | Creature::Mooshroom);
    part(
        [0., 0.70, 0.],
        if wool {
            [0.39, 0.335, 0.53]
        } else {
            [0.34, 0.29, 0.49]
        },
        col,
    );
    let face = if kind == Creature::Sheep {
        [0.66, 0.53, 0.43]
    } else {
        col
    };
    part([0., 0.89, -0.47], [0.23; 3], face);
    if wool {
        part([0., 1.085, -0.46], [0.256, 0.084, 0.25], col);
    }
    let snout = if wolf {
        INK
    } else if kind == Creature::Pig {
        [0.76, 0.36, 0.38]
    } else {
        [0.85, 0.65, 0.54]
    };
    part([0., 0.805, -0.714], [0.14, 0.071, 0.048], snout);
    for side in [-1., 1.] {
        part([side * 0.14, 0.96, -0.704], [0.037, 0.041, 0.01], INK);
        part([side * 0.068, 0.804, -0.764], [0.021, 0.022, 0.006], INK);
        part([side * 0.233, 1.037, -0.48], [0.061, 0.054, 0.068], face);
        if cow || wolf {
            part(
                [side * 0.17, 1.15, -0.44],
                [0.044, 0.088, 0.046],
                if cow { [0.9, 0.81, 0.66] } else { INK },
            );
        }
    }
    if cow {
        for (y, z) in [(0.81, 0.21), (0.56, -0.17)] {
            part([0., y, z], [0.344, 0.15, 0.128], [0.86, 0.81, 0.7]);
        }
    }

    // Opposite corners share one leg tag so the shader alternates the gait.
    for x in [-0.21, 0.21] {
        for z in [-0.32, 0.32] {
            let start = vertices.len();
            cuboid(
                vertices,
                at,
                0.,
                [x, 0.25, z],
                [0.09, 0.24, 0.1],
                if kind == Creature::Pig {
                    col
                } else {
                    [0.34, 0.27, 0.21]
                },
            );
            for v in &mut vertices[start..] {
                v.tile = u32::from(x * z > 0.);
            }
        }
    }
}

#[test]
fn young_model_edges_can_be_aimed_at_as_the_animal_turns() {
    use super::CreatureModel;
    use Creature::*;
    use rustcraft_survival::life::{Body, Life};
    use rustcraft_voxel::{World, player::Player};
    let mut w = World::new(7);
    let mut p = Player::new(7);
    let (mut total, mut misses) = (0, 0);
    for (kind, food) in [
        (Chicken, 295),
        (Cow, 296),
        (Pig, 296),
        (Sheep, 124),
        (Mooshroom, 296),
        (Wolf, 366),
    ] {
        let mut life = Life::default();
        let mut vertices = Vec::new();
        life.entity([0., 116., 0.], Body::Young(kind), 4);
        CreatureModel::Young(kind, 0).append(&mut vertices, [0.; 3]);
        let (mut rays, mut failed) = (0, 0);
        // Sample every cuboid corner from a side-on ray. Rotate the model
        // through a full turn, including both extremes of its leg swing.
        let (parts, remainder) = vertices.as_chunks::<36>();
        assert!(remainder.is_empty() && !parts.is_empty());
        for corner in parts.iter().flat_map(|b| b[..12].iter()) {
            for stride in [-0.45_f32, 0., 0.45] {
                let [x, mut y, mut z] = corner.pos;
                if corner.tile < 2 {
                    let hip = 0.2726;
                    let pivot = z.signum() * hip * 0.68;
                    let (s, c) = if corner.tile == 1 { stride } else { -stride }.sin_cos();
                    (y, z) = (
                        hip + (y - hip) * c - (z - pivot) * s,
                        pivot + (y - hip) * s + (z - pivot) * c,
                    );
                }
                for turn in 0..24 {
                    let (s, c) = (std::f32::consts::TAU * turn as f32 / 24.).sin_cos();
                    let side = x * c - z * s;
                    let depth = x * s + z * c;
                    p.feet = [side, 116., depth + 2.];
                    p.yaw = 0.;
                    p.pitch = (y - 1.62).atan2(2.);
                    rays += 1;
                    if life.feeding_target(&mut w, &p, None, food) != Some(kind) {
                        failed += 1;
                    }
                }
            }
        }
        println!("{kind:?} model rays={rays} misses={failed}");
        misses += failed;
        total += rays;
    }
    assert_eq!(total, 75_168);
    assert_eq!(misses, 0);
}
