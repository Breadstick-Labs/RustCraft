//! A book opens a client-side modal. The host still sees
//! Station::Closed and validates every turn, take and individual page edit.
use super::{Desktop, gamepad, input, pad_ui};
use crate::preferences::{Binding, Button};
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
    signing: Option<String>,
    submitted: Option<f64>,
}

#[derive(Debug)]
enum Step {
    Stay,
    Close,
    Submit(Command),
}

// Let Use reach the server when a villager is offering an emerald for
// this blank book. Sneak + Use always keeps the writing gesture.
fn buys_quill(
    life: &rustcraft_survival::life::Life,
    subjects: &[rustcraft_survival::life::ActorView],
    world: &mut rustcraft_voxel::World,
    player: &rustcraft_voxel::player::Player,
    actor: &rustcraft_survival::life::Explorer,
    target: Option<Cell>,
    remote: Option<&rustcraft_survival::life::recovery::VillageView>,
) -> bool {
    let (_, held) = actor.book_hand(player.slot);
    if held != Some(Stack::one(386))
        || player.sneaking
        || actor.mode == rustcraft_survival::progress::Mode::Creative
        || !actor.journey.emerald_market(world.generator())
    {
        return false;
    }
    let Some(e) =
        rustcraft_survival::life::ActorView::villager_target(subjects, world, player, target)
    else {
        return false;
    };
    let local;
    let view = if let Some(view) = remote {
        view
    } else {
        local = life.village_view(player.feet, actor.owner, std::slice::from_ref(e));
        &local
    };
    view.market_offer(e, player.slot, held)
        .is_some_and(|q| !q.sold_out && q.cost == Stack::one(386))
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
        if super::activity::rowing(
            &self.life,
            &self.explorer,
            self.player.feet,
            self.online.playing.then_some(&self.subjects),
        ) {
            return false;
        }
        let (slot, held) = self.explorer.book_hand(self.player.slot);
        let hit = self.aimed_block().map(|h| h.hit);
        let target = hit.map(|(cell @ [x, y, z], _)| (cell, self.world.get(x, y, z)));
        if held.is_some_and(|s| s.id == 386) {
            let p = self.aiming_view();
            if buys_quill(
                &self.life,
                &self.subjects,
                &mut self.world,
                &p,
                &self.explorer,
                target.map(|t| t.0),
                self.online.playing.then_some(&self.remote.village),
            ) {
                return false;
            }
        }
        let Some(book) = Book::open(slot, held, target, self.player.sneaking, &self.book_view())
        else {
            return false;
        };
        if matches!(book, Book::Held(_))
            && !self.player.sneaking
            && let Some(hit) = hit
        {
            let player = self.aiming_view();
            if BookView::foreground_use(
                &self.furnishings,
                &self.subjects,
                &mut self.world,
                &player,
                hit,
            ) {
                return false;
            }
        }
        self.book = Some(book);
        // Consume Use, including any queued meal/bow edges, before a physics
        // step can reinterpret it as placement or the start of a held action.
        self.capture(ctx, false);
        true
    }

    pub(super) fn book_frame(
        &mut self,
        ctx: &egui::Context,
        dt: f32,
        actions: Option<&input::Actions>,
    ) {
        // The opening gesture belongs to play, even when Use shares a frame
        // with a page binding. Forward only fresh actions from an open book.
        let turns = PAGE_ACTIONS.map(|action| {
            self.prefs
                .button(action)
                .filter(|_| actions.is_some_and(|a| a.pressed(action)))
        });
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("book_turn"), turns));
        ctx.input(|i| self.input.suspend(i));
        if self.online.playing {
            self.send_network_input(ctx, input::FrameInput::default());
            return;
        }
        // Pause private worlds during composition. Run the normal tick path
        // to commit edits and to keep a local host responsive for its guests.
        #[cfg(not(target_arch = "wasm32"))]
        let shared = self.sharing();
        #[cfg(target_arch = "wasm32")]
        let shared = false;
        if !shared && matches!(&self.book, Some(Book::Held(d)) if !d.awaiting_commit()) {
            return;
        }
        self.advance_private(ctx, dt, input::FrameInput::default());
    }

    pub(super) fn book_hud(&mut self, ctx: &egui::Context, target: Option<Cell>) -> bool {
        let mut book = self.book.take().unwrap();
        let blocked = input::locked(&self.explorer) || self.explorer.interaction.resting();
        if !blocked {
            let (slot, held) = self.explorer.book_hand(self.player.slot);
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
        // A passive surface behaves like air. Sneak + Use gives the held
        // book priority even at a workstation or a loaded lectern.
        if let Some((cell, block)) = target.filter(|_| !sneaking || held.is_none()) {
            if let Some((_, loaded, _)) = block.lectern_state() {
                if !loaded {
                    return None;
                }
                let reading = view.visible.iter().find(|r| r.at == cell)?.clone();
                return Some(Self::Stand {
                    reading,
                    waiting: None,
                });
            }
            if BookView::block_takes_use(slot, block) {
                return None;
            }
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
            signing: None,
            submitted: None,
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
                if draft.signing.is_some() {
                    return progress.unwrap_or_else(|| draft.sign_panel(ctx, now));
                }
                let editable = draft.original.editable;
                let count = draft.pages.len();
                let action = page_ui(
                    ctx,
                    Page {
                        text: &mut draft.pages[draft.page],
                        signature: draft.original.signature.as_ref(),
                        number: draft.page,
                        count,
                        editable,
                        stand: false,
                        focus: &mut draft.focus,
                        status: if draft.pending.is_some() {
                            Some("Saving pages…")
                        } else if draft.retry {
                            Some("Save unconfirmed. Select Save book to retry.")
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
                    Action::Sign if editable => {
                        draft.signing = Some(String::new());
                        draft.focus = true;
                        Step::Stay
                    }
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
                        signature: reading.signature.as_ref(),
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
                    Action::None | Action::Sign => return Step::Stay,
                };
                *waiting = Some(now);
                Step::Submit(cmd)
            }
        }
    }
}

fn selected(view: &BookView, held: Option<Stack>) -> Option<&Manuscript> {
    let stack = held.filter(|s| matches!(s.id, 386 | 845) && s.valid())?;
    view.held.as_ref().filter(|m| {
        m.ticket == stack.meta
            && (stack.meta == 0 || (stack.id == 845) == m.signature.is_some())
            && (stack.id == 386 || !m.editable)
    })
}

impl Draft {
    // Signing is a separate command after the last page write. A blank
    // book can go straight to that command without a pending page.
    fn awaiting_commit(&self) -> bool {
        self.pending.is_some() || self.submitted.is_some()
    }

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

    fn sign_panel(&mut self, ctx: &egui::Context, now: f64) -> Step {
        if self.submitted.is_some_and(|then| now - then >= 3.) {
            self.submitted = None;
            self.retry = true;
        }
        let busy = self.awaiting_commit();
        let Some(title) = self.signing.as_mut() else {
            return Step::Stay;
        };
        let mut back = false;
        let mut confirm = false;
        super::dialog(ctx, "Sign Book", 350., |ui| {
            let id = egui::Id::new("book_title");
            if ui.is_enabled() && std::mem::take(&mut self.focus) {
                ui.data_mut(|d| d.remove::<egui::text_edit::TextEditState>(id));
                ui.memory_mut(|m| m.request_focus(id));
            }
            let field = ui.add_enabled(
                !busy,
                egui::TextEdit::singleline(title)
                    .id(id)
                    .char_limit(15)
                    .hint_text("Book title")
                    .desired_width(f32::INFINITY),
            );
            title.retain(|c| !c.is_control());
            let length = title.encode_utf16().count();
            ui.label("Signing makes the book read-only for everyone, including you.");
            ui.horizontal_wrapped(|ui| {
                let valid = !title.trim().is_empty() && length <= 15 && !busy;
                confirm = ui
                    .add_enabled(valid, egui::Button::new("Sign and close"))
                    .clicked()
                    || valid
                        && field.lost_focus()
                        && ui.input(|i| input::just_pressed(i, Key::Enter));
                back = ui.add_enabled(!busy, egui::Button::new("Back")).clicked();
            });
            if busy {
                ui.label(if self.pending.is_some() {
                    "Saving pages…"
                } else {
                    "Signing…"
                });
            } else if length > 15 {
                ui.label("Shorten the title to sign.");
            } else if self.retry {
                ui.label("Save unconfirmed. Check the title and try again.");
            }
        });
        if !busy && (back || ctx.input(|i| input::just_pressed(i, Key::Escape))) {
            self.signing = None;
            self.focus = true;
        } else if confirm {
            return self.save(now);
        }
        Step::Stay
    }

    fn sign(&mut self, now: f64) -> Step {
        let Some(name) = self.signing.as_ref() else {
            return Step::Close;
        };
        let name = name.trim();
        if self.submitted.is_some()
            || !self.original.editable
            || name.is_empty()
            || name.encode_utf16().count() > 15
        {
            return Step::Stay;
        }
        let mut title = ['\0'; 15];
        for (to, ch) in title.iter_mut().zip(name.chars()) {
            *to = ch;
        }
        self.retry = false;
        self.submitted = Some(now);
        Step::Submit(Command::SignBook {
            slot: self.slot,
            expected: self.original.ticket,
            revision: self.original.revision,
            title,
        })
    }

    fn save(&mut self, now: f64) -> Step {
        if self.pending.is_some() {
            return Step::Stay;
        }
        if self.original.ticket == 0 && self.pages.len() == 1 && self.pages[0].is_empty() {
            return self.sign(now);
        }
        let Some(page) = self
            .pages
            .iter()
            .enumerate()
            .position(|(i, text)| self.original.pages.get(i) != Some(text))
        else {
            return self.sign(now);
        };
        if !self.original.editable || page >= MAX_PAGES {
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
    Sign,
    Done,
    Cancel,
    Turn(usize),
    Take,
}

struct Page<'a> {
    signature: Option<&'a rustcraft_survival::life::Signature>,
    text: &'a mut String,
    number: usize,
    count: usize,
    editable: bool,
    stand: bool,
    focus: &'a mut bool,
    status: Option<&'static str>,
    busy: bool,
}

const PAGE_ACTIONS: [Binding; 2] = [Binding::BookBack, Binding::BookNext];

fn page_keys(ctx: &egui::Context, editing: bool) -> [bool; 2] {
    let turns = ctx.data_mut(|d| d.remove_temp::<[Option<Button>; 2]>(egui::Id::new("book_turn")));
    // A standalone panel outside the play loop uses the registry defaults.
    let Some(buttons) = turns else {
        return PAGE_ACTIONS.map(|a| match a.default_button() {
            Some(Button::Key(key)) => ctx.input(|i| input::just_pressed(i, key)),
            _ => false,
        });
    };
    // Leave printable keys, editing shortcuts and cursor motion to TextEdit.
    // Function keys and side buttons remain usable while writing.
    buttons.map(|button| match button {
        None => false,
        Some(_) if !editing => true,
        Some(Button::Key(key)) => {
            matches!(key, Key::PageUp | Key::PageDown) || (Key::F1..=Key::F35).contains(&key)
        }
        Some(button @ Button::Mouse(_)) => !button.ui_pointer(),
        _ => false,
    })
}

fn page_ui(ctx: &egui::Context, page: Page<'_>) -> Action {
    let nav = pad_ui::navigation(ctx);
    let can_go_back = !page.busy && page.number > 0;
    let can_advance =
        !page.busy && page.number + 1 < if page.editable { MAX_PAGES } else { page.count };
    let id = egui::Id::new(("manuscript", page.number));
    let editing = page.editable && (*page.focus || ctx.memory(|m| m.has_focus(id)));
    let [back, next] = page_keys(ctx, editing);
    let back = nav.page < 0 || (!nav.active && back);
    let next = nav.page > 0 || (!nav.active && next);
    let escape = ctx.input(|i| input::just_pressed(i, Key::Escape));
    let mut action = Action::None;
    let title = if let Some(signature) = page.signature {
        &signature.title
    } else if page.stand {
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
                if let Some(signature) = page.signature {
                    let edition = match signature.generation {
                        0 => "Original",
                        1 => "Copy",
                        _ => "Copy of a copy",
                    };
                    ui.colored_label(RUST, format!("{} · {}", signature.author, edition));
                }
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
            let finish = if page.editable {
                ui.add_enabled(!page.busy, egui::Button::new("Save book"))
                    .clicked()
            } else {
                crate::survival_ui::menu_icon::close(ui, "Close book")
            };
            if finish {
                action = Action::Done;
            }
            if page.editable
                && ui
                    .add_enabled(!page.busy, egui::Button::new("Sign"))
                    .clicked()
            {
                action = Action::Sign;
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
            "Save book keeps a draft. Sign makes a final edition."
        } else if page.signature.is_some() {
            "Signed books are read-only."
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

#[test]
fn rebound_page_keys_respect_text_entry_and_the_opening_frame() {
    let ctx = egui::Context::default();
    let next = |button: Option<Button>, editing| {
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("book_turn"), [None, button]));
        page_keys(&ctx, editing)
    };
    for key in [Key::J, Key::ArrowLeft, Key::Delete, Key::Space] {
        assert_eq!(next(Some(Button::Key(key)), true), [false, false]);
        assert_eq!(next(Some(Button::Key(key)), false), [false, true]);
    }
    for button in [
        Button::Key(Key::F7),
        Button::Key(Key::PageUp),
        Button::Mouse(egui::PointerButton::Extra1),
    ] {
        assert_eq!(next(Some(button), true), [false, true]);
    }
    ctx.begin_pass(egui::RawInput {
        events: vec![egui::Event::Key {
            key: Key::PageDown,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
        ..Default::default()
    });
    assert_eq!(next(None, true), [false, false]);
    let _ = ctx.end_pass();
}

#[cfg(test)]
mod tests;
