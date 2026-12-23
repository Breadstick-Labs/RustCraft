//! Drive one physical slot through real egui passes, reusing its id when
//! the inventory changes. Look at the painted layer, including empty frames.
use super::*;
use egui::{Event, Id, Pos2, Rect, Shape, Vec2, pos2, vec2};

struct Cell {
    ctx: egui::Context,
    screen: Rect,
    rect: Rect,
    clip: Rect,
    value: Option<Stack>,
    slot: Slot,
}

impl Cell {
    fn new(size: Vec2, pos: Pos2) -> Self {
        let screen = Rect::from_min_size(Pos2::ZERO, size);
        Self {
            ctx: Default::default(),
            screen,
            rect: Rect::from_center_size(pos, Vec2::splat(38.)),
            clip: screen,
            value: Some(Stack::one(1)),
            slot: Slot::Grid(0),
        }
    }

    fn frame(&self, events: Vec<Event>) -> Option<(String, usize)> {
        let focused = !events.contains(&Event::WindowFocused(false));
        let input = egui::RawInput {
            events,
            focused,
            screen_rect: Some(self.screen),
            // Few enough samples that pointer velocity is unavailable.
            time: Some(self.ctx.cumulative_pass_nr() as f64 * 0.2),
            ..Default::default()
        };
        let mut result = None;
        let _ = self.ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.set_clip_rect(self.clip);
                let id = Id::new("cell");
                let response = ui.interact(self.rect, id, slot_sense());
                response.request_focus();
                interact(response, self.value, self.slot, &mut None);
                let layer =
                    egui::LayerId::new(egui::Order::Tooltip, egui::popup::tooltip_id(id, 0));
                result = ctx.graphics(|graphics| {
                    let mut tip = None;
                    for entry in graphics.get(layer)?.all_entries() {
                        if let Shape::Text(t) = &entry.shape {
                            assert!(self.screen.contains_rect(t.visual_bounding_rect()));
                            tip = Some((t.galley.text().to_owned(), t.galley.rows.len()));
                        } else {
                            // egui groups the shadow and popup as a shape list.
                            let frame = match &entry.shape {
                                Shape::Vec(parts) => parts.last().unwrap(),
                                other => other,
                            };
                            assert!(self.screen.contains_rect(frame.visual_bounding_rect()));
                            tip.get_or_insert((String::new(), 0));
                        }
                    }
                    assert!(
                        tip.as_ref().is_none_or(|(_, rows)| *rows > 0),
                        "empty popup"
                    );
                    tip
                });
            });
        });
        result
    }

    fn hover(&self, pos: Pos2) -> Option<(String, usize)> {
        self.frame(vec![Event::PointerMoved(pos)]);
        for _ in 0..3 {
            self.frame(vec![]);
        }
        self.frame(vec![])
    }
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        pressed,
        button: egui::PointerButton::Primary,
        modifiers: egui::Modifiers::NONE,
    }
}

#[test]
fn a_stationary_pointer_follows_every_change_of_bed_color() {
    let pos = pos2(680., 325.);
    let mut cell = Cell::new(vec2(720., 360.), pos);
    assert_eq!(cell.hover(pos), Some(("Stone".into(), 1)));
    for (meta, color) in [
        "Red",
        "Orange",
        "Magenta",
        "Light blue",
        "Yellow",
        "Lime",
        "Pink",
        "Gray",
        "Light gray",
        "Cyan",
        "Purple",
        "Blue",
        "Brown",
        "Green",
        "White",
        "Black",
    ]
    .into_iter()
    .enumerate()
    {
        cell.value = Some(Stack {
            meta: meta as u64,
            ..Stack::one(355)
        });
        assert_eq!(cell.frame(vec![]), Some((format!("{color} Bed"), 1)));
    }
}

#[test]
fn slot_tooltips_remeasure_on_the_first_frame_after_a_swap() {
    for scale in [0.75, 1., 1.75] {
        let screen = vec2(840., 595.) / scale;
        for x in [22., screen.x - 22.] {
            for y in [22., screen.y - 22.] {
                let pos = pos2(x, y);
                let mut cell = Cell::new(screen, pos);
                let away = screen.to_pos2() * 0.5;
                cell.frame(vec![button(away, true)]);
                cell.frame(vec![button(away, false)]);
                assert_eq!(cell.hover(pos), Some(("Stone".into(), 1)));
                let mut pick = Stack::one(278);
                pick.enchant(rustcraft_survival::enchant::roll(278, 40, 7).unwrap());
                cell.value = Some(pick);
                let (text, rows) = cell.frame(vec![]).unwrap();
                assert!(text.starts_with("Enchanted Diamond Pickaxe\nDurability "));
                assert!(text.contains("Efficiency"));
                assert_eq!(rows, text.lines().count());
                cell.value = None;
                assert_eq!(cell.frame(vec![]), None);
                assert_eq!(cell.hover(pos), None);
                cell.value = Some(pick);
                assert_eq!(cell.hover(away), None);
            }
        }
    }
}

#[test]
fn slot_tooltips_follow_visible_cells_and_skip_drag_scroll_and_focus_loss() {
    let pos = pos2(200., 100.);
    let mut cell = Cell::new(vec2(480., 340.), pos);
    assert!(cell.hover(pos).is_some());
    assert_eq!(cell.frame(vec![button(pos, true)]), None);
    assert_eq!(cell.hover(pos + vec2(12., 0.)), None);
    assert_eq!(cell.hover(pos), None);
    assert_eq!(cell.frame(vec![button(pos, false)]), None);
    assert!(cell.hover(pos).is_some());
    assert_eq!(
        cell.frame(vec![Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0., -32.),
            modifiers: egui::Modifiers::NONE,
        }]),
        None
    );
    cell.clip.min.y = pos.y + 2.;
    assert_eq!(cell.hover(pos), None);
    assert!(cell.hover(pos + vec2(0., 10.)).is_some());
    assert_eq!(cell.frame(vec![Event::WindowFocused(false)]), None);
    assert_eq!(cell.frame(vec![Event::PointerGone]), None);
}

#[test]
fn slot_tooltips_never_linger_after_a_touch_tap() {
    let pos = pos2(210., 220.);
    let cell = Cell::new(vec2(480., 340.), pos);
    let touch = |phase| Event::Touch {
        device_id: egui::TouchDeviceId(0),
        id: egui::TouchId(1),
        phase,
        pos,
        force: None,
    };
    cell.frame(vec![]);
    assert_eq!(
        cell.frame(vec![button(pos, true), touch(egui::TouchPhase::Start)]),
        None
    );
    assert_eq!(
        cell.frame(vec![
            button(pos, false),
            Event::PointerGone,
            touch(egui::TouchPhase::End)
        ]),
        None
    );
    for _ in 0..4 {
        assert_eq!(cell.frame(vec![]), None);
    }
}

#[test]
fn slot_tooltips_wrap_when_the_viewport_really_is_narrow() {
    let pos = pos2(92., 210.);
    let mut cell = Cell::new(vec2(120., 240.), pos);
    cell.value = Some(Stack::one(278));
    let (text, rows) = cell.hover(pos).unwrap();
    assert_eq!(text, "Diamond Pickaxe\nDurability 1561/1561 (100%)");
    assert!(rows > text.lines().count());
}

#[test]
fn logic_access_hint_follows_the_stack_in_the_same_slot() {
    let pos = pos2(286., 190.);
    let mut cell = Cell::new(vec2(320., 220.), pos);
    for id in [4399, 4400] {
        cell.value = Some(Stack::one(id));
        let text = cell.hover(pos).unwrap().0;
        assert_eq!(
            text,
            format!("{}\nCreative operators · /test help", name(cell.value))
        );
    }
    for id in 4394..=4398 {
        cell.value = Some(Stack::one(id));
        let text = cell.hover(pos).unwrap().0;
        assert_eq!(
            text,
            format!("{}\nCreative operators · /logic help", name(cell.value))
        );
    }
    cell.value = Some(Stack::one(1));
    assert_eq!(cell.hover(pos), Some(("Stone".into(), 1)));
}

#[test]
fn ominous_banner_hides_motifs_without_hiding_regular_weaves() {
    let pos = pos2(250., 100.);
    let mut cell = Cell::new(vec2(720., 360.), pos);
    let mut banner = Stack::ominous_banner();
    for _ in 0..=8 {
        cell.value = Some(banner);
        assert_eq!(cell.hover(pos), Some(("Ominous Banner".into(), 1)));
        let Some(washed) = banner.wash_banner() else {
            break;
        };
        banner = washed;
    }
    cell.value = rustcraft_survival::stations::preview([Stack::one(4257), Stack::one(351)], 24);
    let (text, rows) = cell.hover(pos).unwrap();
    assert_eq!(rows, 2);
    assert!(text.contains("White Banner") && text.contains("Chevron"));
}

#[test]
fn patterned_pot_tooltips_show_even_the_faces_hidden_by_the_icon() {
    let pos = pos2(450., 310.);
    let mut cell = Cell::new(vec2(480., 340.), pos);
    let grid = rustcraft_survival::CraftGrid {
        slots: [0, 680, 0, 681, 0, 336, 0, 336, 0].map(|id| (id != 0).then_some(Stack::one(id))),
    };
    let pot = grid.result(true).unwrap();
    assert_eq!(name(Some(pot)), "Decorated Pot");
    for slot in [
        Slot::CraftResult,
        Slot::Belt(0),
        Slot::Bag(0),
        Slot::Chest(0),
    ] {
        cell.slot = slot;
        cell.value = Some(Stack::one(4328));
        assert_eq!(cell.hover(pos), Some(("Decorated Pot".into(), 1)));
        cell.value = Some(pot);
        let (text, rows) = cell.frame(vec![]).unwrap();
        assert_eq!(rows, 5);
        assert_eq!(
            text,
            "Decorated Pot\nFront · Brick\nLeft · Brewer Pottery Sherd\nRight · Brick\nBack · Arms Up Pottery Sherd"
        );
        cell.value = Some(Stack::one(4328));
        assert_eq!(cell.frame(vec![]), Some(("Decorated Pot".into(), 1)));
    }
}
