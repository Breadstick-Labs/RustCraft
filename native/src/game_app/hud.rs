//! In-world overlays, active stations and frame statistics.
use super::{Desktop, Menu, theme::panel, view::ViewMode};
use eframe::egui::{self, Color32};
use rustcraft_survival::{
    Stack,
    dragon::{Dragon, Phase},
    encounter::RaidView,
    labels,
    life::{Command, Explorer, Life, Station},
};
use rustcraft_voxel::Block;

fn spyglass(ctx: &egui::Context) {
    let screen = ctx.screen_rect();
    let center = screen.center();
    let radius = screen.width().min(screen.height()) * 0.43;
    let outer = screen.size().length();
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Middle,
        egui::Id::new("spyglass"),
    ));
    let mut mask = egui::Mesh::default();
    const SEGMENTS: u32 = 96;
    for i in 0..=SEGMENTS {
        let angle = (i % SEGMENTS) as f32 * std::f32::consts::TAU / SEGMENTS as f32;
        let axis = egui::Vec2::angled(angle);
        mask.colored_vertex(center + axis * radius, Color32::from_rgb(14, 11, 13));
        mask.colored_vertex(center + axis * outer, Color32::BLACK);
        if i > 0 {
            let j = 2 * i;
            mask.add_triangle(j - 2, j - 1, j);
            mask.add_triangle(j, j - 1, j + 1);
        }
    }
    painter.add(egui::Shape::mesh(mask));
    for (offset, width, color) in [
        (4., 6_f32, Color32::from_rgb(91, 53, 37)),
        (2., 2., Color32::from_rgb(210, 150, 86)),
        (-2., 4., Color32::from_black_alpha(130)),
    ] {
        painter.circle_stroke(
            center,
            (radius + offset).max(1.),
            egui::Stroke::new(width, color),
        );
    }
}

fn rescue_icon(screen: egui::Rect, progress: f32) -> egui::Rect {
    let unit = screen.width().min(screen.height());
    let appear = (progress * 7.).min(1.);
    let leave = ((1. - progress) * 4.).min(1.);
    let scale = (0.3 + 0.7 * appear) * leave;
    let center = screen.center() + egui::vec2(0., -(0.11 + 0.09 * appear + 0.07 * progress)) * unit;
    egui::Rect::from_center_size(center, egui::Vec2::splat(0.18 * unit * scale))
}

// Keep the target visible throughout the burst, including on narrow screens.
fn rescue(ctx: &egui::Context, progress: f32) {
    let paint = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Middle,
        egui::Id::new("rescue"),
    ));
    let icon = rescue_icon(ctx.screen_rect(), progress);
    let center = icon.center();
    for i in 0..16 {
        let angle = i as f32 * std::f32::consts::TAU / 16. + progress * 0.9;
        let (color, reach) = if i % 2 == 0 {
            (Color32::from_rgb(255, 222, 114), 0.75)
        } else {
            (Color32::from_rgb(90, 238, 193), 0.60)
        };
        let distance = icon.width() * (reach + 0.19 * progress);
        let point = center + egui::Vec2::angled(angle) * distance;
        let size = icon.width() * 0.037 * (1. - progress);
        paint.rect_filled(
            egui::Rect::from_center_size(point, egui::Vec2::splat(size)),
            0.,
            color,
        );
    }
    crate::item_art::icon(&paint, icon, Stack::one(705));
}

#[test]
fn rescue_stays_clear_of_crosshairs() {
    for (w, h) in [(320., 480.), (480., 320.), (1280., 720.), (2560., 1080.)] {
        let screen = egui::Rect::from_min_size(egui::pos2(15., 12.), egui::vec2(w, h));
        for tick in 0..40 {
            let icon = rescue_icon(screen, tick as f32 / 40.);
            assert!(screen.contains_rect(icon));
            assert!(icon.bottom() < screen.center().y - 16.);
        }
    }
}

// Stepped eye sockets leave the crosshair and action target clear.
// A narrow amber bevel separates the cut rind from the dark interior.
fn pumpkin_mask(ctx: &egui::Context) {
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Middle,
        egui::Id::new("pumpkin-mask"),
    ));
    let screen = ctx.screen_rect();
    let step = screen.size() / 16.;
    let rows = [
        "################",
        "################",
        "###..######..###",
        "##....####....##",
        "#......##......#",
        "#..............#",
        "#..............#",
        "##............##",
        "####........####",
        "#######..#######",
        "###..######..###",
        "##.....##.....##",
        "###..........###",
        "#####..##..#####",
        "################",
        "################",
    ];
    let mut mask = egui::Mesh::default();
    for (y, row) in rows.iter().enumerate() {
        for (x, mark) in row.bytes().enumerate() {
            if mark == b'#' {
                let pos = screen.min + egui::vec2(x as f32 * step.x, y as f32 * step.y);
                let edge = rows
                    .get(y + 1)
                    .is_some_and(|below| below.as_bytes()[x] == b'.');
                let color = if edge {
                    Color32::from_rgba_unmultiplied(103, 49, 12, 201)
                } else {
                    Color32::from_rgba_unmultiplied(29, 13, 10, 230)
                };
                mask.add_colored_rect(egui::Rect::from_min_size(pos, step), color);
            }
        }
    }
    painter.add(mask);
}

#[test]
fn achievement_notices_paint_over_the_spyglass_and_pumpkin_masks() {
    use rustcraft_survival::progress::Goal;
    let title = Goal::SpyParrot.title();
    for mask in [spyglass, pumpkin_mask] {
        let ctx = egui::Context::default();
        let draw = || {
            ctx.run(egui::RawInput::default(), |ctx| {
                // The feedback area is submitted before the HUD draws its mask.
                super::shortcuts::feedback_area().show(ctx, |ui| {
                    ui.label(title);
                });
                mask(ctx);
            })
        };
        let _ = draw();
        let frame = draw();
        let mask = frame
            .shapes
            .iter()
            .rposition(|s| matches!(s.shape, egui::Shape::Mesh(_)))
            .unwrap();
        let label = frame
            .shapes
            .iter()
            .position(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == title))
            .unwrap();
        assert!(label > mask);
    }
}

fn boss_bar(ctx: &egui::Context, dragon: Option<&Dragon>) {
    let Some(d) = dragon.filter(|d| d.phase != Phase::Finished) else {
        return;
    };
    let top = 18.;
    #[cfg(target_arch = "wasm32")]
    let top = crate::web::hud_top(ctx, top, None);
    egui::Area::new("end-dragon-health".into())
        .anchor(egui::Align2::CENTER_TOP, [0., top])
        .show(ctx, |ui| {
            ui.set_width(280.);
            ui.add(
                egui::ProgressBar::new(f32::from(d.health) / 200.)
                    .fill(egui::Color32::from_rgb(123, 86, 167))
                    .text("Ender Dragon"),
            );
        });
}

const RAID_FILL: Color32 = Color32::from_rgb(227, 75, 60);

fn paint_raid(ui: &mut egui::Ui, raid: RaidView) {
    let width = ui.available_width().clamp(32., 280.);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 30.), egui::Sense::hover());
    let canvas = ui.painter();
    canvas.rect_filled(rect, 3., Color32::from_rgba_unmultiplied(22, 16, 24, 218));
    let label = match raid {
        RaidView::Ongoing(_) => "Raid",
        RaidView::TwoLeft(_) => "Raid · 2 raiders left",
        RaidView::OneLeft(_) => "Raid · 1 raider left",
        RaidView::Victory => "Raid · Victory",
        RaidView::Defeat(_) => "Raid · Defeat",
    };
    canvas.text(
        rect.center_top() + egui::vec2(0., 10.),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(14.),
        Color32::from_rgb(255, 241, 216),
    );
    let stride = (width - 8.) / 10.;
    let fill = raid.fraction() * 10.;
    for i in 0..10 {
        let pos = rect.left_bottom() + egui::vec2(5. + i as f32 * stride, -10.);
        let cell = egui::Rect::from_min_size(pos, egui::vec2(stride - 2., 6.));
        canvas.rect_filled(cell, 0., Color32::from_rgb(86, 37, 45));
        let part = (fill - i as f32).clamp(0., 1.);
        if part > 0. {
            canvas.rect_filled(
                egui::Rect::from_min_size(pos, egui::vec2(cell.width() * part, cell.height())),
                0.,
                RAID_FILL,
            );
        }
    }
}

#[test]
fn raid_meter_draws_the_remaining_count_and_final_outcome_on_a_small_display() {
    let ctx = egui::Context::default();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(240., 144.));
    for (raid, label, segments) in [
        (RaidView::Ongoing(u16::MAX), "Raid", 10),
        (RaidView::TwoLeft(32767), "Raid · 2 raiders left", 5),
        (RaidView::OneLeft(1), "Raid · 1 raider left", 1),
        (RaidView::Victory, "Raid · Victory", 0),
        (RaidView::Defeat(16384), "Raid · Defeat", 3),
    ] {
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| paint_raid(ui, raid));
            },
        );
        assert!(output.shapes.iter().any(|s|
            matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == label && screen.contains_rect(t.visual_bounding_rect()))
        ));
        let filled = output.shapes.iter().filter(|s|
            matches!(&s.shape, egui::Shape::Rect(r) if r.fill == RAID_FILL && screen.contains_rect(r.rect))
        ).count();
        assert_eq!(filled, segments);
    }
}

#[derive(Default)]
pub(super) struct FrameStats {
    samples: Vec<f32>,
    seconds: f32,
    summary: String,
}

impl FrameStats {
    fn record(&mut self, dt: f32) {
        self.samples.push(dt * 1000.);
        self.seconds += dt;
        if self.seconds >= 1. {
            let fps = self.samples.len() as f32 / self.seconds;
            let p99 = crate::benchmark::percentile(&mut self.samples, 99);
            self.summary = format!("{fps:.0} FPS | {:.2} ms avg | {p99:.2} ms p99", 1000. / fps);
            self.samples.clear();
            self.seconds = 0.;
        }
    }
}

#[test]
fn fps_counts_elapsed_time_including_slow_frames() {
    let mut stats = FrameStats::default();
    for _ in 0..7 {
        stats.record(0.125);
    }
    stats.record(0.25);
    assert_eq!(stats.summary, "7 FPS | 140.62 ms avg | 250.00 ms p99");
    assert!(stats.samples.is_empty());
}

fn refresh_local_labels(life: &Life, actor: &mut Explorer, slot: usize) {
    // Match the hand used for the idle prompt in held_feedback. With the
    // inventory open, tooltips need the labels of every carried tag.
    let held = actor.pack.items.belt[slot].or(actor.gear.offhand);
    if !matches!(actor.station, Station::Closed) || held.is_some_and(|s| s.id == 421 && s.meta != 0)
    {
        actor.books.tags = life.tag_view(actor);
        actor.books.paper_result = life.paper_result(actor);
    } else {
        actor.books.tags.clear();
        actor.books.paper_result = None;
    }
}

#[test]
fn a_local_anvil_label_follows_the_held_tag_after_swapping_hands() {
    use rustcraft_survival::{Slot, life::Aim, stonecutting::Target};
    let mut life = Life::default();
    let mut actor = Explorer::default();
    let mut world = rustcraft_voxel::World::new(77);
    world.set(8, 115, 8, Block::Stone);
    world.set(8, 116, 8, Block::Anvil);
    let aim = Aim {
        feet: [8.5, 116., 9.5],
        direction: [0., -0.6, -0.8],
        slot: 3,
        hit: Some(([8, 116, 8], [8, 117, 8])),
        can_place: false,
    };
    life.act(&mut world, &mut actor, aim, false, Some(Command::Use));
    actor.gear.levels = 2;
    actor.pack.grid.slots[0] = Some(Stack::one(421));
    let offer = actor.tag_offer("Otto").unwrap();
    life.act(
        &mut world,
        &mut actor,
        aim,
        false,
        Some(offer.command(Target::Slot(Slot::Belt(3)))),
    );
    life.act(&mut world, &mut actor, aim, false, Some(Command::Close));
    let named = actor.pack.items.belt[3].unwrap();
    refresh_local_labels(&life, &mut actor, 3);
    assert_eq!(actor.books.tag_name(named), Some("Otto"));
    life.act(&mut world, &mut actor, aim, false, Some(Command::SwapHands));
    assert_eq!(actor.gear.offhand, Some(named));
    refresh_local_labels(&life, &mut actor, 3);
    assert_eq!(actor.books.tag_name(named), Some("Otto"));
    actor.pack.items.belt[3] = Some(Stack::one(421));
    refresh_local_labels(&life, &mut actor, 3);
    assert!(actor.books.tags.is_empty());
    actor.station = Station::Pack;
    refresh_local_labels(&life, &mut actor, 3);
    assert_eq!(actor.books.tag_name(named), Some("Otto"));
    assert_eq!(actor.books.tag_name(Stack::one(421)), None);
}

impl Desktop {
    pub(super) fn hud(&mut self, ctx: &egui::Context, target: Option<[i32; 3]>) {
        self.with_private_window(|app| app.paint_hud(ctx, target));
    }

    fn paint_hud(&mut self, ctx: &egui::Context, target: Option<[i32; 3]>) {
        if self.book.is_some() && self.book_hud(ctx, target) {
            return;
        }
        if self.explorer.journey.ending == rustcraft_survival::encounter::Ending::Reading {
            if crate::ending::credits(ctx) {
                self.input.command = Some(Command::DismissEnding);
            }
            return;
        }
        if self.sleep_hud(ctx) {
            return;
        }
        if self.scoping() {
            spyglass(ctx);
        }
        if !self.hide_hud
            && self.view_mode == ViewMode::FirstPerson
            && self.explorer.gear.armor[0].is_some_and(|s| s.id == 4256)
            && self.explorer.vitals.health > 0
            && matches!(self.explorer.station, Station::Closed)
        {
            pumpkin_mask(ctx);
        }
        let hit = self.explorer.vitals.hurt_phase();
        if hit > 0. {
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Middle,
                egui::Id::new("damage"),
            ));
            let screen = ctx.screen_rect();
            painter.rect_filled(
                screen,
                0.,
                egui::Color32::from_rgba_unmultiplied(220, 12, 8, (hit * 32.) as u8),
            );
            let width = screen.height().min(screen.width()) * 0.014;
            for i in 0..8 {
                painter.rect_stroke(
                    screen.shrink(width * i as f32),
                    0.,
                    egui::Stroke::new(
                        width,
                        egui::Color32::from_rgba_unmultiplied(
                            232,
                            24,
                            10,
                            (hit * (8 - i) as f32 * 12.) as u8,
                        ),
                    ),
                    egui::StrokeKind::Inside,
                );
            }
        }
        if !self.hide_hud
            && self.explorer.vitals.health > 0
            && let Some(progress) = self
                .explorer
                .interaction
                .gesture(self.life.time)
                .rescue_progress(self.life.time)
        {
            rescue(ctx, progress);
        }
        if self.hide_hud
            && matches!(self.explorer.station, Station::Closed)
            && self.explorer.vitals.health > 0
        {
            return;
        }
        let active = self
            .encounter
            .dragon
            .iter()
            .chain(&self.encounter.summons)
            .find(|d| d.phase != Phase::Finished);
        boss_bar(ctx, active);
        if let Some(raid) = self.encounter.raid {
            let dragon = active.is_some();
            let top = 18.;
            #[cfg(target_arch = "wasm32")]
            let top = crate::web::hud_top(ctx, top, None);
            let offset = if dragon { 26. } else { 0. };
            egui::Area::new("raid-health".into())
                .anchor(egui::Align2::CENTER_TOP, [0., top + offset])
                .interactable(false)
                .show(ctx, |ui| {
                    ui.set_width((ctx.screen_rect().width() - 24.).clamp(32., 280.));
                    paint_raid(ui, raid);
                });
        }
        if let Station::Sign(p) = self.explorer.station {
            let hanging = self
                .world
                .loaded_block(p)
                .or_else(|| self.world.edited_block(p))
                .and_then(Block::sign)
                .is_some_and(|b| b.mount.hanging());
            if let Some(cmd) = self.inscription.panel(
                ctx,
                p,
                self.explorer.editing_back(),
                hanging,
                &self.furnishings,
            ) {
                self.input.inventory_action(cmd);
            }
            return;
        }
        self.inscription.reset();
        // Use the exact cell submitted for the selection outline, including
        // the different liquid-picking rules while holding a bucket.
        let block = target.map_or(Block::Air, |[x, y, z]| self.world.get(x, y, z));
        let mut clue = None;
        if let Some(cell) = &target
            && let Some(sign) = self.furnishings.board(*cell, block)
            && let Some((lines, dye, glowing)) = {
                let signs = &self.furnishings.signs;
                let back = sign.back_from(*cell, self.player.feet);
                signs
                    .face(cell, back)
                    .map(|text| (text, signs.dye(cell, back), signs.glowing(cell, back)))
            }
            && lines.iter().any(|s| !s.is_empty())
        {
            crate::field_art::read_sign(ctx, lines, dye, glowing);
        } else if matches!(self.explorer.station, Station::Closed)
            && self.explorer.vitals.health > 0
            && self.explorer.navigation_stack(self.player.slot).is_none()
            && let Some(hint) = self
                .explorer
                .millwater_hint(&self.world, self.player.feet, block)
        {
            clue = Some(trail_panel(ctx, hint));
        }

        self.aim_overlay(ctx, block, target, clue);
        self.inventory_hud(ctx);
    }

    fn aimed_name(&mut self) -> Option<&str> {
        if self.online.playing {
            if self.remote.village.names.is_empty() {
                return None;
            }
        } else if !self.life.has_names() {
            return None;
        }
        let player = self.aiming_view();
        let id = aimed_creature(
            &self.subjects,
            &mut self.world,
            &player,
            self.explorer.mode == rustcraft_survival::progress::Mode::Creative,
        )?;
        if self.online.playing {
            self.remote.village.name_for(id)
        } else {
            self.life.name_for(id)
        }
    }

    fn aim_overlay(
        &mut self,
        ctx: &egui::Context,
        block: Block,
        target: Option<[i32; 3]>,
        clue: Option<egui::Rect>,
    ) {
        let area = ctx.screen_rect();
        let paint = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("aim"),
        ));
        let aiming =
            matches!(self.explorer.station, Station::Closed) && self.explorer.vitals.health > 0;
        if aiming {
            self.paint_weather(&paint, area);
        }
        // Peers receive only their own labels with the inventory. Compute the
        // same projection in solo play while inspecting or holding a tag.
        if !self.online.playing {
            refresh_local_labels(&self.life, &mut self.explorer, self.player.slot);
        }
        let feedback = self.held_feedback(&paint, area, target, block);
        let c = area.center();
        if aiming && self.view_mode != ViewMode::Facing {
            let tool = self.explorer.pack.items.belt[self.player.slot]
                .filter(|held| matches!(held.id, 259 | 318 | 385) && block.is_tnt());
            let name = self.aimed_name();
            if let Some(name) = name {
                target_label(&paint, None, name.to_owned(), clue, feedback, false);
            } else if block == Block::EndGateway {
                target_label(&paint, None, "End Gateway".into(), clue, feedback, false);
            } else if let Some((stack, name)) = material(block) {
                target_label(&paint, Some(stack), name, clue, feedback, tool.is_some());
            }
            if name.is_none()
                && let Some(held) = tool
            {
                let light = format!(
                    "{} to light TNT",
                    self.prefs.use_hint(crate::survival_ui::touch())
                );
                let hint = if held.id == 318 {
                    "Use Flint and Steel or a Fire Charge"
                } else {
                    light.as_str()
                };
                let font = egui::FontId::proportional(14.);
                let label = paint.layout_no_wrap(hint.into(), font, Color32::WHITE);
                let rect = egui::Rect::from_center_size(c + egui::vec2(0., 36.), label.size());
                paint.rect_filled(rect.expand(5.), 3., Color32::from_black_alpha(180));
                paint.galley(rect.min, label, Color32::WHITE);
            }
            let unit = (area.height() / 290.).clamp(1.5, 3.5);
            let arm = unit * 8.;
            // A quiet dark keyline keeps the sight readable on snow, clouds
            // and bright ore as well as against shaded block faces.
            for (pad, color) in [
                (1., Color32::from_black_alpha(166)),
                (0., Color32::from_white_alpha(236)),
            ] {
                for size in [egui::vec2(arm, unit), egui::vec2(unit, arm)] {
                    paint.rect_filled(egui::Rect::from_center_size(c, size).expand(pad), 0., color);
                }
            }
        }
        if let Some(charge) = self.explorer.weapon_pose
            && !self.explorer.using_spyglass(self.player.slot)
        {
            let left = c + egui::vec2(-10., (area.height() / 72.).clamp(6., 14.) + 6.);
            let right = left + egui::vec2(20., 0.);
            paint.line_segment([left, right], (3., Color32::BLACK));
            use rustcraft_survival::life::combat::spear;
            let (width, color) = match spear::hand_pose(charge) {
                0 => (20., Color32::LIGHT_BLUE),
                spear::FIRST_TIRED..=spear::LAST_TIRED => (14., Color32::from_rgb(255, 169, 64)),
                spear::DISENGAGED => (7., Color32::LIGHT_RED),
                spear::EXPIRED.. => (0., Color32::GRAY),
                22..=26 => (
                    20. * rustcraft_survival::life::combat::guard_lift(Some(charge)),
                    Color32::LIGHT_BLUE,
                ),
                21 => (20., Color32::GOLD),
                draw => (f32::from(draw - 1), Color32::WHITE),
            };
            paint.line_segment([left, left + egui::vec2(width, 0.)], (2., color));
        }
    }

    fn inventory_hud(&mut self, ctx: &egui::Context) {
        self.palette.beacon(&self.explorer, &self.world);
        self.palette
            .horse(if let Station::Horse(id) = self.explorer.station {
                let gear = if self.online.playing {
                    self.remote.horses.animal(id).map(|h| h.tack)
                } else {
                    self.life.horse_tack(id)
                };
                self.subjects
                    .iter()
                    .find_map(|e| match e.body {
                        rustcraft_survival::life::Body::Creature(kind)
                            if e.id == id && kind.tack_station() =>
                        {
                            Some(kind)
                        }
                        _ => None,
                    })
                    .zip(gear)
            } else {
                None
            });
        let furnace = if let Station::Furnace(p) = self.explorer.station {
            // Local saves and peers share a furnace payload. Its recipe set
            // and timing belong to the block at the open station.
            let state = if self.online.playing {
                self.remote.furnace.as_ref()
            } else {
                self.life.furnace_at(p)
            };
            self.world
                .loaded_block(p)
                .or_else(|| self.world.edited_block(p))
                .filter(|b| b.is_furnace())
                .zip(state)
        } else {
            None
        };

        let local_chest = if self.online.playing {
            None
        } else {
            self.life.viewer_storage(&self.explorer)
        };
        let chest = if self.online.playing {
            self.remote.chest.as_deref()
        } else {
            local_chest.as_deref()
        };
        crate::navigation::hud(
            ctx,
            &self.explorer,
            &self.player,
            self.life.world_time(),
            &self.world,
        );
        self.palette.shulker(matches!(self.explorer.station, Station::Chest(p) if self.world.loaded_block(p).is_some_and(Block::is_shulker_box)));
        let previous = self.palette.selected_cut(&self.explorer);
        let inspecting = !matches!(self.explorer.station, Station::Closed | Station::Sign(_));
        if inspecting {
            let previews = if self.online.playing {
                self.explorer.bundle_preview.clone()
            } else {
                self.life.bundle_view(&self.explorer, chest)
            };
            super::tooltip::set_bundles(ctx, previews);
        }
        self.palette.preview_belt = self.remote.placements.belt(&self.explorer.pack.items.belt);
        // Only the synchronous inventory draw sees projected stacks. Other
        // gameplay, crafting and placement always read the replicated pack.
        let mut preview = self.remote.pack.preview(&self.explorer);
        if let Some(display) = &mut preview {
            std::mem::swap(&mut self.explorer.pack, display);
        }
        let action = crate::survival_ui::hud(
            ctx,
            &self.explorer,
            &mut self.player.slot,
            &mut self.palette,
            &self.wardrobe,
            furnace,
            chest,
        )
        .map(|cmd| {
            if !self.input.inventory_pending() {
                self.remote.pack.guard(&self.explorer, cmd)
            } else {
                cmd
            }
        });
        if inspecting {
            super::tooltip::clear_bundles(ctx);
        }
        if let Some(authority) = preview {
            self.explorer.pack = authority;
        }
        if let Some(cmd) = action {
            self.input.inventory_action(cmd);
        }
        if self.gameplay_audio()
            && let Some(chosen) = self.palette.selected_cut(&self.explorer)
            && Some(chosen) != previous
        {
            self.audio.cutter_selection(self.prefs.sound);
        }
    }

    pub(super) fn debug_hud(&mut self, ctx: &egui::Context, dt: f32) {
        if self.debug_overlay && self.menu == Menu::Play {
            self.frame_stats.record(dt);
            egui::Area::new("frame-times".into())
                .default_width(350.)
                .anchor(egui::Align2::LEFT_TOP, [12., 10.])
                .show(ctx, |ui| {
                    let m = self.scene.metrics;
                    let display = ctx.screen_rect().size() * ctx.pixels_per_point();
                    let [w, h] = crate::resolution::pixels(
                        [display.x.round() as u32, display.y.round() as u32],
                        self.world_scale.percent,
                    );
                    panel().show(ui, |ui| {
                        if !self.world_scale.reason.is_empty() {
                            ui.small(format!(
                                "Auto {}% ({})",
                                self.world_scale.percent, self.world_scale.reason
                            ));
                        }
                        ui.add(egui::Label::new(egui::RichText::new(format!(
                            "{}\n{w}×{h} | {} jobs | {} columns\n{} meshes | {:.1} MiB\nXYZ  {:.1}  {:.1}  {:.1}",
                            if self.frame_stats.summary.is_empty() { "Measuring FPS…" } else { &self.frame_stats.summary },
                            m.jobs,
                            m.columns,
                            m.meshes,
                            m.mesh_bytes as f32 / 1048576.,
                            self.player.feet[0], self.player.feet[1], self.player.feet[2]
                        )).monospace().color(egui::Color32::WHITE)).extend())
                    });
                });
        } else if !self.frame_stats.samples.is_empty() || !self.frame_stats.summary.is_empty() {
            self.frame_stats = Default::default();
        }
    }
}

/// Paint directly so the clue never steals mouse capture or a finger drag.
fn trail_panel(
    ctx: &egui::Context,
    (title, detail): rustcraft_survival::life::trail::Hint,
) -> egui::Rect {
    let area = ctx.screen_rect();
    let top = 14.;
    #[cfg(target_arch = "wasm32")]
    let top = crate::web::hud_top(ctx, top, None);
    let zoom = ctx.zoom_factor();
    let font = if area.width() * zoom < 480. || area.height() * zoom < 450. {
        14.
    } else {
        16.
    };
    let p = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("millwater"),
    ));
    let accent = Color32::from_rgb(255, 211, 126);
    let label = |s: &str, color| {
        let mut size = font / zoom;
        let mut l = p.layout_no_wrap(s.into(), egui::FontId::proportional(size), color);
        let max = (area.width() - 50. / zoom).max(1.);
        if l.size().x > max {
            size *= max / l.size().x;
            l = p.layout_no_wrap(s.into(), egui::FontId::proportional(size), color);
        }
        l
    };
    let heading = label(title, accent);
    let text = label(detail, Color32::WHITE);
    let mid = area.center().x;
    let height = heading.size().y + text.size().y + 15. / zoom;
    let width = heading.size().x.max(text.size().x) + 28. / zoom;
    let origin = egui::pos2(mid - width / 2., area.top() + top);
    let r = egui::Rect::from_min_size(origin, egui::vec2(width, height));
    p.rect_filled(r, 4., Color32::from_rgba_unmultiplied(13, 27, 32, 228));
    p.line_segment(
        [
            r.left_top() + egui::vec2(6., 0.),
            r.right_top() - egui::vec2(6., 0.),
        ],
        (1.5 / zoom, accent),
    );
    let y = r.top() + 6. / zoom;
    let y2 = y + heading.size().y + 2. / zoom;
    p.galley(egui::pos2(mid - heading.size().x / 2., y), heading, accent);
    p.galley(
        egui::pos2(mid - text.size().x / 2., y2),
        text,
        Color32::WHITE,
    );
    r
}

// Inspect only the first living hit within interaction range. A wall or
// a closer unnamed animal must hide the name of a creature behind it.
fn aimed_creature(
    subjects: &[rustcraft_survival::life::ActorView],
    world: &mut rustcraft_voxel::World,
    player: &rustcraft_voxel::player::Player,
    creative: bool,
) -> Option<u64> {
    let reach = if creative { 5. } else { 3. };
    let ray = player.forward();
    let limit = player.sight(world, ray, reach).map_or(reach, |(_, d)| d);
    rustcraft_survival::life::ActorView::aimed(
        subjects,
        player.eye().to_array(),
        ray.to_array(),
        limit,
    )
    .map(|e| e.id)
}

fn material(block: Block) -> Option<(Stack, String)> {
    // Preserve visible material variants without revealing hidden states.
    let block = match block {
        b if b.is_air() || b == Block::EndGateway => return None,
        Block::InfestedStone => Block::Stone,
        b if b.is_water() => Block::Water,
        b if b.is_lava() => Block::Lava,
        _ => block,
    };
    let icon = crate::item_art::material_stack(block);
    let label = match block {
        b if let Some(n) = b.anchor_charges() => format!("Respawn Anchor · {n}/4"),
        Block::Water => "Water".into(),
        Block::Lava => "Lava".into(),
        b if let Some(level) = b.light_level() => format!("Light · {level}/15"),
        b if b.launch_id() == 123 => format!("Tideglass · {}/15", b.emission()),
        b if b.launch_id() == 92 => format!("Cake · {}/7", b.cake_slices().unwrap()),
        Block::PowderSnow => "Powder Snow".into(),
        Block::LavaCauldron => "Lava Cauldron".to_owned(),
        b if let Some(level) = b.powder_level() => format!("Powder Snow Cauldron · {level}/3"),
        b if let Some(level) = b.cauldron_level() => format!("Cauldron · {level}/3"),
        b if b.potato_age() == Some(7) => "Ripe potatoes".into(),
        b if b.potato_age().is_some() => "Growing potatoes".into(),
        b if b.cocoa_age() == Some(2) => "Ripe cocoa".into(),
        b if b.cocoa_age().is_some() => "Growing cocoa".into(),
        b if matches!(b.sweet_berry_age(), Some(2 | 3)) => "Ripe sweet berries".into(),
        b if b.sweet_berry_age().is_some() => "Sweet berry bush".into(),
        b if b.launch_id() == 4273 => "Attached melon stem".into(),
        b if b.launch_id() == 4274 => "Attached pumpkin stem".into(),
        // Older worlds can store a separate growth counter on a full-height
        // stem. Describe its visible shape without promising fruit.
        Block::MelonStem => "Tall melon stem".into(),
        Block::PumpkinStem => "Tall pumpkin stem".into(),
        b if b.launch_id() == 105 => "Growing melon stem".into(),
        b if b.launch_id() == 104 => "Growing pumpkin stem".into(),
        b if b.beetroot_age() == Some(3) => "Ripe beetroots".into(),
        b if b.beetroot_age().is_some() => "Growing beetroots".into(),
        b if b.carrot_age() == Some(7) => "Ripe carrots".into(),
        b if b.carrot_age().is_some() => "Growing carrots".into(),
        b if b.wheat_age() == Some(7) => "Ripe wheat".into(),
        b if b.wheat_age().is_some() => "Growing wheat".into(),
        _ => labels::name(Some(icon)),
    };
    Some((icon, label))
}

// Prefer the top edge. On short touch screens a trail clue can extend
// almost to the sight, leaving room only below it.
fn label_rect(
    area: egui::Rect,
    top: f32,
    zoom: f32,
    width: f32,
    prompt: bool,
    occupied: impl Fn(egui::Rect) -> bool,
) -> Option<egui::Rect> {
    let c = area.center();
    let size = egui::vec2(width + 49. / zoom, 32. / zoom);
    [top + 16. / zoom, c.y - 42. / zoom, c.y + 42. / zoom]
        .into_iter()
        .take(if prompt { 2 } else { 3 })
        .map(|y| egui::Rect::from_center_size(egui::pos2(c.x, y), size))
        .find(|r| area.contains_rect(*r) && !occupied(r.expand(3. / zoom)))
}

pub(super) fn target_rect(
    ctx: &egui::Context,
    top: f32,
    width: f32,
    clue: Option<egui::Rect>,
    feedback: Option<egui::Rect>,
    prompt: bool,
    pad: Option<egui::Rect>,
) -> Option<egui::Rect> {
    let area = ctx.screen_rect();
    let zoom = ctx.zoom_factor();
    // Touch buttons are DOM elements. Since the label is centered,
    // avoiding the right pad also clears its mirror, the thumbstick.
    let actions = pad.map(|p| egui::Rect::from_min_max(p.min / zoom, p.max / zoom));
    let drink = actions.filter(|_| area.height() * zoom > 320.5).map(|p| {
        egui::Rect::from_min_max(
            egui::pos2(p.center().x, p.top() - 52. / zoom),
            p.right_top(),
        )
    });
    let timers = super::view::timer_bounds(ctx);
    ctx.memory(|memory| {
        label_rect(area, top, zoom, width, prompt, |r| {
            [clue, feedback, timers, actions, drink]
                .into_iter()
                .flatten()
                .any(|panel| r.intersects(panel))
                || [
                    "end-dragon-health",
                    "raid-health",
                    "placed sign text",
                    "player_feedback",
                    "survival_belt",
                    "frame-times",
                    "navigation-instrument",
                ]
                .into_iter()
                .any(|key| {
                    let layer = egui::LayerId::new(egui::Order::Middle, key.into());
                    memory.areas().is_visible(&layer)
                        && memory.area_rect(layer.id).is_some_and(|a| a.intersects(r))
                })
        })
    })
}

fn target_label(
    paint: &egui::Painter,
    icon: Option<Stack>,
    name: String,
    clue: Option<egui::Rect>,
    feedback: Option<egui::Rect>,
    prompt: bool,
) {
    let ctx = paint.ctx();
    let zoom = ctx.zoom_factor();
    let top = 14.;
    #[cfg(target_arch = "wasm32")]
    let top = crate::web::hud_top(ctx, top, None);
    let font = egui::FontId::proportional(16. / zoom);
    let cream = Color32::from_rgb(255, 241, 216);
    let text = paint.layout_no_wrap(name, font, cream);
    #[cfg(target_arch = "wasm32")]
    let pad = super::view::action_pad();
    #[cfg(not(target_arch = "wasm32"))]
    let pad = None;
    let Some(rect) = target_rect(ctx, top, text.size().x, clue, feedback, prompt, pad) else {
        return;
    };
    paint.rect_filled(rect, 3., Color32::from_rgba_unmultiplied(22, 24, 32, 220));
    paint.rect_stroke(
        rect,
        3.,
        (1. / zoom, Color32::from_rgb(165, 113, 80)),
        egui::StrokeKind::Inside,
    );
    let at = rect.left_center();
    let image = egui::Rect::from_center_size(
        at + egui::vec2(18. / zoom, 0.),
        egui::Vec2::splat(22. / zoom),
    );
    if let Some(stack) = icon {
        crate::item_art::icon(paint, image, stack);
    } else if let Some(gateway) = crate::item_art::block_icon(ctx, Block::EndGateway) {
        paint.image(
            gateway.texture,
            image,
            gateway.uv(0, 0., 0., 16., 16.),
            Color32::WHITE,
        );
    }
    paint.galley(
        at + egui::vec2(36. / zoom, -text.size().y / 2.),
        text,
        cream,
    );
}

#[test]
fn mob_labels_stop_at_the_first_body_or_solid_face_and_respect_reach() {
    use rustcraft_survival::life::{Body, Creature, Life};
    use rustcraft_voxel::{Generator, World, player::Player};
    let mut world = World::with_generator(70, Generator::End);
    let mut life = Life::default();
    let mut p = Player::new(70);
    p.feet = [0.5, 100., 0.5];
    p.pitch = 0.;
    p.yaw = 0.;
    life.entity([0.5, 100., -3.5], Body::Creature(Creature::Skeleton), 20);
    let far = life.entities[0].id;
    assert_eq!(
        aimed_creature(&life.visible(p.feet), &mut world, &p, false),
        None
    );
    assert_eq!(
        aimed_creature(&life.visible(p.feet), &mut world, &p, true),
        Some(far)
    );
    life.entity([0.5, 100., -1.5], Body::Creature(Creature::Zombie), 20);
    let near = life.entities[1].id;
    assert_eq!(
        aimed_creature(&life.visible(p.feet), &mut world, &p, false),
        Some(near)
    );
    assert_eq!(
        aimed_creature(&life.visible(p.feet), &mut world, &p, true),
        Some(near)
    );
    assert!(world.set(0, 101, -1, Block::Stone));
    assert_eq!(
        aimed_creature(&life.visible(p.feet), &mut world, &p, true),
        None
    );
}

#[test]
fn crosshair_names_cover_material_variants_without_leaking_hidden_state() {
    assert_eq!(material(Block::Air), None);
    let label = |b| material(b).unwrap().1;
    assert_eq!(label(Block::InfestedStone), "Stone");
    assert_eq!(label(Block::Cactus), "Cactus");
    assert_eq!(label(Block::from_item(35, 14).unwrap()), "Red Wool");
    assert_eq!(label(Block::wheat(1)), "Growing wheat");
    assert_eq!(label(Block::wheat(7)), "Ripe wheat");
    for age in 0..=7 {
        let crop = Block::carrots(age);
        let (stack, name) = material(crop).unwrap();
        assert_eq!(Some(stack), rustcraft_survival::placement::pick(crop));
        assert_eq!(stack, Stack::one(rustcraft_survival::alchemy::CARROT));
        assert_eq!(
            name,
            if age == 7 {
                "Ripe carrots"
            } else {
                "Growing carrots"
            }
        );
    }
    for (b, id, description) in [
        (Block::cocoa(0, 1), 658, "Growing cocoa"),
        (Block::cocoa(3, 2), 658, "Ripe cocoa"),
        (Block::potatoes(7), 659, "Ripe potatoes"),
        (Block::potatoes(6), 659, "Growing potatoes"),
        (Block::sweet_berry_bush(1), 657, "Sweet berry bush"),
        (Block::sweet_berry_bush(2), 657, "Ripe sweet berries"),
        (Block::beetroots(2), 684, "Growing beetroots"),
        (Block::beetroots(3), 684, "Ripe beetroots"),
        (Block::MelonStem.stem_at(6), 105, "Growing melon stem"),
        (Block::PumpkinStem.stem_at(0), 104, "Growing pumpkin stem"),
        (Block::MelonStem, 105, "Tall melon stem"),
        (Block::PumpkinStem, 104, "Tall pumpkin stem"),
        (Block::AttachedMelonStem, 362, "Attached melon stem"),
        (Block::AttachedPumpkinStem, 361, "Attached pumpkin stem"),
        (Block::CarvedPumpkinSouth, 4256, "Carved Pumpkin"),
    ] {
        assert_eq!(material(b), Some((Stack::one(id), description.into())));
    }
    assert_eq!(label(Block::SlimeBlock), "Slime Block");
    for slices in 1..=7 {
        assert_eq!(label(Block::cake(slices)), format!("Cake · {slices}/7"));
    }
    assert_eq!(label(Block::PowderSnow), "Powder Snow");
    for snow in 1..=3 {
        assert_eq!(
            label(Block::powder_cauldron(snow)),
            format!("Powder Snow Cauldron · {snow}/3")
        );
    }
    for water in 0..=3 {
        assert_eq!(
            label(Block::cauldron(water)),
            format!("Cauldron · {water}/3")
        );
    }
    for power in 0..=15 {
        assert_eq!(
            label(Block::tideglass(power)),
            format!("Tideglass · {power}/15")
        );
    }
    for &block in &Block::ALL[1..] {
        if block.is_air() || block == Block::EndGateway {
            assert_eq!(material(block), None);
            continue;
        }
        let (icon, text) = material(block).unwrap();
        assert!(
            rustcraft_survival::item(icon.id).is_some(),
            "{block:?} {icon:?}"
        );
        assert!(!text.is_empty() && !text.contains('?'), "{block:?}");
    }
}

#[test]
fn material_label_clears_clues_and_prompts_on_a_landscape_phone() {
    let area = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(700., 320.));
    let top = 62.;
    let clue = egui::Rect::from_min_size(egui::pos2(150., top), egui::vec2(400., 50.));
    let regular = label_rect(area, top, 1., 144., false, |_| false).unwrap();
    assert_eq!(regular.top(), top);
    let occupied = |r| clue.intersects(r);
    let below = label_rect(area, top, 1., 144., false, occupied).unwrap();
    assert!(below.top() > area.center().y + 12.);
    // A compact meal receipt can occupy the only remaining position.
    let receipt = egui::Rect::from_center_size(egui::pos2(350., 184.), egui::vec2(96., 28.));
    assert!(
        label_rect(area, top, 1., 144., false, |r| occupied(r)
            || receipt.intersects(r))
        .is_none()
    );
    assert!(label_rect(area, top, 1., 144., true, occupied).is_none());
    let portrait = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(390., 700.));
    let above = label_rect(portrait, top, 1., 144., true, occupied).unwrap();
    assert!(above.bottom() < portrait.center().y - 12. && above.top() > clue.bottom());
}
