use super::*;
use crate::textures::{Look, mob};
use rustcraft_survival::{
    fish::{Fish, Pattern, Tropical},
    life::Creature::*,
};
use std::collections::BTreeSet;

#[test]
fn motion_and_texture_addresses_survive_every_render_selector() {
    for look in Look::ALL {
        let ornate = look == Look::Storybook;
        let page = mob::builtin(look);
        let catalog = mob::catalog(ornate);
        let mut skins = BTreeSet::new();
        let mut hinges = BTreeSet::new();
        for model in roster::inventory() {
            let (model, _) = model.batch(ornate);
            let mut mesh = vec![];
            model.build(&mut mesh, [0.; 3], ornate);
            if mesh.is_empty() {
                continue;
            }
            skins.insert(model.skin());
            let skin = catalog.skin(model.skin()).unwrap();
            let gpu = bake(model, ornate, &mesh);
            assert_eq!(gpu.len(), mesh.len());
            for (a, b) in mesh.iter().zip(&gpu) {
                assert_eq!((b.pos, b.motion), (a.pos, a.tile));
                if a.projectile {
                    assert_eq!(b.uv, [0, 0]);
                    continue;
                }
                let [x, y] = b.uv.map(|v| u32::from(v) / 16);
                let [u, v] = skin.origin;
                assert!((u..u + skin.size.0).contains(&x));
                assert!((v..v + skin.size.1).contains(&y));
                assert!(
                    page[(x, y)][3] > 0 || catalog.cutouts,
                    "{} has a missing texel {x} {y}",
                    skin.name
                );
                if a.tile > 255 && a.tile != u32::MAX {
                    hinges.insert(a.tile as u8);
                }
            }
        }
        for joint in [41, 45, 47, 97, 217] {
            assert!(hinges.contains(&joint), "joint {joint}");
        }
        for &kind in Creature::ALL {
            assert!(skins.contains(kind.symbol()));
        }
        let baked = catalog
            .skins
            .iter()
            .filter(|s| s.name != "Dragon")
            .map(|s| s.name)
            .collect::<BTreeSet<_>>();
        assert_eq!(skins, baked);
    }
}

#[test]
fn faces_are_oriented_outward_and_use_inset_fixed_point_coordinates() {
    let mut points = vec![];
    cuboid(&mut points, [0.; 3], 0., [0.; 3], [1., 2., 3.], [1.; 3]);
    let part: &[Vertex; 36] = points.as_slice().try_into().unwrap();
    assert_eq!(uv::extent(part), [2., 4., 6.]);
    for (f, side) in uv::Face::ALL.into_iter().zip(part.as_chunks::<6>().0) {
        for (i, v) in side.iter().enumerate() {
            let [x, y, z] = v.pos;
            use uv::Face::*;
            let (right, down) = match f {
                NegX => (z, -y),
                PosX => (-z, -y),
                Top => (x, z),
                Bottom => (x, -z),
                Front => (-x, -y),
                Back => (x, -y),
            };
            assert_eq!(f.corner(i), [u16::from(right > 0.), u16::from(down > 0.)]);
        }
    }
    assert_eq!(uv::Rect([4095, 4095, 1, 1]).texel([1, 1]), [u16::MAX; 2]);
}

#[test]
fn swatches_change_only_instance_data() {
    for ornate in [false, true] {
        let mut shapes = std::collections::HashSet::new();
        let mut tints = BTreeSet::new();
        for pattern in Pattern::ALL {
            for colors in 0..=255 {
                let model = CreatureModel::Fish(Fish::Tropical(Tropical { pattern, colors }));
                let (key, tint) = model.batch(ornate);
                shapes.insert(key);
                tints.insert(tint);
            }
        }
        assert_eq!((shapes.len(), tints.len()), (12, 256));
        for code in 0..16 {
            let wool = CreatureModel::Adult(Sheep, code);
            let (model, tint) = wool.batch(ornate);
            assert!(model == CreatureModel::Adult(Sheep, 32));
            assert_ne!(tint, 0);
            let (shorn, dye) = CreatureModel::Adult(Sheep, 16 | code).batch(ornate);
            assert!(shorn == CreatureModel::Adult(Sheep, 48));
            assert_eq!(dye, if code == 0 { u32::MAX } else { tint });
            assert!(shorn.batch(ornate) == (shorn, 0));
            let (lamb, _) = CreatureModel::Young(Sheep, 16 | code).batch(ornate);
            assert!(lamb == CreatureModel::Young(Sheep, 16));
        }
        let mut armor = std::collections::HashSet::new();
        for n in 0..=65535u32 {
            let key = CreatureModel::WolfArmor {
                seated: false,
                dye: Some([n as u8, (n >> 8) as u8, 12]),
                cracks: 1,
            };
            let (model, tint) = key.batch(ornate);
            armor.insert(model);
            assert_eq!(tint & 0xffff, n);
        }
        assert_eq!(armor.len(), 1);
    }
}

#[test]
fn imported_beard_inherits_head_pivot_and_preserves_scale_through_the_box_net() {
    let goat = CreatureModel::Adult(Goat, 0);
    let mut mesh = Vec::new();
    goat.build(&mut mesh, [0.; 3], true);
    let gpu = bake(goat, true, &mesh);
    let mut visited = Vec::new();
    for (part, painted) in mesh.as_chunks::<36>().0.iter().zip(gpu.as_chunks::<36>().0) {
        let Some(def) = part[0].imported else {
            continue;
        };
        visited.push(def.name);
        for side in painted {
            assert_eq!(side.motion.to_le_bytes(), [217, 0, 14, (-12i8) as u8]);
        }
        for (units, n) in uv::extent(part).into_iter().zip(def.key.extent) {
            assert!(
                (units * 32. - n as f32).abs() < 0.0001,
                "{} changed scale",
                def.name
            );
        }
        let center = (glam::Vec3::from(part[0].pos) + glam::Vec3::from(part[11].pos)) * 16.;
        assert!(center.z < -22.);
        let front = &painted[24..30];
        let flipped = front[1].uv[0] < front[0].uv[0];
        assert_eq!(flipped, def.name == "BeardTip");
    }
    assert_eq!(visited, ["ThroatRuff", "BeardTip"]);
    for (model, ornate) in [(goat, false), (CreatureModel::Young(Goat, 0), true)] {
        mesh.clear();
        model.build(&mut mesh, [0.; 3], ornate);
        assert!(!mesh.iter().any(|v| v.imported.is_some()));
    }
}

#[test]
fn shaggy_forehead_splits_the_short_and_long_axes_instead_of_stretching_a_square() {
    let slots = mob::catalog(true).boxes("Cow");
    let slot = slots
        .iter()
        .find(|s| s[6..9] == [16, 4, 6] && s[14] == 0x62)
        .unwrap();
    let (origin, size) = uv::unpack(slot);
    let uv::Rect([_, _, wide, high]) = uv::net(origin, size, uv::Face::Front);
    let uv::Rect([_, _, _, deep]) = uv::net(origin, size, uv::Face::Top);
    assert_eq!([wide, high, deep], [16, 4, 6]);
    let stretch = |w: u16, h: u16| (16. / w as f32) / (4. / h as f32);
    assert_eq!(stretch(16, 16), 4.);
    assert_eq!(stretch(wide, high), 1.);
}

#[test]
fn goat_horns_have_a_solid_inset_at_the_skull_in_both_looks() {
    for ornate in [false, true] {
        for missing in 0u8..=3 {
            let mut mesh = Vec::new();
            CreatureModel::Adult(Goat, missing).build(&mut mesh, [0.; 3], ornate);
            let mut roots = 0;
            for part in mesh.as_chunks::<36>().0 {
                let key = BoxKey::of(part);
                if key.joint == 217 && key.center[1..] == [39, -16] && key.extent == [5, 6, 6] {
                    roots += 1;
                    assert!(part.iter().all(|v| v.pos[0].abs() * 32. <= 7.25));
                }
            }
            assert_eq!(roots, 2 - missing.count_ones());
        }
    }
}

#[test]
fn indexed_faces_reconstruct_every_triangle_and_keep_discontinuous_projectiles() {
    let indices = face_indices();
    let mut indexed = 0;
    let mut triangles = 0;
    for ornate in [false, true] {
        for key in roster::inventory() {
            let (key, _) = key.batch(ornate);
            let mut points = vec![];
            key.build(&mut points, [0.; 3], ornate);
            let mesh = bake(key, ornate, &points);
            if mesh.is_empty() {
                continue;
            }
            let mut packed = mesh.clone();
            if compact(&mut packed) {
                indexed += 1;
                assert_eq!(packed.len() * 3, mesh.len() * 2);
                for (&index, vertex) in indices.iter().zip(&mesh) {
                    assert!(packed[usize::from(index)] == *vertex);
                }
            } else {
                triangles += 1;
                assert!(mesh == packed);
            }
        }
    }
    assert!(indexed > 500 && triangles > 0);
}
