use super::super::{CreatureModel, Vertex};
use rustcraft_survival::life::{Body, Creature::*, Life};
use rustcraft_voxel::{World, player::Player};

fn mesh(ornate: bool, key: CreatureModel) -> Vec<Vertex> {
    let mut vertices = Vec::new();
    key.append_with_style(&mut vertices, [0.; 3], ornate);
    vertices
}

// Follow the same two hip pivots and young scale as voxel.wgsl.
fn young_pose(vertex: Vertex, stride: f32) -> [f32; 3] {
    let joint = vertex.tile & 255;
    let [x, y, z] = vertex.pos;
    let (hip, pivot, swing) = match joint {
        255 => return vertex.pos,
        0 | 1 => (0.2726, z.signum() * 0.2726 * 0.68, stride),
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
    for ornate in [false, true] {
        let mut w = World::new(7);
        let mut p = Player::new(7);
        for (kind, food, fleece) in [
            (Chicken, 295, 0),
            (Cow, 296, 0),
            (Pig, 296, 0),
            (Sheep, 124, 0),
            (Sheep, 124, 16),
            (Mooshroom, 296, 0),
            (Wolf, 366, 0),
        ] {
            let mut life = Life::default();
            life.entity([0., 116., 0.], Body::Young(kind), 4);
            life.entities[0].fleece = fleece;
            let vertices = mesh(ornate, CreatureModel::Young(kind, fleece));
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
                                "{kind:?}, ornate {ornate}, fleece {fleece}, part {index}, corner {corner}, stride {stride}, turn {turn}"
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
    for ornate in [false, true] {
        for kind in [Chicken, Cow, Mooshroom, Pig, Sheep, Wolf] {
            for model in [CreatureModel::Adult(kind, 0), CreatureModel::Young(kind, 0)] {
                let mut feet = [false; 4];
                let ceiling = if kind == Chicken { 0.84 } else { 1.24 };
                for vertex in mesh(ornate, model) {
                    let [x, y, z] = vertex.pos;
                    assert!((0. ..=ceiling).contains(&y), "{kind:?} at {y}");
                    if y == 0. {
                        let joint = if kind == Chicken {
                            12 + u32::from(x > 0.)
                        } else {
                            u32::from(x * z > 0.)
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
fn shorn_sheep_hide_their_dye_until_the_fleece_returns() {
    for ornate in [false, true] {
        for size in [CreatureModel::Adult, CreatureModel::Young] {
            let clipped = mesh(ornate, size(Sheep, 16));
            let mut wool = std::collections::HashSet::new();
            for color in 0..16 {
                assert_eq!(
                    bytemuck::cast_slice::<_, u8>(&mesh(ornate, size(Sheep, color | 16))),
                    bytemuck::cast_slice::<_, u8>(&clipped)
                );
                let dyed = mesh(ornate, size(Sheep, color));
                assert!(wool.insert(bytemuck::cast_slice::<_, u8>(&dyed).to_vec()));
            }
        }
    }
}

#[test]
fn saddle_keeps_the_same_pig_and_centers_the_rider_at_one_block() {
    for ornate in [false, true] {
        let pig = mesh(ornate, CreatureModel::Adult(Pig, 0));
        let saddled = mesh(ornate, CreatureModel::SaddledPig);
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
