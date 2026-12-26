//! Local recipe browser. No inventory or gameplay commands are produced here.
use super::{
    catalog::{Catalog, Entry, Plan},
    *,
};
use egui::{Button, FontId, Rect, RichText, ScrollArea, Sense, Ui, Vec2, vec2};

use crate::game_app::theme::{GOLD, PAPER as CREAM};

struct Page {
    item: usize,
    uses: bool,
    index: usize,
}

pub(super) struct Guide {
    catalog: Catalog,
    query: String,
    results: Vec<usize>,
    history: Vec<Page>,
    pub typing: bool,
}

impl Guide {
    pub fn new() -> Self {
        let catalog = Catalog::new();
        let results = (0..catalog.items.len()).collect();
        Self {
            catalog,
            query: String::new(),
            results,
            history: vec![],
            typing: false,
        }
    }

    fn filter(&mut self) {
        let query = self.query.trim().to_lowercase();
        self.results = self
            .catalog
            .items
            .iter()
            .enumerate()
            .filter_map(|(index, e)| {
                (e.label.to_lowercase().contains(&query) || e.stack.id.to_string() == query)
                    .then_some(index)
            })
            .collect();
    }

    fn open(&mut self, item: usize) {
        if self.history.last().is_some_and(|page| page.item == item) {
            return;
        }
        let entry = &self.catalog.items[item];
        self.history.push(Page {
            item,
            uses: entry.recipes.is_empty(),
            index: 0,
        });
    }

    pub fn depth(&self) -> usize {
        self.history.len()
    }

    pub fn back(&mut self) -> bool {
        self.history.pop().is_some()
    }

    pub fn show(&mut self, ctx: &egui::Context, actor: &Explorer) -> bool {
        let screen = ctx.screen_rect();
        let width = (screen.width() - 48.).clamp(212., 470.);
        let height = (screen.height() - 48.).clamp(202., 530.);
        let mut close = false;
        self.typing = false;
        ctx.layer_painter(egui::LayerId::background()).rect_filled(
            screen,
            0.,
            Color32::from_black_alpha(105),
        );
        egui::Area::new("recipe_guide".into())
            .movable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                crate::game_app::menu_frame()
                    .inner_margin(12)
                    .show(ui, |ui| {
                        crate::game_app::menu_style(ui);
                        ui.set_width(width);
                        ui.set_height(height);
                        ui.spacing_mut().button_padding = vec2(7., 5.);
                        ui.spacing_mut().item_spacing = vec2(5., 5.);
                        ui.horizontal(|ui| {
                            if !self.history.is_empty()
                                && ui.add_sized([56., 34.], Button::new("Back")).clicked()
                            {
                                self.back();
                            }
                            let title = if width < 340. {
                                "Recipes"
                            } else {
                                "Recipe guide"
                            };
                            ui.label(
                                RichText::new(title)
                                    .size(if width < 340. { 19. } else { 24. })
                                    .color(GOLD),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    close = ui.add_sized([62., 34.], Button::new("Done")).clicked();
                                },
                            );
                        });
                        ui.separator();
                        if let Some(page) = self.history.last_mut() {
                            let entry = &self.catalog.items[page.item];
                            let link = detail(ui, entry, page, &self.catalog, actor);
                            if let Some(stack) = link
                                && let Some(index) =
                                    self.catalog.items.iter().position(|e| e.stack == stack)
                            {
                                self.open(index);
                            }
                        } else {
                            self.browse(ui);
                        }
                    });
            });
        close
    }

    fn browse(&mut self, ui: &mut Ui) {
        let mut changed = false;
        ui.horizontal(|ui| {
            let search = ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .hint_text("Find an item or ID")
                    .desired_width(ui.available_width() - 82.)
                    .margin(egui::Margin::symmetric(8, 7)),
            );
            self.typing = search.has_focus();
            changed = search.changed();
            if ui
                .add_enabled(
                    !self.query.is_empty(),
                    Button::new("Clear").min_size(vec2(58., 34.)),
                )
                .clicked()
            {
                self.query.clear();
                changed = true;
            }
        });
        if changed {
            self.filter();
        }
        if self.results.is_empty() {
            ui.label("No items found. Try a shorter name.");
            return;
        }
        let mut scroll = ScrollArea::vertical()
            .id_salt("item_index")
            .auto_shrink([false, false]);
        if changed {
            scroll = scroll.vertical_scroll_offset(0.);
        }
        let mut selected = None;
        scroll.show_rows(ui, 44., self.results.len(), |ui, rows| {
            for row in rows {
                let i = self.results[row];
                let entry = &self.catalog.items[i];
                let caption = if let Some(&index) = entry.recipes.first() {
                    self.catalog.plans[index].station()
                } else if !entry.uses.is_empty() {
                    "Ingredient"
                } else {
                    "Item"
                };
                if item_row(ui, entry.stack, &entry.label, caption) {
                    selected = Some(i);
                }
            }
            pad_ui::scroll(ui);
            let page = pad_ui::navigation(ui.ctx()).page;
            if page != 0 {
                ui.scroll_with_delta(vec2(0., -147. * f32::from(page)));
            }
        });
        if let Some(index) = selected {
            self.open(index);
        }
    }
}

fn item_row(ui: &mut Ui, stack: Stack, label: &str, caption: &str) -> bool {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width() - 9., 44.), Sense::click());
    let inspecting = super::tooltip::item(&response, stack, caption, true);
    let painter = ui.painter();
    let hover = response.hovered() || response.has_focus();
    painter.rect_filled(
        rect,
        0.,
        if hover {
            crate::game_app::theme::SELECTED
        } else {
            crate::game_app::theme::NIGHT
        },
    );
    crate::game_app::control_edges(&response, ui);
    let at = rect.left_center();
    crate::item_art::icon(
        painter,
        Rect::from_center_size(at + vec2(23., 0.), Vec2::splat(32.)),
        stack,
    );
    let narrow = rect.width() < 395.;
    let height = if narrow { -9. } else { 0. };
    let name = painter.layout_no_wrap(label.into(), FontId::proportional(16.), CREAM);
    let max = rect.width() - if narrow { 58. } else { 194. };
    let scale = (max / name.size().x).min(1.);
    painter.text(
        at + vec2(47., height),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(16. * scale),
        CREAM,
    );
    let (point, align) = if narrow {
        (at + vec2(47., 10.), Align2::LEFT_CENTER)
    } else {
        (rect.right_center() - vec2(12., 0.), Align2::RIGHT_CENTER)
    };
    painter.text(point, align, caption, FontId::proportional(13.), GOLD);
    !inspecting && response.clicked()
}

fn detail(
    ui: &mut Ui,
    entry: &Entry,
    page: &mut Page,
    book: &Catalog,
    actor: &Explorer,
) -> Option<Stack> {
    let mut link = None;
    let nav = pad_ui::navigation(ui.ctx());
    if nav.section != 0 && !entry.recipes.is_empty() && !entry.uses.is_empty() {
        page.uses = !page.uses;
        page.index = 0;
    }
    ui.horizontal(|ui| {
        let (r, response) = ui.allocate_exact_size(Vec2::splat(32.), Sense::click());
        super::tooltip::item(&response, entry.stack, "", false);
        crate::item_art::icon(ui.painter(), r, entry.stack);
        ui.label(RichText::new(&entry.label).size(19.));
    });
    ui.horizontal(|ui| {
        for (uses, title, count) in [
            (false, "Make", entry.recipes.len()),
            (true, "Uses", entry.uses.len()),
        ] {
            let button = Button::new(format!("{title} ({count})"))
                .selected(page.uses == uses)
                .min_size(vec2(86., 34.));
            if ui.add_enabled(count > 0, button).clicked() {
                page.uses = uses;
                page.index = 0;
            }
        }
    });
    if entry.recipes.is_empty() {
        ui.colored_label(crate::game_app::HINT, "No crafting or furnace recipe.");
    }
    let options = if page.uses {
        &entry.uses
    } else {
        &entry.recipes
    };
    if options.is_empty() {
        return None;
    }
    if options.len() > 1 {
        page.index =
            (page.index as isize + nav.page as isize).rem_euclid(options.len() as isize) as usize;
        ui.horizontal(|ui| {
            if ui.add_sized([52., 32.], Button::new("Prev")).clicked() {
                page.index = (page.index + options.len() - 1) % options.len();
            }
            ui.label(format!("{} of {}", page.index + 1, options.len()));
            if ui.add_sized([52., 32.], Button::new("Next")).clicked() {
                page.index = (page.index + 1) % options.len();
            }
        });
    }
    let plan = &book.plans[options[page.index]];
    ScrollArea::vertical()
        .id_salt(("recipe", page.item, page.uses, page.index))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.separator();
            ui.colored_label(GOLD, plan.station());
            if page.uses {
                ui.label(name(Some(plan.output)));
            } else {
                ui.label(format!(
                    "Makes {}  ·  Select an ingredient to explore",
                    plan.output.count
                ));
            }
            if plan.requires_fire() {
                ui.colored_label(GOLD, "Fire drops no item. Chain armor is in Creative.");
            }
            if plan.shapeless {
                ui.colored_label(crate::game_app::HINT, "Any arrangement");
            }
            if plan.side == 1 {
                ui.colored_label(crate::game_app::HINT, "Add fuel such as coal.");
            }
            if let Some(stack) = diagram(ui, plan, page.uses) {
                link = Some(stack);
            }
            if !page.uses {
                let tip=match plan.output.id {
                    386 => Some("Use in the air or while sneaking to write. Next adds a page. Done saves all pages."),
                    4290 => Some("Use a book and quill on an empty lectern. Readers share one page. Use the lectern to read or take the book."),
                    323 => Some("Place on top for a post or on a side for a wall sign. Use the face you want to edit. Done saves all lines. Use a dye on the writing to color that face."),
                    600 => Some("Strip the wood with an axe. Hang the sign under a block or on a wall. Sneak while placing under a ceiling to tie the chains together. Use either face to edit. Dye colors one side at a time."),
                    351 if plan.output.meta == 15 => Some("Use bone meal on growing crops, or craft it into white dye. Give a mature melon or pumpkin stem room to grow fruit beside it."),
                    721 => Some("White dye colors wool, beds and banners. Keep bone meal for the garden."),
                    351 if plan.output.meta == 0 => Some("Squid drop ink sacs. Craft a sac into black dye, then use the dye to turn colored writing black."),
                    _=>None,
                };
                if let Some(tip)=tip { ui.colored_label(crate::game_app::HINT, tip); }
            }
            ui.add_space(4.);
            for (ingredient, count) in plan.ingredients() {
                let pack = &actor.pack;
                let stacks = pack
                    .items
                    .belt
                    .iter()
                    .chain(&pack.items.bag)
                    .chain(&pack.grid.slots)
                    .chain([&pack.cursor])
                    .flatten()
                    .copied();
                let held = ingredient.available(count, stacks);
                if item_row(
                    ui,
                    ingredient.stack,
                    &ingredient.label(),
                    &format!("Need {count}  ·  Have {held}"),
                ) {
                    link = Some(ingredient.stack);
                }
            }
            pad_ui::scroll(ui);
        });
    link
}

fn diagram(ui: &mut Ui, plan: &Plan, uses: bool) -> Option<Stack> {
    let side = ((ui.available_width() - 55.) / 4.).clamp(30., 48.);
    let n = plan.side as f32;
    let width = (n + 1.) * side + 36.;
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), n * side), Sense::hover());
    let origin = row.center() - vec2(width, n * side) * 0.5;
    let cell = |offset| Rect::from_min_size(origin + offset, Vec2::splat(side)).shrink(1.);
    let mut link = None;
    let mut tile = |r: Rect, stack: Option<Stack>, id: usize, enabled: bool| {
        let response = ui.interact(
            r,
            ui.id().with(("recipe_cell", id)),
            if stack.is_some() {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let hot = enabled && (response.hovered() || response.has_focus());
        crate::game_app::slot_well(ui.painter(), r, hot, id == 9);
        if let Some(s) = stack {
            paint_slot(ui.painter(), r, Slot::CraftResult, Some(s));
            let hint = plan
                .cells
                .get(id)
                .copied()
                .flatten()
                .map(|i| i.label())
                .filter(|label| *label != name(Some(s)))
                .unwrap_or_default();
            if !super::tooltip::item(&response, s, &hint, enabled) && enabled && response.clicked()
            {
                link = Some(Stack { count: 1, ..s });
            }
        }
    };
    for y in 0..plan.side {
        for x in 0..plan.side {
            let index = y * 3 + x;
            let ingredient = plan.cells[index];
            tile(
                cell(vec2(x as f32, y as f32) * side),
                ingredient.map(|i| i.stack),
                index,
                ingredient.is_some(),
            );
        }
    }
    let offset = vec2(n * side + 36., (n - 1.) * side * 0.5);
    tile(cell(offset), Some(plan.output), 9, uses);
    inventory::craft_arrow(ui, origin + offset + vec2(-18., side * 0.5), side);
    link
}
