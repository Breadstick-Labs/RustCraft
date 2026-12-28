use super::*;
use egui::{
    Align2, Color32, FontId, Key, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};
use rustcraft_survival::labels::durability;

pub(super) const INK: Color32 = Color32::from_rgb(18, 23, 30);
pub(super) const PANEL: Color32 = Color32::from_rgb(27, 34, 43);
pub(super) const SOFT: Color32 = Color32::from_rgb(158, 175, 192);
pub(super) const MINT: Color32 = Color32::from_rgb(139, 225, 188);
pub(super) const SELECTED: Color32 = Color32::from_rgb(40, 69, 69);
const CATALOG_WIDTH: f32 = 320.;
const PANEL_MARGIN: i8 = 14;
const NAME_OFFSET: f32 = 42.;
const NAME_SIZE: f32 = 14.;

use catalog::{Filter, pot_preview};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Tab {
    Items,
    Actors,
    Structures,
    Scripts,
}

impl Tab {
    pub(super) fn selector(self, ui: &mut Ui) -> Self {
        let mut selected = self;
        for (tab, label, tip) in [
            (Self::Items, "Items", "Inspect items, blocks and hand poses"),
            (Self::Actors, "Actors", "Inspect mobs and projectiles"),
            (
                Self::Structures,
                "Structures",
                "Inspect generated landmarks",
            ),
            (
                Self::Scripts,
                "Scripts",
                "Direct a scene, check frames and record a film",
            ),
        ] {
            if ui
                .selectable_label(tab == self, label)
                .on_hover_text(tip)
                .clicked()
            {
                selected = tab;
            }
        }
        selected
    }
}

#[derive(Default)]
struct LidPreview {
    motion: Option<(bool, f32, web_time::Instant)>,
}

impl LidPreview {
    fn stop(&mut self) {
        self.motion = None;
    }

    fn start(&mut self, opening: bool, degrees: f32, block: Block) {
        let phase = if block.is_shulker_box() {
            degrees / 270.
        } else {
            1. - (1. - degrees / 90.).cbrt()
        };
        self.motion = Some((opening, phase, web_time::Instant::now()));
    }

    fn show(&mut self, ui: &mut Ui, controls: &mut Controls, block: Block) -> bool {
        let limit = if block.is_shulker_box() { 270. } else { 90. };
        heading(
            ui,
            if block.is_shulker_box() {
                "SHULKER BOX"
            } else {
                "CHEST"
            },
        );
        let mut focus = false;
        if let Some((opening, phase, start)) = self.motion {
            let delta = start.elapsed().as_secs_f32() / chest::duration(block);
            let t = (phase + if opening { delta } else { -delta }).clamp(0., 1.);
            controls.lid = chest::angle(block, t).to_degrees();
            if t == if opening { 1. } else { 0. } {
                self.motion = None;
            }
            ui.ctx().request_repaint();
        }
        if ui
            .add(
                egui::Slider::new(&mut controls.lid, 0.0..=limit)
                    .suffix("°")
                    .text("Lid"),
            )
            .changed()
        {
            self.stop();
            focus = true;
        }
        ui.horizontal(|ui| {
            for (label, opening) in [("Open", true), ("Close", false)] {
                let enabled = if opening {
                    controls.lid < limit
                } else {
                    controls.lid > 0.
                };
                if ui.add_enabled(enabled, egui::Button::new(label)).clicked() {
                    self.start(opening, controls.lid, block);
                    focus = true;
                    ui.ctx().request_repaint();
                }
            }
        });
        focus
    }
}

type ReadyArt = (Art, Option<PathBuf>, Option<textures::TerrainUpdate>);

pub(super) struct Studio {
    lid: LidPreview,
    stage: Stage,
    art: Art,
    editor: Option<cinema::Editor>,
    tab: Tab,
    bench: Option<actors::Workbench>,
    sites: Option<structures::Workbench>,
    wardrobe: skin::Wardrobe,
    targets: [(Target, egui::TextureId); 4],
    atlas: egui::TextureHandle,
    finishes: Vec<egui::TextureHandle>,
    variants: egui::TextureHandle,
    sprites: egui::TextureHandle,
    pack: Option<PathBuf>,
    skin_dirs: [Option<PathBuf>; 2],
    repaint: textures::Refresh<ReadyArt>,
    pack_message: Option<Result<String, String>>,
    items: Vec<Entry>,
    pot: Option<(usize, Entry)>,
    states: Vec<catalog::State>,
    query: String,
    filter: Filter,
    current: usize,
    scroll: bool,
    selected: View,
    hand_frame: usize,
    controls: Controls,
    rendered: Option<(Option<usize>, Controls)>,
    playing: bool,
    elapsed: f32,
}

impl Studio {
    pub fn new(ctx: &egui::Context, state: RenderState, art: &Art, pack: Option<PathBuf>) -> Self {
        ctx.set_theme(egui::Theme::Dark);
        ctx.style_mut(|style| {
            style.visuals.panel_fill = PANEL;
            style.visuals.selection.bg_fill = SELECTED;
            style.visuals.selection.stroke = Stroke::new(1_f32, MINT);
            style.visuals.override_text_color = Some(Color32::from_gray(232));
            style.visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(42, 52, 65);
            style.visuals.extreme_bg_color = INK;
            style.spacing.button_padding = vec2(9., 6.);
            style.spacing.item_spacing = vec2(7., 6.);
        });
        let stage = Stage::new(ctx, state, art);
        let pixels = &art.terrain;
        let targets = VIEWS.map(|v| {
            Target::new(
                &stage.state,
                if v == View::Hand {
                    display_size(0)
                } else {
                    [896, 672]
                },
            )
        });
        let items = catalog::items();
        Self {
            lid: LidPreview::default(),
            stage,
            art: art.clone(),
            editor: None,
            tab: Tab::Items,
            bench: None,
            sites: None,
            wardrobe: skin::Wardrobe::new(ctx, skin::ranger()),
            targets,
            sprites: item_art::sprite_texture(ctx),
            atlas: source(ctx, "Terrain source", pixels),
            finishes: finish_sources(ctx, pixels),
            variants: source(ctx, "Variant art", &textures::variants::row(pixels)),
            pack,
            skin_dirs: Look::ALL.map(|look| {
                if look == art.look {
                    art.skins.clone()
                } else {
                    None
                }
            }),
            pack_message: None,
            repaint: Default::default(),
            states: catalog::states(&items),
            items,
            pot: None,
            query: String::new(),
            filter: Filter::All,
            current: 0,
            scroll: false,
            selected: View::Model,
            hand_frame: 0,
            controls: Controls::default(),
            rendered: None,
            playing: false,
            elapsed: 0.,
        }
    }

    pub(super) fn focus_key(&mut self, key: &str) -> anyhow::Result<()> {
        let pot = pot_preview(&self.items, key);
        if let Some(state) = catalog::state_query(key) {
            self.filter = Filter::States;
            self.select_state(state);
        } else if let Some(index) = pot.as_ref().map(|(i, _)| *i).or_else(|| {
            self.items.iter().position(|e| {
                e.key == key
                    || (e.stack.is_ominous_banner() && catalog::ominous_pose(key).is_some())
            })
        }) {
            self.filter = Filter::All;
            self.select(index);
            self.controls.state = catalog::ominous_pose(key);
        } else {
            anyhow::bail!("Unknown stack or state {key}. Use ID:meta or #state.")
        }
        self.query.clear();
        if pot.is_some() {
            self.query.push_str(key);
        }
        self.set_pot(pot);
        self.scroll = true;
        Ok(())
    }

    fn set_pot(&mut self, pot: Option<(usize, Entry)>) {
        if self.pot.is_some() || pot.is_some() {
            // Two different shells share a catalog index and a terrain mesh.
            self.rendered = None;
            self.pot = pot;
        }
    }

    fn select_state(&mut self, state: Block) {
        // Some states have no corresponding stack. Keep the last
        // stack index for returning to the regular catalog.
        if let Some(i) = self.states[state as usize].item {
            self.select(i);
        } else {
            self.controls.meal = None;
            self.controls.pose = None;
            self.controls.armor_set = false;
            self.controls.pin = None;
        }
        self.controls.large = None;
        self.controls.state = Some(state);
        self.controls.grip = false;
        if !self.controls.neighbors.supports(state) {
            self.controls.neighbors = Neighbors::Solo;
        }
        self.selected = View::Model;
    }

    fn state_without_item(&self) -> bool {
        self.filter == Filter::States
            && self
                .controls
                .state
                .is_some_and(|block| block.is_air() || block == Block::EndGateway)
    }

    pub(super) fn preview(&mut self, preview: Preview<'_>) -> anyhow::Result<()> {
        self.focus_key(preview.key)?;
        self.selected = preview.view;
        anyhow::ensure!(
            !self.state_without_item() || preview.view == View::Model,
            "This state has no portable item"
        );
        anyhow::ensure!(
            !preview.armor_set || self.items[self.current].has_set(),
            "A matching set needs a piece of armor"
        );
        self.controls.armor_set = preview.armor_set;
        self.controls.pin = preview.pin;
        if preview.neighbors != Neighbors::Solo {
            anyhow::ensure!(
                self.controls
                    .state
                    .or(self.items[self.current].block)
                    .is_some_and(|b| preview.neighbors.supports(b)),
                "This block does not support the {} layout",
                preview.neighbors.name()
            );
        }
        self.controls.neighbors = preview.neighbors;
        if preview.underside {
            anyhow::ensure!(
                self.controls
                    .state
                    .or(self.items[self.current].block)
                    .is_some(),
                "An underside preview needs a placed block"
            );
            self.controls.underside = true;
        }
        if preview.view == View::Hand {
            self.inspect_hand(preview.ratio);
        }
        if preview.meal {
            anyhow::ensure!(
                consumable_stack(self.items[self.current].stack),
                "The meal pose needs food, milk or a drinkable bottle"
            );
            self.controls.meal = Some(0.5);
        }
        Ok(())
    }

    fn inspect_hand(&mut self, index: usize) {
        self.selected = View::Hand;
        if index == self.hand_frame {
            return;
        }
        self.hand_frame = index;
        let target = &mut self.targets[View::Hand as usize];
        let state = &self.stage.state;
        state.renderer.write().free_texture(&target.1);
        *target = Target::new(state, display_size(index));
        self.rendered = None;
    }

    fn reload(&mut self, ctx: &egui::Context) {
        if self.pack.is_some() || self.art.skins.is_some() {
            self.terrain(ctx, pack::Action::Reload);
        }
    }

    fn terrain(&mut self, ctx: &egui::Context, action: pack::Action) {
        let mut skins = self.art.skins.clone();
        let mut refresh = false;
        let mut only_skins = false;
        let (look, path) = match action {
            pack::Action::Skins(dir) => {
                skins = dir;
                only_skins = true;
                refresh = true;
                (self.art.look, self.pack.clone())
            }
            pack::Action::Template(path) => {
                self.pack_message = Some(
                    pack::template(&path, self.art.look)
                        .map(|_| format!("Saved {} to {}", self.art.look.name(), path.display()))
                        .map_err(|e| format!("Choose a new PNG file. {e:#}")),
                );
                ctx.request_repaint();
                return;
            }
            pack::Action::Look(look) if look == self.art.look => {
                if self.repaint.pending() {
                    self.repaint.cancel();
                    self.pack_message = Some(Ok(format!("Kept {}", look.name())));
                }
                return;
            }
            pack::Action::Look(look) => (look, self.pack.clone()),
            pack::Action::Reload => {
                refresh = true;
                (self.art.look, self.pack.clone())
            }
            pack::Action::Original => (self.art.look, None),
            pack::Action::Open(path) => (self.art.look, Some(path)),
        };
        let changed = look != self.art.look;
        if changed {
            skins = self.skin_dirs[look as usize].clone();
        }
        // An open PNG stays as last previewed when switching styles.
        // Keep the whole old generation visible during disk I/O.
        let current = self.art.clone();
        let load = move || {
            if only_skins {
                return Ok((current.with_skins(skins)?, path, None));
            }
            let terrain = match &path {
                Some(_) if changed => current.terrain.clone(),
                Some(path) => textures::load_png(path).map_err(|e| e.to_string())?,
                None => look.terrain(),
            };
            let art = if changed || refresh {
                Art::with_terrain(look, terrain).with_skins(skins)?
            } else {
                Art { terrain, ..current }
            };
            let update = textures::TerrainUpdate::changed(&current.terrain, &art.terrain);
            Ok((art, path, update))
        };
        self.pack_message = Some(self.repaint.start(load).map(|_| "Loading art…".into()));
        ctx.request_repaint();
    }

    fn poll_art(&mut self, ctx: &egui::Context) {
        if let Some(ready) = self.repaint.poll() {
            self.publish(ctx, ready);
        }
        if self.repaint.pending() {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }
    }

    fn publish(&mut self, ctx: &egui::Context, result: Result<ReadyArt, String>) {
        self.pack_message = Some(match result {
            Ok((art, path, update)) => {
                let look = art.look;
                let changed =
                    look != self.art.look || !std::sync::Arc::ptr_eq(&art.mobs, &self.art.mobs);
                self.skin_dirs[look as usize] = art.skins.clone();
                let terrain_changed =
                    self.stage
                        .gpu
                        .apply_edit(&self.stage.state.queue, &art, update.as_ref());
                self.art = art;
                if terrain_changed {
                    update
                        .expect("pages for changed terrain")
                        .icons
                        .install(ctx);
                    self.atlas = source(ctx, "Terrain source", &self.art.terrain);
                    self.finishes = finish_sources(ctx, &self.art.terrain);
                    self.variants = source(
                        ctx,
                        "Variant art",
                        &textures::variants::row(&self.art.terrain),
                    );
                }
                self.pack = path;
                if let Some(editor) = &mut self.editor {
                    editor.reload();
                }
                if let Some(bench) = &mut self.bench {
                    bench.invalidate(&self.stage.state, changed);
                }
                if let Some(sites) = &mut self.sites {
                    sites.invalidate();
                }
                self.rendered = None;
                Ok(if self.art.skins.is_some() {
                    format!("{} · custom mob skins", look.name())
                } else if self.pack.is_some() {
                    format!("{} · custom terrain", look.name())
                } else {
                    format!("Using {}", look.name())
                })
            }
            Err(err) => Err(format!("Kept previous atlas. {err}")),
        });
        ctx.request_repaint();
    }

    fn select(&mut self, index: usize) {
        if self.current != index {
            self.lid.stop();
            self.controls.lid = 0.;
            self.controls.large = None;
            let previous = self.items[self.current].stack;
            self.current = index;
            self.controls.pose = None;
            self.controls.armor_set &= self.items[index].has_set();
            let stack = self.items[index].stack;
            if !consumable_stack(stack) {
                self.controls.meal = None;
            } else if let Some(progress) = &mut self.controls.meal {
                // Keep the same elapsed tick when comparing different meal lengths.
                let elapsed = *progress * meal_ticks(previous.id) as f32;
                *progress = (elapsed / meal_ticks(stack.id) as f32).min(1.);
            }
            self.controls.state = None;
            self.controls.grip = false;
            self.controls.underside &= self.items[index].block.is_some();
            if !self.items[index]
                .block
                .is_some_and(|b| self.controls.neighbors.supports(b))
            {
                self.controls.neighbors = Neighbors::Solo;
            }
        }
    }

    fn browser(&mut self, ui: &mut Ui) -> bool {
        ui.add_space(4.);
        ui.horizontal(|ui| {
            ui.heading(RichText::new("Studio").size(19.).strong());
            if let Some(action) = pack::menu(
                ui,
                self.pack.is_some(),
                self.art.skins.is_some(),
                self.art.look,
            ) {
                self.terrain(ui.ctx(), action);
            }
        });
        let tab = ui.horizontal_wrapped(|ui| self.tab.selector(ui)).inner;
        self.navigate(tab, ui.ctx());
        ui.add_space(4.);
        if self.tab == Tab::Actors {
            return self.bench.as_mut().unwrap().browser(ui, &mut self.stage);
        }
        if self.tab == Tab::Structures {
            return self.sites.as_mut().unwrap().browser(ui);
        }
        if self.tab == Tab::Scripts {
            return true;
        }
        let search = ui.add(
            egui::TextEdit::singleline(&mut self.query)
                .hint_text("Name, ID, ID:meta or #state")
                .desired_width(f32::INFINITY)
                .margin(8.),
        );
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::F)) {
            search.request_focus();
        }
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            self.query.clear();
            search.surrender_focus();
            self.scroll = true;
        }
        let filters = [
            (Filter::All, "All entries"),
            (Filter::Blocks, "Blocks"),
            (Filter::States, "Placed states"),
            (Filter::Items, "Items"),
            (Filter::Armor, "Wearable armor"),
            (Filter::Creative, "Creative palette"),
            (Filter::Meals, "Food and drinks"),
            (Filter::Extra, "Outside Creative"),
        ];
        let previous = self.filter;
        if self
            .pot
            .as_ref()
            .is_none_or(|(_, entry)| entry.key != self.query.trim())
        {
            self.set_pot(pot_preview(&self.items, self.query.trim()));
        }
        let key = self.query.trim();
        if search.changed() && key.starts_with('#') {
            self.filter = Filter::States;
        } else if search.changed() && (catalog::ominous_pose(key).is_some() || self.pot.is_some()) {
            self.filter = Filter::All;
        }
        egui::ComboBox::from_id_salt("scope")
            .width(ui.available_width())
            .selected_text(filters.iter().find(|f| f.0 == self.filter).unwrap().1)
            .show_ui(ui, |ui| {
                for (filter, name) in filters {
                    ui.selectable_value(&mut self.filter, filter, name);
                }
            });
        if previous == Filter::States && self.filter != Filter::States {
            self.controls.state = None;
            if self.query.trim().starts_with('#') {
                self.query.clear();
            }
        }
        let query = self.query.trim().to_lowercase();
        let states = self.filter == Filter::States;
        let (rows, current): (Vec<usize>, _) = if states {
            let current = self
                .controls
                .state
                .or_else(|| self.items[self.current].placed());
            (
                self.states
                    .iter()
                    .filter(|row| row.matches(&query, &self.items))
                    .map(|row| row.block as usize)
                    .collect(),
                current.unwrap_or(Block::Air) as usize,
            )
        } else if let Some((index, entry)) = &self.pot {
            (
                self.filter
                    .includes(entry)
                    .then_some(*index)
                    .into_iter()
                    .collect(),
                self.current,
            )
        } else {
            (
                self.items
                    .iter()
                    .enumerate()
                    .filter(|(_, entry)| self.filter.includes(entry) && entry.matches(&query))
                    .map(|(i, _)| i)
                    .collect(),
                self.current,
            )
        };
        if rows.is_empty() {
            ui.add_space(10.);
            ui.label("No matching entries");
            if ui.button("Clear filters").clicked() {
                self.query.clear();
                self.filter = Filter::All;
                self.controls.state = None;
            }
            return false;
        }
        self.scroll |= search.changed() || previous != self.filter;
        let mut index = rows.iter().position(|&i| i == current).unwrap_or(0);
        if !ui.ctx().wants_keyboard_input() {
            let (prev, next) = ui.input(|i| {
                (
                    i.key_pressed(Key::ArrowUp) || i.key_pressed(Key::ArrowLeft),
                    i.key_pressed(Key::ArrowDown) || i.key_pressed(Key::ArrowRight),
                )
            });
            if prev || next {
                let step = if prev { rows.len() - 1 } else { 1 };
                index = (index + step) % rows.len();
                self.scroll = true;
            }
        }
        ui.horizontal(|ui| {
            if ui.button("Prev").clicked() {
                index = (index + rows.len() - 1) % rows.len();
                self.scroll = true;
            }
            ui.label(
                RichText::new(format!("{} / {}", index + 1, rows.len()))
                    .monospace()
                    .color(SOFT),
            );
            if ui.button("Next").clicked() {
                index = (index + 1) % rows.len();
                self.scroll = true;
            }
        });
        let row_height = 40.;
        let mut list = egui::ScrollArea::vertical().auto_shrink([false; 2]);
        if std::mem::take(&mut self.scroll) {
            let offset = (row_height + ui.spacing().item_spacing.y) * index as f32;
            list = list.vertical_scroll_offset((offset - ui.available_height() * 0.44).max(0.));
        }
        list.show_rows(ui, row_height, rows.len(), |ui, range| {
            for row in range {
                let (item, name, key) = if states {
                    let state = &self.states[rows[row]];
                    (
                        state.item.map(|i| &self.items[i]),
                        state.list_name(&self.items),
                        &state.caption,
                    )
                } else {
                    let entry = self
                        .pot
                        .as_ref()
                        .map_or(&self.items[rows[row]], |(_, entry)| entry);
                    (Some(entry), entry.list_name(), &entry.key)
                };
                let (rect, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), row_height), Sense::click());
                if response.clicked() {
                    index = row;
                }
                let p = ui.painter_at(rect);
                if row == index || response.hovered() {
                    p.rect_filled(rect, 4., if row == index { SELECTED } else { INK });
                }
                if let Some(item) = item {
                    item_art::icon(
                        &p,
                        Rect::from_min_size(rect.min + vec2(5., 4.), vec2(32., 32.)),
                        item.stack,
                    );
                }
                let at = rect.min + vec2(NAME_OFFSET, 3.);
                p.text(
                    at,
                    Align2::LEFT_TOP,
                    name,
                    FontId::proportional(NAME_SIZE),
                    Color32::WHITE,
                );
                p.text(
                    at + vec2(0., 18.),
                    Align2::LEFT_TOP,
                    key,
                    FontId::monospace(12.),
                    if row == index { MINT } else { SOFT },
                );
                let full = if states {
                    name
                } else {
                    &self.items[rows[row]].name
                };
                response.on_hover_text(full);
            }
        });
        if states {
            let block = self.states[rows[index]].block;
            if self.controls.state != Some(block) || previous != self.filter || search.changed() {
                self.select_state(block);
            }
        } else {
            self.select(rows[index]);
            if search.changed()
                && let Some(pose) = catalog::ominous_pose(&query)
            {
                self.controls.state = Some(pose);
            }
        }
        true
    }

    fn pin(&mut self, block: Option<Block>) {
        self.controls.pin = block;
        self.selected = View::Hand;
        self.controls.pitch = 0.;
        self.controls.yaw = 0.;
        self.controls.zoom = 0.;
        // Keep the exact background state while switching to an item list.
        if self.filter == Filter::States {
            self.filter = Filter::All;
            self.query.clear();
            self.controls.state = None;
            self.scroll = true;
        }
    }

    fn inspect(&mut self, ui: &mut Ui) {
        if self.state_without_item() {
            if self.controls.state == Some(Block::EndGateway) {
                heading(ui, "END GATEWAY");
                ui.label("A generated portal with no item form.");
            } else {
                heading(ui, "EMPTY STAGE");
                ui.label(
                    "Air has no item stack. Use this view as the reference for an empty scene.",
                );
            }
            ui.checkbox(&mut self.controls.underside, "Inspect underside  ·  U");
            return;
        }
        let entry = self
            .pot
            .as_ref()
            .map_or(&self.items[self.current], |(_, entry)| entry);
        let stack = entry.stack;
        let data = entry.stack_data();
        heading(ui, "INVENTORY");
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(112., 112.), Sense::hover());
            ui.painter().rect_filled(rect, 5., INK);
            item_art::icon(ui.painter(), rect.shrink(4.), stack);
            ui.vertical(|ui| {
                for second in [false, true] {
                    let s = if second { entry.slot_sample() } else { stack };
                    if second && s == stack {
                        continue;
                    }
                    let (rect, response) = ui.allocate_exact_size(vec2(52., 52.), Sense::hover());
                    slot(ui.painter(), rect, s);
                    response.on_hover_text(match durability(s) {
                        Some(points) => points.to_string(),
                        None if second => "Full stack".into(),
                        None => "Single".into(),
                    });
                }
            });
        });
        if self.pot.is_some() {
            let mut faces = String::new();
            rustcraft_survival::labels::append_pot_materials(&mut faces, stack);
            ui.small(faces.trim());
        }
        heading(ui, "TEXTURE SOURCE");
        let mut lookup = None;
        if let Some(block) = self.controls.state.or_else(|| entry.placed())
            && let Some((sheet, slot)) = guide_source(block)
        {
            ui.horizontal(|ui| {
                let atlas = &self.finishes[sheet];
                let (response, uv) = tile_sample(ui, atlas, slot, 72., Sense::hover());
                response.on_hover_ui(|ui| {
                    ui.add(egui::Image::new((atlas.id(), vec2(240., 240.))).uv(uv));
                    ui.monospace("textures::indicators");
                });
                ui.vertical(|ui| {
                    ui.small("Creative guide");
                    ui.small("Invisible in play");
                    if let Some(level) = block.light_level() {
                        ui.monospace(format!("Level {level}"));
                    }
                });
            });
        } else if let (Some(item), Some(worn)) = (entry.tiles.sprite, entry.tiles.worn) {
            ui.horizontal(|ui| {
                for (tile, label) in [(item, "Item"), (worn, "Worn")] {
                    ui.vertical(|ui| {
                        if tile_image(ui, &self.sprites, tile, 88., "sprite") {
                            lookup = Some(format!("sprite:{tile}"));
                        }
                        ui.monospace(format!("{label} {tile}"));
                    });
                }
            });
        } else if let Some(tile) = entry.tiles.sprite {
            let [x, y] = item_art::sprite_origin(stack);
            ui.horizontal(|ui| {
                if tile_image(ui, &self.sprites, tile, 96., "sprite") {
                    lookup = Some(format!("sprite:{tile}"));
                }
                ui.vertical(|ui| {
                    ui.monospace(format!("Sprite {tile}"));
                    ui.small(format!("x {x}  y {y}"));
                    ui.small("16 × 16");
                });
            });
        }
        let sources = self
            .controls
            .state
            .map_or(&entry.tiles, |b| &self.states[b as usize].tiles);
        if let Some(b) = self
            .controls
            .state
            .or_else(|| entry.placed())
            .or_else(|| catalog::cargo(stack))
            && let Some(tiles) = sources.terrain
        {
            if entry.tiles.sprite.is_some() {
                ui.small(if entry.block.is_some() {
                    "Placed terrain"
                } else {
                    "Cart cargo"
                });
            }
            let faces = ["Side", "Top", "Base"];
            let labels = sources.roles.unwrap_or(faces);
            let material = finish_faces(b);
            if material.iter().any(Option::is_some) {
                ui.small("Finished faces");
                ui.horizontal(|ui| {
                    for (plane, label) in material.into_iter().zip(labels) {
                        let Some((sheet, slot)) = plane else { continue };
                        ui.vertical(|ui| {
                            let atlas = &self.finishes[sheet];
                            let (response, uv) = tile_sample(ui, atlas, slot, 56., Sense::hover());
                            response.on_hover_ui(|ui| {
                                ui.add(
                                    egui::Image::new((atlas.id(), egui::Vec2::splat(240.))).uv(uv),
                                );
                                if let Some(model) = sources.procedural {
                                    ui.monospace(model);
                                }
                            });
                            ui.small(label);
                        });
                    }
                });
                ui.small("Base terrain · click to find uses");
            } else if let Some(model) = sources.procedural {
                ui.small("Placed colors come from");
                ui.monospace(model);
                ui.small("Terrain assignments only");
            }
            let mut show_faces = |ui: &mut Ui, tiles: [u32; 3], labels: [&str; 3]| {
                ui.horizontal(|ui| {
                    for (tile, label) in tiles.into_iter().zip(labels) {
                        ui.vertical(|ui| {
                            if tile_image(ui, &self.atlas, tile, 56., "terrain") {
                                lookup = Some(format!("terrain:{tile}"));
                            }
                            ui.small(label);
                            ui.monospace(format!("{tile}"));
                        });
                    }
                });
            };
            show_faces(ui, tiles, labels);
            for (&name, &tiles) in &sources.parts {
                ui.small(name);
                show_faces(ui, tiles, faces);
            }
            if terrain::face_tile(b, 0) & terrain::VARIANT_TINT != 0 {
                ui.small("Color tint applied in game");
            }
            if let Some(tile) = sources.water {
                ui.horizontal(|ui| {
                    if tile_image(ui, &self.atlas, tile, 56., "terrain") {
                        self.filter = Filter::States;
                        lookup = Some(format!("terrain:{tile}"));
                    }
                    ui.monospace(format!("Water {tile}"));
                });
            }
            if let Some(faces) = sources.variant {
                ui.small("Variant art used in game");
                ui.horizontal(|ui| {
                    for tile in faces
                        .into_iter()
                        .take(if terrain::plant(b) { 1 } else { 3 })
                    {
                        ui.vertical(|ui| {
                            if tile_image(ui, &self.variants, tile, 56., "variant") {
                                lookup = Some(format!("variant:{tile}"));
                            }
                            ui.monospace(format!("{tile}"));
                        });
                    }
                });
            }
        }
        if let Some(query) = lookup {
            if self.filter != Filter::States {
                self.filter = Filter::All;
            }
            self.query = query;
            self.scroll = true;
            ui.ctx().request_repaint();
        }
        if let Some(b) = entry.block {
            heading(ui, "PLACED STATE");
            if self.filter == Filter::States {
                ui.label(format!("{:?}", self.controls.state.unwrap_or(b)));
                if ui.button("Browse material stack").clicked() {
                    self.filter = Filter::All;
                    self.query.clear();
                    self.controls.state = None;
                    self.scroll = true;
                }
            } else {
                let old = self.controls.state;
                egui::ComboBox::from_id_salt("block-state")
                    .selected_text(self.controls.state.map_or_else(
                        || format!("Auto · {b:?}"),
                        |s| format!("#{} {s:?}", s.state_id()),
                    ))
                    .width(ui.available_width())
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.controls.state, None, "Automatic");
                        ui.selectable_value(
                            &mut self.controls.state,
                            Some(Block::Air),
                            "#0 Air · empty stage",
                        );
                        for &state in Block::ALL
                            .iter()
                            .filter(|state| state.launch_id() == b.launch_id())
                        {
                            ui.selectable_value(
                                &mut self.controls.state,
                                Some(state),
                                format!("#{} {state:?}", state.state_id()),
                            );
                        }
                    });
                if old != self.controls.state {
                    self.controls.large = None;
                    self.selected = View::Model;
                    self.controls.grip = false;
                }
                ui.small("Overrides placement, keeps the stack");
            }
            let active = self.controls.state.unwrap_or(b);
            if !self.controls.neighbors.supports(active) {
                self.controls.neighbors = Neighbors::Solo;
            }
            if Neighbors::patterns().any(|pattern| pattern.supports(active)) {
                let old = self.controls.neighbors;
                egui::ComboBox::from_id_salt("neighbors")
                    .width(ui.available_width())
                    .selected_text(format!("Layout · {}", old.label()))
                    .show_ui(ui, |ui| {
                        for pattern in std::iter::once(Neighbors::Solo).chain(Neighbors::patterns())
                        {
                            if pattern.supports(active) {
                                ui.selectable_value(
                                    &mut self.controls.neighbors,
                                    pattern,
                                    pattern.label(),
                                );
                            }
                        }
                    });
                if old != self.controls.neighbors {
                    self.controls.grip = false;
                    self.selected = View::Model;
                }
            }
            if ui
                .checkbox(&mut self.controls.underside, "Inspect underside  ·  U")
                .on_hover_text("Lift the placed model above the floor and look up at its base.")
                .changed()
            {
                self.selected = View::Model;
                self.controls.grip = false;
                self.controls.pitch = 0.;
            }
        }
        if (entry.block.is_some() || VehicleKind::from_item(stack.id).is_some() || stack.id == 321)
            && ui
                .checkbox(&mut self.controls.grip, "Inspect grip model")
                .changed()
        {
            self.selected = View::Model;
            self.controls.underside = false;
        }
        let wearable = entry.wearable();
        let has_set = entry.has_set();
        let creative = entry.creative;
        let block = self
            .controls
            .state
            .or_else(|| entry.placed())
            .filter(|&b| !b.is_air());
        if !self.controls.grip
            && let Some(kind) = VehicleKind::from_item(stack.id)
        {
            heading(ui, "PASSENGERS");
            if kind.seat_count() == 0 {
                ui.label("Utility cart · no passenger seats");
            }
            let mut changed = false;
            for (i, choice) in self.controls.riders.iter_mut().enumerate() {
                if i >= kind.seat_count() && *choice == 0 {
                    continue;
                }
                ui.label(if !seats::allowed(kind, i, *choice) {
                    "Unavailable seat or rider · remove or change vehicle"
                } else if i == 1 {
                    "Seat 1 · passenger"
                } else if kind.boat() {
                    "Seat 0 · driver"
                } else {
                    "Seat 0 · rider"
                });
                egui::ComboBox::from_id_salt(("rider", i))
                    .selected_text(seats::choices().nth(*choice).unwrap_or("Empty"))
                    .show_ui(ui, |ui| {
                        for (n, name) in seats::choices().enumerate() {
                            if seats::allowed(kind, i, n) {
                                changed |= ui.selectable_value(choice, n, name).changed();
                            }
                        }
                    });
            }
            if kind.seat_count() == 2 && ui.button("Swap seats").clicked() {
                self.controls.riders.swap(0, 1);
                changed = true;
            }
            if kind.seat_count() > 0 {
                changed |= ui
                    .checkbox(&mut self.controls.rowing, "Moving ride")
                    .changed();
                if changed {
                    self.selected = View::Model;
                }
                if ui
                    .add_enabled(
                        seats::valid(kind, self.controls.riders),
                        egui::Button::new("Open ride in Scripts"),
                    )
                    .clicked()
                {
                    let mut text = seats::base(kind, self.controls.rowing);
                    for (i, choice) in self.controls.riders.into_iter().enumerate() {
                        text.push_str(&seats::actor(choice, i));
                    }
                    self.open_scripts(None, false);
                    self.editor.as_mut().unwrap().open_passengers(text);
                    return;
                }
            }
        }
        if !self.controls.grip
            && let Some(b) = preview_chest(block, Some(stack))
        {
            let mut focus = self.lid.show(ui, &mut self.controls, b);
            if block.is_some() && b.is_chest() && b.launch_id() != 240 {
                let mut large = self.controls.large.unwrap_or(b.chest_side() != 0);
                if ui.checkbox(&mut large, "Large chest").changed() {
                    self.controls.large = Some(large);
                    focus = true;
                }
            }
            if focus {
                self.selected = View::Model;
            }
        } else {
            self.lid.stop();
        }
        if let Some(pinned) = self.controls.pin {
            heading(ui, "FIRST PERSON");
            ui.label(format!("#{} {pinned:?}", pinned.state_id()));
            if ui.button("Unpin block").clicked() {
                self.pin(None);
            }
        }
        if block.is_some()
            && self.controls.pin != block
            && ui
                .button("Pin in first person")
                .on_hover_text("Keep this block in front of the player as you browse items.")
                .clicked()
        {
            self.pin(block);
        }
        if has_set
            && ui
                .checkbox(&mut self.controls.armor_set, "Wear matching set")
                .changed()
        {
            self.selected = View::Explorer;
        }
        egui::CollapsingHeader::new("Inventory player")
            .id_salt(("inventory-player", wearable))
            .default_open(wearable)
            .show(ui, |ui| {
                let peer = explorer(stack, self.controls);
                self.wardrobe.inventory(
                    ui,
                    vec2(ui.available_width(), 184.),
                    peer.armor,
                    peer.held,
                );
            });
        heading(ui, "STACK DATA");
        egui::Grid::new("values")
            .spacing(vec2(16., 6.))
            .show(ui, |ui| {
                for (key, value) in [
                    ("ID", stack.id.to_string()),
                    ("Metadata", stack.meta.to_string()),
                    (
                        "Stack limit",
                        data.limit
                            .map_or_else(|| "Preview only".into(), |n| n.to_string()),
                    ),
                    ("Durability", durability_value(stack)),
                    ("Fuel ticks", data.fuel.to_string()),
                    ("Creative", if creative { "Yes" } else { "No" }.into()),
                ] {
                    ui.colored_label(SOFT, key);
                    ui.monospace(value);
                    ui.end_row();
                }
            });
        if let Some(ticks) = data.effect_ticks {
            ui.label(match ticks {
                1 => "Instant effect".to_owned(),
                _ => format!("Base duration   {ticks} ticks"),
            });
        }
        heading(ui, "POSE");
        if consumable_stack(stack) {
            let mut active = self.controls.meal.is_some();
            let action = match stack.id {
                335 => "Drink milk",
                373 | 620 => "Drink",
                _ => "Eat",
            };
            if ui.checkbox(&mut active, action).changed() {
                self.controls.meal = active.then_some(0.5);
                self.controls.swing = 0.;
                if active && !matches!(self.selected, View::Hand | View::Explorer) {
                    self.selected = View::Hand;
                }
            }
            if let Some(progress) = &mut self.controls.meal {
                if ui
                    .add(
                        egui::Slider::new(progress, 0.0..=1.0)
                            .text("Progress")
                            .show_value(false),
                    )
                    .dragged()
                {
                    self.playing = false;
                }
                let duration = meal_ticks(stack.id);
                ui.label(format!(
                    "Tick {} / {duration}",
                    (*progress * duration as f32).round() as u64
                ));
                return;
            }
        }
        ui.add(
            egui::Slider::new(&mut self.controls.swing, 0.0..=1.0)
                .text("Swing")
                .show_value(false),
        );
        if stack.id == 261 || matches!(stack.id, 267 | 268 | 272 | 276 | 283) {
            let mut active = self.controls.pose.is_some();
            let bow = stack.id == 261;
            if ui
                .checkbox(&mut active, if bow { "Draw" } else { "Guard" })
                .changed()
            {
                self.controls.pose = active.then_some(if bow { 21 } else { 0 });
            }
        }
    }

    fn show_view(&mut self, ui: &mut Ui) {
        let entry = self
            .pot
            .as_ref()
            .map_or(&self.items[self.current], |(_, entry)| entry);
        let state = self.controls.state.or_else(|| entry.placed());
        let item_index = (!self.state_without_item()).then_some(self.current);
        ui.horizontal_wrapped(|ui| {
            let name = if self.filter == Filter::States
                && let Some(b) = state
            {
                self.states[b as usize].list_name(&self.items)
            } else {
                &entry.name
            };
            ui.heading(RichText::new(name).size(22.).strong());
            let key = |ui: &mut Ui, text: &str, help| {
                if ui
                    .link(RichText::new(text).monospace().color(MINT))
                    .on_hover_text(help)
                    .clicked()
                {
                    ui.ctx().copy_text(text.to_owned());
                }
            };
            if item_index.is_some() {
                key(ui, &entry.key, "Copy ID:meta");
            }
            if let Some(b) = state {
                key(ui, &format!("#{}", b.state_id()), "Copy serialized state");
                if self.filter == Filter::States
                    && let Some((_, pose)) = self.states[b as usize].caption.split_once(' ')
                {
                    ui.label(pose.trim());
                }
            }
        });
        ui.horizontal(|ui| {
            ui.toggle_value(&mut self.playing, "Animate");
            ui.toggle_value(&mut self.controls.night, "Night");
            if ui
                .button("Reset")
                .on_hover_text("Reset camera, time and pose  ·  R")
                .clicked()
            {
                self.reset();
            }
            if self.selected == View::Hand {
                let mut index = self.hand_frame;
                egui::ComboBox::from_id_salt("hand-aspect")
                    .selected_text(HAND_FRAMES[index].0)
                    .width(88.)
                    .show_ui(ui, |ui| {
                        for (i, (label, _)) in HAND_FRAMES.iter().enumerate() {
                            ui.selectable_value(&mut index, i, *label);
                        }
                    });
                self.inspect_hand(index);
            } else {
                ui.add(
                    egui::Slider::new(&mut self.controls.zoom, -0.65..=0.85)
                        .text("Zoom")
                        .show_value(false),
                );
            }
        });
        let width = ui.available_width();
        let thumb = (width - 3. * ui.spacing().item_spacing.x) / 4.;
        let thumb_h = (thumb * 0.69).min(146.);
        let size = vec2(width, (ui.available_height() - thumb_h - 63.).max(120.));
        let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        if response.dragged() {
            let delta = response.drag_delta();
            self.controls.yaw -= delta.x * 0.012;
            self.controls.pitch = (self.controls.pitch + delta.y * 0.01).clamp(-0.45, 1.2);
        }
        if response.hovered() && (self.selected != View::Hand || self.controls.pin.is_some()) {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            self.controls.zoom = (self.controls.zoom + scroll * 0.005).clamp(-0.65, 0.85);
        }
        if response.double_clicked() {
            self.reset();
        }
        if self.rendered != Some((item_index, self.controls)) {
            for (view, target) in VIEWS.into_iter().zip(&self.targets) {
                self.stage.render(
                    &target.0,
                    item_index
                        .map(|i| self.pot.as_ref().map_or(&self.items[i], |(_, entry)| entry)),
                    view,
                    self.controls,
                );
            }
            self.rendered = Some((item_index, self.controls));
        }
        let preview = |ui: &Ui, view: View, rect: Rect| {
            let (target, id) = &self.targets[view as usize];
            let w = rect.width().min(rect.height() * target.aspect);
            let image = Rect::from_center_size(rect.center(), vec2(w, w / target.aspect));
            ui.painter()
                .rect_filled(rect, 4., Color32::from_rgb(13, 17, 23));
            ui.painter().image(
                *id,
                image,
                Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
                Color32::WHITE,
            );
        };
        preview(ui, self.selected, rect);
        ui.label(
            RichText::new(
                if self.selected == View::Hand && self.controls.pin.is_some() {
                    "Drag to look   ·   Scroll to step closer or back   ·   R resets"
                } else {
                    "Drag to orbit   ·   1–4 views   ·   Arrows browse   ·   Space animates"
                },
            )
            .size(12.)
            .color(SOFT),
        );
        ui.add_space(4.);
        ui.horizontal(|ui| {
            for view in VIEWS {
                let (rect, response) =
                    ui.allocate_exact_size(vec2(thumb, thumb_h + 25.), Sense::click());
                if response.clicked() {
                    self.selected = view;
                }
                let selected = self.selected == view;
                let p = ui.painter();
                p.rect_filled(rect, 4., if selected { SELECTED } else { PANEL });
                preview(
                    ui,
                    view,
                    Rect::from_min_size(rect.min, vec2(thumb, thumb_h)).shrink(3.),
                );
                p.text(
                    rect.center_bottom() - vec2(0., 7.),
                    Align2::CENTER_BOTTOM,
                    if view == View::Model && item_index.is_none() {
                        if state == Some(Block::EndGateway) {
                            "Placed"
                        } else {
                            "Empty stage"
                        }
                    } else if view == View::Model && self.controls.grip {
                        "Grip model"
                    } else {
                        view.label(&self.items[self.current])
                    },
                    FontId::proportional(if thumb < 100. { 12. } else { 14. }),
                    if selected { MINT } else { Color32::WHITE },
                );
                if selected || response.hovered() {
                    p.rect_stroke(
                        rect,
                        4.,
                        Stroke::new(1_f32, if selected { MINT } else { SOFT }),
                        StrokeKind::Inside,
                    );
                }
            }
        });
    }

    fn reset(&mut self) {
        self.lid.stop();
        self.playing = false;
        self.controls = Controls {
            state: self
                .controls
                .state
                .filter(|_| self.filter == Filter::States),
            ..Controls::default()
        };
        self.elapsed = 0.;
    }

    fn navigate(&mut self, tab: Tab, ctx: &egui::Context) {
        if self.tab == tab {
            return;
        }
        self.lid.stop();
        if let Some(sites) = &mut self.sites {
            sites.pause();
        }
        match tab {
            Tab::Items => {
                if let Some(bench) = &mut self.bench {
                    bench.pause();
                }
                self.tab = Tab::Items;
            }
            Tab::Actors => self.open_actors(),
            Tab::Structures => self.open_structures(),
            Tab::Scripts => self.open_scripts(None, false),
        }
        ctx.request_repaint();
    }

    pub(super) fn open_structures(&mut self) {
        self.playing = false;
        if let Some(bench) = &mut self.bench {
            bench.pause();
        }
        self.tab = Tab::Structures;
        self.sites
            .get_or_insert_with(|| structures::Workbench::new(&self.stage.state));
    }

    pub(super) fn open_actors(&mut self) {
        self.playing = false;
        self.tab = Tab::Actors;
        self.bench
            .get_or_insert_with(|| actors::Workbench::new(&self.stage.state));
    }

    pub(super) fn bind_textures(&mut self, library: cinema::Library) {
        if !library.files.is_empty() {
            self.editor.get_or_insert_with(cinema::Editor::new).library = library;
        }
    }

    pub(super) fn open_scripts(&mut self, path: Option<&Path>, prepare: bool) {
        self.playing = false;
        if let Some(bench) = &mut self.bench {
            bench.pause();
        }
        self.tab = Tab::Scripts;
        let editor = self.editor.get_or_insert_with(cinema::Editor::new);
        if let Some(path) = path {
            editor.open(path);
            if prepare {
                editor.prepare_on_open();
            }
        }
    }

    pub(super) fn show(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.key_pressed(Key::F5)) {
            self.reload(ctx);
        }
        self.poll_art(ctx);
        if self.tab == Tab::Scripts {
            let editor = self.editor.as_mut().unwrap();
            let tab = editor.show(
                ctx,
                &self.stage.state,
                &self.art,
                self.pack.as_deref(),
                self.pack_message.as_ref(),
            );
            if tab != Tab::Scripts {
                self.navigate(tab, ctx);
            } else if let Some(action) = editor.terrain.take() {
                self.terrain(ctx, action);
            }
            return;
        }
        let frame = egui::Frame::new().fill(PANEL).inner_margin(PANEL_MARGIN);
        let result = egui::SidePanel::left("catalog")
            .resizable(false)
            .exact_width(CATALOG_WIDTH)
            .frame(frame)
            .show(ctx, |ui| self.browser(ui))
            .inner;
        if self.tab == Tab::Scripts {
            return;
        }
        if !result {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.centered_and_justified(|ui| ui.heading("Try another name or ID"));
            });
            return;
        }
        if self.tab == Tab::Structures {
            self.sites.as_mut().unwrap().show(
                ctx,
                &mut self.stage,
                frame,
                self.pack_message.as_ref(),
            );
            return;
        }
        if self.tab == Tab::Actors {
            if let Some((title, text)) = self.bench.as_mut().unwrap().show(
                ctx,
                &mut self.stage,
                frame,
                self.pack_message.as_ref(),
            ) {
                self.open_scripts(None, false);
                self.editor.as_mut().unwrap().open_example(title, text);
                ctx.request_repaint();
            }
            return;
        }
        if !ctx.wants_keyboard_input() {
            ctx.input(|i| {
                for (view, key) in
                    VIEWS
                        .into_iter()
                        .zip([Key::Num1, Key::Num2, Key::Num3, Key::Num4])
                {
                    if i.key_pressed(key) {
                        self.selected = view;
                    }
                }
                if i.key_pressed(Key::Space) {
                    self.playing = !self.playing;
                }
                if i.key_pressed(Key::R) {
                    self.reset();
                }
                if i.key_pressed(Key::U)
                    && (self.filter == Filter::States || self.items[self.current].block.is_some())
                {
                    self.controls.underside = !self.controls.underside;
                    self.controls.grip = false;
                    self.controls.pitch = 0.;
                    self.selected = View::Model;
                }
            });
        }
        if self.playing {
            let dt = ctx.input(|i| i.stable_dt.min(0.1));
            self.elapsed += dt * 20.;
            self.controls.tick += self.elapsed.floor() as u64;
            self.elapsed = self.elapsed.fract();
            match self.selected {
                View::Hand | View::Explorer if let Some(t) = &mut self.controls.meal => {
                    let duration = meal_ticks(self.items[self.current].stack.id);
                    *t = (*t + dt * 20. / duration as f32).fract();
                }
                View::Model | View::Explorer => self.controls.yaw += dt * 0.8,
                View::Hand => self.controls.swing = (self.controls.swing + dt * 1.4).fract(),
                View::Drop => {}
            }
            ctx.request_repaint();
        }
        egui::SidePanel::right("inspector")
            .resizable(false)
            .exact_width(228.)
            .frame(frame)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    self.inspect(ui);
                    if let Some(path) = &self.pack {
                        heading(ui, "TERRAIN PACK");
                        ui.label(path.file_name().unwrap_or_default().to_string_lossy());
                        if ui.button("Reload  ·  F5").clicked() {
                            self.reload(ctx);
                        }
                    }
                    if let Some(message) = &self.pack_message {
                        match message {
                            Ok(message) => ui.colored_label(MINT, message),
                            Err(err) => ui.colored_label(Color32::LIGHT_RED, err),
                        };
                    }
                })
            });
        egui::CentralPanel::default()
            .frame(frame.fill(INK).inner_margin(16))
            .show(ctx, |ui| self.show_view(ui));
    }
}

impl eframe::App for Studio {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.show(ctx);
        if let Some(editor) = &mut self.editor {
            editor.confirm_close(ctx);
        }
    }
}

fn durability_value(stack: Stack) -> String {
    durability(stack).map_or_else(
        || "No wear".into(),
        |points| format!("{} points", points.total),
    )
}

fn display_size(index: usize) -> [u32; 2] {
    if index == 0 {
        return [1024, 576];
    }
    let [w, h] = HAND_FRAMES[index].1;
    [w, h].map(|n| n * (1024 / w.max(h)))
}

fn source(ctx: &egui::Context, name: &str, image: &image::RgbaImage) -> egui::TextureHandle {
    ctx.load_texture(
        name,
        egui::ColorImage::from_rgba_unmultiplied(
            [image.width() as usize, image.height() as usize],
            image.as_raw(),
        ),
        egui::TextureOptions::NEAREST,
    )
}

pub(super) fn heading(ui: &mut Ui, text: &str) {
    ui.add_space(6.);
    ui.label(
        RichText::new(text)
            .color(MINT)
            .monospace()
            .size(12.)
            .strong(),
    );
}

// Invisible blocks have no base terrain tile. Show the current level's guide.
fn guide_source(block: Block) -> Option<(usize, u32)> {
    textures::finishes::index(textures::indicators::selector(block)?)
}

// Keep the terrain search keyed to the raw pack. A rendered face may
// occupy a different sheet or a different slot for each placed state.
fn finish_faces(block: Block) -> [Option<(usize, u32)>; 3] {
    let block = block.infested_host().unwrap_or(block);
    [0, 1, 2].map(|face| {
        let tile = terrain::tile_index(terrain::face_tile(block, face));
        textures::finishes::index(tile)
    })
}

fn finish_sources(ctx: &egui::Context, pack: &image::RgbaImage) -> Vec<egui::TextureHandle> {
    textures::finishes::sheets(pack)
        .into_iter()
        .map(|(top, pixels)| source(ctx, &format!("Finished faces {top}"), &pixels))
        .collect()
}

fn tile_sample(
    ui: &mut Ui,
    atlas: &egui::TextureHandle,
    tile: u32,
    width: f32,
    sense: Sense,
) -> (egui::Response, Rect) {
    let [w, h] = atlas.size().map(|n| n as f32);
    let uv = Rect::from_min_size(
        pos2((tile % 16 * 16) as f32 / w, (tile / 16 * 16) as f32 / h),
        vec2(16. / w, 16. / h),
    );
    let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(width), sense);
    ui.painter().rect_filled(rect, 2., INK);
    ui.painter().image(atlas.id(), rect, uv, Color32::WHITE);
    (response, uv)
}

fn tile_image(ui: &mut Ui, atlas: &egui::TextureHandle, tile: u32, width: f32, kind: &str) -> bool {
    let (response, uv) = tile_sample(ui, atlas, tile, width, Sense::click());
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_ui(|ui| {
            ui.add(egui::Image::new((atlas.id(), egui::Vec2::splat(240.))).uv(uv));
            ui.monospace(format!("Click to find {kind}:{tile}"));
        })
        .clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pot_preview_accepts_only_crafted_patterns_without_expanding_the_catalog() {
        let items = catalog::items();
        let mut pots = items.iter().enumerate().filter(|(_, e)| e.stack.id == 4328);
        let (index, plain) = pots.next().unwrap();
        assert!(pots.next().is_none());
        let mut patterns = 0;
        for meta in 0_u64..=8192 {
            let key = format!("4328:{meta}");
            let result = pot_preview(&items, &key);
            let valid =
                (4097..8192).contains(&meta) && (0..4).all(|side| (meta >> (3 * side)) & 7 < 6);
            assert_eq!(result.is_some(), valid, "{key}");
            if let Some((row, entry)) = result {
                patterns += 1;
                assert_eq!(row, index);
                assert_eq!(entry.key, key);
                assert_eq!(entry.stack.meta, meta);
                assert_eq!(entry.slot_sample().meta, meta);
                assert_eq!(entry.placed(), plain.placed());
                assert!(!entry.creative);
            }
        }
        assert_eq!(patterns, 1295);
        for key in [
            "4327:4097",
            "4328:",
            "4328:+4097",
            "4328:04097",
            "4328:18446744073709551616",
        ] {
            assert!(pot_preview(&items, key).is_none(), "{key}");
        }
        assert_eq!(plain.key, "4328:0");
        assert_eq!(plain.stack, Stack::one(4328));
    }

    #[test]
    #[ignore = "needs a WGPU adapter"]
    fn pot_preview_draws_sherds_and_clears_them_on_the_same_catalog_row() -> anyhow::Result<()> {
        let ctx = egui::Context::default();
        let state = export::headless(&WgpuConfiguration::default())?;
        let mut studio = Studio::new(&ctx, state.clone(), &Art::default(), None);
        let output = export::Readback::new(&state, [384, 288]);
        let icon = export::Readback::new(&state, [128, 128]);
        let sheet = export::Readback::new(&state, [1280, 800]);
        // Compare only the model area. A change to a text label or inventory
        // icon alone must not mask a stale cached 3D view.
        let model = |studio: &mut Studio| -> anyhow::Result<_> {
            let image = sheet.paint(&ctx, &state, |ctx| studio.show(ctx))?;
            Ok(image::imageops::crop_imm(&image, 500, 220, 340, 240).to_image())
        };
        assert!(studio.focus_key("4328:4096").is_err());
        for look in Look::ALL {
            studio.terrain(&ctx, pack::Action::Look(look));
            settle(&mut studio, &ctx);
            studio.preview(Preview::parse(std::ffi::OsStr::new("4328:6865"), &[]).unwrap())?;
            let mixed = model(&mut studio)?;
            let (index, design) = studio.pot.clone().unwrap();
            assert_eq!(index, studio.current);
            assert_eq!(design.stack.pot_faces(0), Some([680, 693, 695, 681]));
            let plain = &studio.items[index];
            for view in [View::Model, View::Drop, View::Hand] {
                let mut draw = |entry| {
                    output.scene(&state, |target| {
                        studio
                            .stage
                            .render(target, Some(entry), view, Controls::default());
                    })
                };
                let clay = draw(plain)?;
                assert!(clay != draw(&design)?, "{look:?} {view:?}");
                assert!(clay == draw(plain)?, "{look:?} {view:?} stale sherds");
            }
            let paint = |stack| {
                icon.paint(&ctx, &state, |ctx| {
                    let painter = ctx.layer_painter(egui::LayerId::background());
                    item_art::icon(&painter, ctx.screen_rect().shrink(8.), stack);
                })
            };
            assert!(
                paint(plain.stack)? != paint(design.stack)?,
                "{look:?} inventory"
            );
            studio.query = "4328:6144".into();
            let shelter = model(&mut studio)?;
            assert!(mixed != shelter, "{look:?} stale mixed design");
            assert_eq!(studio.pot.as_ref().unwrap().1.stack.meta, 6144);
            studio.query.clear();
            assert!(shelter != model(&mut studio)?, "{look:?} stale Shelter");
            assert_eq!(studio.current, index);
            assert!(studio.pot.is_none());
        }
        Ok(())
    }

    #[test]
    fn indicator_swatch_keeps_the_level_when_waterlogged() {
        let mut guides = std::collections::BTreeSet::new();
        for level in 0..=15 {
            let dry = guide_source(Block::light(level, false)).unwrap();
            assert_eq!(Some(dry), guide_source(Block::light(level, true)));
            assert!(guides.insert(dry));
        }
        assert!(guides.insert(guide_source(Block::Barrier).unwrap()));
        assert!(guides.insert(guide_source(Block::StructureVoid).unwrap()));
        assert_eq!(guide_source(Block::Air), None);
        assert_eq!(guide_source(Block::EndGateway), None);
    }

    #[test]
    fn finished_faces_use_the_selected_pose_and_active_pack() {
        use image::GenericImageView;
        let effigy = Block::ALL
            .iter()
            .copied()
            .find(|b| b.copper_statue().is_some())
            .unwrap();
        let shelf = |mask| {
            Block::ALL
                .iter()
                .copied()
                .find(|b| b.shelf_mask() == Some(mask))
                .unwrap()
        };
        let empty = finish_faces(shelf(0));
        let full = finish_faces(shelf(63));
        assert_ne!(empty[0], full[0]);
        assert_eq!(empty[1..], full[1..]);
        assert_eq!(finish_faces(Block::Air), [None; 3]);
        let mut looks = Vec::new();
        for look in [Look::Classic, Look::Storybook] {
            let pack = look.terrain();
            let sheets = textures::finishes::sheets(&pack);
            let statue = textures::effigy::sheet(&pack);
            let pixels = |image: &image::RgbaImage, index: u32| {
                image
                    .view(index % 16 * 16, index / 16 * 16, 16, 16)
                    .to_image()
            };
            for (face, sample) in finish_faces(effigy).into_iter().enumerate() {
                let (sheet, slot) = sample.unwrap();
                let index =
                    textures::effigy::selector(effigy.copper_statue().unwrap(), face as u32)
                        - textures::effigy::FIRST;
                assert_eq!(pixels(&sheets[sheet].1, slot), pixels(&statue, index));
            }
            for &b in Block::ALL {
                for (sheet, slot) in finish_faces(b).into_iter().flatten() {
                    assert_eq!(sheets[sheet].1.width(), 256);
                    assert!((slot / 16 + 1) * 16 <= sheets[sheet].1.height(), "{b:?}");
                }
            }
            looks.push(statue);
        }
        assert_ne!(looks[0], looks[1]);
    }

    #[test]
    fn durability_shows_total_points_and_preserves_sample_damage() {
        for entry in catalog::items() {
            let stack = entry.stack;
            let def = rustcraft_survival::item(stack.id).unwrap();
            let sample = entry.slot_sample();
            assert_eq!(
                sample.count,
                stack.stack_limit().unwrap_or(1),
                "{}",
                entry.key
            );
            if def.wear == 0 {
                assert_eq!(durability_value(stack), "No wear", "{}", entry.key);
                assert_eq!(sample.meta, stack.meta);
                continue;
            }
            let total = def.wear;
            assert_eq!(
                durability_value(stack),
                format!("{total} points"),
                "{}",
                entry.key
            );
            let mut worn = Some(stack);
            rustcraft_survival::wear_tool(&mut worn, def.wear / 2);
            assert_eq!(Some(sample), worn, "{}", entry.key);
            assert_eq!(durability_value(sample), durability_value(stack));
            let points = durability(sample).unwrap();
            assert_eq!(points.remaining, total - sample.damage());
            assert!((1..total).contains(&points.remaining));
        }
    }

    #[test]
    fn catalog_names_fit_beside_their_icons() {
        let items = catalog::items();
        let states = catalog::states(&items);
        // Leave room for the scroll bar even when the list fills the panel.
        let available = CATALOG_WIDTH - 2. * f32::from(PANEL_MARGIN) - NAME_OFFSET - 16.;
        // Glyph advances round differently at fractional display scales.
        for scale in [1., 1.2, 1.25, 1.5, 1.75, 2.] {
            let ctx = egui::Context::default();
            ctx.set_pixels_per_point(scale);
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                let painter = ctx.debug_painter();
                let names = items
                    .iter()
                    .map(|i| i.list_name())
                    .chain(states.iter().map(|s| s.list_name(&items)));
                for state in &states {
                    let caption = painter.layout_no_wrap(
                        state.caption.clone(),
                        FontId::monospace(12.),
                        Color32::WHITE,
                    );
                    assert!(caption.size().x <= available, "{}", state.caption);
                }
                for name in names {
                    let label = painter.layout_no_wrap(
                        name.to_owned(),
                        FontId::proportional(NAME_SIZE),
                        Color32::WHITE,
                    );
                    let width = label.size().x;
                    assert!(
                        width <= available,
                        "{name} needs {width} of {available} points at {scale}x"
                    );
                }
            });
        }
    }

    #[test]
    #[ignore = "needs a WGPU adapter"]
    fn superseded_look_and_invalid_terrain_cannot_publish_outdated_icons() -> anyhow::Result<()> {
        let ctx = egui::Context::default();
        let state = export::headless(&WgpuConfiguration::default())?;
        let mut studio = Studio::new(&ctx, state.clone(), &Art::default(), None);
        let tile = export::Readback::new(&state, [48, 48]);
        let icon = || {
            let id = item_art::block_icon(&ctx, Block::Stone).unwrap().texture;
            let pixels = tile
                .paint(&ctx, &state, |ctx| {
                    let p = ctx.layer_painter(egui::LayerId::background());
                    item_art::icon(&p, ctx.screen_rect(), Stack::one(1));
                })
                .unwrap();
            (id, pixels)
        };
        let initial = icon();
        let atlas = studio.atlas.id();
        let story = || pack::Action::Look(Look::Storybook);
        let classic = || pack::Action::Look(Look::Classic);
        let root = tempfile::tempdir()?;
        let broken = || pack::Action::Open(root.path().join("unfinished.png"));

        // No frame boundary between clicks. Reselecting Classic should
        // discard the pending color grading and the replacement pages.
        for _ in 0..12 {
            studio.terrain(&ctx, story());
        }
        studio.terrain(&ctx, classic());
        settle(&mut studio, &ctx);
        assert_eq!(studio.atlas.id(), atlas);
        assert!(icon() == initial);

        // Both orderings matter. A late failure keeps the previous icon
        // handles and an earlier one cannot poison the subsequent success.
        studio.terrain(&ctx, story());
        studio.terrain(&ctx, broken());
        settle(&mut studio, &ctx);
        assert!(matches!(&studio.pack_message, Some(Err(_))));
        assert!(icon() == initial);
        assert_eq!(studio.atlas.id(), atlas);
        studio.terrain(&ctx, broken());
        studio.terrain(&ctx, story());
        settle(&mut studio, &ctx);
        assert!(matches!(&studio.pack_message, Some(Ok(_))));
        assert_eq!(studio.art.look, Look::Storybook);
        let other = icon();
        assert!(other.0 != initial.0 && other.1 != initial.1);
        assert_ne!(studio.atlas.id(), atlas);
        studio.terrain(&ctx, classic());
        settle(&mut studio, &ctx);
        assert_eq!(studio.art.look, Look::Classic);
        assert!(icon().1 == initial.1);
        Ok(())
    }

    #[test]
    #[ignore = "needs a WGPU adapter"]
    fn bluebell_folder_reloads_two_edits_on_a_walking_cow_and_calf() -> anyhow::Result<()> {
        let ctx = egui::Context::default();
        let state = export::headless(&WgpuConfiguration::default())?;
        let mut studio = Studio::new(&ctx, state, &Art::default(), None);
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("Cow.coat.png");
        let coat = include_bytes!("../../../assets/mobs/examples/bluebell/Cow.coat.png");
        let mut ink = image::load_from_memory(coat)?.into_rgba8();
        std::fs::write(&path, coat)?;
        std::fs::write(
            dir.path().join("Cow.mask.png"),
            include_bytes!("../../../assets/mobs/examples/bluebell/Cow.mask.png"),
        )?;
        let mut args = vec!["side".into(), "walk".into(), "frame".into(), "7".into()];
        let cow = actors::Display::parse("mob:Cow", &args)?;
        args.push("young".into());
        let calf = actors::Display::parse("mob:Cow", &args)?;
        studio.terrain(&ctx, pack::Action::Skins(Some(dir.path().into())));
        settle(&mut studio, &ctx);
        assert!(matches!(studio.pack_message, Some(Ok(_))));
        let mut before = [
            cow.image(&mut studio.stage)?,
            calf.image(&mut studio.stage)?,
        ];
        // Match the two consecutive color replacements in the artist guide.
        for (from, to, expected) in [
            ([0x67, 0x8d, 0xe7], [0xf5, 0x84, 0x2f], 32),
            ([0x38, 0x4a, 0xa9], [0xff, 0xf3, 0xbf], 48),
        ] {
            let mut count = 0;
            for pixel in ink.pixels_mut() {
                if pixel[3] == 255 && pixel.0[..3] == from {
                    pixel.0[..3].copy_from_slice(&to);
                    count += 1;
                }
            }
            assert_eq!(count, expected);
            ink.save(&path)?;
            studio.reload(&ctx);
            settle(&mut studio, &ctx);
            assert!(matches!(studio.pack_message, Some(Ok(_))));
            for (pose, prev) in [cow, calf].into_iter().zip(&mut before) {
                let image = pose.image(&mut studio.stage)?;
                let petals = prev
                    .pixels()
                    .zip(image.pixels())
                    .filter(|(a, b)| a[2] > a[0] && b[0] > b[2] && b[0] > a[0])
                    .count();
                assert!(petals > 10, "only {petals} visible petals on {pose:?}");
                *prev = image;
            }
        }
        Ok(())
    }

    #[test]
    #[ignore = "needs a WGPU adapter"]
    fn repeated_mob_repaints_publish_whole_frames_and_keep_export_pixels() -> anyhow::Result<()> {
        use std::sync::Arc;
        let ctx = egui::Context::default();
        let state = export::headless(&WgpuConfiguration::default())?;
        let mut studio = Studio::new(&ctx, state.clone(), &Art::default(), None);
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("Cow.png");
        let cow = textures::mob::catalog(false).skin("Cow").unwrap();
        let paint = |color| {
            image::RgbaImage::from_pixel(cow.size.0, cow.size.1, image::Rgba(color)).save(&path)
        };
        let moving =
            actors::Display::parse("mob:Cow", &["walk".into(), "frame".into(), "5".into()])?;
        let pose =
            actors::Display::parse("mob:Cow", &["walk".into(), "frame".into(), "11".into()])?;
        let classic = moving.image(&mut studio.stage)?;
        let original_icons = studio.atlas.id();
        paint([252, 3, 4, 255])?;
        studio.terrain(&ctx, pack::Action::Skins(Some(dir.path().into())));
        assert!(moving.image(&mut studio.stage)? == classic);
        settle(&mut studio, &ctx);
        let red = moving.image(&mut studio.stage)?;
        assert!(red != classic);
        let mut exporter = Stage::new(&egui::Context::default(), state, &studio.art);
        assert!(moving.image(&mut exporter)? == red);
        let next = pose.image(&mut exporter)?;
        assert!(red != next);
        let first = studio.art.mobs.clone();
        paint([7, 5, 254, 255])?;
        studio.reload(&ctx);
        // An immediate render still uses the complete first generation.
        assert!(moving.image(&mut studio.stage)? == red);
        settle(&mut studio, &ctx);
        let second = studio.art.mobs.clone();
        assert!(!Arc::ptr_eq(&first, &second));
        let blue = moving.image(&mut studio.stage)?;
        assert!(blue != classic && blue != red);
        assert_eq!(studio.atlas.id(), original_icons);
        let differs = red
            .pixels()
            .zip(blue.pixels())
            .filter(|(a, b)| a[0] > a[2] && b[2] > b[0])
            .count();
        assert!(differs > 500, "only {differs} coat pixels were refreshed");
        assert!(moving.image(&mut exporter)? == red && pose.image(&mut exporter)? == next);
        std::fs::write(&path, b"half written")?;
        studio.reload(&ctx);
        settle(&mut studio, &ctx);
        assert!(matches!(&studio.pack_message,Some(Err(e)) if e.contains("Cow.png")));
        assert!(Arc::ptr_eq(&studio.art.mobs, &second));
        assert!(moving.image(&mut studio.stage)? == blue);
        // A cutout across the face and flanks must expose the exact
        // background, including depth. Reverting it restores opaque drawing.
        assert!(!studio.art.mob_cutouts);
        image::RgbaImage::from_fn(cow.size.0, cow.size.1, |x, y| {
            if (x + y) % 2 == 0 {
                image::Rgba([7, 5, 254, 255])
            } else {
                image::Rgba([0; 4])
            }
        })
        .save(&path)?;
        studio.reload(&ctx);
        settle(&mut studio, &ctx);
        assert!(studio.art.mob_cutouts);
        let perforated = moving.image(&mut studio.stage)?;
        let background = blue[(0, 0)];
        let clear = blue
            .pixels()
            .zip(perforated.pixels())
            .filter(|(a, b)| **a != background && **b == background)
            .count();
        assert!(clear > 500, "only {clear} pixels exposed");
        paint([7, 5, 254, 255])?;
        studio.reload(&ctx);
        settle(&mut studio, &ctx);
        assert!(!studio.art.mob_cutouts);
        assert!(moving.image(&mut studio.stage)? == blue);
        studio.terrain(&ctx, pack::Action::Look(Look::Storybook));
        settle(&mut studio, &ctx);
        let story = moving.image(&mut studio.stage)?;
        assert!(story != blue && story != classic);
        assert_ne!(studio.atlas.id(), original_icons);
        studio.terrain(&ctx, pack::Action::Look(Look::Classic));
        settle(&mut studio, &ctx);
        assert!(moving.image(&mut studio.stage)? == blue);
        studio.terrain(&ctx, pack::Action::Skins(None));
        settle(&mut studio, &ctx);
        assert!(moving.image(&mut studio.stage)? == classic);
        assert!(moving.image(&mut exporter)? == red);
        let retired = [Arc::downgrade(&first), Arc::downgrade(&second)];
        drop((first, second, exporter));
        assert!(retired.iter().all(|page| page.upgrade().is_none()));
        Ok(())
    }

    fn settle(studio: &mut Studio, ctx: &egui::Context) {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while studio.repaint.pending() {
            studio.poll_art(ctx);
            assert!(std::time::Instant::now() < end);
            std::thread::yield_now();
        }
    }

    #[test]
    #[ignore = "needs a WGPU adapter"]
    fn studio_controls_and_pack_reload() {
        let ctx = egui::Context::default();
        let state = export::headless(&WgpuConfiguration::default()).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("atlas.png");
        let art = Art::default();
        let mut studio = Studio::new(&ctx, state, &art, Some(path.clone()));
        let pixels = art.terrain;
        let frame = |ui: &mut Studio, events| {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(900., 630.))),
                    events,
                    ..Default::default()
                },
                |ctx| ui.show(ctx),
            );
        };
        let press = |ui: &mut Studio, key, modifiers| {
            for pressed in [true, false] {
                frame(
                    ui,
                    vec![egui::Event::Key {
                        key,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers,
                    }],
                );
            }
        };
        frame(&mut studio, vec![]);
        press(&mut studio, Key::ArrowLeft, egui::Modifiers::NONE);
        assert_eq!(studio.current, studio.items.len() - 1);
        press(&mut studio, Key::ArrowRight, egui::Modifiers::NONE);
        assert_eq!(studio.current, 0);
        press(&mut studio, Key::Num3, egui::Modifiers::NONE);
        assert_eq!(studio.selected, View::Hand);
        for (index, (_, [w, h])) in HAND_FRAMES.iter().copied().enumerate() {
            studio.inspect_hand(index);
            frame(&mut studio, vec![]);
            assert_eq!(
                studio.targets[View::Hand as usize].0.aspect,
                w as f32 / h as f32
            );
        }
        press(&mut studio, Key::Space, egui::Modifiers::NONE);
        assert!(studio.playing);
        press(&mut studio, Key::R, egui::Modifiers::NONE);
        assert!(!studio.playing && studio.controls == Controls::default());
        studio
            .preview(Preview {
                key: "260:0",
                view: View::Hand,
                ratio: 2,
                meal: true,
                pin: None,
                armor_set: false,
                underside: false,
                neighbors: Neighbors::Solo,
            })
            .unwrap();
        frame(&mut studio, vec![]);
        assert_eq!(studio.controls.meal, Some(0.5));
        assert_eq!(studio.hand_frame, 2);
        press(&mut studio, Key::Space, egui::Modifiers::NONE);
        frame(&mut studio, vec![]);
        assert_ne!(studio.controls.meal, Some(0.5));
        let progress = studio.controls.meal;
        studio.focus_key("335:0").unwrap();
        assert_eq!(studio.controls.meal, progress);
        studio.controls.meal = Some(0.5);
        studio.focus_key("620:0").unwrap();
        assert_eq!(studio.controls.meal, Some(16. / 40.));
        studio.controls.meal = Some(39. / 40.);
        studio.focus_key("335:0").unwrap();
        assert_eq!(studio.controls.meal, Some(1.));
        assert!(
            studio
                .preview(Preview {
                    key: "1:0",
                    view: View::Hand,
                    ratio: 2,
                    meal: true,
                    pin: None,
                    armor_set: false,
                    underside: false,
                    neighbors: Neighbors::Solo,
                })
                .is_err()
        );
        assert_eq!(studio.controls.meal, None);
        let outfit = ["explorer".into(), "set".into()];
        let key = OsString::from("303:0");
        studio
            .preview(Preview::parse(&key, &outfit).unwrap())
            .unwrap();
        frame(&mut studio, vec![]);
        assert_eq!(studio.selected, View::Explorer);
        assert!(studio.controls.armor_set);
        studio.focus_key("315:0").unwrap();
        assert!(studio.controls.armor_set);
        studio.focus_key("260:0").unwrap();
        assert!(!studio.controls.armor_set);
        assert!(
            studio
                .preview(Preview::parse(&OsString::from("260:0"), &outfit).unwrap())
                .is_err()
        );
        press(&mut studio, Key::R, egui::Modifiers::NONE);
        press(&mut studio, Key::F, egui::Modifiers::COMMAND);
        frame(&mut studio, vec![egui::Event::Text("#301".into())]);
        assert_eq!(studio.controls.state, Some(Block::CakeOne));
        assert_eq!(studio.selected, View::Model);
        press(&mut studio, Key::Escape, egui::Modifiers::NONE);
        assert!(studio.query.is_empty());
        studio.focus_key("#286").unwrap();
        frame(&mut studio, vec![]);
        let placed = studio.controls.state.unwrap();
        assert_eq!(
            studio.stage.display.placed,
            Some((placed, Y, Neighbors::Solo))
        );
        press(&mut studio, Key::U, egui::Modifiers::NONE);
        assert!(studio.controls.underside && !studio.controls.grip);
        assert_eq!(
            studio.stage.display.placed,
            Some((placed, studio.controls.stage_y(), Neighbors::Solo))
        );
        press(&mut studio, Key::U, egui::Modifiers::NONE);
        assert_eq!(
            studio.stage.display.placed,
            Some((placed, Y, Neighbors::Solo))
        );
        for option in ["corner", "cross", "row-z", "row-x"] {
            let key = OsString::from("#85");
            let preview = Preview::parse(&key, &[option.into()]).unwrap();
            let neighbors = preview.neighbors;
            studio.preview(preview).unwrap();
            frame(&mut studio, vec![]);
            assert_eq!(
                studio.stage.display.placed,
                Some((Block::Fence, Y, neighbors))
            );
            for &[x, dy, z] in Neighbors::Cross.offsets() {
                assert_eq!(studio.stage.world.get(8 + x, Y + dy, 8 + z), Block::Air);
            }
        }
        studio.focus_key("#1").unwrap();
        assert_eq!(studio.controls.neighbors, Neighbors::Solo);
        for option in ["wall", "floor"] {
            let key = OsString::from("45:0");
            let preview = Preview::parse(&key, &[option.into()]).unwrap();
            let layout = preview.neighbors;
            studio.preview(preview).unwrap();
            frame(&mut studio, vec![]);
            assert_eq!(
                studio.stage.display.placed,
                Some((Block::Bricks, Y, layout))
            );
            for &[x, y, z] in layout.offsets() {
                assert_eq!(studio.stage.world.get(8 + x, Y + y, 8 + z), Block::Air);
            }
        }
        studio.focus_key("#85").unwrap();
        assert_eq!(studio.controls.neighbors, Neighbors::Solo);
        assert!(
            studio
                .preview(Preview::parse(&OsString::from("#27"), &["corner".into()]).unwrap())
                .is_err()
        );
        assert!(
            studio
                .preview(Preview::parse(&OsString::from("260:0"), &["underside".into()]).unwrap())
                .is_err()
        );
        studio.focus_key("#0").unwrap();
        frame(&mut studio, vec![]);
        assert!(studio.state_without_item());
        assert_eq!(
            studio.stage.display.placed,
            Some((Block::Air, Y, Neighbors::Solo))
        );
        assert!(studio.rendered.unwrap().0.is_none());
        press(&mut studio, Key::ArrowLeft, egui::Modifiers::NONE);
        assert_eq!(studio.controls.state.as_ref(), Block::ALL.last());
        press(&mut studio, Key::ArrowRight, egui::Modifiers::NONE);
        assert!(studio.state_without_item());
        press(&mut studio, Key::ArrowRight, egui::Modifiers::NONE);
        assert_eq!(studio.controls.state, Some(Block::Stone));
        assert_eq!(studio.items[studio.current].key, "1:0");
        studio.focus_key("#138").unwrap();
        press(&mut studio, Key::R, egui::Modifiers::NONE);
        assert_eq!(studio.controls.state, Some(Block::MagentaWool));
        assert_eq!(studio.items[studio.current].key, "35:2");
        studio.focus_key("#312").unwrap();
        studio.pin(studio.controls.state);
        assert!(studio.filter == Filter::All);
        assert_eq!(studio.selected, View::Hand);
        studio.focus_key("326:0").unwrap();
        studio.inspect_hand(2);
        frame(&mut studio, vec![]);
        assert_eq!(
            studio.stage.display.placed,
            Some((Block::Water, Y, Neighbors::Solo))
        );
        assert_eq!(
            studio.stage.pinned.as_ref().unwrap().placed,
            Some((Block::CauldronOne, Y, Neighbors::Solo))
        );
        assert_eq!(studio.stage.world.get(8, Y, 8), Block::Air);
        frame(
            &mut studio,
            vec![
                egui::Event::PointerMoved(pos2(440., 250.)),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: vec2(0., -120.),
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        assert!(studio.controls.zoom < 0.);
        studio.focus_key("374:0").unwrap();
        assert_eq!(studio.controls.pin, Some(Block::CauldronOne));
        press(&mut studio, Key::R, egui::Modifiers::NONE);
        assert_eq!(studio.controls.pin, None);
        studio.focus_key("#138").unwrap();
        studio.query = "cake".into();
        frame(&mut studio, vec![]);
        assert_eq!(studio.controls.state, Some(Block::Cake));
        press(&mut studio, Key::ArrowDown, egui::Modifiers::NONE);
        assert_eq!(studio.controls.state, Some(Block::CakeOne));
        assert_eq!(studio.items[studio.current].key, "92:0");
        studio.focus_key("355:0").unwrap();
        assert_eq!(studio.controls.state, None);
        assert!(studio.filter == Filter::All);
        let atlas = studio.atlas.id();
        let finish = studio.finishes[0].id();
        press(&mut studio, Key::F5, egui::Modifiers::NONE);
        settle(&mut studio, &ctx);
        assert_eq!(studio.atlas.id(), atlas);
        assert_eq!(studio.finishes[0].id(), finish);
        assert!(matches!(studio.pack_message, Some(Err(_))));
        // A valid but identical PNG clears the error without churning
        // inventory pages. A subsequent edit must replace both previews.
        pixels.save(&path).unwrap();
        press(&mut studio, Key::F5, egui::Modifiers::NONE);
        settle(&mut studio, &ctx);
        assert_eq!(studio.atlas.id(), atlas);
        assert_eq!(studio.finishes[0].id(), finish);
        assert!(matches!(studio.pack_message, Some(Ok(_))));
        let mut edited = pixels.clone();
        edited[(48, 48)] = image::Rgba([182, 70, 213, 255]);
        edited.save(&path).unwrap();
        press(&mut studio, Key::F5, egui::Modifiers::NONE);
        settle(&mut studio, &ctx);
        assert_eq!(studio.art.terrain, edited);
        assert_ne!(studio.atlas.id(), atlas);
        assert_ne!(studio.finishes[0].id(), finish);
        assert!(matches!(studio.pack_message, Some(Ok(_))));
        let alternate = path.with_file_name("alternate.png");
        let mut wood = pixels.clone();
        wood[(48, 48)] = image::Rgba([112, 194, 187, 255]);
        wood.save(&alternate).unwrap();
        studio.terrain(&ctx, pack::Action::Open(alternate.clone()));
        settle(&mut studio, &ctx);
        assert_eq!(studio.art.terrain, wood);
        studio.terrain(&ctx, pack::Action::Open(path.with_file_name("missing.png")));
        settle(&mut studio, &ctx);
        assert_eq!(studio.pack.as_ref(), Some(&alternate));
        assert_eq!(studio.art.terrain, wood);
        studio.terrain(&ctx, pack::Action::Look(Look::Storybook));
        settle(&mut studio, &ctx);
        assert!(studio.stage.gpu.actors.ornate);
        assert_eq!(studio.art.terrain, wood);
        studio.terrain(&ctx, pack::Action::Original);
        settle(&mut studio, &ctx);
        assert!(studio.pack.is_none());
        assert_eq!(studio.art.terrain, Look::Storybook.terrain());
        studio.terrain(&ctx, pack::Action::Look(Look::Classic));
        settle(&mut studio, &ctx);
        assert!(!studio.stage.gpu.actors.ornate);
        assert_eq!(studio.art.terrain, pixels);
    }
}
