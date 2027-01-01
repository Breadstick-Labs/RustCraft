//! Local recipe browser. No inventory or gameplay commands are produced here.
use super::{
    catalog::{Catalog, Entry, Plan, Section},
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
    section: Section,
    query: String,
    results: Vec<usize>,
    learned_only: bool,
    history: Vec<Page>,
    pub typing: bool,
}

impl Guide {
    pub fn new() -> Self {
        Self::for_section(Section::All)
    }

    pub fn kiln(block: Block) -> Self {
        Self::for_section(if block.launch_id() == 4294 {
            Section::Blasting
        } else {
            Section::Cooking
        })
    }

    fn for_section(section: Section) -> Self {
        let mut catalog = Catalog::new();
        if section == Section::Blasting {
            // Some outputs also have crafting recipes. Open the furnace page first.
            for entry in &mut catalog.items {
                if let Some(page) = entry
                    .recipes
                    .iter()
                    .position(|&i| catalog.plans[i].blasting())
                {
                    entry.recipes.swap(0, page);
                }
            }
        }
        let results = catalog.results("", section);
        Self {
            catalog,
            section,
            query: String::new(),
            results,
            learned_only: false,
            history: vec![],
            typing: false,
        }
    }

    fn open(&mut self, item: usize, index: usize) {
        if self.history.last().is_some_and(|page| page.item == item) {
            return;
        }
        let entry = &self.catalog.items[item];
        self.history.push(Page {
            item,
            uses: entry.recipes.is_empty(),
            index,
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
                                "Guide"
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
                                    close = menu_icon::book(ui, "Close recipe guide");
                                },
                            );
                        });
                        ui.separator();
                        if let Some(page) = self.history.last_mut() {
                            let entry = &self.catalog.items[page.item];
                            let link = detail(ui, entry, page, &self.catalog, actor);
                            let source = if page.uses {
                                entry.uses.get(page.index).copied()
                            } else {
                                None
                            };
                            if let Some(stack) = link
                                && let Some((item, index)) = self.catalog.target(stack, source)
                            {
                                self.open(item, index);
                            }
                        } else {
                            self.browse(ui, actor);
                        }
                    });
            });
        close
    }

    fn learned_index(entry: &Entry, actor: &Explorer) -> Option<usize> {
        entry.recipes.iter().position(|&i| {
            rustcraft_survival::RECIPES
                .get(i)
                .is_some_and(|r| actor.journal.knows(r.key))
        })
    }

    fn refresh(&mut self, actor: &Explorer) {
        self.results = self.catalog.results(&self.query, self.section);
        if self.learned_only {
            self.results
                .retain(|&index| Self::learned_index(&self.catalog.items[index], actor).is_some());
        }
    }

    fn browse(&mut self, ui: &mut Ui, actor: &Explorer) {
        let mut changed = false;
        ui.horizontal(|ui| {
            // Leave room for the longer Cooking label without shifting Clear
            // or clipping the search hint on the narrowest panels.
            let filter_width = 80.;
            let clear_width = 52.;
            ui.spacing_mut().button_padding.x = 4.;
            let margin = egui::Margin::symmetric(4, 7);
            let buttons = filter_width + clear_width + 2. * ui.spacing().item_spacing.x;
            let narrow = ui.available_width() < 340.;
            let search = ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .hint_text(if narrow {
                        "Search"
                    } else {
                        "Find an item or ID"
                    })
                    .desired_width(ui.available_width() - buttons - margin.sum().x)
                    .margin(margin),
            );
            self.typing = search.has_focus();
            changed = search.changed();
            let active = self.section != Section::All;
            let label = match self.section {
                Section::Cooking => "Cooking",
                Section::Blasting => "Blasting",
                _ => "Food",
            };
            if ui
                .add_sized([filter_width, 34.], Button::new(label).selected(active))
                .clicked()
            {
                self.section = if active { Section::All } else { Section::Food };
                changed = true;
            }
            if ui
                .add_enabled(
                    !self.query.is_empty() || active || self.learned_only,
                    Button::new("Clear").min_size(vec2(clear_width, 34.)),
                )
                .clicked()
            {
                self.query.clear();
                self.section = Section::All;
                self.learned_only = false;
                changed = true;
            }
        });
        let learned = actor.journal.learned_recipes();
        if learned > 0
            && ui
                .selectable_label(self.learned_only, format!("Learned recipes ({learned})"))
                .clicked()
        {
            self.learned_only = !self.learned_only;
            changed = true;
        }
        if changed {
            self.refresh(actor);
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
                let caption = if let Some(flower) = &entry.flower {
                    flower.as_str()
                } else if let Some(&index) = entry.recipes.first() {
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
            let page = if self.learned_only {
                Self::learned_index(&self.catalog.items[index], actor).unwrap_or(0)
            } else {
                0
            };
            self.open(index, page);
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
        let hint = match entry.stack.id {
            817 | 818 => {
                "Search ancient city chests. Nine fragments make a disc, and eight echo shards around a compass make a recovery compass."
            }
            820..=835 => {
                "Use in the Overworld to locate the site. Share a marked copy at a cartography table with a blank map."
            }
            841 => {
                "Look in ancient city chests. Throw the bottle against a surface to release experience."
            }
            842 => {
                "Take the wings from an End ship. Equip in the chest slot and press Jump again in the air. Repair with phantom membranes."
            }
            2278 => "Brush suspicious gravel in trail ruins to look for this record.",
            _ => "No crafting or furnace recipe.",
        };
        ui.colored_label(crate::game_app::HINT, hint);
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
            if let Some(r)=rustcraft_survival::RECIPES.get(options[page.index]) && actor.journal.knows(r.key) {
                ui.label("Learned from a knowledge book");
            }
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
            if plan.cooking() {
                ui.colored_label(crate::game_app::HINT, "Add fuel to a furnace (10s) or smoker (5s). Or place food on a lit campfire (30s, no fuel).");
            } else if plan.blasting() {
                ui.colored_label(crate::game_app::HINT, "Add fuel to a furnace (10s) or blast furnace (5s).");
            } else if plan.side == 1 {
                ui.colored_label(crate::game_app::HINT, "Add fuel such as coal.");
            }
            if let Some(stack) = diagram(ui, plan, page.uses) {
                link = Some(stack);
            }
            if !page.uses {
                let tip=match plan.output.id {
                    700 => Some("Craft a shield with a banner. Up to four layers can use any colors. Five layers allow three pattern colors and six allow two. Ominous banners also work. Repair with planks at an anvil."),
                    780..=796 => Some("Click a stack with a bundle to pack it. Right-click an empty slot to take the newest stack out. Hold Use to drop stacks. Use dye to change the color."),
                    800..=815 => Some("Place on a flat floor, then Use to sit. Sneak to stand up."),
                    816 => Some("Put equipment on the stand or aim a dispenser at a free slot."),
                    819 => Some("Points to your most recent death in this dimension. The needle spins when there is no target."),
                    838 | 839 => Some("Hang the frame, then use a held item to display it. Use again to rotate. A comparator reads the rotation."),
                    840 => Some("Hold Use to zoom in. Release or switch items to put the spyglass away."),
                    843 if plan.cells.iter().flatten().any(|i| i.stack.id == 843) => Some("Craft a star with fresh dye to set the fade color. The shape and effects stay the same."),
                    843 => Some("Add more dyes for a mix. Choose one shape with a gold nugget, feather, fire charge or head. A diamond adds a trail and glowstone dust adds a twinkle."),
                    844 => Some("More powder gives a longer flight. Use a plain rocket while gliding for a boost. Add stars for an explosion that can hurt you. Hold a rocket in your off hand to load a crossbow."),
                    775 => Some("Use lapis for enchanting or craft it into blue dye."),
                    386 => Some("Use in the air or while sneaking to write. Save book keeps a draft. Sign seals it. Craft a signed book with a blank one to make a copy."),
                    4290 => Some("Use a book and quill on an empty lectern. Readers share one page. Use the lectern to read or take the book."),
                    323 => Some("Place on top for a post or on a side for a wall sign. Use the face you want to edit. Save all keeps every line. Use a dye on the writing to color that face."),
                    600 => Some("Strip the wood with an axe. Hang the sign under a block or on a wall. Sneak while placing under a ceiling to tie the chains together. Use either face to edit. Dye colors one side at a time."),
                    351 if plan.output.meta == 15 => Some("Use bone meal on growing crops, or craft it into white dye. Give a mature melon or pumpkin stem room to grow fruit beside it."),
                    721 => Some("White dye colors wool, beds and banners. Keep bone meal for the garden."),
                    682 => Some("Use two mushrooms of any kind and a bowl. The flower changes the effect."),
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
        classic::well(ui.painter(), r, hot, id == 9);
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

#[cfg(test)]
fn guide_label(out: &egui::FullOutput, screen: Rect, label: &str) -> Rect {
    out.shapes
        .iter()
        .find_map(|shape| {
            if let egui::Shape::Text(t) = &shape.shape
                && t.galley.text() == label
            {
                let rect = Rect::from_min_size(t.pos, t.galley.size());
                let clip = shape.clip_rect.intersect(screen);
                assert!(clip.expand(1.).contains_rect(rect), "{label}");
                return Some(rect);
            }
            None
        })
        .unwrap_or_else(|| panic!("missing {label}"))
}

#[test]
fn compact_food_filters_keep_the_search_hint_visible_and_clear_stationary() {
    let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(260., 300.));
    let ctx = egui::Context::default();
    crate::game_app::theme::configure_theme(&ctx);
    crate::item_art::install(&ctx, &crate::textures::original());
    let actor = Explorer::default();
    let mut previous = None;
    for (section, label) in [(Section::Cooking, "Cooking"), (Section::Food, "Food")] {
        let mut guide = Guide::for_section(section);
        let mut frame = || {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                |ctx| assert!(!guide.show(ctx, &actor)),
            )
        };
        for _ in 0..3 {
            let _ = frame();
        }
        let out = frame();
        let bounds = |label| guide_label(&out, screen, label);
        let clear = bounds("Clear");
        let filter = bounds(label);
        assert!(bounds("Search").right() < filter.left());
        assert!(filter.right() < clear.left());
        if let Some(prior) = previous {
            assert_eq!(prior, clear);
        }
        previous = Some(clear);
    }
}

#[test]
fn cooking_guide_clicks_return_to_the_station_before_closing_it() {
    use egui::{Event, Pos2};
    for (block, size, tap) in [
        (Block::Furnace, vec2(960., 720.), false),
        (Block::LitSmokerWest, vec2(320., 568.), true),
        (Block::LitBlastFurnaceEast, vec2(480., 340.), true),
    ] {
        let screen = Rect::from_min_size(Pos2::ZERO, size);
        let ctx = egui::Context::default();
        crate::item_art::install(&ctx, &crate::textures::original());
        let wardrobe = crate::skin::Wardrobe::new(&ctx, crate::skin::ranger());
        let mut actor = Explorer::default();
        actor.station = Station::Furnace([0, 70, 0]);
        let furnace = Furnace::default();
        let mut palette = Palette::default();
        let frame = |palette: &mut Palette, events| {
            let mut cmd = None;
            let out = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    cmd = hud(
                        ctx,
                        &actor,
                        &mut 0,
                        palette,
                        &wardrobe,
                        Some((block, &furnace)),
                        None,
                    );
                },
            );
            (cmd, out)
        };
        let click = |palette: &mut Palette, label: &str| {
            for _ in 0..3 {
                assert!(frame(palette, vec![]).0.is_none());
            }
            let (_, out) = frame(palette, vec![]);
            let pos = if label == "book" {
                // Use the rendered icon bounds, including during the menu fade.
                out.shapes
                    .iter()
                    .find_map(|s| match &s.shape {
                        egui::Shape::Rect(r) if r.rect.size() == vec2(menu_icon::WIDTH, 30.) => {
                            assert!(s.clip_rect.intersect(screen).contains_rect(r.rect));
                            Some(r.rect.center())
                        }
                        _ => None,
                    })
                    .expect("visible recipe book")
            } else {
                guide_label(&out, screen, label).center()
            };
            let events = |pressed| {
                let mut events = vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        pressed,
                        button: egui::PointerButton::Primary,
                        modifiers: egui::Modifiers::NONE,
                    },
                ];
                if tap {
                    events.push(Event::Touch {
                        device_id: egui::TouchDeviceId(1),
                        id: egui::TouchId(1),
                        phase: if pressed {
                            egui::TouchPhase::Start
                        } else {
                            egui::TouchPhase::End
                        },
                        pos,
                        force: None,
                    });
                }
                events
            };
            assert!(frame(palette, events(true)).0.is_none());
            frame(palette, events(false)).0
        };
        assert!(click(&mut palette, "book").is_none());
        assert_eq!(palette.guide_depth(), Some(0));
        if block.launch_id() == 4294 {
            let guide = palette.panel.guide.as_ref().unwrap();
            assert!(!guide.results.is_empty());
            for &item in &guide.results {
                let plan = guide.catalog.items[item].recipes[0];
                assert!(guide.catalog.plans[plan].blasting());
            }
            assert!(click(&mut palette, "book").is_none());
            assert_eq!(palette.guide_depth(), None);
            continue;
        }
        assert_eq!(palette.panel.guide.as_ref().unwrap().results.len(), 9);
        assert!(click(&mut palette, "Baked Potato").is_none());
        assert_eq!(palette.guide_depth(), Some(1));
        assert!(click(&mut palette, "Back").is_none());
        assert_eq!(palette.guide_depth(), Some(0));
        assert!(click(&mut palette, "Cooking").is_none());
        let total = palette.panel.guide.as_ref().unwrap().results.len();
        assert!(click(&mut palette, "Food").is_none());
        let foods = palette.panel.guide.as_ref().unwrap().results.len();
        assert!(foods >= 40 && foods < total);
        assert!(click(&mut palette, "Clear").is_none());
        assert_eq!(palette.panel.guide.as_ref().unwrap().results.len(), total);
        assert!(click(&mut palette, "book").is_none());
        assert_eq!(palette.guide_depth(), None);
        assert!(click(&mut palette, "book").is_none());
        assert!(palette.back(&ctx));
        assert_eq!(palette.guide_depth(), None);
    }
}
