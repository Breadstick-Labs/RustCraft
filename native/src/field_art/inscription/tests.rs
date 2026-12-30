use super::*;

const SIGN: Cell = [2, 114, 1];

#[test]
fn inscription_keeps_conflicting_drafts_and_times_out_without_repeated_writes() {
    let mut editor = Inscription::default();
    let mut board: [String; 4] = Default::default();
    editor.sync(SIGN, false, &board, 0.);
    for invalid in ["water\t".to_owned(), "水".repeat(16)] {
        editor.draft[0].clone_from(&invalid);
        assert!(editor.next(&board, 0., true).is_none());
        assert_eq!(editor.draft[0], invalid);
    }
    editor.draft[0] = "水".repeat(15);
    let Some(Command::EditSign {
        row: 0,
        text: chars,
        expected,
    }) = editor.next(&board, 0., true)
    else {
        panic!()
    };
    assert_eq!(chars, ['水'; 15]);
    assert_eq!(expected, ['\0'; 15]);
    editor.sync(SIGN, false, &board, 3.1);
    assert!(editor.retry);
    assert!(editor.next(&board, 3.1, false).is_none());
    board[0] = "New".into();
    board[1] = "New row".into();
    editor.sync(SIGN, false, &board, 4.);
    editor.finishing = true;
    assert!(editor.next(&board, 4., true).is_none());
    assert_eq!(editor.draft[0], "水".repeat(15));
    assert_eq!(editor.draft[1], board[1]);
    editor.reset();
    editor.sync(SIGN, false, &board, 5.);
    assert_eq!(editor.draft, board);
    assert!(editor.next(&board, 5., false).is_none());
}

#[test]
fn inscription_done_waits_for_both_lines_before_close() {
    let mut editor = Inscription::default();
    let ctx = egui::Context::default();
    let mut marks = Furnishings::default();
    let mut frame = |events: Vec<egui::Event>, marks: &Furnishings| {
        let mut cmd = None;
        let mut labels = std::collections::HashMap::new();
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(390., 420.),
                )),
                events,
                ..Default::default()
            },
            |ctx| {
                cmd = cmd.or_else(|| editor.panel(ctx, SIGN, false, false, marks));
            },
        );
        for shape in output.shapes {
            if let egui::Shape::Text(text) = shape.shape {
                labels.insert(
                    text.galley.text().to_owned(),
                    text.pos + text.galley.size() * 0.5,
                );
            }
        }
        (cmd, labels)
    };
    let click = |p: egui::Pos2| {
        vec![
            egui::Event::PointerMoved(p),
            egui::Event::PointerButton {
                pos: p,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            },
            egui::Event::PointerButton {
                pos: p,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            },
        ]
    };
    for _ in 0..4 {
        frame(vec![], &marks);
    }
    for (i, word) in ["Port", "水"].into_iter().enumerate() {
        ctx.memory_mut(|m| m.request_focus(egui::Id::new(("sign_line", SIGN, i))));
        assert!(
            frame(vec![egui::Event::Text(word.into())], &marks)
                .0
                .is_none()
        );
        let (_, labels) = frame(vec![], &marks);
        if i == 0 {
            assert!(frame(click(labels["Line 2"]), &marks).0.is_none());
        }
    }
    let (_, labels) = frame(vec![], &marks);
    let (cmd, _) = frame(click(labels["Save all"]), &marks);
    let Some(Command::EditSign {
        row: 0, text: line, ..
    }) = cmd
    else {
        panic!("{cmd:?} {labels:?}")
    };
    assert_eq!(&line[..4], &['P', 'o', 'r', 't']);
    assert!(frame(vec![], &marks).0.is_none());
    marks.signs.entry(SIGN).or_default()[0] = "Port".into();
    let Some(Command::EditSign {
        row: 1, text: line, ..
    }) = frame(vec![], &marks).0
    else {
        panic!()
    };
    assert_eq!(line[0], '水');
    assert!(frame(vec![], &marks).0.is_none());
    marks.signs.get_mut(&SIGN).unwrap()[1] = "水".into();
    assert!(matches!(frame(vec![], &marks).0, Some(Command::Close)));
    assert!(frame(vec![], &marks).0.is_none());
}

#[test]
fn inscription_escape_keeps_unsaved_text_and_enter_only_commits_one_line() {
    let ctx = egui::Context::default();
    let mut editor = Inscription::default();
    let mut marks = Furnishings::default();
    let key = |key| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    };
    let frame = |editor: &mut Inscription, marks: &Furnishings, events| {
        let mut cmd = None;
        let _ = ctx.run(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                cmd = cmd.or_else(|| editor.panel(ctx, SIGN, false, false, marks));
            },
        );
        cmd
    };
    frame(&mut editor, &marks, vec![]);
    ctx.memory_mut(|m| m.request_focus(egui::Id::new(("sign_line", SIGN, 0usize))));
    frame(&mut editor, &marks, vec![egui::Event::Text("港".into())]);
    assert!(frame(&mut editor, &marks, vec![key(Key::Escape)]).is_none());
    assert!(editor.confirm_discard);
    assert_eq!(editor.draft[0], "港");
    ctx.memory_mut(|m| m.request_focus(egui::Id::new(("sign_line", SIGN, 0usize))));
    let Some(Command::EditSign {
        row: 0, text: line, ..
    }) = frame(&mut editor, &marks, vec![key(Key::Enter)])
    else {
        panic!()
    };
    assert_eq!(line[0], '港');
    marks.signs.entry(SIGN).or_default()[0] = "港".into();
    assert!(frame(&mut editor, &marks, vec![]).is_none());
    assert!(matches!(
        frame(&mut editor, &marks, vec![key(Key::Escape)]),
        Some(Command::Close)
    ));
}

#[test]
fn reopening_on_the_other_face_has_no_stale_draft_or_pending_write() {
    let mut editor = Inscription::default();
    let mut front: [String; 4] = Default::default();
    front[1] = "Front".into();
    let mut rear: [String; 4] = Default::default();
    rear[1] = "Reverse".into();
    editor.sync(SIGN, false, &front, 0.);
    editor.draft[0] = "West".into();
    assert!(matches!(
        editor.next(&front, 0., true),
        Some(Command::EditSign { .. })
    ));
    editor.sync(SIGN, true, &rear, 0.2);
    assert_eq!(editor.draft, rear);
    assert_eq!(editor.original, rear);
    assert!(editor.pending.is_none());
    assert!(editor.next(&rear, 4., true).is_none());
    editor.sync(SIGN, false, &front, 5.);
    assert_eq!(editor.draft, front);
}

#[test]
fn compact_editor_keeps_both_faces_and_narrow_width_feedback_visible() {
    for size in [egui::vec2(320., 480.), egui::vec2(420., 320.)] {
        for back in [false, true] {
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
            let ctx = egui::Context::default();
            let mut editor = Inscription::default();
            let marks = Furnishings {
                signs: serde_json::from_value(serde_json::json!([[SIGN,{
                    "front":["Front", "Needles","!.,:!.,:!.,:!!!","Harbor"],
                    "back":["Back", "Heading","!.,:!.,:!.,:!!!","Return"],
                    "dyes":[4,15]
                }]]))
                .unwrap(),
                ..Furnishings::default()
            };
            let frame = |editor: &mut Inscription| {
                let mut readable = std::collections::HashSet::new();
                for _ in 0..4 {
                    readable.clear();
                    let output = ctx.run(
                        egui::RawInput {
                            screen_rect: Some(screen),
                            ..Default::default()
                        },
                        |ctx| {
                            assert!(editor.panel(ctx, SIGN, back, true, &marks).is_none());
                        },
                    );
                    for shape in output.shapes {
                        if let egui::Shape::Text(text) = shape.shape {
                            let rect = text.visual_bounding_rect();
                            if screen.contains_rect(rect)
                                && shape.clip_rect.expand(1.).contains_rect(rect)
                            {
                                readable.insert(text.galley.text().to_owned());
                            }
                        }
                    }
                }
                readable
            };
            let shown = frame(&mut editor);
            for key in [
                "Line 1",
                "Line 4",
                "Save line",
                "Save all",
                if back {
                    "Back of hanging sign"
                } else {
                    "Edit hanging sign"
                },
            ] {
                assert!(shown.contains(key), "{size:?} {key} {shown:?}");
            }
            if size.y > 400. {
                for key in [
                    if back { "Back" } else { "Front" },
                    "!.,:!.,:!.,:!!!",
                    if back { "Return" } else { "Harbor" },
                ] {
                    assert!(shown.contains(key), "{size:?} {key} {shown:?}");
                }
            }
            editor.draft[0] = "ABCDEFGH..!水".to_owned();
            let shown = frame(&mut editor);
            assert!(
                shown.contains("Shorten this line to fit the hanging sign."),
                "{size:?} {shown:?}"
            );
            let lines = marks.signs.face(&SIGN, back).unwrap();
            assert!(editor.next(lines, 4., true).is_none());
            assert_eq!(editor.draft[0], "ABCDEFGH..!水");
            editor.draft[0] = "ABCDEFGH..!!".to_owned();
            let Some(Command::EditSign {
                row: 0,
                text,
                expected,
            }) = editor.next(lines, 5., true)
            else {
                panic!()
            };
            assert!(
                text.into_iter()
                    .take_while(|c| *c != '\0')
                    .eq(editor.draft[0].chars())
            );
            assert!(
                expected
                    .into_iter()
                    .take_while(|c| *c != '\0')
                    .eq(lines[0].chars())
            );
        }
    }
}
