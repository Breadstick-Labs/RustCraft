//! The result well displays the host-verifiable offer. It is never a recipe.
use super::*;
use rustcraft_survival::{
    life::{Cell, TagName, TagOffer},
    progress::Mode,
    stonecutting::Target,
    workshop::{Kind, Offer},
};

#[derive(Default)]
pub(super) struct Feedback {
    blocked: Option<(Offer, Target)>,
    tag_blocked: Option<(TagOffer, Target)>,
    draft: Option<Draft>,
}

// The draft never enters the save or the network. Bind it to the input and
// anvil revision so a returned stack or another player cannot inherit text.
#[derive(PartialEq, Eq, Debug, Clone, Copy)]
struct Binding {
    at: Cell,
    input: Stack,
    owner: u64,
    nonce: u64,
}

impl Binding {
    fn current(actor: &Explorer) -> Option<Self> {
        let Station::Workshop(at, Kind::Anvil) = actor.station else {
            return None;
        };
        Some(Self {
            at,
            input: actor.tag_input()?,
            owner: actor.owner,
            nonce: actor.gear.nonce,
        })
    }
}

struct Draft {
    source: Binding,
    text: String,
}

impl Feedback {
    fn edit(&mut self, ui: &mut egui::Ui, actor: &Explorer) -> Option<TagOffer> {
        let Some(source) = Binding::current(actor) else {
            self.draft = None;
            self.tag_blocked = None;
            return None;
        };
        if self.draft.as_ref().is_none_or(|d| d.source != source) {
            self.tag_blocked = None;
            self.draft = Some(Draft {
                source,
                text: actor
                    .books
                    .tag_name(source.input)
                    .unwrap_or_default()
                    .to_owned(),
            });
        }
        let draft = self.draft.as_mut()?;
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            let title =
                (ui.available_width() >= 200.).then(|| ui.colored_label(classic::INK, "Name"));
            let field = egui::TextEdit::singleline(&mut draft.text)
                .hint_text("Name your mob")
                .margin(egui::Margin::symmetric(4, 0))
                .id_salt((
                    "mob-name",
                    source.at,
                    source.owner,
                    source.nonce,
                    source.input.meta,
                ))
                .char_limit(50)
                .desired_width(f32::INFINITY);
            let response = ui.add(field);
            if let Some(title) = title {
                response.labelled_by(title.id);
            }
        });
        self.tag(actor)
    }

    fn tag(&self, actor: &Explorer) -> Option<TagOffer> {
        let draft = self.draft.as_ref()?;
        (Some(draft.source) == Binding::current(actor)).then(|| actor.tag_offer(&draft.text))?
    }

    fn tag_status(&self, actor: &Explorer, offer: Option<TagOffer>) -> (String, Color32) {
        let ready = Color32::from_rgb(171, 228, 154);
        let Some(q) = offer else {
            let text = self.draft.as_ref().map_or("", |d| d.text.as_str());
            return if text.trim().is_empty() {
                ("Enter a name".into(), crate::game_app::HINT)
            } else if text.encode_utf16().count() > 50 {
                ("Shorten the name".into(), ERROR)
            } else if TagName::new(text).is_none() {
                ("Remove invalid characters".into(), ERROR)
            } else {
                ("Choose a different name".into(), crate::game_app::HINT)
            };
        };
        if !q.affordable {
            ("Need 1 level".into(), ERROR)
        } else if actor.mode == Mode::Creative {
            ("No cost in Creative".into(), ready)
        } else {
            ("Cost 1 level".into(), ready)
        }
    }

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
        self.blocked = None;
        self.tag_blocked = None;
        inventory::result_command(cmd, |target| {
            if actor.tag_input().is_some() {
                let tag = self.tag(actor).filter(|t| t.affordable)?;
                if Self::blocked(actor, target).is_some() {
                    self.tag_blocked = Some((tag, target));
                    return None;
                }
                return Some(tag.command(target));
            }
            let quote = actor.workshop().filter(|q| q.affordable)?;
            if Self::blocked(actor, target).is_some() {
                self.blocked = Some((quote, target));
                return None;
            }
            Some(quote.command(target))
        })
    }

    fn error(&mut self, actor: &Explorer, quote: Option<Offer>) -> Option<&'static str> {
        if let Some((old, target)) = self.tag_blocked {
            let error = Self::blocked(actor, target).filter(|_| Some(old) == self.tag(actor));
            if error.is_none() {
                self.tag_blocked = None;
            }
            return error;
        }
        let (old, target) = self.blocked?;
        let error = Self::blocked(actor, target).filter(|_| Some(old) == quote);
        if error.is_none() {
            self.blocked = None;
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
        (Kind::Anvil | Kind::Grindstone, None)
            if actor.pack.grid.shield_hint().is_some()
                && grid[..2].iter().all(|s| {
                    s.is_some_and(|s| s.id == rustcraft_survival::life::combat::SHIELD)
                }) =>
        {
            return ("Use matching designs or one plain shield".to_owned(), ERROR);
        }
        (_, None) => return ("These items cannot combine".to_owned(), ERROR),
        (Kind::Anvil, Some(0)) => "Add gear, a book or a name tag",
        (Kind::Anvil, _) if grid[0].is_some_and(|s| s.id == 403) => "Add a matching book",
        (Kind::Anvil, _) if grid[0].is_some_and(|s| s.armor_slot() == Some(3)) => {
            "Add material, boots or a Frost Walker book"
        }
        (Kind::Anvil, _) if grid[0].is_some_and(|s| s.id == 346) => "Add a rod or a fishing book",
        (Kind::Anvil, _)
            if grid[0].is_some_and(|s| s.id == rustcraft_survival::life::combat::SHIELD) =>
        {
            "Add planks or a matching shield"
        }
        (Kind::Anvil, _) => "Add material or matching gear",
        (Kind::Grindstone, _) if grid[0].or(grid[1]).is_some() => {
            return ("Add matching gear to repair".to_owned(), ERROR);
        }
        (Kind::Grindstone, _) => "Add enchanted gear, a book or a repair pair",
        (Kind::Smithing, Some(0)) => "Add a smithing template",
        (Kind::Smithing, Some(1))
            if grid[0].is_some_and(|s| rustcraft_survival::trim::is_template(s.id)) =>
        {
            "Add armor"
        }
        (Kind::Smithing, Some(2))
            if grid[0].is_some_and(|s| rustcraft_survival::trim::is_template(s.id)) =>
        {
            "Add a trim material"
        }
        (Kind::Smithing, Some(1)) => "Add diamond gear",
        (Kind::Smithing, _) => "Add a netherite ingot",
    };
    (hint.to_owned(), HINT)
}

// The light repair hammer and dark smithing hammer share a stepped profile.
fn hammer(ui: &egui::Ui, layout: classic::Layout, smithing: bool) {
    let (steel, shine) = if smithing {
        (
            Color32::from_rgb(54, 61, 73),
            Color32::from_rgb(100, 112, 131),
        )
    } else {
        (Color32::from_gray(164), Color32::WHITE)
    };
    let ink = Color32::from_gray(28);
    let wood = Color32::from_rgb(135, 84, 39);
    // Draw the outline before the inlay so adjacent steps join cleanly.
    for outline in [true, false] {
        let tile = |x, y, color| {
            let r = layout.rect(x, y, 3., 3.);
            if outline {
                ui.painter().rect_filled(r.expand(layout.unit), 0., ink);
            } else {
                ui.painter().rect_filled(r, 0., color);
            }
        };
        for i in 0..10 {
            let offset = 1.5 * i as f32;
            tile(10. + offset, 22. - offset, wood);
        }
        for i in 0..8 {
            let offset = 1.5 * i as f32;
            for j in 0..4 {
                let depth = 1.5 * j as f32;
                tile(
                    22. + offset - depth,
                    1. + offset + depth,
                    if j == 3 { steel } else { shine },
                );
            }
        }
    }
}

pub(super) fn show(
    ui: &mut egui::Ui,
    actor: &Explorer,
    kind: Kind,
    actions: &mut sweep::Grid,
    feedback: &mut Feedback,
) {
    let offer = actor.workshop();
    let layout = classic::Layout::new(ui, 58.);
    let field = layout.rect(55., 0., 111., 19.);
    if kind == Kind::Anvil {
        ui.painter().rect_filled(field, 0., classic::WELL);
        classic::bevel(
            ui.painter(),
            field,
            layout.unit,
            classic::INK,
            Color32::WHITE,
        );
    }
    // The editor overlays the reserved diagram. Advancing the parent cursor
    // to the editor would put the status line on top of the input slots.
    let inset = egui::vec2(2. * layout.unit, 2.);
    let mut editor = ui.new_child(egui::UiBuilder::new().max_rect(field.shrink2(inset)));
    let tag = feedback.edit(&mut editor, actor);
    actions.tag = tag;
    let (status, color) = if actor.tag_input().is_some() {
        feedback.tag_status(actor, tag)
    } else {
        status(actor, kind, offer)
    };
    let roles: &[(f32, f32, &str)] = match kind {
        Kind::Anvil => {
            layout.plus(ui, 53., 36.);
            &[
                (26., 33., "Gear, enchanted book or name tag"),
                (75., 33., "Material, matching gear or enchanted book"),
            ]
        }
        Kind::Smithing => &[
            (7., 34., "Netherite upgrade or armor trim"),
            (25., 34., "Diamond gear or armor"),
            (43., 34., "Netherite ingot or trim material"),
        ],
        Kind::Grindstone => {
            for (x, y, w, h) in [
                (30., 10., 10., 45.),
                (74., 10., 10., 45.),
                (40., 0., 34., 45.),
            ] {
                classic::bevel(
                    ui.painter(),
                    layout.rect(x, y, w, h),
                    layout.unit,
                    classic::INK,
                    Color32::WHITE,
                );
            }
            &[(48., 3., "First item"), (48., 24., "Second item")]
        }
    };
    if kind != Kind::Grindstone {
        hammer(ui, layout, kind == Kind::Smithing);
    }
    for (i, &(x, y, role)) in roles.iter().enumerate() {
        let stack = actor.pack.grid.slots[i];
        slot_at(
            ui,
            layout.cell(x, y),
            stack,
            Slot::Grid(i as u8),
            actions,
            Some(stack.and_then(|s| actor.books.tag_name(s)).unwrap_or(role)),
        );
    }
    let (arrow, x, y) = match kind {
        Kind::Anvil => (102., 133., 33.),
        Kind::Grindstone => (95., 128., 18.),
        Kind::Smithing => (68., 97., 34.),
    };
    layout.arrow(ui, arrow, y + 1., 0.);
    if color == ERROR && offer.is_none() && tag.is_none() {
        let center = layout.cell(arrow + 2., y).center();
        for dx in [-1., 1.] {
            let d = egui::vec2(dx, 1.) * layout.unit * 5.;
            ui.painter()
                .line_segment([center - d, center + d], (3., Color32::DARK_RED));
        }
    }
    let result = offer
        .map(|q| q.result)
        .or_else(|| tag.map(|_| Stack::one(421)));
    let button = button_at(ui, layout.cell(x, y), result, Slot::CraftResult, actions);
    let mut label = tag.map_or_else(|| "Result".to_owned(), |t| t.text.to_string());
    if kind != Kind::Smithing || result.is_none() {
        label.push('\n');
        label.push_str(&status);
    }
    interact_named(
        button,
        result,
        Slot::CraftResult,
        &mut actions.cmd,
        label,
        offer.is_some_and(|q| q.affordable) || tag.is_some_and(|t| t.affordable),
    );
    let error = feedback.error(actor, offer);
    let tint = if error.is_some() || color == ERROR {
        Color32::DARK_RED
    } else if color == crate::game_app::HINT {
        classic::INK
    } else {
        Color32::from_rgb(18, 86, 31)
    };
    ui.vertical_centered(|ui| {
        ui.add(
            egui::Label::new(
                egui::RichText::new(error.unwrap_or(&status))
                    .size(14.)
                    .color(tint),
            )
            .wrap(),
        );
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
    }
}
