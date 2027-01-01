//! Non-interactive tooltips. Inventory cells and virtual rows reuse their
//! widget ids, so measure the current stack before choosing a side.
use eframe::egui::{
    self, Color32, Context, Frame, Id, LayerId, Order, Rect, Response, Vec2, text::LayoutJob,
};
use rustcraft_survival::{
    Stack,
    labels::tooltip::{Description, Style, View, describe},
    life::BundleView,
};

pub(crate) fn set_advanced(ctx: &Context, enabled: bool) {
    ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<View>(Id::new("item-view"))
            .advanced = enabled
    });
}

pub(crate) fn set_creative(ctx: &Context, enabled: bool) {
    ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<View>(Id::new("item-view"))
            .creative = enabled
    });
}

pub(super) fn set_bundles(ctx: &Context, view: BundleView) {
    ctx.data_mut(|data| data.insert_temp(Id::new("bundle-window"), view));
}

pub(super) fn clear_bundles(ctx: &Context) {
    ctx.data_mut(|data| data.remove::<BundleView>(Id::new("bundle-window")));
}

fn accents(style: Style) -> Color32 {
    use Style::*;
    match style {
        Common => Color32::WHITE,
        Uncommon => Color32::from_rgb(255, 255, 85),
        Rare => Color32::from_rgb(85, 255, 255),
        Epic => Color32::from_rgb(255, 85, 255),
        Muted | Enchantment | Dyed => Color32::from_gray(170),
        Technical => super::HINT,
        Total => Color32::from_rgb(0, 170, 0),
        Bonus => Color32::from_rgb(85, 85, 255),
        Penalty | Curse => Color32::from_rgb(255, 85, 85),
        Lore => Color32::from_rgb(170, 0, 170),
        Hint => super::GOLD,
    }
}

#[derive(Clone, Copy)]
struct Hover {
    id: Id,
    pass: u64,
    since: f64,
    visible: bool,
}

// Touch inspection owns the gesture through release. egui may emit a
// secondary click at the long-press threshold, before the finger lifts.
fn inspecting(response: &Response) -> bool {
    let ctx = &response.ctx;
    let key = Id::new("inspect-hold");
    let (touch, pressed, release, held, focused) = ctx.input(|i| {
        (
            i.any_touches(),
            i.pointer.any_pressed(),
            i.pointer.any_released(),
            i.pointer
                .press_start_time()
                .map_or(0., |start| i.time - start),
            i.focused,
        )
    });
    if !focused || pressed || !touch && !release {
        ctx.data_mut(|data| data.remove::<Id>(key));
    }
    if focused
        && touch
        && response.contains_pointer()
        && (response.is_pointer_button_down_on() || response.long_touched())
    {
        if held >= 0.45 || response.long_touched() {
            ctx.data_mut(|data| data.insert_temp(key, response.id));
        } else {
            ctx.request_repaint_after_secs((0.45 - held) as f32);
        }
    }
    response.long_touched() || ctx.data(|data| data.get_temp::<Id>(key)) == Some(response.id)
}

fn focus_mode(ctx: &Context) -> bool {
    let key = Id::new("inspect-focus");
    let mode = ctx.input(|i| {
        i.events.iter().rev().find_map(|event| match event {
            egui::Event::Key {
                key:
                    egui::Key::Tab
                    | egui::Key::ArrowLeft
                    | egui::Key::ArrowRight
                    | egui::Key::ArrowDown
                    | egui::Key::ArrowUp,
                pressed: true,
                ..
            } => Some(true),
            egui::Event::PointerButton { .. }
            | egui::Event::PointerMoved(_)
            | egui::Event::WindowFocused(false) => Some(false),
            _ => None,
        })
    });
    if let Some(value) = mode {
        ctx.data_mut(|data| data.insert_temp(key, value));
    }
    super::pad_ui::navigation(ctx).active
        || ctx
            .data(|data| data.get_temp::<bool>(key))
            .unwrap_or_default()
}

fn ready(response: &Response, hold: bool) -> bool {
    let ctx = &response.ctx;
    if !response.interact_rect.is_positive()
        || ctx.dragged_id().is_some()
        || egui::DragAndDrop::has_any_payload(ctx)
    {
        return false;
    }
    let focus = focus_mode(ctx);
    let keyboard = focus && response.has_focus();
    let Some(now) = ctx.input(|i| {
        let pointer = !focus
            && response.contains_pointer()
            && i.pointer
                .hover_pos()
                .is_some_and(|pos| response.interact_rect.contains(pos));
        (i.focused
            && (keyboard || pointer)
            && (!i.pointer.any_down() || hold && i.any_touches())
            && !i.pointer.any_released()
            && i.raw_scroll_delta == Vec2::ZERO
            && i.smooth_scroll_delta == Vec2::ZERO)
            .then_some(i.time)
    }) else {
        return false;
    };
    if keyboard || hold {
        return true;
    }

    let delay = ctx.style().interaction.tooltip_delay;
    let key = ctx.viewport_id().0;
    let pass = ctx.cumulative_pass_nr();
    let remaining = ctx.data_mut(|data| {
        let hover = data.get_temp_mut_or(
            key,
            Hover {
                id: response.id,
                pass,
                since: now,
                visible: false,
            },
        );
        if pass > hover.pass + 1 || (hover.id != response.id && !hover.visible) {
            hover.since = now;
        }
        hover.id = response.id;
        hover.pass = pass;
        let remaining = delay - (now - hover.since) as f32;
        hover.visible = remaining <= 0.;
        remaining
    });
    if remaining > 0. {
        ctx.request_repaint_after_secs(remaining);
        return false;
    }
    true
}

/// Return true while inspecting by touch, including the release pass.
pub(crate) fn item(response: &Response, stack: Stack, hint: &str, enabled: bool) -> bool {
    let hold = inspecting(response);
    let view = response
        .ctx
        .data(|data| data.get_temp::<View>(Id::new("item-view")))
        .unwrap_or_default();
    let tip = std::cell::OnceCell::new();
    let description = || {
        tip.get_or_init(|| {
            let mut tip = describe(stack, view);
            if stack.is_bundle()
                && stack.meta != 0
                && let Some((name, count, underneath)) = response.ctx.data(|d| {
                    d.get_temp::<BundleView>(Id::new("bundle-window"))?
                        .next_out(stack)
                })
            {
                tip.line(Style::Total, format!("Next out · {count} × {name}"));
                match underneath {
                    0 => {}
                    1 => tip.line(Style::Muted, "One more stack underneath"),
                    n => tip.line(Style::Muted, format!("{n} more stacks underneath")),
                }
            }
            for line in hint.lines() {
                tip.line(Style::Hint, line);
            }
            tip
        })
    };
    response.widget_info(|| {
        let mut text = description().plain();
        if stack.count > 1 {
            text.push_str(&format!("\nQuantity {}", stack.count));
        }
        egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, text)
    });
    if ready(response, hold) && paint(response, description()) {
        #[cfg(target_arch = "wasm32")]
        crate::web::inspect_item(&description().plain());
    }
    hold
}

pub(crate) fn hint(response: &Response, label: &str, enabled: bool) -> bool {
    let hold = inspecting(response);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            enabled,
            if label.is_empty() {
                "Empty slot"
            } else {
                label
            },
        )
    });
    if !label.is_empty() && ready(response, hold) {
        let mut tip = Description::default();
        tip.line(Style::Hint, label);
        paint(response, &tip);
    }
    hold
}

pub(crate) fn show(response: &Response, label: impl FnOnce() -> String) {
    if !ready(response, inspecting(response)) {
        return;
    }
    let text = label();
    if text.trim().is_empty() {
        return;
    }
    let mut tip = Description::default();
    tip.line(Style::Common, text);
    paint(response, &tip);
}

// When neither side can show all rows, rotate through complete wrapped
// rows. An item swap always starts at page one, even under a still pointer.
fn page(ctx: &Context, id: Id, galley: &egui::Galley, rows: usize) -> LayoutJob {
    let capacity = if rows > 2 { rows - 1 } else { rows.max(1) };
    let total = galley.rows.len().div_ceil(capacity);
    let now = ctx.input(|i| i.time);
    let pass = ctx.cumulative_pass_nr();
    let key = Id::new("inspect-page");
    let content = id.with(galley.text());
    let elapsed = ctx.data_mut(|data| {
        let state = data.get_temp_mut_or(key, (content, pass, now));
        if state.0 != content || pass > state.1 + 1 {
            *state = (content, pass, now);
        }
        state.1 = pass;
        now - state.2
    });
    let interval = (capacity as f64 * 0.7).clamp(3., 8.);
    ctx.request_repaint_after_secs((interval - elapsed % interval) as f32);
    let index = (elapsed / interval) as usize % total;
    let first = index * capacity;
    let mut job = LayoutJob::default();
    let mut offset: usize = galley.rows[..first]
        .iter()
        .map(|row| row.char_count_including_newline())
        .sum();
    let chars = galley
        .text()
        .char_indices()
        .map(|(n, _)| n)
        .chain([galley.text().len()])
        .collect::<Vec<_>>();
    for (number, row) in galley.rows.iter().skip(first).take(capacity).enumerate() {
        let start = chars[offset];
        let end = chars[offset + row.char_count_excluding_newline()];
        let section = galley
            .job
            .sections
            .iter()
            .find(|s| s.byte_range.contains(&start))
            .unwrap_or_else(|| galley.job.sections.last().unwrap());
        if number != 0 {
            job.append("\n", 0., section.format.clone());
        }
        job.append(&galley.text()[start..end], 0., section.format.clone());
        offset += row.char_count_including_newline();
    }
    if rows > 2 {
        let mut format = galley.job.sections[0].format.clone();
        format.color = super::GOLD;
        job.append(&format!("\n{} / {total}", index + 1), 0., format);
    }
    job
}

fn paint(response: &Response, tip: &Description) -> bool {
    let ctx = &response.ctx;
    let style = ctx.style();
    let frame = Frame::popup(&style).fill(crate::game_app::theme::NIGHT);
    let screen = ctx.screen_rect().shrink(3.);
    let font = egui::TextStyle::Body.resolve(&style);
    let row = ctx.fonts(|fonts| fonts.row_height(&font));
    let painter = ctx.layer_painter(LayerId::new(
        Order::Tooltip,
        egui::popup::tooltip_id(response.id, 0),
    ));
    let mut job = LayoutJob::default();
    for (index, (style, text)) in tip.lines.iter().enumerate() {
        let format = egui::TextFormat {
            font_id: font.clone(),
            color: accents(*style),
            italics: matches!(style, Style::Dyed | Style::Lore),
            ..Default::default()
        };
        if index != 0 {
            job.append("\n", 0., format.clone());
        }
        job.append(text, 0., format);
    }
    let target = response.interact_rect.expand(5.);
    let mut areas = [
        Rect {
            min: egui::pos2(screen.left(), target.bottom()),
            ..screen
        },
        Rect {
            max: egui::pos2(screen.right(), target.top()),
            ..screen
        },
        Rect {
            min: egui::pos2(target.right(), screen.top()),
            ..screen
        },
        Rect {
            max: egui::pos2(target.left(), screen.bottom()),
            ..screen
        },
    ];
    let touch = ctx.input(|i| i.any_touches());
    if touch {
        areas.swap(0, 1);
    }
    let margin = frame.total_margin().sum();
    let mut best = None;
    let mut score = 0.;
    // Prefer a readable page above or below the cell to a tall strip
    // that splits even the item name across several lines.
    let mut intact_title = false;
    for area in areas {
        let available = area.size() - margin;
        if available.x < font.size * 2. || available.y < row {
            continue;
        }
        job.wrap.max_width = available.x;
        let galley = painter.layout_job(job.clone());
        let ratio = available.y / galley.size().y;
        let intact =
            galley.rows.len() == 1 || galley.rows.first().is_some_and(|row| row.ends_with_newline);
        let better =
            ratio >= 1. || (intact && !intact_title) || (intact == intact_title && ratio > score);
        if better && galley.size().x <= available.x {
            score = ratio;
            intact_title = intact;
            best = Some((area, galley));
            if ratio >= 1. {
                break;
            }
        }
    }
    let Some((area, mut galley)) = best else {
        return false;
    };
    if score < 1. {
        let capacity = ((area.height() - margin.y) / row).floor() as usize;
        galley = painter.layout_job(page(ctx, response.id, &galley, capacity));
    }
    let size = galley.size() + margin;
    if size.x > area.width() || size.y > area.height() {
        return false;
    }
    let pos = target.left_top().min(area.max - size).max(area.min);
    let content = Rect::from_min_size(pos, size) - frame.total_margin();
    painter.add(frame.paint(content));
    painter.galley(content.min, galley, Color32::WHITE);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    // Stack has no curse or free-form lore encoding. Exercise the presentation
    // independently without assigning unsupported flags to a saved item.
    #[test]
    fn cursed_armor_example_keeps_the_warning_and_italic_lore_distinct() {
        let mut tip = describe(Stack::one(669), View::default());
        tip.lines
            .insert(1, (Style::Curse, "Curse of Binding".into()));
        tip.lines.insert(2, (Style::Lore, "An heirloom".into()));
        let ctx = Context::default();
        let output = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let (_, response) = ui.allocate_exact_size(Vec2::splat(38.), egui::Sense::click());
                assert!(paint(&response, &tip));
            });
        });
        let job = output
            .shapes
            .iter()
            .find_map(|s| {
                if let egui::Shape::Text(t) = &s.shape {
                    Some(&t.galley.job)
                } else {
                    None
                }
            })
            .unwrap();
        assert_eq!(job.text, tip.plain());
        let format = |line: &str| {
            &job.sections
                .iter()
                .find(|s| &job.text[s.byte_range.clone()] == line)
                .unwrap()
                .format
        };
        assert_eq!(
            format("Curse of Binding").color,
            Color32::from_rgb(255, 85, 85)
        );
        let lore = format("An heirloom");
        assert!(lore.italics);
        assert_eq!(lore.color, Color32::from_rgb(170, 0, 170));
    }
}
