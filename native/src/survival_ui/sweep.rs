//! A right-button sweep previews a single atomic transfer. Hit-test the
//! original event path, including cells crossed between rendered frames.
use super::*;
use egui::{Event, PointerButton, Pos2, Rect};
use rustcraft_survival::life::Spread;

type Cell = (Slot, Rect, Option<Stack>);

#[derive(Default)]
pub(super) struct Grid {
    pub cmd: Option<Command>,
    pub slots: Vec<Cell>,
}

pub(super) struct Drag {
    last: Pos2,
    held: Stack,
    targets: Spread,
    preview: Vec<Slot>,
}

// Parameter of the first intersection of the segment with a visible cell.
// Sorting by entry time makes the last few items follow the pointer direction.
fn entry(rect: Rect, from: Pos2, to: Pos2) -> Option<f32> {
    if !rect.is_positive() {
        return None;
    }
    let (mut start, mut end) = (0f32, 1f32);
    for axis in 0..2 {
        let delta = to[axis] - from[axis];
        let lo = rect.min[axis] - from[axis];
        let hi = rect.max[axis] - from[axis];
        if delta == 0. {
            if lo > 0. || hi < 0. {
                return None;
            }
        } else {
            start = start.max((lo / delta).min(hi / delta));
            end = end.min((lo / delta).max(hi / delta));
        }
    }
    (start <= end).then_some(start)
}

impl Drag {
    fn cross(&mut self, to: Pos2, cells: &[Cell]) {
        let mut hits: Vec<_> = cells
            .iter()
            .filter_map(|&(slot, rect, value)| Some((entry(rect, self.last, to)?, slot, value)))
            .collect();
        hits.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        for (_, slot, value) in hits {
            if self.targets.visit(slot, self.held, value) {
                self.preview.push(slot);
            }
        }
        self.last = to;
    }
}

impl Grid {
    pub fn update(
        &mut self,
        ctx: &egui::Context,
        cursor: Option<Stack>,
        drag: &mut Option<Drag>,
    ) -> Option<Stack> {
        if cursor.is_none()
            || touch()
            || !ctx.input(|i| i.focused)
            || drag.as_ref().is_some_and(|d| Some(d.held) != cursor)
        {
            *drag = None;
            return cursor;
        }
        ctx.input(|input| {
            for event in &input.events {
                match *event {
                    Event::PointerButton {
                        button: PointerButton::Secondary,
                        pos,
                        pressed: true,
                        modifiers,
                    } if !modifiers.shift && self.slots.iter().any(|(_, r, _)| r.contains(pos)) => {
                        let mut d = Drag {
                            last: pos,
                            held: cursor.unwrap(),
                            targets: Spread::default(),
                            preview: Vec::new(),
                        };
                        d.cross(pos, &self.slots);
                        *drag = Some(d);
                    }
                    Event::PointerMoved(pos) => {
                        if let Some(d) = drag {
                            d.cross(pos, &self.slots);
                        }
                    }
                    Event::PointerButton {
                        button: PointerButton::Secondary,
                        pos,
                        pressed: false,
                        ..
                    } => {
                        if let Some(mut d) = drag.take() {
                            d.cross(pos, &self.slots);
                            if d.targets.count() > 0 {
                                self.cmd = Some(Command::Spread(d.targets));
                            }
                        }
                    }
                    Event::PointerGone
                    | Event::WindowFocused(false)
                    | Event::PointerButton { pressed: true, .. } => *drag = None,
                    _ => {}
                }
            }
        });
        let Some(d) = drag else { return cursor };
        let painter =
            ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, "spread".into()));
        for &(slot, rect, value) in &self.slots {
            if rect.is_positive() && d.preview.contains(&slot) {
                let count = value.map_or(1, |s| s.count.saturating_add(1));
                painter.rect_filled(rect.shrink(1.), 2., Color32::from_rgb(112, 74, 62));
                paint_slot(&painter, rect, slot, Some(Stack { count, ..d.held }));
            }
        }
        let count = d.held.count - d.targets.count();
        (count > 0).then_some(Stack { count, ..d.held })
    }
}

#[test]
fn fast_sweep_uses_crossing_order_deduplicates_and_stops_at_empty() {
    let cells: Vec<_> = (0..6)
        .map(|i| {
            (
                Slot::Bag(i),
                Rect::from_min_size(egui::pos2(12. * f32::from(i), 0.), egui::Vec2::splat(10.)),
                (i == 4).then_some(Stack::one(4)),
            )
        })
        .collect();
    let mut d = Drag {
        last: egui::pos2(65., 5.),
        held: Stack {
            count: 3,
            ..Stack::one(5)
        },
        targets: Spread::default(),
        preview: Vec::new(),
    };
    d.cross(egui::pos2(41., 5.), &cells);
    d.cross(egui::pos2(65., 5.), &cells);
    d.cross(egui::pos2(-2., 5.), &cells);
    assert_eq!(d.preview, [Slot::Bag(5), Slot::Bag(3), Slot::Bag(2)]);
    assert!(entry(cells[0].1, egui::pos2(5., 11.), egui::pos2(20., 11.)).is_none());
}

#[test]
fn leaving_the_window_or_losing_focus_discards_the_preview() {
    let ctx = egui::Context::default();
    let pos = egui::pos2(15., 15.);
    let button = |pressed| Event::PointerButton {
        pos,
        pressed,
        button: PointerButton::Secondary,
        modifiers: egui::Modifiers::NONE,
    };
    let cursor = Some(Stack::one(5));
    let mut grid = Grid {
        slots: vec![(
            Slot::Bag(2),
            Rect::from_center_size(pos, egui::Vec2::splat(24.)),
            None,
        )],
        cmd: None,
    };
    for cancel in [Event::PointerGone, Event::WindowFocused(false)] {
        let mut drag = None;
        for (events, expected) in [
            (vec![button(true)], None),
            (vec![cancel], cursor),
            (vec![button(false)], cursor),
        ] {
            ctx.begin_pass(egui::RawInput {
                events,
                ..Default::default()
            });
            assert_eq!(grid.update(&ctx, cursor, &mut drag), expected);
            let _ = ctx.end_pass();
            assert!(grid.cmd.is_none());
        }
        assert!(drag.is_none());
    }
}
