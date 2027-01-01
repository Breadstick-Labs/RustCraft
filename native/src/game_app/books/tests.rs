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
                        ..Stack::one(if h.signature.is_some() { 845 } else { 386 })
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
            signature: None,
            revision: 2,
            editable: true,
            pages: vec!["Alpha".into(), "Beta".into()],
        }),
        ..Default::default()
    }
}

#[test]
fn held_books_open_over_passive_surfaces_and_leave_interactions_for_the_host() {
    let mut actor = Explorer::default();
    for id in [386, 845] {
        let mut view = authored();
        if id == 845 {
            let book = view.held.as_mut().unwrap();
            book.editable = false;
            book.signature = Some(rustcraft_survival::life::Signature {
                title: "Log".into(),
                author: "Alex".into(),
                generation: 0,
            });
        }
        view.visible.push(Reading {
            at: DESK,
            ticket: 9,
            signature: None,
            page: 0,
            pages: 1,
            text: "Stand".into(),
        });
        for offhand in [false, true] {
            let stack = Stack::checked(id, 8, 1).unwrap();
            actor.pack.items.belt[3] = (!offhand).then_some(stack);
            actor.gear.offhand = offhand.then_some(stack);
            let (slot, held) = actor.book_hand(3);
            let open = |block, sneak| Book::open(slot, held, Some((DESK, block)), sneak, &view);
            for surface in [
                Block::Stone,
                Block::Grass,
                Block::Glass,
                Block::Bookshelf,
                Block::composter(3),
            ] {
                assert!(
                    matches!(open(surface, false), Some(Book::Held(d)) if usize::from(d.slot) == slot && d.original.editable == (id == 386)),
                    "{surface:?}"
                );
            }
            for target in [
                Block::CraftingTable,
                Block::Furnace,
                Block::Chest,
                Block::Barrel,
                Block::BrewingStand,
                Block::Hopper,
                Block::Anvil,
                Block::StandingSign,
                Block::OakButton,
                Block::WoodDoor,
                Block::Lever,
                Block::NoteBlock,
                Block::composter(8),
                Block::chiseled_bookshelf(0, 0),
                Block::wood_shelf(0, 0, 0, false),
                Block::decorated_pot(0, false, false),
                Block::Lectern,
            ] {
                assert!(open(target, false).is_none(), "{target:?}");
                assert!(
                    matches!(open(target, true), Some(Book::Held(_))),
                    "{target:?}"
                );
            }
            let lit = Block::Candle.with_candles(1, true, false).unwrap();
            assert_eq!(open(lit, false).is_none(), offhand);
            let loaded = Block::lectern(0, true, false);
            assert!(
                matches!(open(loaded, false), Some(Book::Stand { reading, .. }) if reading.ticket == 9)
            );
            assert!(matches!(open(loaded, true), Some(Book::Held(_))));
            assert!(Book::open(slot, held, Some(([16, 116, 0], loaded)), false, &view).is_none());
        }
    }
}

#[test]
fn a_display_or_nearer_subject_keeps_use_but_cover_and_range_clip_the_ray() {
    use rustcraft_survival::{
        furnishings::{Furnishings, ItemFrame},
        life::{ActorView, Body, Creature, Form},
    };
    use rustcraft_voxel::vehicles::VehicleKind;
    let mut world = World::new(33);
    let mut player = Player::new(33);
    player.feet = AIM.feet;
    player.yaw = 0.;
    player.pitch = 0.;
    for z in -3..=3 {
        world.set(15, 116, z, Block::Air);
    }
    world.set(15, 116, 0, Block::Stone);
    let hit = AIM.hit.unwrap();
    assert_eq!(player.target(&mut world).unwrap().cell.to_array(), hit.0);
    let mut decor = Furnishings::default();
    assert!(!BookView::foreground_use(
        &decor,
        &[],
        &mut world,
        &player,
        Some(hit)
    ));
    decor.frames.insert(
        hit.1,
        ItemFrame {
            normal: [0, 0, 1],
            glow: false,
            item: None,
            rotation: 0,
        },
    );
    assert!(BookView::foreground_use(
        &decor,
        &[],
        &mut world,
        &player,
        Some(hit)
    ));
    decor.frames.get_mut(&hit.1).unwrap().normal = [1, 0, 0];
    assert!(!BookView::foreground_use(
        &decor,
        &[],
        &mut world,
        &player,
        Some(hit)
    ));
    for (body, y) in [
        (Body::Creature(Creature::Villager), 115.),
        (Body::Creature(Creature::Horse), player.eye().y - 0.9),
        (
            Body::Vehicle(VehicleKind::ChestCart, 0.),
            player.eye().y - 0.32,
        ),
    ] {
        let subject = |z| ActorView::staged(1, [15.5, y, z], body, Form::Natural);
        assert!(BookView::foreground_use(
            &decor,
            &[subject(1.5)],
            &mut world,
            &player,
            Some(hit)
        ));
        assert!(!BookView::foreground_use(
            &decor,
            &[subject(-0.5)],
            &mut world,
            &player,
            Some(hit)
        ));
        // With the wall removed, the same body is reachable without a
        // backing block. Empty air and distant subjects still open the book.
        world.set(15, 116, 0, Block::Air);
        assert!(player.target(&mut world).is_none());
        assert!(BookView::foreground_use(
            &decor,
            &[subject(-0.5)],
            &mut world,
            &player,
            None
        ));
        assert!(!BookView::foreground_use(
            &decor,
            &[subject(-3.)],
            &mut world,
            &player,
            None
        ));
        world.set(15, 116, 0, Block::Stone);
    }
    world.set(15, 116, 0, Block::Air);
    assert!(!BookView::foreground_use(
        &decor,
        &[],
        &mut world,
        &player,
        None
    ));
    world.set(15, 116, -2, Block::Stone);
    player.feet[2] = 3.9;
    let far = ([15, 116, -2], [15, 116, -1]);
    assert_eq!(player.target(&mut world).unwrap().cell.to_array(), far.0);
    // In front of the wall at z=-1, but outside the four-block mob reach.
    let out_of_reach = ActorView::staged(
        1,
        [15.5, 115., -0.65],
        Body::Creature(Creature::Villager),
        Form::Natural,
    );
    assert!(!BookView::foreground_use(
        &decor,
        &[out_of_reach],
        &mut world,
        &player,
        Some(far)
    ));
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
            signature: None,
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
    actor.gear.offhand = actor.pack.items.belt[0].take();
    assert!(accepts(&player, &actor, 0));
    assert!(!accepts(&player, &actor, 1 << 9));
    actor.pack.items.belt[0] = Some(Stack::one(4));
    assert!(!accepts(&player, &actor, 0));
    actor.pack.items.belt[0] = None;
    player.sneaking = true;
    assert!(!accepts(&player, &actor, 0));
    actor.pack.items.belt[0] = actor.gear.offhand.take();
    assert!(!accepts(&player, &actor, 0));
    player.sneaking = false;
    actor.pack.items.belt[0].as_mut().unwrap().meta = 4;
    assert!(!accepts(&player, &actor, 0));
    actor.pack.items.belt[0] = Some(Stack::one(386));
    player.yaw = std::f32::consts::PI;
    assert!(!accepts(&player, &actor, 0));
}

#[test]
fn signing_waits_for_each_page_and_sends_no_client_author() {
    let held = BookView {
        held: Some(Manuscript {
            editable: true,
            ..Default::default()
        }),
        ..Default::default()
    };
    let Some(Book::Held(mut draft)) = Book::open(0, Some(Stack::one(386)), None, false, &held)
    else {
        panic!()
    };
    draft.pages = vec!["Page 1".into(), "Page 2".into()];
    draft.signing = Some(" Tide ".into());
    assert!(matches!(
        draft.save(1.),
        Step::Submit(Command::WriteBook {
            page: 0,
            expected: 0,
            ..
        })
    ));
    assert!(draft.awaiting_commit());
    assert!(matches!(draft.save(1.1), Step::Stay));
    let mut live = Manuscript {
        editable: true,
        ticket: 8,
        revision: 1,
        pages: vec!["Page 1".into()],
        ..Default::default()
    };
    assert!(matches!(
        draft.sync(&live, 2.),
        Some(Step::Submit(Command::WriteBook {
            page: 1,
            expected: 8,
            revision: 1,
            ..
        }))
    ));
    live.revision = 2;
    live.pages.push("Page 2".into());
    let Some(Step::Submit(Command::SignBook {
        expected: 8,
        revision: 2,
        title,
        slot: 0,
    })) = draft.sync(&live, 3.)
    else {
        panic!()
    };
    assert_eq!(title[..4], ['T', 'i', 'd', 'e']);
    assert!(title[4..].iter().all(|&c| c == '\0'));
    assert!(draft.pending.is_none() && draft.awaiting_commit());
    assert!(matches!(draft.save(3.1), Step::Stay));
    live.editable = false;
    live.revision += 1;
    live.signature = Some(rustcraft_survival::life::Signature {
        title: "Tide".into(),
        author: "Alex".into(),
        generation: 0,
    });
    assert!(matches!(draft.sync(&live, 4.), Some(Step::Close)));
    let v = BookView {
        held: Some(live),
        ..Default::default()
    };
    let sealed = Stack::checked(845, 8, 1);
    assert!(selected(&v, Stack::checked(386, 8, 1)).is_none());
    let mut reader = Book::open(0, sealed, None, false, &v).unwrap();
    let ctx = Context::default();
    for _ in 0..3 {
        draw(&ctx, &mut reader, &v, vec![]);
    }
    let (_, labels) = draw(&ctx, &mut reader, &v, vec![]);
    assert!(labels.contains_key("Tide") && labels.contains_key("Alex · Original"));
    assert!(!labels.contains_key("Sign"));
}

#[test]
fn offhand_editor_writes_and_signs_the_same_address_then_closes_on_a_hand_change() {
    let mut actor = Explorer::default();
    actor.gear.offhand = Some(Stack::one(386));
    let mut player = Player::new(33);
    player.slot = 4;
    let view = Life::default().book_view(&actor, &player);
    let (slot, held) = actor.book_hand(player.slot);
    assert_ne!(slot, player.slot);
    let mut book = Book::open(slot, held, None, false, &view).unwrap();
    let Book::Held(draft) = &mut book else {
        panic!()
    };
    draft.pages[0] = "Private".to_owned();
    draft.signing = Some("Note".to_owned());
    let Step::Submit(Command::WriteBook {
        slot: write_slot, ..
    }) = draft.save(1.)
    else {
        panic!()
    };
    assert_eq!(usize::from(write_slot), slot);
    let updated = Manuscript {
        ticket: 8,
        revision: 1,
        editable: true,
        pages: draft.pages.clone(),
        ..Default::default()
    };
    assert!(matches!(
        draft.sync(&updated, 2.),
        Some(Step::Submit(Command::SignBook { slot, expected: 8, revision: 1, .. })) if slot == write_slot
    ));
    actor.pack.items.belt[player.slot] = Some(Stack::one(386));
    let (main, held) = actor.book_hand(player.slot);
    assert_eq!(main, player.slot);
    let ctx = Context::default();
    let _ = ctx.run(RawInput::default(), |ctx| {
        assert!(matches!(
            book.panel(ctx, main, held, None, &view),
            Step::Close
        ));
    });
}

#[test]
fn signing_a_blank_book_runs_the_private_world_until_the_host_replies() {
    let mut live = Manuscript {
        editable: true,
        ..Default::default()
    };
    let view = BookView {
        held: Some(live.clone()),
        ..Default::default()
    };
    let Some(Book::Held(mut draft)) = Book::open(0, Some(Stack::one(386)), None, false, &view)
    else {
        panic!()
    };
    draft.signing = Some("Journal".into());
    assert!(!draft.awaiting_commit());
    assert!(matches!(
        draft.save(1.),
        Step::Submit(Command::SignBook {
            expected: 0,
            revision: 0,
            slot: 0,
            ..
        })
    ));
    assert!(draft.pending.is_none());
    assert!(draft.awaiting_commit());
    assert!(draft.sync(&live, 1.1).is_none());
    assert!(draft.awaiting_commit());
    live.editable = false;
    live.ticket = 9;
    live.revision = 1;
    live.signature = Some(rustcraft_survival::life::Signature {
        title: "Journal".into(),
        author: "Alex".into(),
        generation: 0,
    });
    assert!(matches!(draft.sync(&live, 1.2), Some(Step::Close)));
}
