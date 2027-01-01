//! Draw the equipped player in the wardrobe and inventory panels.
use super::Wardrobe;
use eframe::egui;

impl Wardrobe {
    pub(super) fn preview(&mut self, ui: &mut egui::Ui, height: f32) {
        let width = ui.available_width().min(190.);
        let size = egui::vec2(width, (height - 44.).clamp(80., 220.).min(width * 1.42));
        let (r, gesture) = ui.allocate_exact_size(size, egui::Sense::drag());
        ui.painter().rect_filled(r, 0., egui::Color32::BLACK);
        crate::game_app::theme::stone::bevel(
            ui.painter(),
            r,
            2.,
            egui::Color32::from_gray(15),
            egui::Color32::from_gray(139),
        );
        self.yaw = (self.yaw + gesture.drag_delta().x * 0.018).rem_euclid(std::f32::consts::TAU);
        let t = ui.input(|i| i.time) as f32;
        self.draw(
            ui,
            r,
            self.yaw,
            0.055 * (1.5 * t).sin(),
            0.18 * (t * 3.).sin(),
            ([0; 4], None, None),
        );
        if ui.button("Turn around").clicked() {
            self.yaw += std::f32::consts::PI;
        }
    }

    pub fn inventory(
        &self,
        ui: &mut egui::Ui,
        size: egui::Vec2,
        armor: [u16; 4],
        held: Option<rustcraft_survival::Stack>,
        offhand: Option<rustcraft_survival::life::Offhand>,
    ) {
        let (r, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        ui.painter().rect_filled(r, 0., egui::Color32::BLACK);
        let offset = ui
            .ctx()
            .pointer_hover_pos()
            .map(|p| p - r.center())
            .unwrap_or(egui::vec2(-70., 0.));
        let yaw = -(offset.x / 235.).atan() * 0.67;
        let pitch = -((offset.y + r.height() * 0.27) / 320.).atan() * 0.46;
        self.draw(ui, r, yaw, pitch, 0., (armor, held, offhand));
    }

    // Project the same articulated model and UVs that appear in third person.
    fn draw(
        &self,
        ui: &egui::Ui,
        r: egui::Rect,
        yaw: f32,
        pitch: f32,
        stride: f32,
        (armor, held, offhand): (
            [u16; 4],
            Option<rustcraft_survival::Stack>,
            Option<rustcraft_survival::life::Offhand>,
        ),
    ) {
        use glam::{Quat, Vec3};
        let peer = rustcraft_net::Peer {
            session: 0,
            epoch: 0,
            gesture: Default::default(),
            name: String::new(),
            skin: None,
            feet: [0., -0.9, 0.],
            yaw,
            pitch,
            armor,
            held,
            swing: 0,
            offhand,
            weapon_pose: None,
            sneak: false,
        };
        let mut model = Vec::with_capacity(432);
        let (_, left_start) =
            crate::avatars::append_explorer(&mut model, &peer, 0, stride, yaw, None, None);
        let tilt = Quat::from_rotation_x(-0.125);
        for v in &mut model {
            v.pos = (tilt * Vec3::from(v.pos)).to_array();
        }
        // Fit tall horn tips above the ranger while keeping the feet
        // and held item aligned with the rest of the portrait.
        let projected_height = if armor[0] == 4321 {
            2.46
        } else if matches!(armor[0], 4320..=4326) {
            2.2
        } else {
            2.1
        };
        let mut faces: Vec<_> = model
            .as_chunks::<6>()
            .0
            .iter()
            .enumerate()
            .map(|(index, face)| (face, usize::from(index * 6 >= left_start)))
            .filter(|(face, _)| {
                let [a, b, c, ..] = face.map(|v| Vec3::from(v.pos));
                (b - a).cross(c - a).z < 0.
            })
            .collect();
        faces.sort_by(|(a, _), (b, _)| {
            (b[0].pos[2] + b[2].pos[2]).total_cmp(&(a[0].pos[2] + a[2].pos[2]))
        });
        // Project the hotbar atlas onto held blocks, including pack and
        // material variants. Keep the skin, armor and held faces depth sorted.
        let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(r));
        let hands = [held, offhand.map(|s| s.stack)];
        let blocks = hands.map(|stack| {
            stack
                .and_then(crate::item_art::model_block)
                .map(crate::item_art::item_pose)
                .and_then(|b| crate::item_art::block_icon(ui.ctx(), b))
        });
        let worn = rustcraft_voxel::Block::from_launch_id(armor[0])
            .filter(|b| b.is_head())
            .and_then(|b| crate::item_art::block_icon(ui.ctx(), b));
        let material_block = |face: &[crate::terrain::Vertex; 6], hand: usize| {
            let tile = crate::terrain::tile_index(face[0].tile);
            if crate::textures::heads::index(tile)
                .is_some_and(|slot| 4320 + slot as u16 / 5 == armor[0])
            {
                worn.as_ref()
            } else {
                blocks[hand].as_ref()
            }
        };
        let sprites = crate::item_art::sprite_texture(ui.ctx()).id();
        let texture = |&(face, hand): &(&[crate::terrain::Vertex; 6], usize)| {
            match crate::terrain::tile_index(face[0].tile) {
                400 => Some(self.texture.id()),
                480 => Some(sprites),
                // A miniature keeps its material flag across every atlas
                // bank. Plain colored cuboids use the all-ones sentinel.
                tile if tile < 400
                    || (face[0].tile != u32::MAX
                        && face[0].tile & crate::terrain::MINIATURE != 0) =>
                {
                    material_block(face, hand).map(|b| b.texture)
                }
                _ => None,
            }
        };
        for run in faces.chunk_by(|a, b| texture(a) == texture(b)) {
            let material = texture(&run[0]);
            let mut mesh = material.map(egui::Mesh::with_texture).unwrap_or_default();
            for &(face, hand) in run {
                let held = hands[hand];
                let points = [0, 5, 2, 1].map(|i| {
                    let [x, y, _] = face[i].pos;
                    r.center() - egui::vec2(x, y) * (r.height() / projected_height)
                });
                if let Some(block) = material_block(face, hand)
                    && material == Some(block.texture)
                {
                    // Miniature UVs in the terrain shader start at bottom left.
                    let [bl, tl, tr, br] = points;
                    let side = block.face(face[0].tile);
                    let shade = if held.is_some_and(|s| s.id == 4328) && side >= 3 {
                        220 // Sherd over the clay wall.
                    } else {
                        [220, 255, 155, 220, 155][side]
                    };
                    let uv = block.uv(side, 0., 0., 16., 16.);
                    if let Some(stack) =
                        held.filter(|s| s.meta != 0 && (4257..=4272).contains(&s.id))
                    {
                        crate::item_art::banners::append(
                            ui.ctx(),
                            &mut mesh,
                            stack,
                            side,
                            [tl, tr, br, bl],
                            shade,
                        );
                    } else if face[0].color[2] < 0. {
                        // Partial pieces already carry per-corner UVs in
                        // block space. Keep them even on rotated top faces.
                        let start = mesh.vertices.len() as u32;
                        for (pos, i) in points.into_iter().zip([0, 5, 2, 1]) {
                            let [u, v, _] = face[i].color;
                            mesh.vertices.push(egui::epaint::Vertex {
                                pos,
                                uv: uv.min + uv.size() * egui::vec2(u, 1. - v),
                                color: egui::Color32::from_gray(shade),
                            });
                        }
                        mesh.indices.extend([0, 1, 2, 0, 2, 3].map(|i| start + i));
                    } else {
                        crate::item_art::quad(&mut mesh, [tl, tr, br, bl], uv, shade);
                    }
                } else if material == Some(sprites) {
                    // Equipped cloth uses the same absolute sprite texels as
                    // the actor shader. Preserve each joint's winding.
                    let start = mesh.vertices.len() as u32;
                    for (pos, i) in points.into_iter().zip([0, 5, 2, 1]) {
                        let [x, y, _] = face[i].color;
                        mesh.vertices.push(egui::epaint::Vertex {
                            pos,
                            uv: crate::item_art::sprite_uv(x, y),
                            color: egui::Color32::WHITE,
                        });
                    }
                    mesh.indices.extend([0, 1, 2, 0, 2, 3].map(|i| start + i));
                } else if material.is_none() {
                    let [red, green, blue] = face[0].fallback_color().map(|x| (255. * x) as u8);
                    let color = egui::Color32::from_rgb(red, green, blue);
                    let start = mesh.vertices.len() as u32;
                    for p in points {
                        mesh.colored_vertex(p, color);
                    }
                    mesh.indices.extend([0, 1, 2, 0, 2, 3].map(|i| start + i));
                } else {
                    let uv = |i: usize| egui::pos2(face[i].color[0], face[i].color[1]) / 64.;
                    crate::item_art::quad(
                        &mut mesh,
                        points,
                        egui::Rect::from_two_pos(uv(0), uv(2)),
                        (face[0].color[2] * 255.) as u8,
                    );
                }
            }
            painter.add(mesh);
        }
    }
}

#[test]
fn inventory_draws_equipped_panels_from_the_shared_sprite_sheet() {
    let ctx = egui::Context::default();
    let outfit = Wardrobe::new(&ctx, super::ranger());
    let sprites = crate::item_art::sprite_texture(&ctx).id();
    // Use four materials at once to catch any slot-to-tile swaps.
    let armor = [298, 303, 308, 313];
    let frame = ctx.run(Default::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            outfit.inventory(ui, egui::vec2(192., 256.), armor, None, None);
        });
    });
    let mut seen = std::collections::BTreeSet::new();
    for shape in frame.shapes {
        if let egui::Shape::Mesh(mesh) = shape.shape
            && mesh.texture_id == sprites
        {
            for v in &mesh.vertices {
                let [x, y] = crate::item_art::SPRITE_SIZE.map(|n| (n / 16) as f32);
                let tile = (v.uv.x * x) as u32 + (v.uv.y * y) as u32 * x as u32;
                seen.insert(tile);
            }
        }
    }
    assert_eq!(
        seen,
        armor
            .into_iter()
            .filter_map(crate::item_art::armor_tile)
            .collect()
    );
}

#[test]
fn equipped_materials_keep_their_slot_faces_and_crops() {
    let ctx = egui::Context::default();
    let outfit = Wardrobe::new(&ctx, super::ranger());
    crate::item_art::install(&ctx, &crate::textures::original());
    use rustcraft_survival::Stack;
    let glazed = (0..16).map(|meta| Stack {
        id: 235,
        meta,
        count: 1,
    });
    // Signs, hive, copper bulb, piglin head and the newer wood page.
    let models =
        [(63, 0), (68, 0), (237, 0), (4163, 0), (4322, 0), (5, 7)].map(|(id, meta)| Stack {
            meta,
            ..Stack::one(id)
        });
    for held in glazed.chain((4394..=4400).map(Stack::one)).chain(models) {
        let block = crate::item_art::item_pose(
            rustcraft_voxel::Block::from_item(held.id, held.meta).unwrap(),
        );
        let faces = crate::item_art::block_icon(&ctx, block).unwrap();
        let total = match held.id {
            235 | 4394..=4397 => 4,
            4322 => 5,
            _ => 3,
        };
        let frame = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                outfit.inventory(ui, egui::vec2(192., 256.), [0; 4], Some(held), None);
            });
        });
        let mut count = 0;
        for shape in frame.shapes {
            if let egui::Shape::Mesh(mesh) = shape.shape
                && mesh.texture_id == faces.texture
            {
                for v in &mesh.vertices {
                    if block.is_sign() {
                        // The writing surface occupies the top half of the board.
                        let mut crop = faces.uv(3, 0., 0., 16., 16.);
                        crop.max.y = crop.center().y;
                        assert!(
                            crop.expand(f32::EPSILON).contains(v.uv),
                            "{held:?} {:?}",
                            v.uv
                        );
                    } else {
                        assert!(
                            (0..total).any(|turn| faces.uv(turn, 0., 0., 16., 16.).contains(v.uv)),
                            "{held:?} {:?}",
                            v.uv
                        );
                    }
                }
                count += mesh.indices.len();
            }
        }
        assert!(count >= 6, "{held:?} has no textured faces");
    }
}
