use super::super::{CreatureModel, Vertex};
use glam::Vec3;
use rustcraft_survival::life::{Body, Creature::*, Life};
use rustcraft_voxel::{World, player::Player};

fn mesh(key: CreatureModel) -> Vec<Vertex> {
    let mut vertices = Vec::new();
    key.append(&mut vertices, [0.; 3]);
    vertices
}

// Follow the same two hip pivots and young scale as voxel.wgsl.
fn young_pose(vertex: Vertex, stride: f32) -> [f32; 3] {
    let joint = vertex.tile & 255;
    let [x, y, z] = vertex.pos;
    let (hip, pivot, swing) = match joint {
        80..=83 | 93 | 95 | 168..=171 | 174 | 255 => return vertex.pos,
        0 | 1 => (0.2726, z.signum() * 0.2726 * 0.68, stride),
        84 | 85 => {
            let side = if joint == 84 { -1. } else { 1. };
            let w = (1. - y / (0.34 * 0.5)).clamp(0., 1.);
            return [x, y + 0.04 * w, z + w * side * stride * 0.24 * 0.5];
        }
        22 | 23 => (
            8. * 0.58 / 17.5,
            if z > 0. { 5. } else { -3. } * 0.58 / 17.5,
            stride,
        ),
        172 | 173 => {
            let sign = if joint == 172 { -1. } else { 1. };
            let weight = (1. - y / (0.4 * 0.58)).clamp(0., 1.);
            return [
                x,
                y + 0.08 * 0.58 * weight,
                z + weight * stride * sign * 0.36 * 0.58,
            ];
        }
        12 | 13 => (6. / 32. * 0.58, 0., stride * (7. / 9.)),
        _ => panic!("unexpected joint {joint}"),
    };
    let (s, c) = if joint & 1 == 1 { swing } else { -swing }.sin_cos();
    [
        x,
        hip + (y - hip) * c - (z - pivot) * s,
        pivot + (y - hip) * s + (z - pivot) * c,
    ]
}

#[test]
fn young_model_edges_can_be_aimed_at_as_the_animal_turns() {
    {
        let mut w = World::new(7);
        let mut p = Player::new(7);
        for (kind, food, fleece) in [
            (Chicken, 295, 0),
            (Cow, 296, 0),
            (Pig, rustcraft_survival::alchemy::CARROT, 0),
            (Pig, rustcraft_survival::alchemy::CARROT, 1),
            (Pig, rustcraft_survival::alchemy::CARROT, 2),
            (Sheep, 124, 0),
            (Sheep, 124, 16),
            (Mooshroom, 296, 0),
            (Wolf, 366, 0),
        ] {
            let mut life = Life::default();
            life.entity([0., 116., 0.], Body::Young(kind), 4);
            if kind == Sheep {
                life.entities[0].set_shorn(fleece == 16);
            } else {
                life.entities[0].paint(fleece);
            }
            let vertices = mesh(CreatureModel::Young(kind, fleece));
            // Both X faces contain all eight corners. Sample each once at rest
            // and at both extremes of the stride, through a complete turn.
            let (parts, remainder) = vertices.as_chunks::<36>();
            assert!(remainder.is_empty() && !parts.is_empty());
            for (index, part) in parts.iter().enumerate() {
                for corner in [0, 1, 2, 5, 6, 7, 8, 11] {
                    for stride in [-0.45_f32, 0., 0.45] {
                        let [x, y, z] = young_pose(part[corner], stride);
                        for turn in 0..24 {
                            let (s, c) = (std::f32::consts::TAU * turn as f32 / 24.).sin_cos();
                            let side = x * c - z * s;
                            let depth = x * s + z * c;
                            p.feet = [side, 116., depth + 2.];
                            p.yaw = 0.;
                            p.pitch = (y - 1.62).atan2(2.);
                            assert_eq!(
                                life.feeding_target(&mut w, &p, None, food),
                                Some(kind),
                                "{kind:?}, , fleece {fleece}, part {index}, corner {corner}, stride {stride}, turn {turn}"
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn feet_touch_the_ground_and_ears_clear_the_courtship_marker() {
    {
        for kind in [Chicken, Cow, Mooshroom, Pig, Sheep, Wolf] {
            for model in [CreatureModel::Adult(kind, 0), CreatureModel::Young(kind, 0)] {
                let mut feet = [false; 4];
                let ceiling = match kind {
                    Chicken => 0.84,
                    Sheep => 1.30,
                    Cow | Mooshroom => 1.41,
                    _ => 1.24,
                };
                for vertex in mesh(model) {
                    let [x, y, z] = vertex.pos;
                    assert!((0. ..=ceiling).contains(&y), "{kind:?} at {y}");
                    if y == 0. {
                        let joint = if kind == Chicken {
                            12 + u32::from(x > 0.)
                        } else {
                            u32::from(x * z > 0.)
                                + match kind {
                                    Pig => 84,
                                    Sheep => 22,
                                    Wolf => 172,
                                    Cow | Mooshroom
                                        if matches!(model, CreatureModel::Adult(..)) =>
                                    {
                                        26
                                    }
                                    _ => 0,
                                }
                        };
                        assert_eq!(vertex.tile & 255, joint, "{kind:?}");
                        feet[usize::from(x > 0.) * 2 + usize::from(z > 0.)] = true;
                    }
                }
                assert!(feet.into_iter().all(|contact| contact), "{kind:?}");
            }
        }
    }
}

#[test]
fn rainbow_wool_only_tints_fleece_and_uses_one_mesh_per_shape() {
    for body in [Body::Creature(Sheep), Body::Young(Sheep)] {
        let mut life = crate::avatars::Cast::default();
        life.entity([0.; 3], body, 8);
        let e = &mut life.entities[0];
        for shorn in [false, true] {
            e.form = rustcraft_survival::life::Form::Wool { dye: 14, shorn };
            e.set_rainbow_wool(None);
            let ordinary = CreatureModel::of(e).unwrap();
            e.set_rainbow_wool(Some(0));
            let cycling = CreatureModel::of(e).unwrap();
            assert!(ordinary != cycling);
            for tick in 1..=400 {
                e.form = rustcraft_survival::life::Form::Wool {
                    dye: (tick % 16) as u8,
                    shorn,
                };
                e.set_rainbow_wool(Some(tick));
                assert!(CreatureModel::of(e) == Some(cycling));
            }
            {
                let plain = mesh(ordinary);
                assert!(plain.iter().all(|v| v.color[0] >= 0.));
                let animated = mesh(cycling);
                let wool = animated.iter().filter(|v| v.color[0] < 0.).count();
                assert_eq!(wool > 0, !shorn || matches!(body, Body::Creature(_)));
                assert!(wool < animated.len());
                assert_eq!(plain.len(), animated.len());
                for (a, b) in plain.iter().zip(&animated) {
                    assert_eq!((a.tile, a.pos), (b.tile, b.pos));
                    if b.color[0] >= 0. {
                        assert_eq!(a.color, b.color);
                    }
                }
            }
        }
    }
}

#[test]
fn only_dyed_adults_keep_short_tufts_and_regrow_the_whole_coat() {
    {
        for size in [CreatureModel::Adult, CreatureModel::Young] {
            let clipped = mesh(size(Sheep, 16));
            let mut parts = Vec::new();
            size(Sheep, 16).build(&mut parts, [0.; 3]);
            let coat = super::Shorn as u8;
            let torso = parts
                .as_chunks::<36>()
                .0
                .iter()
                .position(|part| part.iter().any(|v| v.marking == coat))
                .expect("clipped torso");
            let mut wool = std::collections::HashSet::new();
            let mut stubble = std::collections::HashSet::new();
            let adult = matches!(size(Sheep, 0), CreatureModel::Adult(..));
            for color in 0..16 {
                let shorn = mesh(size(Sheep, color | 16));
                stubble.insert(bytemuck::cast_slice::<_, u8>(&shorn).to_vec());
                assert_eq!(shorn.len(), clipped.len());
                for (i, (a, b)) in clipped.iter().zip(&shorn).enumerate() {
                    assert_eq!((a.pos, a.tile), (b.pos, b.tile));
                    assert_eq!(a.color != b.color, adult && color != 0 && i / 36 == torso);
                }
                let dyed = mesh(size(Sheep, color));
                assert!(wool.insert(bytemuck::cast_slice::<_, u8>(&dyed).to_vec()));
            }
            assert_eq!(stubble.len(), if adult { 16 } else { 1 });
        }
    }
}

#[test]
fn saddle_keeps_the_same_pig_and_centers_the_rider_at_one_block() {
    {
        let pig = mesh(CreatureModel::Adult(Pig, 0));
        let saddled = mesh(CreatureModel::SaddledPig(0));
        let (body, tack) = saddled.split_at(pig.len());
        assert_eq!(
            bytemuck::cast_slice::<_, u8>(body),
            bytemuck::cast_slice::<_, u8>(&pig)
        );
        let mut seat_height = 0_f32;
        for part in tack.as_chunks::<36>().0 {
            let [mut lo, mut hi] = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
            for vertex in part {
                for axis in 0..3 {
                    lo[axis] = lo[axis].min(vertex.pos[axis]);
                    hi[axis] = hi[axis].max(vertex.pos[axis]);
                }
            }
            if lo[0] < 0. && hi[0] > 0. && lo[2] < 0. && hi[2] > 0. {
                seat_height = seat_height.max(hi[1]);
            }
        }
        assert_eq!(seat_height, 1.);
    }
}

// Measure the mesh as the renderer sees it. The structural landmarks keep
// individual parts in proportion even if the overall bounding box is unchanged.
fn part_bounds(model: CreatureModel, scale: f32) -> Vec<(Vec3, Vec3)> {
    mesh(model)
        .as_chunks::<36>()
        .0
        .iter()
        .map(|part| {
            let points = part.map(|v| Vec3::from(v.pos) * scale);
            let lo = points.into_iter().reduce(Vec3::min).unwrap();
            let hi = points.into_iter().reduce(Vec3::max).unwrap();
            (lo, hi)
        })
        .collect()
}

#[test]
fn cattle_keep_the_crown_above_the_back_and_clear_of_the_courtship_marker() {
    for kind in [Cow, Mooshroom] {
        for coat in 0..kind.coats().len() as u8 {
            let parts = part_bounds(CreatureModel::Adult(kind, coat), 32.);
            let bounds = |size: [f32; 3]| {
                parts
                    .iter()
                    .copied()
                    .find(|&(lo, hi)| hi - lo == Vec3::from(size))
                    .unwrap_or_else(|| panic!("{kind:?} coat {coat} lacks {size:?}"))
            };
            let (chest, back) = bounds([24., 20., 32.]);
            let (chin, crown) = bounds([16., 16., 12.]);
            let (_, udder) = bounds([8., 3., 7.]);
            assert!(crown.z > chest.z && chin.y < back.y);
            assert!(crown.y > back.y);
            assert_eq!(udder.y, chest.y);
            assert!(parts.iter().all(|(_, hi)| hi.y <= 45.));
        }
    }
}

#[test]
fn classic_pig_and_wolf_keep_their_profiles_at_world_scale() {
    let dimensions = |model, scale| {
        let parts = part_bounds(model, scale);
        move |size: [f32; 3]| {
            parts
                .iter()
                .filter(|&&(lo, hi)| (hi - lo).abs_diff_eq(Vec3::from(size), 0.001))
                .count()
        }
    };
    let pig = dimensions(CreatureModel::Adult(Pig, 0), 32.);
    assert_eq!(pig([20., 16., 32.]), 1); // trunk
    assert_eq!(pig([16.; 3]), 1); // head
    assert_eq!(pig([8., 6., 2.]), 1); // shallow snout
    assert_eq!(pig([8., 12., 8.]), 4);
    let wolf = dimensions(CreatureModel::Adult(Wolf, 0), 17.5);
    assert_eq!(wolf([8., 7., 6.]), 1); // broader shoulders
    assert_eq!(wolf([6., 6., 12.]), 1);
    assert_eq!(wolf([6., 6., 4.]), 1); // inset head
    assert_eq!(wolf([3.; 3]), 1);
    assert_eq!(wolf([2., 2., 1.]), 2);
    assert_eq!(wolf([2., 7.5, 2.]), 4);
}

#[test]
fn classic_shearing_removes_hood_and_cuffs_without_moving_the_animal() {
    let full = part_bounds(CreatureModel::Adult(Sheep, 0), 17.5);
    let shorn = part_bounds(CreatureModel::Adult(Sheep, 16), 17.5);
    let cuffs = |parts: &[(Vec3, Vec3)]| {
        parts
            .iter()
            .filter(|&&(lo, hi)| {
                (hi - lo).abs_diff_eq(Vec3::new(5., 7., 5.), 0.001) && (lo.y - 5.5).abs() < 0.001
            })
            .count()
    };
    assert_eq!((cuffs(&full), cuffs(&shorn)), (4, 0));
    for parts in [&full, &shorn] {
        let (lo, hi) = parts.iter().min_by(|a, b| a.0.z.total_cmp(&b.0.z)).unwrap();
        assert!(lo.abs_diff_eq(Vec3::new(-3., 16., -13.), 0.001));
        assert!((*hi - *lo).abs_diff_eq(Vec3::new(6., 6., 8.), 0.001));
    }
    let legs = |parts: &[(Vec3, Vec3)]| {
        parts
            .iter()
            .copied()
            .filter(|(lo, _)| lo.y.abs() < 0.001)
            .collect::<Vec<_>>()
    };
    assert_eq!(legs(&full).len(), 4);
    assert_eq!(legs(&full), legs(&shorn));
}

#[test]
fn pig_coats_keep_their_head_ears_and_tack_across_voice_changes() {
    {
        for (body, saddled) in [
            (Body::Creature(Pig), false),
            (Body::Creature(Pig), true),
            (Body::Young(Pig), false),
        ] {
            let mut life = crate::avatars::Cast::default();
            life.entity([0.; 3], body, 10);
            let e = life.entities.first_mut().unwrap();
            e.set_saddled(saddled);
            let mut shapes = std::collections::HashSet::new();
            for coat in 0..=2 {
                e.paint(coat);
                let baseline = CreatureModel::of(e).unwrap();
                let vertices = mesh(baseline);
                let tags: Vec<_> = vertices.iter().map(|v| v.tile & 255).collect();
                assert!(tags.contains(&80));
                assert!(tags.contains(&95));
                assert!(shapes.insert(bytemuck::cast_slice::<_, u8>(&vertices).to_vec()));
                for voice in 0..=7 {
                    e.form = rustcraft_survival::life::Form::breed(Pig, coat, voice);
                    assert!(CreatureModel::of(e) == Some(baseline));
                }
                if saddled {
                    let pig = mesh(CreatureModel::Adult(Pig, coat));
                    assert!(vertices.len() > pig.len());
                    assert_eq!(
                        bytemuck::cast_slice::<_, u8>(&vertices[..pig.len()]),
                        bytemuck::cast_slice::<_, u8>(&pig)
                    );
                }
            }
            e.form = rustcraft_survival::life::Form::Natural;
            let default = CreatureModel::of(e);
            for coat in 3..=15 {
                e.paint(coat);
                assert!(CreatureModel::of(e) == default);
            }
        }
    }
}

#[test]
fn regional_coats_and_shearing_change_the_mesh_without_voice_aliases() {
    {
        for kind in [Cow, Mooshroom, Wolf, Pig, Chicken, SnowGolem] {
            for young in [false, true] {
                if young && kind == SnowGolem {
                    continue;
                }
                let mut looks = std::collections::BTreeSet::new();
                for code in 0..kind.coats().len() as u8 {
                    let model = if young {
                        CreatureModel::Young(kind, code)
                    } else {
                        CreatureModel::Adult(kind, code)
                    };
                    let vertices = mesh(model);
                    assert!(
                        looks.insert(bytemuck::cast_slice::<_, u8>(&vertices).to_vec()),
                        "{kind:?} {code} young={young} "
                    );
                    for voice in 0..kind.voices().len().max(1) as u8 {
                        let mut life = crate::avatars::Cast::default();
                        life.entity(
                            [0.; 3],
                            if young {
                                Body::Young(kind)
                            } else {
                                Body::Creature(kind)
                            },
                            10,
                        );
                        life.entities[0].form =
                            rustcraft_survival::life::Form::breed(kind, code, voice);
                        assert!(CreatureModel::of(&life.entities[0]) == Some(model));
                    }
                }
                if kind == Wolf && !young {
                    let collared = mesh(CreatureModel::Adult(Wolf, 16));
                    assert!(looks.insert(bytemuck::cast_slice::<_, u8>(&collared).to_vec()));
                }
            }
        }
    }
}
