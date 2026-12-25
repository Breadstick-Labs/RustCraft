//! Use egui's directional focus and accessibility activation. Never move
//! the system pointer or synthesize a click at the last mouse position.
use super::*;
use egui::{Color32, Context, Id, RawInput, vec2};
use std::collections::HashMap;

use crate::game_app::pad_ui::{Navigation, id, target};
#[derive(Default)]
pub(super) struct Focus {
    last: Option<Id>,
    saved: HashMap<Id, Id>,
    direction: Option<Key>,
    next: f64,
    moved: bool,
    restoring: bool,
}

fn direction(frame: Frame) -> Option<Key> {
    let v = frame.walk;
    if frame.held(UP) || frame.hit(UP) {
        Some(Key::ArrowUp)
    } else if frame.held(DOWN) || frame.hit(DOWN) {
        Some(Key::ArrowDown)
    } else if frame.held(LEFT) || frame.hit(LEFT) {
        Some(Key::ArrowLeft)
    } else if frame.held(RIGHT) || frame.hit(RIGHT) {
        Some(Key::ArrowRight)
    } else if v.length() < 0.42 {
        None
    } else if v.x.abs() > v.y.abs() {
        Some(if v.x > 0. {
            Key::ArrowRight
        } else {
            Key::ArrowLeft
        })
    } else {
        Some(if v.y > 0. {
            Key::ArrowUp
        } else {
            Key::ArrowDown
        })
    }
}

impl Focus {
    pub fn begin(&mut self, ctx: &Context, active: bool, changed: bool, screen: Id) {
        if !active {
            if self.last.take().is_some() {
                self.direction = None;
                self.saved.clear();
            }
            ctx.data_mut(|d| d.remove::<Navigation>(id()));
            return;
        }
        self.restoring = changed && self.saved.contains_key(&screen);
        if changed {
            self.direction = None;
            ctx.memory_mut(|m| {
                if let Some(old) = m.focused() {
                    m.surrender_focus(old);
                }
                if let Some(&saved) = self.saved.get(&screen) {
                    m.request_focus(saved);
                }
            });
        }
        self.last = Some(screen);
        ctx.data_mut(|d| {
            d.insert_temp(
                id(),
                Navigation {
                    active: true,
                    ..Default::default()
                },
            )
        });
    }

    fn repeat(&mut self, key: Option<Key>, now: f64) -> Option<Key> {
        let first = self.direction != key;
        self.direction = key;
        if first || now >= self.next {
            self.next = now + if first { 0.36 } else { 0.11 };
            key
        } else {
            None
        }
    }

    pub fn route(
        &mut self,
        ctx: &Context,
        raw: &mut RawInput,
        frame: Frame,
        chat: bool,
        settings: bool,
        inventory: bool,
    ) {
        let focused = target(ctx);
        // Areas and drag-only scroll surfaces are also tab stops in egui.
        // Skip their frames instead of highlighting an entire dialog.
        // A newly measured widget can still report disabled for one pass.
        // Let egui decide which widgets are enabled for focus and activation.
        let valid = focused.as_ref().is_some_and(|r| {
            r.id != r.layer_id.id.with("move")
                && (r.sense.senses_click()
                    || (r.sense.senses_drag() && r.rect.height() < 45. && r.rect.width() > 30.))
        });
        if valid && let Some(screen) = self.last {
            self.saved.insert(screen, focused.as_ref().unwrap().id);
        }
        if frame.hit(B | MENU) {
            tap(raw, Key::Escape, false);
            return;
        }
        if chat {
            if frame.hit(X) {
                tap(raw, Key::Tab, false);
            } else if frame.hit(A) {
                tap(raw, Key::Enter, false);
            } else if let Some(key) = self.repeat(direction(frame), ctx.input(|i| i.time)) {
                tap(raw, key, false);
            }
            return;
        }
        let (time, dt) = ctx.input(|i| (i.time, i.unstable_dt.min(0.1)));
        let key = self.repeat(direction(frame), time);
        let page = i8::from(frame.hit(RT)) - i8::from(frame.hit(LT));
        let section = frame.slot_delta();
        let mut nav = Navigation {
            active: true,
            section,
            page,
            scroll: -frame.look.y * 680. * dt,
            moved: self.moved || key.is_some(),
            ..Default::default()
        };
        self.moved = key.is_some();
        if !inventory {
            nav.scroll -= f32::from(page) * 160.;
        }
        if !valid {
            if !self.restoring {
                nav.initial_focus = true;
                tap(raw, Key::Tab, false);
            }
        } else if frame.hit(A) {
            tap(raw, Key::Enter, false);
        } else if inventory && frame.hit(X | Y) {
            nav.quick = frame.hit(Y);
            nav.split = !nav.quick;
        } else if section != 0 && !inventory && !settings {
            tap(raw, Key::Tab, section < 0);
        } else if let Some(key) = key {
            tap(raw, key, false);
        }
        ctx.data_mut(|d| d.insert_temp(id(), nav));
    }
}

pub(super) fn paint(ctx: &Context, prompt: &str) {
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, id()));
    if let Some(r) = target(ctx)
        && r.id != r.layer_id.id.with("move")
        && r.interact_rect.is_positive()
    {
        painter.rect_stroke(
            r.interact_rect.expand(1.),
            2.,
            (2., Color32::from_rgb(255, 218, 126)),
            egui::StrokeKind::Inside,
        );
    }
    if prompt.is_empty() {
        return;
    }
    let screen = ctx.screen_rect();
    let text = painter.layout_no_wrap(
        prompt.into(),
        egui::FontId::proportional(13.),
        Color32::WHITE,
    );
    let rect = egui::Rect::from_center_size(
        screen.center_bottom() - vec2(0., 12.),
        text.size() + vec2(16., 6.),
    );
    painter.rect_filled(rect, 3., Color32::from_black_alpha(215));
    painter.galley(rect.min + vec2(8., 3.), text, Color32::WHITE);
}

#[test]
fn directional_repeat_has_delay_and_resets_on_direction_change() {
    let mut focus = Focus::default();
    let key = Some(Key::ArrowRight);
    assert_eq!(focus.repeat(key, 0.), key);
    assert_eq!(focus.repeat(key, 0.3), None);
    assert_eq!(focus.repeat(key, 0.37), key);
    assert_eq!(focus.repeat(key, 0.46), None);
    assert_eq!(focus.repeat(key, 0.49), key);
    assert_eq!(
        focus.repeat(Some(Key::ArrowLeft), 0.51),
        Some(Key::ArrowLeft)
    );
    assert_eq!(focus.repeat(None, 0.52), None);
    assert_eq!(focus.repeat(key, 0.53), key);
}

#[test]
fn navigate_activate_and_restore_a_dialog_without_a_pointer() {
    let ctx = Context::default();
    let mut focus = Focus::default();
    let mut render = |screen: u32, pressed: u16| {
        let id = Id::new(screen);
        let mut raw = RawInput::default();
        focus.begin(&ctx, true, focus.last != Some(id), id);
        focus.route(
            &ctx,
            &mut raw,
            Frame {
                pressed,
                ..Default::default()
            },
            false,
            false,
            false,
        );
        let mut selected = None;
        let mut clicked = None;
        let _ = ctx.run(raw, |ctx| {
            egui::Area::new(id).movable(false).show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for label in ["First", "Second"] {
                        let r = ui.button(label);
                        if r.has_focus() {
                            selected = Some(label);
                        }
                        if r.clicked() {
                            clicked = Some(label);
                        }
                    }
                });
            });
        });
        (selected, clicked)
    };
    for _ in 0..6 {
        render(1, 0);
    }
    assert_eq!(render(1, 0), (Some("First"), None));
    render(1, DOWN);
    assert_eq!(render(1, 0), (Some("Second"), None));
    assert_eq!(render(1, A).1, Some("Second"));
    for _ in 0..6 {
        render(2, 0);
    }
    assert_eq!(render(2, 0).0, Some("First"));
    for _ in 0..4 {
        render(1, 0);
    }
    assert_eq!(render(1, 0).0, Some("Second"));
}

#[test]
fn chat_controller_choices_are_separate_from_send_and_cancel() {
    let ctx = Context::default();
    for (pressed, key) in [
        (A, Key::Enter),
        (X, Key::Tab),
        (B, Key::Escape),
        (UP, Key::ArrowUp),
        (DOWN, Key::ArrowDown),
    ] {
        let mut raw = RawInput::default();
        Focus::default().route(
            &ctx,
            &mut raw,
            Frame {
                pressed,
                ..Default::default()
            },
            true,
            false,
            false,
        );
        assert!(
            matches!(&raw.events[..],[Event::Key{key:down,pressed:true,..}, Event::Key{key:up,pressed:false,..}] if *down == key && *up == key)
        );
    }
}
