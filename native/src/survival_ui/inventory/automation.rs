//! Both machines expose nine storage slots. Only a pulse can take the preview.
use super::*;

pub(super) fn show(
    ui: &mut egui::Ui,
    actor: &Explorer,
    storage: Option<&[Option<Stack>]>,
    actions: &mut sweep::Grid,
) {
    let disabled = match actor.station {
        Station::Crafter(_, mask) => Some(mask),
        Station::Dropper(_) => None,
        _ => return,
    };
    let side = side(ui.ctx());
    let pitch = side + ui.spacing().item_spacing.x;
    let height = pitch * 2. + side;
    let (area, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), height),
        egui::Sense::hover(),
    );
    let Some(slots) = storage.filter(|s| s.len() == 9) else {
        ui.painter().text(
            area.center(),
            Align2::CENTER_CENTER,
            "Waiting for inventory…",
            egui::FontId::proportional(15.),
            crate::game_app::HINT,
        );
        return;
    };
    let extra = if disabled.is_some() { 3. * pitch } else { 0. };
    let start = area.center() - egui::vec2(height + extra, height) * 0.5;
    for (i, &value) in slots.iter().enumerate() {
        let slot = Slot::Chest(i as u8);
        let offset = egui::vec2((i % 3) as f32, (i / 3) as f32) * pitch;
        let rect = egui::Rect::from_min_size(start + offset, egui::Vec2::splat(side));
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
            if disabled.is_some_and(|mask| mask & (1 << i) != 0) {
                locked(ui, slot, actor.pack.cursor.is_none(), actions);
            } else {
                grid_button(ui, value, slot, false, actions);
            }
        });
    }
    if disabled.is_some() {
        let result = rustcraft_survival::life::crafter_result(slots)
            .filter(|&stack| actor.item_set.allows(stack));
        let center = start + egui::vec2(5. * pitch, height * 0.5);
        craft_arrow(ui, center - egui::vec2(1.25 * pitch, 0.), side * 1.25);
        let rect = egui::Rect::from_center_size(center, egui::Vec2::splat(side));
        let preview = ui.interact(rect, ui.id().with("preview"), egui::Sense::hover());
        let label = if let Some(stack) = result {
            let mut label = format!("{} • Requires a redstone pulse", name(result));
            append_pot_materials(&mut label, stack);
            label
        } else {
            "No recipe".to_owned()
        };
        preview.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &label));
        tooltip::show(&preview, || label);
        let p = ui.painter();
        crate::game_app::slot_well(p, rect, false, result.is_some());
        paint_slot(p, rect, Slot::CraftResult, result);
        let font = egui::FontId::proportional((side * 0.5).clamp(12., 16.));
        let offset = egui::vec2(0., pitch);
        p.text(
            center - offset,
            Align2::CENTER_CENTER,
            "Preview",
            font.clone(),
            crate::game_app::HINT,
        );
        p.text(
            center + offset,
            Align2::CENTER_CENTER,
            if result.is_some() {
                "Pulse to craft"
            } else {
                "No recipe"
            },
            font,
            crate::game_app::HINT,
        );
    }
}

fn locked(ui: &mut egui::Ui, slot: Slot, empty_hand: bool, actions: &mut sweep::Grid) {
    let side = side(ui.ctx());
    let (rect, button) = ui.allocate_exact_size(egui::Vec2::splat(side), egui::Sense::click());
    let p = ui.painter();
    crate::game_app::slot_well(
        p,
        rect,
        button.contains_pointer() || button.has_focus(),
        false,
    );
    p.rect_filled(rect.shrink(3.), 0., Color32::from_rgb(51, 43, 57));
    // Blocky brass padlock with a cut-out keyhole, readable at 21 px.
    let unit = (side / 10.).floor();
    let gold = Color32::from_rgb(241, 178, 104);
    let ink = Color32::from_rgb(61, 42, 46);
    for (w, h, y, color) in [
        (4., 4., -1.5, gold),
        (2., 3., -1., ink),
        (6., 4., 1.5, gold),
        (1., 2., 1.5, ink),
    ] {
        p.rect_filled(
            egui::Rect::from_center_size(
                rect.center() + egui::vec2(0., y * unit),
                egui::vec2(w, h) * unit,
            ),
            0.,
            color,
        );
    }
    let label = if empty_hand {
        "Enable slot"
    } else {
        "Slot disabled"
    };
    button.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, empty_hand, label));
    tooltip::show(&button, || label.to_owned());
    let nav = pad_ui::navigation(ui.ctx());
    if nav.active {
        actions.focus_cell(&button, slot);
    }
    // Track a press to reject stale releases, but never register a sweep destination.
    if empty_hand {
        actions
            .slots
            .push((slot, rect.intersect(ui.clip_rect()), None));
        if button.clicked() || button.secondary_clicked() || button.has_focus() && nav.split {
            actions.cmd = Some(Command::Click(slot, false));
        }
    }
}
