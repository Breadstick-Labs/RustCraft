//! The result well displays the host-verifiable offer. It is never a recipe.
use super::*;
use rustcraft_survival::{
    progress::Mode,
    stonecutting::Target,
    workshop::{Kind, Offer},
};

#[derive(Default)]
pub(super) struct Feedback(Option<(Offer, Target)>);

impl Feedback {
    // A failed move may become possible on the very next inventory update.
    fn blocked(actor: &Explorer, target: Target) -> Option<&'static str> {
        let items = &actor.pack.items;
        let slot = match target {
            Target::Cursor => {
                return actor
                    .pack
                    .cursor
                    .is_some()
                    .then_some("Put down the carried item");
            }
            Target::Inventory => {
                return items
                    .belt
                    .iter()
                    .chain(&items.bag)
                    .all(Option::is_some)
                    .then_some("Inventory full");
            }
            Target::Slot(Slot::Bag(i)) => items.bag.get(usize::from(i)),
            Target::Slot(Slot::Belt(i)) => items.belt.get(usize::from(i)),
            Target::Slot(_) => None,
        };
        (!matches!(slot, Some(None))).then_some("Choose an empty slot")
    }

    pub(super) fn command(&mut self, actor: &Explorer, cmd: Command) -> Option<Command> {
        self.0 = None;
        inventory::result_command(cmd, |target| {
            let quote = actor.workshop().filter(|q| q.affordable)?;
            if Self::blocked(actor, target).is_some() {
                self.0 = Some((quote, target));
                return None;
            }
            Some(quote.command(target))
        })
    }

    fn error(&mut self, actor: &Explorer, quote: Option<Offer>) -> Option<&'static str> {
        let (old, target) = self.0?;
        let error = Self::blocked(actor, target).filter(|_| Some(old) == quote);
        if error.is_none() {
            self.0 = None;
        }
        error
    }
}

const ERROR: Color32 = Color32::from_rgb(255, 161, 142);

fn status(actor: &Explorer, kind: Kind, offer: Option<Offer>) -> (String, Color32) {
    use crate::game_app::HINT;
    if let Some(q) = offer {
        let ready = Color32::from_rgb(171, 228, 154);
        let cost = q.levels;
        let have = actor.gear.levels;
        if !q.affordable {
            return (
                if cost >= 40 {
                    format!("Too expensive · {cost} levels")
                } else {
                    format!("Need {cost} · You have {have} levels")
                },
                ERROR,
            );
        }
        let text = match kind {
            Kind::Anvil if actor.mode == Mode::Creative => "No cost in Creative".to_owned(),
            Kind::Anvil => format!("Cost {cost} · You have {have} levels"),
            Kind::Grindstone => {
                if actor.pack.grid.slots[..2]
                    .iter()
                    .flatten()
                    .any(|s| s.spells().0 != 0)
                {
                    "Removes enchantments".to_owned()
                } else {
                    "Combine to repair".to_owned()
                }
            }
            Kind::Smithing => name(Some(q.result)),
        };
        return (text, ready);
    }
    let grid = &actor.pack.grid.slots;
    let missing = grid[..usize::from(kind.inputs())]
        .iter()
        .position(Option::is_none);
    let hint = match (kind, missing) {
        (_, None) => return ("These items cannot combine".to_owned(), ERROR),
        (Kind::Anvil, Some(0)) => "Add gear or an enchanted book",
        (Kind::Anvil, _) if grid[0].is_some_and(|s| s.id == 403) => "Add a matching book",
        (Kind::Anvil, _) if grid[0].is_some_and(|s| s.armor_slot() == Some(3)) => {
            "Add material, boots or a Frost Walker book"
        }
        (Kind::Anvil, _) => "Add material or matching gear",
        (Kind::Grindstone, _) if grid[0].or(grid[1]).is_some() => {
            return ("Add matching gear to repair".to_owned(), ERROR);
        }
        (Kind::Grindstone, _) => "Add enchanted gear, a book or a repair pair",
        (Kind::Smithing, Some(0)) => "Add a netherite upgrade template",
        (Kind::Smithing, Some(1)) => "Add diamond gear",
        (Kind::Smithing, _) => "Add a netherite ingot",
    };
    (hint.to_owned(), HINT)
}

pub(super) fn show(
    ui: &mut egui::Ui,
    actor: &Explorer,
    kind: Kind,
    actions: &mut sweep::Grid,
    feedback: &mut Feedback,
) {
    let offer = actor.workshop();
    let (status, color) = status(actor, kind, offer);
    let roles: &[(&str, &str)] = match kind {
        Kind::Anvil => &[
            ("Base", "Gear or enchanted book"),
            ("Add", "Material, matching gear or enchanted book"),
        ],
        Kind::Grindstone => &[("Gear", "First item"), ("Gear", "Second item")],
        Kind::Smithing => &[
            ("Template", "Netherite upgrade template"),
            ("Gear", "Diamond gear"),
            ("Ingot", "Netherite ingot"),
        ],
    };
    let side = side(ui.ctx());
    let compact = ui.available_width() < 270.;
    let font = if compact { 12. } else { 14. };
    let pitch = (ui.available_width() / (roles.len() as f32 + 1.5)).min(side * 2.);
    let gap = pitch - side;
    ui.add_space(18.);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.;
        let width = (roles.len() as f32 + 0.5) * pitch + side;
        ui.add_space((ui.available_width() - width) * 0.5);
        let mut well =
            |ui: &mut egui::Ui, index, stack: Option<Stack>, caption, role: &str, enabled| {
                let button = slot_button(ui, stack, index, false, actions);
                ui.painter().text(
                    button.rect.center_top() - egui::vec2(0., 2.),
                    Align2::CENTER_BOTTOM,
                    caption,
                    egui::FontId::proportional(font),
                    crate::game_app::HINT,
                );
                let mut label = role.to_owned();
                if stack.is_some() {
                    label.push_str(" · ");
                    label.push_str(&name(stack));
                }
                if index == Slot::CraftResult && (kind != Kind::Smithing || stack.is_none()) {
                    label.push('\n');
                    label.push_str(&status);
                }
                interact_named(button, stack, index, &mut actions.cmd, label, enabled);
            };
        for (i, &(caption, role)) in roles.iter().enumerate() {
            if i > 0 {
                ui.add_space(gap);
            }
            well(
                ui,
                Slot::Grid(i as u8),
                actor.pack.grid.slots[i],
                caption,
                role,
                true,
            );
        }
        let (arrow, _) =
            ui.allocate_exact_size(egui::vec2(gap + pitch * 0.5, side), egui::Sense::hover());
        inventory::craft_arrow(ui, arrow.center(), side);
        if color == ERROR && offer.is_none() {
            for dx in [-1., 1.] {
                let d = egui::vec2(dx, 1.) * side * 0.28;
                ui.painter()
                    .line_segment([arrow.center() - d, arrow.center() + d], (3., ERROR));
            }
        }
        well(
            ui,
            Slot::CraftResult,
            offer.map(|q| q.result),
            "Result",
            "Result",
            offer.is_some_and(|q| q.affordable),
        );
    });
    ui.vertical_centered(|ui| {
        // A blocked transfer must not move the wells under the pointer.
        let (text, tint) = match feedback.error(actor, offer) {
            Some(error) => (error, ERROR),
            None => (status.as_str(), color),
        };
        ui.label(egui::RichText::new(text).size(font + 1.).color(tint));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_distinguishes_insufficient_levels_from_invalid_inputs_and_full_inventory() {
        let mut actor = Explorer::default();
        let mut feedback = Feedback::default();
        actor.station = Station::Workshop([1, 110, 0], Kind::Anvil);
        let sword = Stack {
            meta: 100,
            ..Stack::one(276)
        };
        actor.pack.grid.slots[0] = Some(sword);
        actor.pack.grid.slots[1] = Some(Stack::one(1));
        let take = Command::QuickMove(Slot::CraftResult);
        let check = |a: &Explorer| status(a, Kind::Anvil, a.workshop());
        assert!(check(&actor).0.contains("cannot combine"));
        assert!(feedback.command(&actor, take).is_none());
        actor.pack.grid.slots[1] = Some(Stack::one(264));
        assert!(check(&actor).0.contains("Need 1"));
        assert!(feedback.command(&actor, take).is_none());
        actor.gear.levels = 1;
        assert!(check(&actor).0.contains("Cost 1"));
        actor.pack.items.belt.fill(Some(sword));
        actor.pack.items.bag.fill(Some(sword));
        assert!(feedback.command(&actor, take).is_none());
        assert_eq!(
            feedback.error(&actor, actor.workshop()),
            Some("Inventory full")
        );
        let swap = Command::SwapBelt(Slot::CraftResult, 7);
        assert!(feedback.command(&actor, swap).is_none());
        actor.pack.items.belt[7] = None;
        assert!(feedback.error(&actor, actor.workshop()).is_none());
        assert!(matches!(
            feedback.command(&actor, swap),
            Some(Command::Workshop(_, Target::Slot(Slot::Belt(7))))
        ));
        // Six previous operations exceed the survival cap even with enough XP.
        actor.pack.grid.slots[0] = Some(Stack {
            meta: sword.meta | ((7 | (6 << 3)) << 13),
            ..sword
        });
        actor.gear.levels = 100;
        assert!(check(&actor).0.contains("Too expensive"));
        assert!(feedback.command(&actor, take).is_none());
        actor.mode = Mode::Creative;
        assert!(check(&actor).0.contains("No cost"));
        assert!(feedback.command(&actor, take).is_some());
        actor.item_set = ItemSet::Chest;
        assert!(feedback.command(&actor, take).is_none());
    }
}
