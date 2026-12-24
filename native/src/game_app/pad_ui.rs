use eframe::egui::{self, Context, Id, Ui, vec2};
#[derive(Default, Copy, Clone)]
pub(crate) struct Navigation {
    pub active: bool,
    pub initial_focus: bool,
    pub split: bool,
    pub quick: bool,
    pub section: i8,
    pub page: i8,
    pub scroll: f32,
    pub moved: bool,
}

pub(crate) fn id() -> Id {
    Id::new("controller-navigation")
}

pub(crate) fn navigation(ctx: &Context) -> Navigation {
    let mut nav = ctx
        .data(|d| d.get_temp::<Navigation>(id()))
        .unwrap_or_default();
    // egui can repeat layout, but each button edge belongs to one pass.
    if ctx.output(|o| o.num_completed_passes) > 0 {
        nav = Navigation {
            active: nav.active,
            ..Default::default()
        };
    }
    nav
}

pub(crate) fn target(ctx: &Context) -> Option<egui::Response> {
    ctx.memory(|m| m.focused())
        .and_then(|id| ctx.read_response(id))
}

pub(crate) fn scroll(ui: &Ui) {
    let nav = navigation(ui.ctx());
    if !nav.active {
        return;
    }
    if nav.scroll != 0. {
        ui.scroll_with_delta_animation(vec2(0., nav.scroll), egui::style::ScrollAnimation::none());
    } else if let Some(response) = target(ui.ctx())
        && response.layer_id == ui.layer_id()
        && (nav.moved || response.gained_focus())
        && ui.min_rect().intersects(response.rect)
        && !ui.clip_rect().shrink(2.).contains_rect(response.rect)
    {
        response.scroll_to_me_animation(None, egui::style::ScrollAnimation::none());
    }
}
