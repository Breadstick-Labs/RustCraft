use super::*;
use rustcraft_survival::{Stack, life::horses::Tack};
use std::collections::HashSet;

fn signature(mesh: &[Vertex]) -> Vec<([u32; 3], [u32; 3], u32)> {
    mesh.iter()
        .map(|v| (v.pos.map(f32::to_bits), v.color.map(f32::to_bits), v.tile))
        .collect()
}

#[test]
fn all_markings_and_ages_distinct_in_both_looks_and_legs_hinge_as_pairs() {
    let mut looks = HashSet::new();
    for ornate in [false, true] {
        for young in [false, true] {
            for code in 0..35 {
                let mut mesh = vec![];
                draw(
                    &mut mesh,
                    [0.; 3],
                    Coat::from_code(code).unwrap(),
                    young,
                    ornate,
                );
                assert!(mesh.len().is_multiple_of(36));
                assert!(mesh.len() < 3_000);
                let mut feet = HashSet::new();
                for v in &mesh {
                    let [x, y, z] = v.pos;
                    assert!(x.abs() < 0.4 && z.abs() < 1.16 && (0.0..1.85).contains(&y));
                    assert!(v.color.iter().all(|a| (0.0..=1.0).contains(a)));
                    if y == 0. {
                        feet.insert((x > 0., z > 0.));
                    }
                    if y == 0. {
                        assert!(matches!(v.tile, 28 | 29));
                    }
                    if matches!(v.tile, 26..=29) {
                        assert_eq!(v.tile & 1, u32::from(x * z > 0.));
                    }
                }
                assert_eq!(feet.len(), 4);
                assert!(looks.insert(signature(&mesh)));
            }
        }
    }
    assert_eq!(looks.len(), 140);
}

#[test]
fn independent_tack_layers_keep_the_same_origin_and_dye_only_leather_plates() {
    for ornate in [false, true] {
        let gear = |armor, saddle, ridden| {
            let mut mesh = vec![];
            equipment(&mut mesh, [0.; 3], Tack { saddle, armor }, ridden, ornate);
            assert!(
                mesh.iter()
                    .all(|v| matches!(v.tile, u32::MAX | 26 | 27 | 30 | 31) && v.pos[1] > 0.)
            );
            signature(&mesh)
        };
        assert!(gear(None, None, true).is_empty());
        let saddle = Some(Stack::one(329));
        let seat = gear(None, saddle, false);
        let ridden = gear(None, saddle, true);
        assert!(ridden.starts_with(&seat[..3 * 36]) && ridden.len() > seat.len());
        // The extra reins run from the bit back toward the rider.
        for (position, _, _) in &ridden[seat.len()..] {
            assert!((-0.86..-0.13).contains(&f32::from_bits(position[2])));
        }
        let mut looks = HashSet::new();
        for kind in Armor::ALL {
            let stack = Some(Stack::one(kind as u16));
            let plate = gear(stack, None, false);
            assert!(looks.insert(plate.clone()));
            let both = gear(stack, saddle, true);
            assert!(both.starts_with(&plate) && both.ends_with(&ridden));
        }
        let plain = Stack::one(512);
        let dyed = Armor::dye(plain, &[[0, 255, 0]]);
        let a = gear(Some(plain), None, false);
        let b = gear(dyed, None, false);
        assert_ne!(a, b);
        assert_eq!(a.len(), b.len());
        assert!(a.iter().zip(&b).all(|(a, b)| a.0 == b.0));
        assert!(a.iter().zip(&b).any(|(a, b)| a.1 == b.1));
    }
}

#[test]
fn the_muzzle_reaches_grass_without_crossing_it_at_any_grazing_sample() {
    for young in [false, true] {
        let mut mesh = Vec::new();
        draw(&mut mesh, [0.; 3], Coat::from_code(0).unwrap(), young, true);
        let scale = if young { 0.7 } else { 1. } / 32.;
        let root = Vec3::new(0., 29., -12.);
        let poll = Vec3::from(POLL);
        for frame in 0..=63 {
            let graze = frame as f32 / 63.;
            let neck = Quat::from_rotation_x(graze * if young { -2.025 } else { -1.831 });
            let nod = Quat::from_rotation_x(-0.71 * graze);
            let joint = root + neck * (poll - root);
            let clearance = mesh
                .iter()
                .filter(|v| v.tile == 30)
                .map(|v| (joint + nod * (Vec3::from(v.pos) / scale - poll)).y * scale)
                .fold(f32::INFINITY, f32::min);
            assert!(clearance >= 0., "{young} {frame} {clearance}");
            if frame == 63 {
                assert!(clearance < 0.02, "{young} {clearance}");
            }
        }
    }
}
