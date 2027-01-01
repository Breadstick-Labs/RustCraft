//! Personal crafting controls share the equipment diagram's coordinate system.
use super::*;

pub(super) fn controls(
    ui: &mut egui::Ui,
    layout: classic::Layout,
    touch: bool,
    guide: &mut Option<guide::Guide>,
    actions: &mut sweep::Grid,
) {
    let title = layout.rect(97., 0., 46., 9.);
    ui.painter().text(
        title.left_center(),
        Align2::LEFT_CENTER,
        "Crafting",
        egui::FontId::proportional((layout.unit * 7.).clamp(9., 21.)),
        classic::INK,
    );
    if menu_icon::pack_book(ui, layout.rect(104., 54., 20., 18.)) {
        *guide = Some(guide::Guide::new());
    }
    // Keyboard and gamepad have dedicated back controls. Touch needs a tap target.
    if touch && menu_icon::pack_close(ui, layout.rect(149., 54., 20., 18.)) {
        actions.cmd = Some(Command::Close);
    }
}
