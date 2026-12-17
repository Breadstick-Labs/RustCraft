use super::*;

const SIGN: Cell = [2, 114, 1];

#[test]
fn inscription_keeps_conflicting_drafts_and_times_out_without_repeated_writes() {
    let mut editor = Inscription::default();
    let mut board: [String; 4] = Default::default();
    editor.sync(SIGN, &board, 0.);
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
    editor.sync(SIGN, &board, 3.1);
    assert!(editor.retry);
    assert!(editor.next(&board, 3.1, false).is_none());
    board[0] = "New".into();
    board[1] = "New row".into();
    editor.sync(SIGN, &board, 4.);
    editor.finishing = true;
    assert!(editor.next(&board, 4., true).is_none());
    assert_eq!(editor.draft[0], "水".repeat(15));
    assert_eq!(editor.draft[1], board[1]);
    editor.reset();
    editor.sync(SIGN, &board, 5.);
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
                cmd = cmd.or_else(|| editor.panel(ctx, SIGN, marks));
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
    let (cmd, _) = frame(click(labels["Done"]), &marks);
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
                cmd = cmd.or_else(|| editor.panel(ctx, SIGN, marks));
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
