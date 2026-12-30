use super::*;
use egui::{Context, Event, Pos2, RawInput};
use rustcraft_survival::life::{Aim, Explorer, Life};
use rustcraft_voxel::{World, player::Player};
use std::collections::HashMap;

const DESK: Cell = [15, 116, 0];
const AIM: Aim = Aim {
    feet: [15.5, 115., 3.5],
    direction: [0., 0., -1.],
    slot: 0,
    hit: Some((DESK, [15, 116, 1])),
    can_place: false,
};

fn click(pos: Pos2) -> Vec<Event> {
    let mut events = vec![Event::PointerMoved(pos)];
    for pressed in [true, false] {
        events.push(Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        });
    }
    events
}

fn key(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    }
}

fn draw(
    ctx: &Context,
    book: &mut Book,
    view: &BookView,
    events: Vec<Event>,
) -> (Step, HashMap<String, Pos2>) {
    let mut step = Step::Stay;
    let out = ctx.run(
        RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                Pos2::ZERO,
                egui::vec2(375., 480.),
            )),
            events,
            ..Default::default()
        },
        |ctx| {
            if matches!(step, Step::Stay) {
                step = book.panel(
                    ctx,
                    0,
                    view.held.as_ref().map(|h| Stack {
                        meta: h.ticket,
                        ..Stack::one(386)
                    }),
                    Some(DESK),
                    view,
                );
            }
        },
    );
    let mut labels = HashMap::new();
    for shape in out.shapes {
        if let egui::Shape::Text(t) = shape.shape {
            labels.insert(t.galley.text().to_owned(), t.pos + t.galley.size() * 0.5);
        }
    }
    (step, labels)
}

#[test]
fn compose_two_pages_insert_read_turn_and_take_via_the_play_queue() {
    let ctx = Context::default();
    let mut world = World::new(33);
    world.set(15, 115, 0, Block::Stone);
    world.set(15, 116, 0, Block::Lectern);
    let mut player = Player::new(33);
    player.feet = AIM.feet;
    let mut life = Life::default();
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = Some(Stack::one(386));
    let mut queue = input::PlayInput::default();
    let mut apply = |step: Step| {
        let Step::Submit(cmd) = step else {
            panic!("{step:?}")
        };
        queue.inventory_action(cmd);
        life.act(&mut world, &mut actor, AIM, false, queue.next_command());
        assert!(queue.next_command().is_none());
        life.book_view(&actor, &player)
    };
    let mut held = BookView {
        held: Some(Manuscript {
            editable: true,
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut editor = Book::open(0, Some(Stack::one(386)), None, false, &held).unwrap();
    for _ in 0..4 {
        draw(&ctx, &mut editor, &held, vec![]);
    }
    assert!(ctx.wants_keyboard_input());
    draw(&ctx, &mut editor, &held, vec![Event::Text("Port".into())]);
    draw(&ctx, &mut editor, &held, vec![key(Key::PageDown)]);
    draw(&ctx, &mut editor, &held, vec![]);
    let (_, labels) = draw(
        &ctx,
        &mut editor,
        &held,
        vec![Event::Paste("水".repeat(40))],
    );
    assert!(labels.contains_key("Page 2 of 2"), "{labels:?}");
    let (step, _) = draw(&ctx, &mut editor, &held, click(labels["Save book"]));
    assert!(
        matches!(
            step,
            Step::Submit(Command::WriteBook {
                expected: 0,
                revision: 0,
                page: 0,
                ..
            })
        ),
        "{step:?}"
    );
    assert!(matches!(
        draw(&ctx, &mut editor, &held, vec![]).0,
        Step::Stay
    ));
    held = apply(step);
    let id = held.held.as_ref().unwrap().ticket;
    let (step, _) = draw(&ctx, &mut editor, &held, vec![]);
    assert!(
        matches!(step,Step::Submit(Command::WriteBook {expected,revision:1,page:1,..}) if expected==id)
    );
    held = apply(step);
    assert!(matches!(
        draw(&ctx, &mut editor, &held, vec![]).0,
        Step::Close
    ));
    assert_eq!(
        held.held.as_ref().unwrap().pages,
        ["Port".to_owned(), "水".repeat(32)]
    );
    let stack = Some(Stack {
        meta: id,
        ..Stack::one(386)
    });
    assert!(Book::open(0, stack, Some((DESK, Block::Lectern)), false, &held).is_none());
    let stand = apply(Step::Submit(Command::Use));
    let expected = stand.visible[0].ticket;
    let mut reader = Book::open(
        0,
        None,
        Some((DESK, Block::lectern(0, true, false))),
        false,
        &stand,
    )
    .unwrap();
    for _ in 0..4 {
        draw(&ctx, &mut reader, &stand, vec![]);
    }
    let (_, labels) = draw(&ctx, &mut reader, &stand, vec![]);
    assert!(labels.contains_key("Port"));
    let (turn, _) = draw(&ctx, &mut reader, &stand, click(labels["Next"]));
    assert!(
        matches!(turn,Step::Submit(Command::TurnPage { at:DESK, expected:e, from:0,to:1 }) if e==expected)
    );
    let stand = apply(turn);
    assert_eq!(stand.visible[0].text, "水".repeat(32));
    draw(&ctx, &mut reader, &stand, vec![]);
    let (_, labels) = draw(&ctx, &mut reader, &stand, vec![]);
    let (take, _) = draw(&ctx, &mut reader, &stand, click(labels["Take Book"]));
    assert!(matches!(take,Step::Submit(Command::TakeBook { at:DESK, expected:e }) if e==expected));
    let empty = apply(take);
    assert!(empty.visible.is_empty());
    assert!(matches!(
        draw(&ctx, &mut reader, &empty, vec![]).0,
        Step::Close
    ));
    assert_eq!(actor.pack.items.belt[0], stack);
}

fn authored() -> BookView {
    BookView {
        held: Some(Manuscript {
            ticket: 8,
            revision: 2,
            editable: true,
            pages: vec!["Alpha".into(), "Beta".into()],
        }),
        ..Default::default()
    }
}

#[test]
fn pending_edits_never_rebase_onto_another_book_or_unexpected_revision() {
    let view = authored();
    let stack = Some(Stack {
        meta: 8,
        ..Stack::one(386)
    });
    let draft = || {
        let Book::Held(mut d) =
            Book::open(0, stack, Some((DESK, Block::Lectern)), true, &view).unwrap()
        else {
            panic!()
        };
        d.pages[0] = "Changed".into();
        d.pages[1] = "Later".into();
        assert!(matches!(
            d.save(1.),
            Step::Submit(Command::WriteBook {
                slot: 0,
                expected: 8,
                revision: 2,
                page: 0,
                ..
            })
        ));
        d
    };
    let mut live = view.held.clone().unwrap();
    let mut slow = draft();
    assert!(slow.sync(&live, 3.9).is_none());
    assert!(slow.pending.is_some());
    assert!(slow.sync(&live, 4.1).is_none());
    assert!(slow.retry && slow.pending.is_none());
    assert_eq!(slow.pages[1], "Later");
    live.pages[0] = "Changed".into();
    live.revision = 3;
    live.ticket = 12;
    assert!(matches!(draft().sync(&live, 2.), Some(Step::Close)));
    live.ticket = 8;
    live.revision = 4;
    assert!(matches!(draft().sync(&live, 2.), Some(Step::Close)));
    live.revision = 3;
    live.pages[1] = "Other".into();
    assert!(matches!(draft().sync(&live, 2.), Some(Step::Close)));
}

#[test]
fn stale_lectern_and_crosshair_changes_close_before_input_and_other_readers_turn_live() {
    let ctx = Context::default();
    let mut view = BookView {
        visible: vec![Reading {
            at: DESK,
            ticket: 4,
            page: 0,
            pages: 3,
            text: "Port".into(),
        }],
        ..Default::default()
    };
    let mut book = Book::open(
        0,
        None,
        Some((DESK, Block::lectern(1, true, false))),
        false,
        &view,
    )
    .unwrap();
    for _ in 0..3 {
        draw(&ctx, &mut book, &view, vec![]);
    }
    view.visible[0].page = 1;
    view.visible[0].text = "River".into();
    let (step, labels) = draw(&ctx, &mut book, &view, vec![key(Key::PageDown)]);
    assert!(labels.contains_key("River") && matches!(step, Step::Stay));
    assert!(matches!(
        book.panel(&ctx, 0, None, None, &view),
        Step::Close
    ));
    view.visible[0].ticket = 12;
    let (step, _) = draw(&ctx, &mut book, &view, click(labels["Take Book"]));
    assert!(matches!(step, Step::Close));
}

#[test]
fn only_the_author_can_edit_and_page_one_hundred_is_the_last() {
    let ctx = Context::default();
    let mut view = authored();
    let stack = Some(Stack {
        meta: 8,
        ..Stack::one(386)
    });
    view.held.as_mut().unwrap().editable = false;
    let mut book = Book::open(0, stack, None, false, &view).unwrap();
    for _ in 0..3 {
        draw(&ctx, &mut book, &view, vec![]);
    }
    ctx.data_mut(|d| {
        d.insert_temp(
            pad_ui::id(),
            pad_ui::Navigation {
                active: true,
                page: 1,
                ..Default::default()
            },
        )
    });
    draw(
        &ctx,
        &mut book,
        &view,
        vec![Event::Text("Overwrite".into())],
    );
    let (_, labels) = draw(&ctx, &mut book, &view, vec![]);
    assert!(labels.contains_key("Beta"));
    assert!(!labels.contains_key("Take Book"));
    assert!(matches!(
        draw(&ctx, &mut book, &view, vec![key(Key::Escape)]).0,
        Step::Close
    ));
    view.held.as_mut().unwrap().editable = true;
    view.held.as_mut().unwrap().pages.resize(100, String::new());
    let mut book = Book::open(0, stack, None, false, &view).unwrap();
    let Book::Held(d) = &mut book else { panic!() };
    d.page = 99;
    draw(&ctx, &mut book, &view, vec![]);
    let Book::Held(d) = &book else { panic!() };
    assert_eq!(d.pages.len(), 100);
    assert_eq!(d.page, 99);
    assert!(matches!(
        book.panel(&ctx, 1, stack, None, &view),
        Step::Close
    ));
}

#[test]
fn typing_and_escape_never_move_attack_change_slots_or_drop_items_after_close() {
    let ctx = Context::default();
    let view = authored();
    let stack = Some(Stack {
        meta: 8,
        ..Stack::one(386)
    });
    let mut book = Book::open(0, stack, None, false, &view).unwrap();
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = stack;
    let mut input = input::PlayInput::default();
    let prefs = crate::preferences::Preferences::default();
    let use_press = Event::PointerButton {
        pos: Pos2::ZERO,
        button: egui::PointerButton::Secondary,
        pressed: true,
        modifiers: Default::default(),
    };
    ctx.begin_pass(RawInput {
        events: vec![use_press],
        ..Default::default()
    });
    ctx.input(|i| {
        let frame = input.sample(i, &prefs, &mut actor, 0);
        assert_eq!(frame.edit, Some(input::EditIntent::Use));
        input.suspend(i);
    });
    let _ = ctx.end_pass();
    assert!(input.next_command().is_none());
    for _ in 0..3 {
        draw(&ctx, &mut book, &view, vec![]);
    }
    ctx.begin_pass(RawInput {
        events: vec![
            key(Key::W),
            key(Key::Q),
            key(Key::Space),
            key(Key::Num5),
            key(Key::E),
            key(Key::T),
            Event::Text("wq 5et".into()),
        ],
        ..Default::default()
    });
    ctx.input(|i| input.suspend(i));
    assert!(matches!(
        book.panel(&ctx, 0, stack, None, &view),
        Step::Stay
    ));
    let _ = ctx.end_pass();
    let Book::Held(d) = &book else { panic!() };
    assert!(d.pages[0].contains("wq 5et"));
    assert!(matches!(
        draw(&ctx, &mut book, &view, vec![key(Key::Escape)]).0,
        Step::Close
    ));
    ctx.begin_pass(Default::default());
    let frame = ctx.input(|i| input.sample(i, &prefs, &mut actor, 0));
    let _ = ctx.end_pass();
    assert!(frame.slot.is_none() && frame.edit.is_none() && !frame.jump);
    assert_eq!(frame.walk, glam::Vec2::ZERO);
    assert!(input.next_command().is_none());
}

#[test]
fn only_a_blank_book_at_an_open_quill_request_defers_writing() {
    use rustcraft_survival::life::{
        Body, Creature,
        recovery::VillageView,
        villagers::{Origin, Outfit, Profession},
    };
    let mut world = World::new(39);
    for z in 6..=8 {
        for y in 116..=117 {
            world.set(8, y, z, Block::Air);
        }
    }
    let mut life = Life::default();
    life.entity([8.5, 116., 6.5], Body::Creature(Creature::Villager), 20);
    life.entities[0].form = rustcraft_survival::life::Form::Villager {
        outfit: Outfit {
            origin: Origin::Plains,
            profession: Profession::Librarian,
        },
        exhausted: false,
    };
    let stock = |sold_out: u16| VillageView {
        farmers: vec![
            serde_json::from_value(serde_json::json!({"id":1,"level":4,"sold_out":sold_out}))
                .unwrap(),
        ],
        ..Default::default()
    };
    let mut player = Player::new(39);
    player.feet = [8.5, 116., 8.5];
    player.yaw = 0.;
    player.pitch = -0.22;
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = Some(Stack::one(386));
    let mut accepts = |p: &Player, a: &Explorer, n| {
        buys_quill(
            &life,
            &life.visible(p.feet),
            &mut world,
            p,
            a,
            None,
            Some(&stock(n)),
        )
    };
    assert!(accepts(&player, &actor, 0));
    assert!(!accepts(&player, &actor, 1 << 9));
    player.sneaking = true;
    assert!(!accepts(&player, &actor, 0));
    player.sneaking = false;
    actor.pack.items.belt[0].as_mut().unwrap().meta = 4;
    assert!(!accepts(&player, &actor, 0));
    actor.pack.items.belt[0] = Some(Stack::one(386));
    player.yaw = std::f32::consts::PI;
    assert!(!accepts(&player, &actor, 0));
}
