use super::{Grip, Quat, Stack, Vec3, Vertex, grip};
use crate::{avatars, item_art};
use std::sync::OnceLock;

pub(crate) fn append(
    out: &mut Vec<Vertex>,
    stack: Option<Stack>,
    pose: Option<u8>,
    raised: bool,
    center: Vec3,
    rotation: Quat,
    scale: f32,
) {
    let start = out.len();
    let mut size = scale;
    if let Some(stack) = stack {
        match grip(Some(stack)) {
            Grip::Block | Grip::Panel | Grip::Torch => {
                avatars::miniature(out, [0.; 3], 0., stack);
                let block = item_art::model_block(stack);
                let plant = block.is_some_and(avatars::portable_cutout);
                let width = if plant { 0.41 } else { 0.28 };
                size *= 16. / width;
                // Hold short plants by their stem and support thin fixtures
                // on the palm. Offsets are in model texels, before posing.
                let lift = match (stack.id, stack.meta) {
                    // Keep the small blooms above the lower edge. Their
                    // portraits cover less of the tile than a tall stem.
                    (158, 4) | (4187 | 4195, _) => 5.,
                    (31, 1) | (39 | 40 | 4188, _) | (158, 0) | (250, 1) => 4.,
                    (158, 1) | (51 | 4197 | 4198 | 4235, _) => 3.,
                    // The hanging bud occupies only the top of its tile.
                    (158, 5) => -2.5,
                    (158, 2 | 3 | 6) | (250, 5) => 2.5,
                    (31 | 32 | 59 | 104 | 105 | 115, _) => 2.5,
                    (4189 | 4193 | 4199 | 4237 | 4370 | 4387, _) => 2.5,
                    (4239, _) => 1.5,
                    (27 | 28 | 66 | 70 | 72 | 96 | 111 | 179 | 207 | 208 | 211 | 229, _) => 3.5,
                    (75 | 76 | 4238, _) => 2.,
                    (4275, _) => 4.5,
                    _ if block.is_some_and(|b| b.is_lower_slab()) => 2.,
                    (117 | 4285, _) => 3.,
                    (4284, _) => 2.,
                    (55 | 63 | 68 | 69 | 77 | 93 | 94 | 178 | 206, _) => 4.,
                    _ => 0.,
                };
                if lift != 0. {
                    for v in &mut out[start..] {
                        v.pos[1] += lift * (width / 16.);
                    }
                }
            }
            _ if stack.id == 724 => {
                crate::ending::crystal(out, [0.; 3], 0.);
                size *= 8.3;
            }
            _ if matches!(stack.id, 280 | 352 | 369 | 591) => super::carved::shaft(out, stack.id),
            _ if stack.id == 704 => super::carved::horn(out, stack),
            _ if stack.id == rustcraft_survival::fireworks::ROCKET => {
                avatars::projectiles::rocket(
                    out,
                    stack.meta,
                    Vec3::Y * 2.,
                    glam::Mat3::from_rotation_x(std::f32::consts::FRAC_PI_2) * 22.,
                );
            }
            _ if matches!(stack.id, 262 | 581 | 582) => {
                // In a loose grip, the nock hangs six texels below the
                // palm. The same point and vanes ride the crossbow rail.
                avatars::projectiles::on_rail(out, Vec3::ZERO, stack);
                for vertex in &mut out[start..] {
                    let [x, y, z] = vertex.pos;
                    vertex.pos = [x * 1.25, -z * 1.25 - 6., y * 1.25];
                }
            }
            Grip::Bow => bow(out, pose),
            Grip::Crossbow => crossbow(out, pose, stack.loaded_arrow()),
            Grip::Trident => avatars::projectiles::in_hand(out, true),
            Grip::Spear => avatars::projectiles::spear(out, stack.id),
            _ => {
                if let Some(image) = item_art::painted_item(stack) {
                    out.extend(extrude(stack, &image, 0, 0));
                } else {
                    out.extend_from_slice(sprite(stack, raised));
                }
            }
        }
    } else {
        // Same skin layout and second clothing layer as the explorer.
        avatars::skin_box(out, 0, [4., 12., 4.], [40, 16], [40, 32], |p| {
            Vec3::new(p.x, -p.y - 6., -p.z)
        });
    }
    for v in &mut out[start..] {
        v.pos = (center + rotation * Vec3::from(v.pos) * size).to_array();
    }
}

fn sprite(stack: Stack, raised: bool) -> &'static [Vertex] {
    const COUNT: usize = item_art::SPRITE_TILES;
    static MODELS: [OnceLock<Vec<Vertex>>; COUNT] = [const { OnceLock::new() }; COUNT];
    static OPEN: [OnceLock<Vec<Vertex>>; COUNT] = [const { OnceLock::new() }; COUNT];
    let open = raised
        && matches!(stack.id, 373 | 620 | 677)
        && rustcraft_survival::life::consumable_stack(stack);
    let cache = if open { &OPEN } else { &MODELS };
    let [ox, oy] = item_art::sprite_origin(stack);
    cache[(oy + ox / 16) as usize].get_or_init(|| {
        let bottle;
        let (sheet, ox, oy) = if open {
            bottle = item_art::open_bottle(stack);
            (&bottle, 0, 0)
        } else {
            (item_art::sprite_sheet(), ox, oy)
        };
        extrude(stack, sheet, ox, oy)
    })
}

fn extrude(stack: Stack, sheet: &image::RgbaImage, ox: u32, oy: u32) -> Vec<Vertex> {
    let sample = |x: i32, y: i32| -> Option<[u8; 3]> {
        if !(0..16).contains(&x) || !(0..16).contains(&y) {
            return None;
        }
        let [r, g, b, a] = sheet[(ox + x as u32, oy + y as u32)].0;
        (a > 127).then_some([r, g, b])
    };
    let mut out = Vec::new();
    let tool = grip(Some(stack)) == Grip::Tool;
    let (cx, cy) = if tool { (4.5, 11.5) } else { (8., 8.) };
    let upright = if tool {
        Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)
    } else {
        Quat::IDENTITY
    };
    // Adjacent rows need the same edge vertices even across runs of
    // identical color. A long edge meeting two shorter ones can leave
    // a pixel of sky between them after perspective projection.
    let mut face = |mid: Vec3, u: Vec3, v: Vec3, rgb: [u8; 3], shade: f32| {
        let color = rgb.map(|c| f32::from(c) * shade / 255.);
        for point in [
            mid - u - v,
            mid + u - v,
            mid + u + v,
            mid - u - v,
            mid + u + v,
            mid - u + v,
        ] {
            out.push(Vertex {
                pos: (upright * point).to_array(),
                tile: u32::MAX,
                color,
            });
        }
    };
    // A thick extrusion at the edge of the frustum hides the painted
    // face behind its own bevel. Keep a visible rim during the swing.
    let half = Vec3::Z * if tool { 0.32 } else { 0.38 };
    for y in 0..16 {
        for x in 0..16 {
            let Some(rgb) = sample(x, y) else { continue };
            let pixel = Vec3::new(x as f32 + 0.5 - cx, cy - y as f32 - 0.5, 0.);
            face(pixel + half, Vec3::X * 0.5, Vec3::Y * 0.5, rgb, 1.);
            face(pixel - half, -Vec3::X * 0.5, Vec3::Y * 0.5, rgb, 0.94);
            // Only the exposed perimeter needs walls, including internal holes.
            for (dx, dy) in [(0, -1), (-1, 0), (1, 0), (0, 1)] {
                if sample(x + dx, y + dy).is_none() {
                    let n = Vec3::new(dx as f32, -dy as f32, 0.);
                    face(pixel + n * 0.5, Vec3::Z.cross(n) * 0.5, half, rgb, 0.68);
                }
            }
        }
    }
    out
}

#[test]
fn extruded_sprites_have_no_partial_edges() {
    // Each triangle edge needs a complete reverse edge. Two shorter ones
    // can round to different screen pixels, even when collinear in 3D.
    let check = |stack, raised| {
        let (triangles, tail) = sprite(stack, raised).as_chunks::<3>();
        assert!(tail.is_empty() && !triangles.is_empty());
        let mut edges = std::collections::HashMap::new();
        for triangle in triangles {
            let [a, b, c] = triangle.map(|v| v.pos.map(f32::to_bits));
            for (s, t) in [(a, b), (b, c), (c, a)] {
                assert_ne!(s, t);
                *edges.entry((s.min(t), s.max(t))).or_insert(0) += if s < t { 1 } else { -1 };
            }
        }
        assert!(
            edges.values().all(|&n| n == 0),
            "{stack:?}, raised={raised}"
        );
    };
    for def in rustcraft_survival::ITEMS {
        let stack = Stack::one(def.id);
        if matches!(grip(Some(stack)), Grip::Item | Grip::Tool) {
            check(stack, false);
        }
    }
    check(Stack::one(373), true);
    check(Stack::one(620), true);
}

#[test]
fn only_raised_drinkable_bottles_lose_the_stopper() {
    let top = |mesh: &[Vertex]| mesh.iter().map(|v| v.pos[1]).fold(f32::MIN, f32::max);
    let mut opened = std::collections::HashSet::new();
    for meta in [0, 16, 32, 64, 8192, 8193, 8225, 8257, 16384, 16420, 65536] {
        let stack = Stack {
            meta,
            ..Stack::one(373)
        };
        let closed = sprite(stack, false);
        let raised = sprite(stack, true);
        if rustcraft_survival::life::consumable_stack(stack) {
            assert_eq!(top(closed), 8.);
            assert_eq!(top(raised), 7.);
            let colors: Vec<_> = raised.iter().map(|v| v.color.map(f32::to_bits)).collect();
            assert!(opened.insert(colors), "identical open bottle at {meta}");
        } else {
            assert!(std::ptr::eq(closed, raised));
        }
        assert!(std::ptr::eq(closed, sprite(stack, false)));
    }
    assert_eq!(opened.len(), 8);
    let honey = Stack::one(620);
    assert_eq!(top(sprite(honey, false)), 8.);
    assert_eq!(top(sprite(honey, true)), 7.);
    let mut levels = std::collections::HashSet::new();
    for meta in 0..5 {
        let omen = Stack {
            meta,
            ..Stack::one(677)
        };
        let raised = sprite(omen, true);
        assert_eq!(top(sprite(omen, false)), 8.);
        assert_eq!(top(raised), 7.);
        assert!(
            levels.insert(
                raised
                    .iter()
                    .map(|v| v.color.map(f32::to_bits))
                    .collect::<Vec<_>>()
            )
        );
    }
}

#[test]
fn plants_and_indicators_keep_painted_texels_inside_the_resting_frame() {
    use super::Equip;
    use glam::Vec2;
    use rustcraft_voxel::Block;
    let atlas = crate::textures::original();
    let sheets = crate::textures::TerrainSheets::new(&atlas);
    // The individual operator light levels have no Creative slots.
    let lights = (0..16).map(|level| item_art::material_stack(Block::light(level, false)));
    let stacks = rustcraft_survival::ITEMS
        .iter()
        .map(|item| Stack::one(item.id))
        .chain(rustcraft_survival::creative::variants())
        .chain(lights);
    let mut seen = std::collections::BTreeSet::new();
    for stack in stacks {
        let (id, meta) = (stack.id, stack.meta);
        if !matches!(grip(Some(stack)), Grip::Panel)
            || !item_art::model_block(stack).is_some_and(avatars::portable_cutout)
            || !seen.insert((id, meta))
        {
            continue;
        }
        for (width, height) in [(448, 252), (320, 240), (144, 256), (448, 192)] {
            let aspect = width as f32 / height as f32;

            let mut mesh = Vec::new();
            Equip::default()
                .view(Some(stack), None, 0., Vec2::ZERO, aspect, None)
                .vertices(&mut mesh);
            let tile = crate::terrain::tile_index(mesh[0].tile);
            let (image, slot) = sheets.face(tile);

            let start = Vec3::from(mesh[5].pos);
            let across = (Vec3::from(mesh[2].pos) - start) / 16.;
            let down = (Vec3::from(mesh[0].pos) - start) / 16.;
            let painted =
                |x: u32, y: u32| image[(slot % 16 * 16 + x, slot / 16 * 16 + y)][3] >= 128;
            // A disconnected leaf can lie entirely offscreen. Trace
            // pixel centers on the two visible edges through the same
            // perspective transform as the hand shader.
            let to_face = glam::Mat3::from_cols(across, down, start).inverse();
            let touches = |x: i32, y: i32| {
                let u = (x as f32 + 0.5) / width as f32;
                let v = (y as f32 + 0.5) / height as f32;
                let p = to_face * Vec3::new((u - 0.5) * aspect, 0.5 - v, -0.8);
                let uv = p.truncate() / p.z;
                uv.cmpge(Vec2::ZERO).all()
                    && uv.cmplt(Vec2::splat(16.)).all()
                    && painted(uv.x as u32, uv.y as u32)
            };
            assert!(
                (0..width).any(|x| touches(x, height - 1))
                    || (0..height).any(|y| touches(width - 1, y)),
                "{id}:{meta} misses the rim at {width}×{height}"
            );

            let mut visible = 0;
            let mut edge = 0_f32;
            for y in 0..16 {
                for x in 0..16 {
                    if !painted(x, y) {
                        continue;
                    }
                    let p = start + across * (x as f32 + 0.5) + down * (y as f32 + 0.5);
                    let screen = Vec2::splat(0.5) + Vec2::new(p.x / aspect, -p.y) * (0.8 / -p.z);
                    // Transparent margins cannot anchor a cutout. Use
                    // painted texel centers, including those beyond the crop.
                    edge = edge.max(screen.max_element());
                    if screen.cmpge(Vec2::splat(0.5)).all() && screen.cmplt(Vec2::ONE).all() {
                        visible += 1;
                    }
                }
            }
            assert!(edge >= 1., "{id}:{meta} detached at {aspect} ({edge})");
            assert!(
                visible >= 8,
                "{id}:{meta} at {aspect} has only {visible} visible texels"
            );
        }
    }
    assert!(seen.contains(&(158, 4)) && seen.contains(&(4390, 16)));
}

fn rod(out: &mut Vec<Vertex>, a: Vec3, b: Vec3, width: f32, color: [f32; 3]) {
    let start = out.len();
    let axis = b - a;
    let turn = Quat::from_rotation_arc(Vec3::Y, axis.normalize());
    avatars::cuboid(
        out,
        [0.; 3],
        0.,
        [0.; 3],
        [width, axis.length() * 0.5 + 0.04, width],
        color,
    );
    for v in &mut out[start..] {
        v.pos = ((a + b) * 0.5 + turn * Vec3::from(v.pos)).to_array();
    }
}

#[test]
fn crossbow_keeps_its_load_in_the_slot_and_on_the_rail() {
    use rustcraft_survival::{
        alchemy::{SPECTRAL, TIPPED},
        fireworks::ROCKET,
    };
    let mut icons = std::collections::HashSet::new();
    let mut models = std::collections::HashSet::new();
    // Normal, spectral and water-coated arrows, then a plain rocket.
    for (bits, id) in [
        (1 << 19, 262),
        (2 << 19, SPECTRAL),
        (3 << 19, TIPPED),
        (3 << 11, ROCKET),
    ] {
        let stack = Stack::checked(532, bits, 1).unwrap();
        let ammo = stack.loaded_arrow().unwrap();
        assert_eq!(ammo.id, id);
        let icon = item_art::painted_item(stack).unwrap_or_else(|| {
            let [x, y] = item_art::sprite_origin(stack);
            image::imageops::crop_imm(item_art::sprite_sheet(), x, y, 16, 16).to_image()
        });
        assert!(icons.insert(icon.into_raw()));
        let mut mesh = Vec::new();
        crossbow(&mut mesh, None, Some(ammo));
        assert!(mesh.iter().all(|v| Vec3::from(v.pos).is_finite()));
        assert!(
            models.insert(
                mesh.into_iter()
                    .map(|v| v.color.map(f32::to_bits))
                    .collect::<Vec<_>>()
            )
        );
    }
}

fn crossbow(out: &mut Vec<Vertex>, pose: Option<u8>, ammo: Option<Stack>) {
    let ready = ammo.is_some();
    let draw = if ready { 1. } else { super::windup(pose) };
    let walnut = [0.52, 0.27, 0.12];
    let leather = [0.28, 0.13, 0.10];
    let steel = [0.37, 0.47, 0.56];
    let brass = [0.95, 0.64, 0.22];
    let edge = Vec3::new(0., 1., -10.);
    let nock = Vec3::new(0., 2., -7.6 + 7. * draw);
    let butt = Vec3::new(0., 0., 4.);
    let forward = (edge - butt).normalize();
    rod(out, butt, edge, 0.86, walnut);
    rod(out, butt, butt + forward * 0.62, 0.94, leather);
    rod(out, butt + forward * 0.6, butt + forward, 0.91, brass);
    rod(out, Vec3::new(0., -2.2, 0.45), Vec3::Y, 0.77, leather);
    rod(
        out,
        Vec3::new(0., 0.3, -1.15),
        Vec3::new(0., 1., -1.15),
        0.91,
        brass,
    );

    // The bolt rides between raised rails. The limbs flex back and
    // inwards as the string is drawn onto the lock.
    for sign in [-1., 1.] {
        let guide = Vec3::new(sign * 0.56, 0.71, 0.);
        rod(out, guide + Vec3::Z, guide + edge, 0.19, [0.24, 0.18, 0.16]);
        let arc = Vec3::new(5.1 * sign, 1.25, -9.55 + draw);
        let z = -7.6 + draw * 2.;
        let dx = (81. - (nock.z - z).powi(2)).sqrt();
        let tip = Vec3::new(dx * sign, 1.8, z);
        rod(out, edge, arc, 0.56, steel);
        rod(out, arc, tip, 0.43, steel);
        rod(out, edge.lerp(arc, 0.18), edge.lerp(arc, 0.29), 0.59, brass);
        rod(out, arc.lerp(tip, 0.79), tip, 0.5, brass);
        rod(out, tip, nock, 0.095, [0.93, 0.88, 0.76]);
    }

    if let Some(ammo) = ammo {
        avatars::projectiles::on_rail(out, nock, ammo);
    }
}

// Intersect the circle about the elbow with the one about the nock.
// Both the outer limb and its half of the string retain their lengths.
fn bow_limb(elbow: Vec3, nock: Vec3, sign: f32) -> (Vec3, Vec3) {
    let length_sq = 2.5 * 2.5 + 4.3 * 4.3;
    let reach = (nock - elbow).length();
    let axis = (nock - elbow) / reach;
    let side = Vec3::new(-axis.y, axis.x, 0.) * sign;
    let along = (length_sq - 9.5 * 9.5 + reach * reach) / (2. * reach);
    let height = (length_sq - along * along).sqrt();
    let tip = elbow + axis * along + side * height;
    let tangent = (tip - elbow).normalize();
    let bend = elbow.lerp(tip, 0.52) + Vec3::new(-tangent.y, tangent.x, 0.) * sign * 0.38;
    (bend, tip)
}

#[test]
fn bow_string_stays_taut_through_the_full_draw() {
    for step in 0..=20 {
        let nock = Vec3::X * (3.2 + 7.5 * step as f32 / 20.);
        for sign in [-1., 1.] {
            let elbow = Vec3::new(0.7, sign * 5.2, 0.);
            let (bend, tip) = bow_limb(elbow, nock, sign);
            assert!((tip.distance(nock) - 9.5).abs() < 1e-5);
            assert!((tip.distance_squared(elbow) - 24.74).abs() < 2e-5);
            assert!(tip.y.abs() > bend.y.abs() && bend.y.abs() > 5.2);
        }
    }
}

fn bow(out: &mut Vec<Vertex>, pose: Option<u8>) {
    let draw = f32::from(pose.unwrap_or(1).saturating_sub(1).min(20)) / 20.;
    let oak = [0.72, 0.39, 0.15];
    let horn = [0.34, 0.15, 0.105];
    let brass = [0.96, 0.71, 0.27];
    let nock = Vec3::X * (3.2 + draw * 7.5);
    for sign in [-1., 1.] {
        let elbow = Vec3::new(0.7, sign * 5.2, 0.);
        let (bend, tip) = bow_limb(elbow, nock, sign);
        rod(out, Vec3::ZERO, elbow, 0.59, oak);
        rod(out, elbow, bend, 0.5, [0.82, 0.49, 0.21]);
        rod(out, bend, tip, 0.4, oak);
        rod(out, bend.lerp(tip, 0.68), tip, 0.46, horn);
        rod(out, elbow * 0.34, elbow * 0.46, 0.7, brass);
        rod(out, tip, nock, 0.1, [0.94, 0.89, 0.78]);
    }
    rod(out, -Vec3::Y * 1.84, Vec3::Y * 1.84, 0.76, horn);
    rod(
        out,
        -Vec3::Y * 0.46,
        Vec3::Y * 0.46,
        0.79,
        [0.49, 0.22, 0.13],
    );

    if pose.is_some() {
        avatars::projectiles::nocked_arrow(out, nock);
    }
}

#[test]
fn firework_stars_keep_their_crafted_pigments_in_slots_hands_and_world_models() {
    use rustcraft_survival::{CraftGrid, fireworks::STAR};
    let craft = |input, dye, extra: Option<u8>| {
        let mut grid = CraftGrid::default();
        grid.slots[0] = Some(input);
        grid.slots[1] = Stack::dye(dye);
        grid.slots[3] = extra.and_then(Stack::dye);
        let star = grid.result(false).unwrap();
        assert_eq!(star.id, STAR);
        star
    };
    let powder = Stack::one(289);
    let blank = Stack::one(STAR);
    let [x, y] = item_art::sprite_origin(blank);
    let sheet = item_art::sprite_sheet();
    assert!(item_art::painted_item(blank).is_none());
    for dye in 0..16 {
        let star = craft(powder, dye, None);
        let icon = item_art::painted_item(star).unwrap();
        let [r, g, b] = item_art::DYES[15 - usize::from(dye)];
        assert!(icon.pixels().any(|p| p.0 == [r, g, b, 255]));
        for (i, j, pixel) in icon.enumerate_pixels() {
            assert_eq!(pixel[3], sheet[(x + i, y + j)][3]);
        }
    }
    let mix = craft(powder, 1, Some(4));
    let faded = craft(mix, 15, None);
    let icon = item_art::painted_item(faded).unwrap();
    let mut hand = Vec::new();
    append(
        &mut hand,
        Some(faded),
        None,
        false,
        Vec3::ZERO,
        Quat::IDENTITY,
        1.,
    );
    let mut ground = Vec::new();
    avatars::miniature(&mut ground, [0.; 3], 0., faded.public_cargo());
    let purple = std::array::from_fn(|i| item_art::DYES[14][i].midpoint(item_art::DYES[11][i]));
    for [r, g, b] in [purple, item_art::DYES[0]] {
        assert!(icon.pixels().any(|p| p.0 == [r, g, b, 255]));
        let rgb = [r, g, b].map(|n| f32::from(n) / 255.);
        assert!(hand.iter().any(|v| v.color == rgb));
        assert!(ground.iter().any(|v| v.color == rgb));
    }
    assert_ne!(item_art::painted_item(mix).unwrap(), icon);
    assert!(item_art::painted_item(blank).is_none());
}

#[test]
fn shield_decoration_changes_the_held_face_without_mutating_the_cached_base() {
    use rustcraft_survival::{CraftGrid, life::combat::SHIELD};
    let mut grid = CraftGrid::default();
    let bare = Stack::one(SHIELD);
    grid.slots[0] = Some(bare);
    grid.slots[1] = Some(Stack::ominous_banner());
    let shield = grid.result(false).unwrap();
    let draw = |item| {
        let mut vertices = Vec::new();
        append(
            &mut vertices,
            Some(item),
            None,
            false,
            Vec3::ZERO,
            Quat::IDENTITY,
            1.,
        );
        vertices
    };
    let before = draw(bare);
    let painted = draw(shield);
    let after = draw(bare);
    assert_eq!(before.len(), painted.len());
    assert_eq!(before.len(), after.len());
    let mut different = 0;
    for ((a, b), c) in before.iter().zip(&painted).zip(&after) {
        assert_eq!(a.pos, b.pos);
        assert_eq!(a.color, c.color);
        different += usize::from(a.color != b.color);
    }
    assert!(different > 100);
}
