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
                    page[(x, y)][3] > 0,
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
            let (shorn, _) = CreatureModel::Adult(Sheep, 16 | code).batch(ornate);
            assert!(shorn == CreatureModel::Adult(Sheep, if code == 0 { 16 } else { 48 }));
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
