use super::*;
#[test]
fn chat_preserves_overflow_cancel_and_a_full_queue_until_retry() {
    let ctx = egui::Context::default();
    let mut chat = Chat {
        open: true,
        ..Default::default()
    };
    let text = "水".repeat(86);
    for events in [vec![], vec![egui::Event::Paste(text.clone())]] {
        let _ = ctx.run(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let _ = chat.field(ui, Role::Solo, &[], 140.);
                });
            },
        );
    }
    assert_eq!(chat.draft, text);
    chat.finish(false, |_| panic!("Invalid draft must stay local"));
    assert!(chat.open);
    assert_eq!(chat.draft, text);
    chat.finish(true, |_| unreachable!());
    assert!(!chat.open && chat.draft.is_empty());
    assert!(chat.sent.is_empty());
    chat.open = true;
    chat.history(1);
    assert_eq!(chat.draft, text);
    chat.draft.pop();
    chat.draft.push('!');
    let expected = chat.draft.clone();
    assert_eq!(expected.len(), 256);
    chat.finish(false, |_| false);
    assert!(chat.open && chat.queue_full);
    assert_eq!(chat.draft, expected);
    chat.finish(false, |line| {
        assert_eq!(line, expected);
        true
    });
    assert!(!chat.open && !chat.queue_full && chat.draft.is_empty());
}

fn key(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

fn frame(ctx: &egui::Context, chat: &mut Chat, events: Vec<Event>) -> Option<bool> {
    let mut result = None;
    let _ = ctx.run(
        egui::RawInput {
            events,
            ..Default::default()
        },
        |ctx| {
            if !chat.open
                && let Some(command) = ctx.input_mut(|i| opening(i, Key::T, Key::Slash))
            {
                chat.open = true;
                if command && chat.draft.is_empty() {
                    chat.draft.push('/');
                }
                chat.focus(ctx);
            }
            if chat.open {
                result = chat.overlay(ctx, Role::Solo, &[]);
            }
        },
    );
    // Avoid creating repeats when simulating another single press.
    ctx.input_mut(|i| i.keys_down.clear());
    result
}

#[test]
fn first_frame_focus_recall_draft_and_completion_without_submission() {
    let ctx = egui::Context::default();
    let mut chat = Chat::default();
    frame(
        &ctx,
        &mut chat,
        vec![
            key(Key::T),
            Event::Text("t".into()),
            Event::Text("Found a cave".into()),
        ],
    );
    assert_eq!(chat.draft, "Found a cave");
    assert!(ctx.memory(|m| m.has_focus(Chat::field_id())));
    assert_eq!(frame(&ctx, &mut chat, vec![key(Key::Enter)]), Some(false));
    chat.finish(false, |_| true);
    chat.blur(&ctx);
    frame(
        &ctx,
        &mut chat,
        vec![
            key(Key::T),
            Event::Text("T".into()),
            Event::Text("t".into()),
        ],
    );
    assert_eq!(chat.draft, "t");
    frame(&ctx, &mut chat, vec![key(Key::ArrowUp)]);
    assert_eq!(chat.draft, "Found a cave");
    frame(&ctx, &mut chat, vec![key(Key::ArrowDown)]);
    assert_eq!(chat.draft, "t");
    assert_eq!(frame(&ctx, &mut chat, vec![key(Key::Escape)]), Some(true));
    chat.cancel(&ctx);
    frame(
        &ctx,
        &mut chat,
        vec![key(Key::Slash), Event::Text("/".into())],
    );
    assert_eq!(chat.draft, "/");
    chat.cancel(&ctx);
    frame(&ctx, &mut chat, vec![key(Key::T), Event::Text("t".into())]);
    assert!(chat.draft.is_empty());
    frame(&ctx, &mut chat, vec![key(Key::ArrowDown)]);
    assert_eq!(chat.draft, "t");
    chat.cancel(&ctx);
    chat.clear();
    chat.history(1);
    assert!(chat.draft.is_empty());
    frame(
        &ctx,
        &mut chat,
        vec![
            key(Key::Slash),
            Event::Text("/".into()),
            Event::Text("he".into()),
        ],
    );
    assert_eq!(chat.draft, "/he");
    assert_eq!(
        frame(&ctx, &mut chat, vec![key(Key::Tab), key(Key::Enter)]),
        None
    );
    assert_eq!(chat.draft, "/help");
    assert_eq!(frame(&ctx, &mut chat, vec![key(Key::Enter)]), Some(false));
}

#[test]
fn remapped_chat_and_shifted_slash_leave_subsequent_input_alone() {
    let ctx = egui::Context::default();
    for (events, chat, command, expected, remaining) in [
        (
            vec![
                Event::WindowFocused(false),
                Event::WindowFocused(true),
                key(Key::T),
            ],
            Key::T,
            Key::Slash,
            Some(false),
            0,
        ),
        (
            vec![
                key(Key::T),
                Event::WindowFocused(false),
                Event::WindowFocused(true),
            ],
            Key::T,
            Key::Slash,
            None,
            3,
        ),
        (
            vec![key(Key::T), Event::Text("t".into())],
            Key::K,
            Key::Slash,
            None,
            2,
        ),
        (
            vec![
                key(Key::K),
                Event::Text("k".into()),
                Event::Text("k".into()),
            ],
            Key::K,
            Key::Slash,
            Some(false),
            1,
        ),
        (
            vec![key(Key::Num7), Event::Text("/".into())],
            Key::K,
            Key::Slash,
            Some(true),
            0,
        ),
        (
            vec![
                Event::Text("w".into()),
                key(Key::W),
                Event::Text("t".into()),
                key(Key::T),
                Event::Text("t".into()),
            ],
            Key::T,
            Key::Slash,
            Some(false),
            1,
        ),
        (
            vec![
                Event::Text("/".into()),
                key(Key::Slash),
                Event::Text("h".into()),
            ],
            Key::T,
            Key::Slash,
            Some(true),
            1,
        ),
        (
            vec![key(Key::Slash), Event::Text("/".into())],
            Key::T,
            Key::K,
            None,
            2,
        ),
        (
            vec![key(Key::K), Event::Text("K".into())],
            Key::T,
            Key::K,
            Some(true),
            0,
        ),
    ] {
        ctx.begin_pass(egui::RawInput {
            events,
            ..Default::default()
        });
        ctx.input_mut(|i| {
            assert_eq!(opening(i, chat, command), expected);
            assert_eq!(i.events.len(), remaining);
            i.keys_down.clear();
        });
        let _ = ctx.end_pass();
    }
}

#[test]
fn composing_enter_does_not_send_and_history_resets_for_a_new_audience() {
    let ctx = egui::Context::default();
    let mut chat = Chat::default();
    frame(&ctx, &mut chat, vec![key(Key::T)]);
    frame(
        &ctx,
        &mut chat,
        vec![
            Event::Ime(ImeEvent::Enabled),
            Event::Ime(ImeEvent::Preedit("水".into())),
        ],
    );
    assert_eq!(
        frame(
            &ctx,
            &mut chat,
            vec![Event::Ime(ImeEvent::Commit("水".into())), key(Key::Enter)]
        ),
        None
    );
    assert_eq!(chat.draft, "水");
    chat.receive(&[commands::GRANTED.into()]);
    assert!(chat.operator);
    for i in 0..=HISTORY {
        chat.receive(&[format!("From Miner: {i}")]);
        chat.draft = format!("/w Miner {i}");
        chat.finish(false, |_| true);
    }
    assert_eq!(chat.lines.len(), HISTORY);
    assert_eq!(chat.sent.len(), HISTORY);
    chat.clear();
    chat.history(-1);
    assert!(
        chat.lines.is_empty() && chat.sent.is_empty() && chat.draft.is_empty() && !chat.operator
    );
    chat.receive(&[
        format!("<Guest> {}", commands::GRANTED),
        format!("[Guest] {}", commands::GRANTED),
    ]);
    assert!(!chat.operator);
}

#[test]
fn invalid_syntax_stays_editable_and_permission_denial_reaches_authority() {
    let ctx = egui::Context::default();
    let mut chat = Chat::default();
    frame(
        &ctx,
        &mut chat,
        vec![
            key(Key::Slash),
            Event::Text("/".into()),
            Event::Text("help list extra".into()),
        ],
    );
    assert_eq!(frame(&ctx, &mut chat, vec![key(Key::Enter)]), None);
    assert!(chat.invalid && chat.open && chat.sent.is_empty());
    assert_eq!(chat.draft, "/help list extra");
    chat.draft = "/time set day".into();
    assert_eq!(frame(&ctx, &mut chat, vec![key(Key::Enter)]), Some(false));
    chat.finish(false, |_| true);
    chat.history(-1);
    assert_eq!(chat.draft, "/time set day");
}

#[test]
fn suggestions_remain_visible_when_the_reopened_chat_has_history() {
    let ctx = egui::Context::default();
    let mut chat = Chat::default();
    chat.receive(&["<Owner> Found a cave".into()]);
    let mut visible = false;
    for frame in 0..5 {
        let result = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(640., 360.),
                )),
                ..Default::default()
            },
            |ctx| {
                chat.open = frame > 1;
                if chat.open {
                    chat.draft = "/he".into();
                    chat.focus(ctx);
                }
                let _ = chat.overlay(ctx, Role::Solo, &[]);
            },
        );
        visible = result.shapes.iter().any(|shape| {
            matches!(&shape.shape, egui::Shape::Text(t)
                if t.galley.text() == "help" && shape.clip_rect.contains(t.visual_bounding_rect().center()))
        });
    }
    assert!(visible);
}
