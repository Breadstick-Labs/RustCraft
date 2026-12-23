//! A book opens a client-side modal. The host still sees
//! Station::Closed and validates every turn, take and individual page edit.
use super::{Desktop, gamepad, input, pad_ui};
use eframe::egui::{self, Color32, Key};
use rustcraft_survival::{
    Stack,
    life::{BookView, Cell, Command, Manuscript, Reading},
};
use rustcraft_voxel::Block;
use std::borrow::Cow;

const MAX_PAGES: usize = 100;
const PAGE_LEN: usize = 32;

pub(super) enum Book {
    Held(Draft),
    Stand {
        reading: Reading,
        waiting: Option<f64>,
    },
}

pub(super) struct Draft {
    slot: u8,
    original: Manuscript,
    pages: Vec<String>,
    page: usize,
    focus: bool,
    pending: Option<(usize, f64)>,
    retry: bool,
}

#[derive(Debug)]
enum Step {
    Stay,
    Close,
    Submit(Command),
}

impl Desktop {
    fn book_view(&self) -> Cow<'_, BookView> {
        if self.online.playing {
            Cow::Borrowed(&self.explorer.books)
        } else {
            Cow::Owned(self.life.book_view(&self.explorer, &self.player))
        }
    }

    pub(super) fn open_book(&mut self, ctx: &egui::Context, used: bool) -> bool {
        if input::locked(&self.explorer)
            || self.explorer.interaction.resting()
            || self.input.opening_inventory()
            || self.input.mine_held
            || self.input.command.is_some()
            || !ctx.input(|i| !input::lost_focus(i) && (used || self.input.pad.hit(gamepad::LT)))
        {
            return false;
        }
        let slot = self.player.slot;
        let held = self.explorer.pack.items.belt[slot];
        let target = self.aimed_block().map(|h| {
            let cell @ [x, y, z] = h.hit.0;
            (cell, self.world.get(x, y, z))
        });
        let Some(book) = Book::open(slot, held, target, self.player.sneaking, &self.book_view())
        else {
            return false;
        };
        self.book = Some(book);
        // Consume Use, including any queued meal/bow edges, before a physics
        // step can reinterpret it as placement or the start of a held action.
        self.capture(ctx, false);
        true
    }

    pub(super) fn book_frame(&mut self, ctx: &egui::Context, dt: f32) {
        ctx.input(|i| self.input.suspend(i));
        if self.online.playing {
            self.send_network_input(input::FrameInput::default());
            return;
        }
        // Pause private worlds during composition. Run the normal tick path
        // to commit edits and to keep a local host responsive for its guests.
        #[cfg(not(target_arch = "wasm32"))]
        let shared = self.sharing();
        #[cfg(target_arch = "wasm32")]
        let shared = false;
        if shared || !matches!(&self.book, Some(Book::Held(d)) if d.pending.is_none()) {
            self.advance_private(ctx, dt, input::FrameInput::default());
        }
    }

    pub(super) fn book_hud(&mut self, ctx: &egui::Context, target: Option<Cell>) -> bool {
        let mut book = self.book.take().unwrap();
        let blocked = input::locked(&self.explorer) || self.explorer.interaction.resting();
        if !blocked {
            let slot = self.player.slot;
            let held = self.explorer.pack.items.belt[slot];
            let step = book.panel(ctx, slot, held, target, &self.book_view());
            if !matches!(step, Step::Close) {
                if let Step::Submit(cmd) = step {
                    self.input.inventory_action(cmd);
                }
                self.book = Some(book);
                return true;
            }
        }
        self.input.reset_commands();
        self.capture(ctx, !input::locked(&self.explorer));
        !blocked
    }
}

impl Book {
    fn open(
        slot: usize,
        held: Option<Stack>,
        target: Option<(Cell, Block)>,
        sneaking: bool,
        view: &BookView,
    ) -> Option<Self> {
        // Let the game resolve ordinary block uses, including placing the
        // book on an empty lectern. Sneak + Use gives the held book priority.
        if let Some((cell, block)) = target.filter(|_| !sneaking || held.is_none()) {
            let (_, true, _) = block.lectern_state()? else {
                return None;
            };
            let reading = view.visible.iter().find(|r| r.at == cell)?.clone();
            return Some(Self::Stand {
                reading,
                waiting: None,
            });
        }
        let original = selected(view, held)?.clone();
        let mut pages = original.pages.clone();
        if pages.is_empty() {
            pages.push(String::new());
        }
        Some(Self::Held(Draft {
            slot: slot as u8,
            original,
            pages,
            page: 0,
            focus: true,
            pending: None,
            retry: false,
        }))
    }

    fn panel(
        &mut self,
        ctx: &egui::Context,
        slot: usize,
        held: Option<Stack>,
        target: Option<Cell>,
        view: &BookView,
    ) -> Step {
        let now = ctx.input(|i| i.time);
        match self {
            Self::Held(draft) => {
                let Some(live) = selected(view, held).filter(|_| slot == usize::from(draft.slot))
                else {
                    return Step::Close;
                };
                let progress = draft.sync(live, now);
                if matches!(progress, Some(Step::Close)) {
                    return Step::Close;
                }
                let editable = draft.original.editable;
                let count = draft.pages.len();
                let action = page_ui(
                    ctx,
                    Page {
                        text: &mut draft.pages[draft.page],
                        number: draft.page,
                        count,
                        editable,
                        stand: false,
                        focus: &mut draft.focus,
                        status: if draft.pending.is_some() {
                            Some("Saving pages…")
                        } else if draft.retry {
                            Some("Save unconfirmed. Select Done to retry.")
                        } else {
                            None
                        },
                        busy: draft.pending.is_some(),
                    },
                );
                // Keep the page visible on the frame that acknowledges a
                // write and starts the next one.
                if let Some(step) = progress {
                    return step;
                }
                match action {
                    Action::Done if editable => draft.save(now),
                    Action::Done | Action::Cancel => Step::Close,
                    Action::Turn(page) => {
                        if page == count {
                            draft.pages.push(String::new());
                        }
                        draft.page = page;
                        draft.focus = true;
                        Step::Stay
                    }
                    _ => Step::Stay,
                }
            }
            Self::Stand { reading, waiting } => {
                let Some(live) = view.visible.iter().find(|r| {
                    r.at == reading.at && r.ticket == reading.ticket && Some(r.at) == target
                }) else {
                    return Step::Close;
                };
                let changed = live.page != reading.page;
                if changed {
                    reading.clone_from(live);
                    *waiting = None;
                }
                let retry = waiting.is_some_and(|then| now - then >= 3.);
                let action = page_ui(
                    ctx,
                    Page {
                        text: &mut reading.text,
                        number: usize::from(reading.page),
                        count: usize::from(reading.pages),
                        editable: false,
                        stand: true,
                        focus: &mut false,
                        status: if retry {
                            Some("Unconfirmed. Check your aim and retry.")
                        } else if waiting.is_some() {
                            Some("Waiting for lectern…")
                        } else {
                            None
                        },
                        busy: changed || (waiting.is_some() && !retry),
                    },
                );
                let at = reading.at;
                let expected = reading.ticket;
                let cmd = match action {
                    Action::Done | Action::Cancel => return Step::Close,
                    Action::Take => Command::TakeBook { at, expected },
                    Action::Turn(page) => Command::TurnPage {
                        at,
                        expected,
                        from: reading.page,
                        to: page as u8,
                    },
                    Action::None => return Step::Stay,
                };
                *waiting = Some(now);
                Step::Submit(cmd)
            }
        }
    }
}

fn selected(view: &BookView, held: Option<Stack>) -> Option<&Manuscript> {
    let stack = held.filter(|s| s.id == 386)?;
    view.held.as_ref().filter(|m| m.ticket == stack.meta)
}

impl Draft {
    // A blank stack receives a ticket on its first write. Accept that change
    // only with the exact next revision and all the expected pages.
    fn sync(&mut self, live: &Manuscript, now: f64) -> Option<Step> {
        if live == &self.original {
            if let Some((page, then)) = self.pending
                && now - then >= 3.
            {
                self.pending = None;
                self.page = page;
                self.retry = true;
            }
            return None;
        }
        let Some((page, _)) = self.pending else {
            return Some(Step::Close);
        };
        if !live.editable
            || live.ticket == 0
            || (self.original.ticket != 0 && live.ticket != self.original.ticket)
            || Some(live.revision) != self.original.revision.checked_add(1)
        {
            return Some(Step::Close);
        }
        let pages = &mut self.original.pages;
        if page == pages.len() {
            pages.push(self.pages[page].clone());
        } else {
            pages[page].clone_from(&self.pages[page]);
        }
        if *pages != live.pages {
            return Some(Step::Close);
        }
        self.original.ticket = live.ticket;
        self.original.revision = live.revision;
        self.pending = None;
        Some(self.save(now))
    }

    fn save(&mut self, now: f64) -> Step {
        if self.original.ticket == 0 && self.pages.len() == 1 && self.pages[0].is_empty() {
            return Step::Close;
        }
        let Some(page) = self
            .pages
            .iter()
            .enumerate()
            .position(|(i, text)| self.original.pages.get(i) != Some(text))
        else {
            return Step::Close;
        };
        if !self.original.editable || self.pending.is_some() || page >= MAX_PAGES {
            return Step::Stay;
        }
        let mut text = ['\0'; PAGE_LEN];
        for (dest, c) in text.iter_mut().zip(self.pages[page].chars()) {
            *dest = c;
        }
        self.pending = Some((page, now));
        self.retry = false;
        Step::Submit(Command::WriteBook {
            slot: self.slot,
            expected: self.original.ticket,
            revision: self.original.revision,
            page: page as u8,
            text,
        })
    }
}

enum Action {
    None,
    Done,
    Cancel,
    Turn(usize),
    Take,
}

struct Page<'a> {
    text: &'a mut String,
    number: usize,
    count: usize,
    editable: bool,
    stand: bool,
    focus: &'a mut bool,
    status: Option<&'static str>,
    busy: bool,
}

fn page_ui(ctx: &egui::Context, page: Page<'_>) -> Action {
    let nav = pad_ui::navigation(ctx);
    let can_go_back = !page.busy && page.number > 0;
    let can_advance =
        !page.busy && page.number + 1 < if page.editable { MAX_PAGES } else { page.count };
    let turns = ctx.data_mut(|d| d.remove_temp::<(bool, bool)>(egui::Id::new("book_turn")));
    let (back, next, escape) = ctx.input(|i| {
        (
            turns.map_or_else(
                || input::just_pressed(i, Key::PageUp),
                |p| p.0 && (!page.editable || i.key_pressed(Key::PageUp)),
            ) || nav.page < 0,
            turns.map_or_else(
                || input::just_pressed(i, Key::PageDown),
                |p| p.1 && (!page.editable || i.key_pressed(Key::PageDown)),
            ) || nav.page > 0,
            input::just_pressed(i, Key::Escape),
        )
    });
    let mut action = Action::None;
    let title = if page.stand {
        "Lectern"
    } else {
        "Book and Quill"
    };
    super::dialog(ctx, title, 350., |ui| {
        const INK: Color32 = Color32::from_rgb(62, 43, 35);
        const RUST: Color32 = Color32::from_rgb(135, 64, 39);
        egui::Frame::new()
            .inner_margin(12)
            .fill(Color32::from_rgb(251, 232, 186))
            .stroke((2., Color32::from_rgb(158, 103, 64)))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(118.);
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(RUST, format!("Page {} of {}", page.number + 1, page.count));
                    if page.editable {
                        ui.colored_label(
                            INK,
                            format!("  {} / {PAGE_LEN}", page.text.chars().count()),
                        );
                    }
                });
                ui.visuals_mut().widgets.noninteractive.bg_stroke.color =
                    Color32::from_rgb(195, 148, 102);
                ui.separator();
                if page.editable {
                    let id = egui::Id::new(("manuscript", page.number));
                    // The first Area pass only measures disabled widgets.
                    // Request focus on the first interactive pass.
                    if ui.is_enabled() && std::mem::take(page.focus) {
                        // Undo history belongs to this draft alone, even across
                        // two blank books in the same slot or a change of world.
                        ui.data_mut(|d| d.remove::<egui::text_edit::TextEditState>(id));
                        if !nav.active {
                            ui.memory_mut(|m| m.request_focus(id));
                        }
                    }
                    ui.visuals_mut().text_cursor.stroke.color = RUST;
                    ui.add_enabled(
                        !page.busy && !nav.active,
                        egui::TextEdit::multiline(page.text)
                            .id(id)
                            .hint_text(egui::RichText::new("Write here…").color(RUST))
                            .return_key(None)
                            .frame(false)
                            .text_color(INK)
                            .desired_rows(4)
                            .desired_width(f32::INFINITY)
                            .char_limit(PAGE_LEN),
                    );
                    page.text.retain(|c| !c.is_control());
                } else if page.text.is_empty() {
                    ui.colored_label(RUST, "Blank page");
                } else {
                    ui.colored_label(INK, page.text.as_str());
                }
            });
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(can_go_back, egui::Button::new("Previous"))
                .clicked()
                || (back && can_go_back)
            {
                action = Action::Turn(page.number - 1);
            }
            if ui
                .add_enabled(can_advance, egui::Button::new("Next"))
                .clicked()
                || (next && can_advance)
            {
                action = Action::Turn(page.number + 1);
            }
            if page.stand
                && ui
                    .add_enabled(!page.busy, egui::Button::new("Take Book"))
                    .clicked()
            {
                action = Action::Take;
            }
            if ui
                .add_enabled(page.stand || !page.busy, egui::Button::new("Done"))
                .clicked()
            {
                action = Action::Done;
            }
            if page.editable
                && ui
                    .add_enabled(!page.busy, egui::Button::new("Cancel"))
                    .clicked()
            {
                action = Action::Cancel;
            }
        });
        let hint = if page.stand {
            "Everyone sees the same page."
        } else if page.editable {
            "Next adds a page. Done saves all pages."
        } else {
            "Only the author can edit this book."
        };
        ui.colored_label(super::HINT, page.status.unwrap_or(hint));
    });
    if escape && (!page.busy || page.stand) {
        Action::Cancel
    } else {
        action
    }
}

#[cfg(test)]
mod tests;
