//! Personal crafting controls share the equipment diagram's coordinate system.
use super::*;
use egui::{Rect, Sense, vec2};

// A closed green cookbook with a brass clasp, cream pages and a ribbon.
const BOOK: [&str; 14] = [
    "       ###      ",
    "     ##hhg#     ",
    "   ##hhgggg#    ",
    " ##hhggggggg#   ",
    "#shgggggggggg#  ",
    "#gshgggggggyyg# ",
    "#ggshggggyyggg# ",
    "#gggshgggggg##X#",
    "#Xgggshggg##ppX#",
    " #Xgggsh##pppr##",
    "  #Xggg#ppprr## ",
    "   #Xgg#pppr#   ",
    "    #XX#pp##    ",
    "     #####      ",
];

fn icon_button(ui: &mut egui::Ui, rect: Rect, label: &str, icon: &[&str]) -> bool {
    let response = ui.interact(rect, ui.id().with(label), Sense::click());
    let pressed = response.is_pointer_button_down_on();
    let active = response.hovered() || response.has_focus();
    let p = ui.painter();
    let edge = (rect.height() / 18.).round().max(1.);
    let outline = if active {
        Color32::from_rgb(39, 96, 47)
    } else {
        Color32::BLACK
    };
    p.rect_filled(rect, edge, outline);
    let face = rect.shrink(edge);
    p.rect_filled(
        face,
        0.,
        if active {
            Color32::from_gray(227)
        } else {
            classic::FACE
        },
    );
    let (light, dark) = (Color32::WHITE, Color32::from_gray(91));
    let (top, bottom) = if pressed {
        (dark, light)
    } else {
        (light, dark)
    };
    classic::bevel(p, face, edge, top, bottom);

    let unit = rect.height() / 18.;
    let size = vec2(icon[0].len() as f32, icon.len() as f32);
    let origin = rect.center() - size * unit * 0.5 + vec2(0., if pressed { edge } else { 0. });
    for (y, row) in icon.iter().enumerate() {
        for (x, pixel) in row.bytes().enumerate() {
            let color = match pixel {
                b'#' => Color32::from_rgb(22, 36, 23),
                b'X' => Color32::from_rgb(30, 77, 37),
                b's' => Color32::from_rgb(48, 107, 44),
                b'h' => Color32::from_rgb(138, 213, 103),
                b'g' => Color32::from_rgb(73, 158, 65),
                b'y' => Color32::from_rgb(255, 210, 82),
                b'p' => Color32::from_rgb(255, 245, 207),
                b'r' => Color32::from_rgb(180, 44, 36),
                _ => continue,
            };
            let min = origin + vec2(x as f32, y as f32) * unit;
            p.rect_filled(
                Rect::from_min_max(min.round(), (min + vec2(unit, unit)).round()),
                0.,
                color,
            );
        }
    }
    !tooltip::hint(&response, label, true) && response.clicked()
}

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
    if icon_button(ui, layout.rect(104., 54., 20., 18.), "Recipes", &BOOK) {
        *guide = Some(guide::Guide::new());
    }
    // Keyboard and gamepad have dedicated back controls. Touch needs a tap target.
    if touch
        && icon_button(
            ui,
            layout.rect(149., 54., 20., 18.),
            "Close inventory",
            &[
                "##      ##",
                "###    ###",
                " ###  ### ",
                "  ######  ",
                "   ####   ",
                "   ####   ",
                "  ######  ",
                " ###  ### ",
                "###    ###",
                "##      ##",
            ],
        )
    {
        actions.cmd = Some(Command::Close);
    }
}
