//! Text-only menu tooltips. Inventory cells and virtualized rows reuse their
//! widget ids, so never use the previous occupant's popup size for layout.
use eframe::egui::{self, Frame, Id, LayerId, Order, Rect, Response, Vec2};

#[derive(Clone, Copy)]
struct Hover {
    id: Id,
    pass: u64,
    since: f64,
    visible: bool,
}

fn ready(response: &Response) -> bool {
    let ctx = &response.ctx;
    if !response.hovered() || ctx.dragged_id().is_some() || egui::DragAndDrop::has_any_payload(ctx)
    {
        return false;
    }
    let Some(now) = ctx.input(|i| {
        (i.focused
            && i.pointer
                .hover_pos()
                .is_some_and(|pos| response.interact_rect.contains(pos))
            && (!i.pointer.any_down() || i.any_touches())
            && !i.pointer.any_released()
            && i.raw_scroll_delta == Vec2::ZERO
            && i.smooth_scroll_delta == Vec2::ZERO)
            .then_some(i.time)
    }) else {
        return false;
    };

    // Track consecutive passes over real targets. At low frame rates there
    // may be too few pointer samples to estimate velocity after a click.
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
        // Move directly between visible items without repeating the delay.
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

pub(crate) fn show(response: &Response, label: impl FnOnce() -> String) {
    if !ready(response) {
        return;
    }
    let text = label();
    if text.trim().is_empty() {
        return;
    }
    let ctx = &response.ctx;
    let style = ctx.style();
    let frame = Frame::popup(&style);
    let screen = ctx.screen_rect().shrink(2.);
    let available = screen.size() - frame.total_margin().sum();
    let color = style.visuals.text_color();
    let font = egui::TextStyle::Body.resolve(&style);
    let row = ctx.fonts(|fonts| fonts.row_height(&font));
    if available.x < font.size || available.y < row {
        return;
    }
    let painter = ctx.layer_painter(LayerId::new(
        Order::Tooltip,
        egui::popup::tooltip_id(response.id, 0),
    ));
    let mut job = egui::text::LayoutJob::simple(text, font, color, available.x);
    job.wrap.max_rows = (available.y / row) as usize;
    let galley = painter.layout_job(job);

    // Measure before choosing the side, even on the first frame after a
    // slot swap. The interact rect excludes scrolled-out parts of a cell.
    let size = galley.size() + frame.total_margin().sum();
    let target = response.interact_rect;
    let mut pos = target.left_bottom() + Vec2::DOWN * 4.;
    let above = target.top() - 4. - size.y;
    if pos.y + size.y > screen.bottom() || (above >= screen.top() && ctx.input(|i| i.any_touches()))
    {
        pos.y = above;
    }
    pos = pos.min(screen.max - size).max(screen.min);
    let content = Rect::from_min_size(pos, size) - frame.total_margin();
    painter.add(frame.paint(content));
    painter.galley(content.min, galley, color);
}
