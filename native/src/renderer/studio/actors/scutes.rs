//! The preview carries the same piece, dye and wear as the live actor.
use super::*;
use rustcraft_survival::Stack;

pub(super) const CONDITION: [&str; 4] = ["New", "Light", "Medium", "Heavy"];
const WEAR: [u64; 4] = [0, 4, 20, 44];

pub(super) fn parse(option: Option<&str>) -> Result<Stack> {
    let i = CONDITION
        .iter()
        .position(|s| Some(*s) == option)
        .context("Choose New, Light, Medium or Heavy for wolf armor")?;
    Ok(Stack {
        meta: WEAR[i],
        ..Stack::one(703)
    })
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn controls(ui: &mut egui::Ui, piece: &mut Option<Stack>) {
    let mut grade = piece.and_then(|s| WEAR.iter().position(|&w| w == u64::from(s.damage())));
    egui::ComboBox::from_label("Wolf armor")
        .selected_text(grade.map_or("None", |i| CONDITION[i]))
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut grade, None, "None");
            for (i, label) in CONDITION.iter().enumerate() {
                ui.selectable_value(&mut grade, Some(i), *label);
            }
        });
    *piece = grade.map(|i| {
        let mut dye = piece.and_then(Stack::wolf_tint);
        ui.horizontal(|ui| {
            let mut color = dye.unwrap_or([199, 117, 94]);
            if ui.color_edit_button_srgb(&mut color).changed() {
                dye = Some(color);
            }
            if ui.button("Clear dye").clicked() {
                dye = None;
            }
        });
        let rgb = dye.map_or(0, |[r, g, b]| {
            u64::from(u32::from_be_bytes([0, r, g, b])) + 1
        });
        Stack {
            meta: (rgb << 13) | WEAR[i],
            ..Stack::one(703)
        }
    });
}
