use super::*;
use crate::textures::mob;
use rustcraft_survival::{
    fish::{Fish, Pattern, Tropical},
    life::Creature::*,
};
use std::collections::BTreeSet;

#[test]
fn motion_and_texture_addresses_survive_every_render_selector() {
    {
        let page = mob::builtin();
        let catalog = mob::catalog();
        let mut skins = BTreeSet::new();
        let mut hinges = BTreeSet::new();
        for model in roster::inventory() {
            let (model, _) = model.batch();
            let mut mesh = vec![];
            model.build(&mut mesh, [0.; 3]);
            if mesh.is_empty() {
                continue;
            }
            skins.insert(model.skin());
            let skin = catalog.skin(model.skin()).unwrap();
            let gpu = bake(model, &mesh);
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
                    page[(x, y)][3] > 0 || skin.cutouts,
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
fn breeze_keeps_the_crown_in_front_of_the_mask_at_both_scales() {
    for model in [
        CreatureModel::Adult(Breeze, 0),
        CreatureModel::Young(Breeze, 0),
    ] {
        let mut points = vec![];
        model.build(&mut points, [0.; 3]);
        let mesh = bake(model, &points);
        let front = 6 * uv::Face::Front as usize;
        // The lower edge of the cloud bank covers the top of the mask.
        for i in front..front + 6 {
            let mask = mesh[i];
            let cloud = mesh[i + 36];
            assert_eq!(mask.motion, cloud.motion);
            assert_eq!(mask.color[3] & 63, cloud.color[3] & 63);
            assert!(cloud.pos[2] < mask.pos[2]);
        }
    }
}

#[test]
fn feline_tail_stripe_meets_the_coat_at_both_scales() {
    for kind in [Cat, Ocelot] {
        for model in [CreatureModel::Adult(kind, 0), CreatureModel::Young(kind, 0)] {
            let mut points = vec![];
            model.build(&mut points, [0.; 3]);
            let mut tip = points
                .as_chunks::<36>()
                .0
                .iter()
                .filter(|part| part[0].tile as u8 == 186);
            let coat = tip.next().unwrap();
            let stripe = tip.next().unwrap();
            assert_eq!(coat[0].tile, stripe[0].tile);
            let end = &coat.as_chunks::<6>().0[uv::Face::Back as usize];
            let start = &stripe.as_chunks::<6>().0[uv::Face::Front as usize];
            for v in end {
                let p = glam::Vec3::from(v.pos);
                assert!(
                    start.iter().any(|w| p.distance(w.pos.into()) < 1e-6),
                    "{} tail stripe",
                    model.skin()
                );
            }
        }
    }
}

#[test]
fn charging_legs_end_at_the_top_of_each_hoof() {
    use CreatureModel::{Adult, Young};
    for model in [
        Adult(Hoglin, 0),
        Young(Hoglin, 0),
        Adult(Zoglin, 0),
        Young(Zoglin, 0),
        Adult(Ravager, 0),
    ] {
        let mut points = vec![];
        model.build(&mut points, [0.; 3]);
        let mut legs = 0;
        let parts = points.as_chunks::<36>().0;
        for limb in parts.chunk_by(|a, b| a[0].tile == b[0].tile) {
            if matches!(limb[0][0].tile as u8, 98 | 99) {
                let shin = limb[0][6 * uv::Face::Bottom as usize].pos[1];
                let hoof = limb[1][6 * uv::Face::Top as usize].pos[1];
                assert!(
                    (shin - hoof).abs() < 1e-6,
                    "{} shin at {shin}, hoof at {hoof}",
                    model.skin()
                );
                legs += 1;
            }
        }
        assert_eq!(legs, 4);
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
fn painted_caps_follow_the_cutouts_in_the_sides() {
    use uv::Face::*;
    let page = mob::builtin();
    for skin in mob::catalog().skins.iter().filter(|s| s.cutouts) {
        for slot in mob::catalog().boxes(skin.name) {
            let (origin, size @ [w, h, d]) = uv::unpack(slot);
            let ink = |face, x: u16, y: u16| {
                let uv::Rect([u, v, ..]) = uv::net(origin, size, face);
                page[(u32::from(u + x), u32::from(v + y))][3] != 0
            };
            for cap in [Top, Bottom] {
                let y = if cap == Top { 0 } else { h - 1 };
                let painted = |x, z| ink(cap, x, if cap == Top { z } else { d - 1 - z });
                // Flat markings and sails can leave the entire cap clear.
                if !(0..w).any(|x| (0..d).any(|z| painted(x, z))) {
                    continue;
                }
                // A solid strip below an open cuff floats away from the
                // leg as it swings. Compare both sides of every fold.
                let seam = |face, col, x, z| {
                    assert_eq!(
                        ink(face, col, y),
                        painted(x, z),
                        "{} {origin:?} {cap:?} meets {face:?} at {col}",
                        skin.name,
                    );
                };
                for x in 0..w {
                    seam(Front, w - 1 - x, x, 0);
                    seam(Back, x, x, d - 1);
                }
                for z in 0..d {
                    seam(NegX, z, 0, z);
                    seam(PosX, d - 1 - z, w - 1, z);
                }
            }
        }
    }
}

#[test]
fn swatches_change_only_instance_data() {
    {
        let mut shapes = std::collections::HashSet::new();
        let mut tints = BTreeSet::new();
        for pattern in Pattern::ALL {
            for colors in 0..=255 {
                let model = CreatureModel::Fish(Fish::Tropical(Tropical { pattern, colors }));
                let (key, tint) = model.batch();
                shapes.insert(key);
                tints.insert(tint);
            }
        }
        assert_eq!((shapes.len(), tints.len()), (12, 256));
        for code in 0..16 {
            let wool = CreatureModel::Adult(Sheep, code);
            let (model, tint) = wool.batch();
            assert!(model == CreatureModel::Adult(Sheep, 32));
            assert_ne!(tint, 0);
            let (shorn, dye) = CreatureModel::Adult(Sheep, 16 | code).batch();
            assert!(shorn == CreatureModel::Adult(Sheep, 48));
            assert_eq!(dye, if code == 0 { u32::MAX } else { tint });
            assert!(shorn.batch() == (shorn, 0));
            let (lamb, _) = CreatureModel::Young(Sheep, 16 | code).batch();
            assert!(lamb == CreatureModel::Young(Sheep, 16));
        }
        let mut armor = std::collections::HashSet::new();
        for n in 0..=65535u32 {
            let key = CreatureModel::WolfArmor {
                seated: false,
                dye: Some([n as u8, (n >> 8) as u8, 12]),
                cracks: 1,
            };
            let (model, tint) = key.batch();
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
    goat.build(&mut mesh, [0.; 3]);
    let gpu = bake(goat, &mesh);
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
        assert_eq!(center.to_array(), def.key.center.map(f32::from));
        // Import and direct Classic cuboids must address exactly the same texels.
        let mut generated = *part;
        for v in &mut generated {
            v.imported = None;
        }
        for (a, b) in bake(goat, &generated).iter().zip(painted) {
            assert_eq!(a.uv, b.uv, "{}", def.name);
            assert_eq!(a.pos, b.pos);
            assert_eq!(a.motion, b.motion);
        }
    }
    assert_eq!(visited, ["ThroatRuff", "BeardTip"]);
    {
        let model = CreatureModel::Young(Goat, 0);
        mesh.clear();
        model.build(&mut mesh, [0.; 3]);
        assert!(!mesh.iter().any(|v| v.imported.is_some()));
    }
}

#[test]
fn shaggy_forehead_splits_the_short_and_long_axes_instead_of_stretching_a_square() {
    let slots = mob::catalog().boxes("Cow");
    let slot = slots
        .iter()
        .find(|s| s[6..9] == [18, 7, 6] && s[14] == 0x62)
        .unwrap();
    let (origin, size) = uv::unpack(slot);
    let uv::Rect([_, _, wide, high]) = uv::net(origin, size, uv::Face::Front);
    let uv::Rect([_, _, _, deep]) = uv::net(origin, size, uv::Face::Top);
    assert_eq!([wide, high, deep], [9, 4, 3]);
    // Classic targets one texel per two grid units. Round odd extents up.
    for (units, texels) in [18u16, 7, 6].into_iter().zip([wide, high, deep]) {
        assert_eq!(units.div_ceil(2), texels);
    }
}

#[test]
fn goat_horns_have_a_solid_inset_at_the_skull() {
    {
        for missing in 0u8..=3 {
            let mut mesh = Vec::new();
            CreatureModel::Adult(Goat, missing).build(&mut mesh, [0.; 3]);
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
    {
        for key in roster::inventory() {
            let (key, _) = key.batch();
            let mut points = vec![];
            key.build(&mut points, [0.; 3]);
            let mesh = bake(key, &points);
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

#[test]
fn material_split_keeps_every_triangle_with_its_own_skin_and_joint() {
    for model in [
        CreatureModel::Adult(Cow, 0),
        CreatureModel::Adult(Slime, 0),
        CreatureModel::Adult(Bee, 0),
        CreatureModel::Adult(Allay, 0),
        CreatureModel::Young(Frog, 0),
    ] {
        let mut points = vec![];
        model.build(&mut points, [0.; 3]);
        let original = bake(model, &points);
        let layers = points.iter().map(|v| v.translucent).collect::<Vec<_>>();
        let split = opaque_count(&mut points) as usize;
        assert_eq!(split % 36, 0);
        assert!(split > 0);
        assert_eq!(split == points.len(), model.skin() == "Cow");
        let sorted = bake(model, &points);
        for (transparent, actual) in [(false, &sorted[..split]), (true, &sorted[split..])] {
            let expected = original
                .iter()
                .zip(&layers)
                .filter_map(|(v, &layer)| (transparent == layer).then_some(v));
            assert!(actual.iter().eq(expected), "{}", model.skin());
        }
    }
}
