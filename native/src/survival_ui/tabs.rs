//! Creative filters never renumber the server palette.
use super::{Stack, egui, tooltip};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Tab {
    #[default]
    All,
    Build,
    Nature,
    Colors,
    Devices,
    Gear,
    Food,
    Materials,
    Creatures,
}

use Tab::*;

const TABS: [(Tab, &str, u16); 9] = [
    (All, "All items", 54),
    (Build, "Building", 45),
    (Nature, "Nature", 6),
    (Colors, "Colors", 35),
    (Devices, "Devices", 331),
    (Gear, "Equipment", 278),
    (Food, "Food", 260),
    (Materials, "Materials", 264),
    (Creatures, "Creatures", 52),
];

pub(super) fn category(stack: Stack) -> Tab {
    use rustcraft_survival::creative::{self, Category};
    match creative::category(stack) {
        Category::Build => Build,
        Category::Nature => Nature,
        Category::Colors => Colors,
        Category::Devices => Devices,
        Category::Gear => Gear,
        Category::Food => Food,
        Category::Materials | Category::Auto => Materials,
        Category::Creatures => Creatures,
    }
}

impl Tab {
    pub(super) fn accepts(self, stack: Stack) -> bool {
        self == All || self == category(stack)
    }

    pub(super) fn label(self) -> &'static str {
        TABS[self as usize].1
    }

    pub(super) fn show(&mut self, ui: &mut egui::Ui, compact: bool) -> bool {
        let previous = *self;
        let page = super::pad_ui::navigation(ui.ctx()).page;
        if page != 0
            && let Some(i) = TABS.iter().position(|t| t.0 == previous)
        {
            *self = TABS[(i as i8 + page).rem_euclid(TABS.len() as i8) as usize].0;
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.;
            let width = (ui.available_width() - 16.) / 9.;
            let height = width.min(if compact { 32. } else { 44. });
            for (tab, label, id) in TABS {
                let (r, response) =
                    ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
                if response.clicked() {
                    *self = tab;
                }
                let active = *self == tab;
                let p = ui.painter();
                let focus = response.hovered() || response.has_focus();
                let fill = match (active, focus) {
                    (true, _) => ui.visuals().selection.bg_fill,
                    (_, true) => ui.visuals().widgets.inactive.bg_fill,
                    _ => ui.visuals().extreme_bg_color,
                };
                p.rect_filled(r, 0., fill);
                crate::game_app::theme::tab_edges(&response, ui, active);
                let center = r.center() - egui::vec2(0., 1.);
                let icon = egui::Rect::from_center_size(center, egui::Vec2::splat(height * 0.76));
                crate::item_art::icon(p, icon, Stack::one(id));
                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::SelectableLabel,
                        true,
                        active,
                        label,
                    )
                });
                tooltip::show(&response, || label.to_owned());
            }
        });
        *self != previous
    }
}

#[test]
fn tabs_partition_the_complete_catalog_without_moving_any_server_slot() {
    let meal = Stack {
        meta: 15,
        ..Stack::one(351)
    };
    assert!(Materials.accepts(meal));
    assert!(Colors.accepts(Stack::dye(15).unwrap()));
    let mut counts = [0usize; 9];
    for (index, (tab, label, icon)) in TABS.into_iter().enumerate() {
        assert_eq!(tab.label(), label);
        assert_eq!(index, tab as usize);
        assert!(
            rustcraft_survival::creative::search("")
                .any(|(_, s, _)| s.id == icon && tab.accepts(s))
        );
        for (server_index, stack, _) in rustcraft_survival::creative::search("") {
            if tab.accepts(stack) {
                counts[index] += 1;
                assert_eq!(
                    Some(stack),
                    rustcraft_survival::creative::stack(server_index.into())
                );
            }
        }
    }
    assert!(counts.iter().all(|n| *n > 0));
    assert_eq!(counts[0], counts[1..].iter().sum::<usize>());
    let switches = rustcraft_survival::creative::search("")
        .filter(|(_, s, _)| matches!(s.id, 70 | 72 | 77 | 178 | 179 | 206..=208 | 4284..=4287))
        .map(|(_, s, _)| s)
        .collect::<Vec<_>>();
    assert_eq!(switches.len(), 36);
    assert!(switches.into_iter().all(|s| Devices.accepts(s)));
    for id in [76, 4275, 4276, 4277] {
        assert!(Devices.accepts(Stack::one(id)));
    }
    for id in [4278, 4279, 4281, 4282] {
        assert!(Nature.accepts(Stack::one(id)));
    }
    for id in [4291, 4292, 4293, 4377, 4378] {
        assert!(Devices.accepts(Stack::one(id)));
    }
    assert!(Build.accepts(Stack::one(4096)));
    assert!(!Build.accepts(Stack::one(263)));
    assert!((4296..=4300).all(|id| Build.accepts(Stack::one(id))));
    for (_, stack, _) in rustcraft_survival::creative::search("") {
        assert_eq!(
            Food.accepts(stack),
            stack.id == 354 || rustcraft_survival::life::consumable(stack.id),
            "{stack:?}"
        );
    }
    assert!(Gear.accepts(Stack::one(373)));
    assert!(Materials.accepts(Stack::one(662)));
    assert!((663..=671).all(|id| Gear.accepts(Stack::one(id))));
}

#[test]
fn equipment_profiles_always_appear_under_equipment() {
    for item in rustcraft_survival::ITEMS.iter().filter(|d| d.wear > 0) {
        let stack = Stack::one(item.id);
        assert!(Gear.accepts(stack), "{}", item.key.as_str());
        assert!(!Materials.accepts(stack));
    }
}
