//! A carried stack sweep previews a single atomic transfer. Hit-test the
//! original event path, including cells crossed between rendered frames.
use super::*;
use egui::{Event, PointerButton, Pos2, Rect};
use rustcraft_survival::{life::Spread, progress::Mode};

type Cell = (Slot, Rect, Option<Stack>);

#[derive(Default)]
pub(super) struct Grid {
    pub cmd: Option<Command>,
    pub shulker: bool,
    pub slots: Vec<Cell>,
    pub tag: Option<rustcraft_survival::life::TagOffer>,
    focus: [Option<egui::Id>; 3],
    section: Option<usize>,
}

// egui can report a click after a cancelled sweep, and its drag payload
// survives a lost pointer. Keep the press bound to the original inventory.
pub(super) struct Press {
    touch_origin: Option<Pos2>,
    button: PointerButton,
    station: Station,
    mode: Mode,
    slot: Slot,
    original: Option<Stack>,
    cursor: Option<Stack>,
    ingredients: Option<[Option<Stack>; 9]>,
    quote: Option<rustcraft_survival::workshop::Offer>,
    tag: Option<rustcraft_survival::life::TagOffer>,
}

impl Press {
    fn current(&self, actor: &Explorer, grid: &Grid) -> bool {
        self.mode == actor.mode
            && self.station == actor.station
            && self.cursor == actor.pack.cursor
            && (self.slot != Slot::CraftResult
                || (self.quote == actor.workshop() && self.tag == grid.tag))
            && grid.slots.iter().any(|&(s, rect, item)| {
                s == self.slot && rect.is_positive() && item == self.original
            })
            && self
                .ingredients
                .is_none_or(|grid| grid == actor.pack.grid.slots)
    }
}

pub(super) struct Drag {
    last: Pos2,
    button: PointerButton,
    origin: Slot,
    crossed: bool,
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
    fn cross(&mut self, to: Pos2, grid: &Grid, actor: &Explorer) {
        let mut hits: Vec<_> = grid
            .slots
            .iter()
            .filter_map(|&(slot, rect, value)| Some((entry(rect, self.last, to)?, slot, value)))
            .collect();
        hits.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        for (_, slot, value) in hits {
            self.crossed |= slot != self.origin;
            if actor.accepts_slot_item(slot, self.held)
                && !(grid.shulker && matches!(slot, Slot::Chest(_)) && self.held.is_shulker_box())
                && self.targets.visit(slot, self.held, value)
            {
                self.preview.push(slot);
            }
        }
        self.last = to;
    }
}

impl Grid {
    pub fn focus_cell(&mut self, response: &egui::Response, slot: Slot) {
        let section = match slot {
            Slot::Bag(_) => 1,
            Slot::Belt(_) => 2,
            _ => 0,
        };
        self.focus[section].get_or_insert(response.id);
        if response.has_focus() {
            self.section = Some(section);
        }
    }

    pub fn switch_section(&self, ctx: &egui::Context) {
        let delta = pad_ui::navigation(ctx).section;
        if delta == 0 {
            return;
        }
        let current = self.section.unwrap_or(if delta > 0 { 2 } else { 0 }) as i8;
        for step in 1..=3 {
            let section = (current + delta * step).rem_euclid(3) as usize;
            if let Some(id) = self.focus[section] {
                ctx.memory_mut(|m| m.request_focus(id));
                break;
            }
        }
    }

    pub fn check_press(
        &mut self,
        ctx: &egui::Context,
        actor: &Explorer,
        press: &mut Option<Press>,
    ) {
        if press.as_ref().is_some_and(|p| !p.current(actor, self)) {
            *press = None;
        }
        let mut release = None;
        ctx.input(|input| {
            if !input.focused {
                *press = None;
                return;
            }
            for (index, event) in input.events.iter().enumerate() {
                match *event {
                    Event::PointerButton {
                        button,
                        pos,
                        pressed: true,
                        ..
                    } => {
                        // Like the palette, accept one browser echo of the
                        // original pointerdown immediately before Touch::Start.
                        // Never let an echo replace a stale inventory snapshot.
                        if button == PointerButton::Primary
                            && let Some(Event::Touch {
                                phase: egui::TouchPhase::Start,
                                pos: finger,
                                ..
                            }) = input.events.get(index + 1)
                        {
                            if *finger != pos
                                || press.as_mut().and_then(|p| p.touch_origin.take()) != Some(pos)
                            {
                                *press = None;
                            }
                            continue;
                        }
                        // A second button interrupts a drag. Releasing either
                        // button must never drop the original item.
                        if press.take().is_none()
                            && let Some(&(slot, _, original)) =
                                self.slots.iter().find(|(_, rect, _)| rect.contains(pos))
                        {
                            *press = Some(Press {
                                touch_origin: (button == PointerButton::Primary).then_some(pos),
                                button,
                                slot,
                                original,
                                station: actor.station.clone(),
                                mode: actor.mode,
                                cursor: actor.pack.cursor,
                                quote: actor.workshop(),
                                tag: self.tag,
                                ingredients: (slot == Slot::CraftResult)
                                    .then_some(actor.pack.grid.slots),
                            });
                        }
                    }
                    Event::PointerButton {
                        button,
                        pressed: false,
                        ..
                    } => {
                        release = press
                            .take()
                            .filter(|p| p.button == button)
                            .map(|p| (button, p.slot));
                    }
                    Event::PointerGone
                    | Event::Touch {
                        phase: egui::TouchPhase::Cancel,
                        ..
                    }
                    | Event::WindowFocused(false) => *press = None,
                    _ => {}
                }
            }
        });
        let valid = match self.cmd {
            Some(Command::MoveStack(from, _)) => release == Some((PointerButton::Primary, from)),
            Some(Command::Spread(targets)) => release.is_some_and(|(button, _)| {
                targets.is_creative() || button == PointerButton::Secondary
            }),
            Some(
                Command::Click(slot, _) | Command::TakeOutput(slot) | Command::QuickMove(slot),
            ) => {
                // Keyboard and accessibility clicks have no pointer release.
                !ctx.input(|i| i.pointer.any_released())
                    || release.is_some_and(|(_, src)| src == slot)
            }
            _ => true,
        };
        if !valid {
            self.cmd = None;
        }
        if press.is_none() && egui::DragAndDrop::has_payload_of_type::<DragStack>(ctx) {
            egui::DragAndDrop::clear_payload(ctx);
        }
    }

    pub fn update(
        &mut self,
        ctx: &egui::Context,
        actor: &Explorer,
        drag: &mut Option<Drag>,
    ) -> Option<Stack> {
        let cursor = actor.pack.cursor;
        let creative = actor.mode == Mode::Creative;
        if cursor.is_none()
            || touch()
            || !ctx.input(|i| i.focused)
            || drag
                .as_ref()
                .is_some_and(|d| Some(d.held) != cursor || d.targets.is_creative() != creative)
        {
            *drag = None;
            return cursor;
        }
        let quick = quick_click(ctx);
        ctx.input(|input| {
            for event in &input.events {
                match *event {
                    Event::PointerButton {
                        button,
                        pos,
                        pressed: true,
                        modifiers,
                    } => {
                        if drag.take().is_some() {
                            continue;
                        }
                        let Some(&(origin, _, _)) =
                            self.slots.iter().find(|(_, r, _)| r.contains(pos))
                        else {
                            continue;
                        };
                        if quick {
                            continue;
                        }
                        let targets = match (creative, button) {
                            // Right-clicking an empty cell unpacks the
                            // newest stack. A bundle never spreads into cells.
                            (false, PointerButton::Secondary)
                                if !cursor.is_some_and(Stack::is_bundle) =>
                            {
                                Spread::default()
                            }
                            (true, PointerButton::Primary) if modifiers.is_none() => {
                                Spread::CREATIVE_EVEN
                            }
                            (true, PointerButton::Secondary) if modifiers.is_none() => {
                                Spread::CREATIVE_ONE
                            }
                            (true, PointerButton::Middle) if modifiers.is_none() => {
                                Spread::CREATIVE_FILL
                            }
                            _ => continue,
                        };
                        let mut d = Drag {
                            last: pos,
                            origin,
                            button,
                            crossed: false,
                            held: cursor.unwrap(),
                            targets,
                            preview: Vec::new(),
                        };
                        d.cross(pos, self, actor);
                        *drag = Some(d);
                    }
                    Event::PointerMoved(pos) => {
                        if let Some(d) = drag {
                            d.cross(pos, self, actor);
                        }
                    }
                    Event::PointerButton {
                        button,
                        pos,
                        pressed: false,
                        modifiers,
                    } => {
                        if let Some(mut d) = drag.take() {
                            d.cross(pos, self, actor);
                            // A single-cell click retains normal move, split and swap
                            // behavior. Only a sweep copies the Creative template.
                            if button != d.button
                                || creative
                                    && (!modifiers.is_none()
                                        || !self.slots.iter().any(|(_, r, _)| r.contains(pos)))
                            {
                                self.cmd = None;
                            } else if creative && d.crossed || !creative && d.targets.count() > 0 {
                                self.cmd =
                                    (d.targets.count() > 0).then_some(Command::Spread(d.targets));
                            }
                        }
                    }
                    Event::PointerGone | Event::WindowFocused(false) => *drag = None,
                    _ => {}
                }
            }
        });
        let Some(d) = drag else { return cursor };
        if creative {
            // A carried item takes precedence over picking up the stack under it.
            if egui::DragAndDrop::has_payload_of_type::<DragStack>(ctx) {
                egui::DragAndDrop::clear_payload(ctx);
            }
            if !d.crossed {
                return cursor;
            }
        }
        let painter =
            ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, "spread".into()));
        for &(slot, rect, value) in &self.slots {
            if rect.is_positive()
                && d.preview.contains(&slot)
                && let Some(next) = d.targets.placement(slot, d.held, value)
            {
                painter.rect_filled(rect.shrink(1.), 2., crate::game_app::theme::SELECTED);
                paint_slot(&painter, rect, slot, Some(next));
            }
        }
        if creative {
            return cursor;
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
        button: PointerButton::Secondary,
        origin: Slot::Bag(5),
        crossed: false,
        held: Stack {
            count: 3,
            ..Stack::one(5)
        },
        targets: Spread::default(),
        preview: Vec::new(),
    };
    let grid = Grid {
        slots: cells.clone(),
        ..Default::default()
    };
    let actor = Explorer::default();
    d.cross(egui::pos2(41., 5.), &grid, &actor);
    d.cross(egui::pos2(65., 5.), &grid, &actor);
    d.cross(egui::pos2(-2., 5.), &grid, &actor);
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
    let mut actor = Explorer::default();
    actor.pack.cursor = cursor;
    let mut grid = Grid {
        slots: vec![(
            Slot::Bag(2),
            Rect::from_center_size(pos, egui::Vec2::splat(24.)),
            None,
        )],
        ..Default::default()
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
            assert_eq!(grid.update(&ctx, &actor, &mut drag), expected);
            let _ = ctx.end_pass();
            assert!(grid.cmd.is_none());
        }
        assert!(drag.is_none());
    }
}

#[test]
fn station_policy_skips_incompatible_cells_without_spending_the_carried_stack() {
    use rustcraft_survival::workshop::Kind;
    for (station, item, expected) in [
        (Station::Loom([0; 3]), 351, Slot::Grid(1)),
        (Station::Cartography([0; 3], None), 339, Slot::Grid(1)),
        (
            Station::Workshop([0; 3], Kind::Smithing),
            276,
            Slot::Grid(1),
        ),
        (
            Station::Workshop([0; 3], Kind::Smithing),
            644,
            Slot::Grid(2),
        ),
        (Station::Beacon([0; 3]), 4, Slot::Bag(0)),
    ] {
        let mut actor = Explorer::default();
        actor.station = station;
        let mut drag = Drag {
            last: egui::pos2(0., 10.),
            origin: Slot::Grid(0),
            button: PointerButton::Secondary,
            crossed: false,
            held: Stack::one(item),
            targets: Spread::default(),
            preview: vec![],
        };
        let mut grid = Grid::default();
        for (i, slot) in [Slot::Grid(0), Slot::Grid(1), Slot::Grid(2), Slot::Bag(0)]
            .into_iter()
            .enumerate()
        {
            grid.slots.push((
                slot,
                Rect::from_min_size(egui::pos2(20. * i as f32, 0.), egui::Vec2::splat(20.)),
                None,
            ));
        }
        drag.cross(egui::pos2(75., 10.), &grid, &actor);
        assert_eq!(drag.preview, [expected]);
        assert_eq!(drag.targets.count(), 1);
    }
}
