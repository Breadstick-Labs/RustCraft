//! Animate the local hand and the transition between rest and waking.
//! The simulation chooses the checkpoint, wake position and time of day.
mod fishing;

use super::{
    Desktop, Menu,
    play::{PHYSICS_HZ, STEPS_PER_TICK},
};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect};
use rustcraft_survival::{
    Stack, item,
    life::{
        Activity, ActorView, Explorer, Feedback, Interaction, Life, Point, REST_TICKS, Ride,
        Station, consumable_stack, meal_ticks,
    },
    progress::Mode,
};

// The active driver has no free hand. Peers see seat and paddle
// state in the entity snapshot instead of a locally simulated fleet.
pub(super) fn rowing(
    life: &Life,
    actor: &Explorer,
    feet: Point,
    remote: Option<&[ActorView]>,
) -> bool {
    let Some(Ride::Craft(ticket)) = actor.mount else {
        return false;
    };
    if let Some(views) = remote {
        views.iter().any(|e| e.rowing_at(feet))
    } else {
        life.fleet.rowing(ticket)
    }
}

#[cfg(any(target_arch = "wasm32", test))]
pub(super) fn touch_meal(
    life: &Life,
    actor: &Explorer,
    player: &rustcraft_voxel::player::Player,
    remote: Option<&[ActorView]>,
) -> &'static str {
    if rowing(life, actor, player.feet, remote) {
        return "";
    }
    super::input::PlayInput::touch_meal_label(actor, player.slot)
}

fn feedback_layout(
    paint: &egui::Painter,
    area: Rect,
    label: String,
    compact: Option<f32>,
    meter: bool,
    award: bool,
) -> (std::sync::Arc<egui::Galley>, egui::Vec2) {
    let zoom = paint.ctx().zoom_factor();
    let tight = award && area.height() * zoom < 272.;
    let (width, font, mut padding) = if let Some(gap) = compact {
        let font = if tight { 8.5 } else { 10. };
        (gap - 10. / zoom, font / zoom, egui::vec2(8., 9.) / zoom)
    } else {
        (
            (area.width() - 48.).max(120.),
            if area.width() < 420. { 12. } else { 14. },
            egui::vec2(20., 14.),
        )
    };
    let text = paint.layout(
        label,
        FontId::proportional(font),
        Color32::from_rgb(251, 242, 221),
        width,
    );
    // Receipts and trade quotes do not need the progress track's bottom margin.
    if compact.is_some() && !meter && text.rows.len() > 1 {
        padding.y = if tight { 2. / zoom } else { 4. / zoom };
    }
    let size = text.size() + padding;
    (text, size)
}

fn feedback_position(
    area: Rect,
    riding: bool,
    compact_height: Option<f32>,
    belt_top: Option<f32>,
) -> Pos2 {
    // On touch screens even the mounted panel must clear the top toolbar.
    if let Some(height) = compact_height {
        // Armor, air, absorption and timed effects can raise the belt into
        // a multi-line quote. Mirror the prompt across the sight in that case.
        let offset = 12. + height * 0.5;
        let below = area.center().y + offset;
        let above = area.center().y - offset;
        let y = if belt_top.is_some_and(|top| below + height * 0.5 >= top) {
            above
        } else {
            below
        };
        return Pos2::new(area.center().x, y);
    }
    // Guard the rider silhouette and the landing area in external cameras.
    let y = if riding {
        area.top() + (area.height() * 0.24).clamp(66., 130.)
    } else {
        area.center().y + (area.height() * 0.16).clamp(40., 94.)
    };
    Pos2::new(area.center().x, y)
}

#[cfg(target_arch = "wasm32")]
fn capture_hint(zoom: f32) -> Option<(f32, f32)> {
    use wasm_bindgen::JsCast;
    let hint = web_sys::window()?
        .document()?
        .get_element_by_id("capture")?
        .dyn_into::<web_sys::HtmlElement>()
        .ok()?;
    if hint.hidden() {
        return None;
    }
    let top = hint.offset_top() as f32 / zoom;
    Some((top, top + hint.offset_height() as f32 / zoom))
}

// Leave room for the browser's unlocked-look instructions, including
// wrapped text and page zoom. On short screens use the gap above them.
#[cfg(any(target_arch = "wasm32", test))]
fn clear_hint(area: Rect, panel: Rect, (top, bottom): (f32, f32)) -> f32 {
    let top = top + area.top();
    let bottom = bottom + area.top();
    if panel.top() >= bottom + 4. || panel.bottom() <= top - 2. {
        return panel.center().y;
    }
    let below = bottom + panel.height() + 4.;
    if below < area.center().y - 12. || top < area.top() + 42. + panel.height() {
        bottom + panel.height() * 0.5 + 4.
    } else {
        top - panel.height() * 0.5 - 2.
    }
}

fn visitor_prompt(
    quote: Option<rustcraft_survival::life::recovery::TraderOffer>,
    browsing: Option<bool>,
    slot: usize,
    (main, offhand): (Option<Stack>, Option<Stack>),
    mode: Mode,
    press: &str,
) -> String {
    use rustcraft_survival::labels::name;
    if mode == Mode::Creative {
        return "Wandering Trader · Trade in Survival".to_owned();
    }
    let Some(offer) = quote else {
        return "Wandering Trader".to_owned();
    };
    // An unrelated stack in the other hand leaves browsing available.
    let hand = main.or_else(|| offhand.filter(|s| !offer.sold_out && s.covers(offer.cost)));
    let status = match browsing {
        None => "Trader",
        Some(true) => "Browsing",
        Some(false) => return "Wandering Trader · Trading with another player".to_owned(),
    };
    let title = format!("{status} · Slot {}/9", slot + 1);
    let give = name(Some(offer.cost));
    let get = name(Some(offer.goods));
    if hand.is_none() {
        let action = if browsing.is_some() {
            "close"
        } else {
            "browse"
        };
        let deal = if offer.sold_out {
            format!("{get} sold out")
        } else {
            format!("{give} for {get}")
        };
        format!("{title} · {deal} · {press} to {action}")
    } else if offer.sold_out {
        format!("{title} · {get} sold out · Switch slots")
    } else if hand.is_some_and(|s| s.covers(offer.cost)) {
        format!("{title} · {press} to trade {give} for {get}")
    } else {
        format!("{title} · Hold {give} for {get} · Switch slots for offers")
    }
}

fn village_prompt(
    e: &rustcraft_survival::life::Actor,
    (items, slot, offhand): (&rustcraft_survival::Inventory, usize, Option<Stack>),
    mode: Mode,
    (press, sneak, sneaking): (&str, &str, bool),
    village: &rustcraft_survival::life::recovery::VillageView,
    (emeralds, generator): (bool, rustcraft_voxel::Generator),
    compact: bool,
) -> String {
    use rustcraft_survival::{labels, life::Body};
    let label = |s: Stack| {
        if compact && s.id != 403 {
            labels::name(Some(s))
        } else {
            labels::tooltip::trade_label(s)
        }
    };
    let hand = items
        .belt
        .get(slot)
        .copied()
        .flatten()
        .or(offhand.filter(|s| s.valid()));
    if let Some(look) = e.zombie_villager() {
        let name = if matches!(e.body, Body::Young(_)) {
            "Child"
        } else {
            look.profession.name()
        };
        let title = format!("{} · {name} · Zombie Villager", look.origin.name());
        return match village.patient(e.id) {
            Some(p) if p.remaining > 0 => {
                format!("{title} · Curing · {}s", p.remaining.div_ceil(20))
            }
            Some(p) if p.weak && hand.is_some_and(|s| s.id == 322 && s.meta == 0) => {
                format!("{title} · {press} to cure")
            }
            Some(p) if p.weak => format!("{title} · Give a golden apple"),
            Some(_) => format!("{title} · Splash Weakness, then give a golden apple"),
            None => title,
        };
    }
    let look = e.villager().expect("villager target");
    let origin = look.origin.name();
    if matches!(e.body, Body::Young(_)) {
        return format!("{origin} child · Growing up");
    }
    let grateful = village.grateful.contains(&e.id);
    let title = format!(
        "{origin} · {}{}",
        look.profession.name(),
        if grateful { " · Grateful" } else { "" }
    );
    if hand.is_some_and(|s| s.id == 297) {
        return format!("{title} · {press} with 3 bread to feed");
    }
    if look.profession.offer().is_none() {
        return format!("{title} · Feed 3 bread");
    }
    if mode == Mode::Creative {
        return format!("{title} · Trade in Survival");
    }
    if emeralds && let Some(q) = village.market_offer(e, slot, hand) {
        if !q.available_in(generator) {
            return if compact {
                "No landmarks · Try another slot".into()
            } else {
                format!("{title} · Explorer maps need landmarks · Move emeralds to browse")
            };
        }
        if slot == 8
            && hand.is_some_and(|s| s.id == 388)
            && let Some(tenth) = village.market_offer_with_stance(e, slot, hand, true)
            && tenth != q
        {
            let (page, selected) = if sneaking {
                ("10/10", tenth)
            } else {
                ("9/10", q)
            };
            let action = if selected.sold_out {
                "Sold out"
            } else if selected.payable(items, slot, offhand) {
                press
            } else {
                "Blocked"
            };
            let price = label(selected.cost);
            let piece = label(selected.goods);
            let change = if sneaking {
                "Stand for 9".to_owned()
            } else if sneak == "Unbound" {
                "Bind Sneak for 10".to_owned()
            } else {
                format!("{sneak} for 10")
            };
            let line = format!("{page} · {action} · {price} → {piece} · {change}");
            return if compact {
                line
            } else {
                format!("{title} · Sale {line}")
            };
        }
        let title = format!("{title} · Slot {}/9", slot + 1);
        let give = match q.ingredient {
            Some(ingredient) => format!("{} + {}", label(q.cost), label(ingredient)),
            None => label(q.cost),
        };
        let get = label(if q.goods.id == 682 {
            Stack::one(682)
        } else {
            q.goods
        });
        // The narrow strip between the touch pads only holds a few lines.
        // Give the complete quote priority over the title and browsing tips.
        if compact {
            let action = if q.sold_out {
                "Sold out"
            } else if q.payable(items, slot, offhand) {
                press
            } else {
                "Blocked"
            };
            return format!("{action} · {give} → {get}");
        }
        if q.sold_out {
            return format!("{title} · {give} for {get} sold out · Restocks at work");
        }
        if q.payable(items, slot, offhand) {
            let hint = if q.cost.id == 388 {
                "Move emeralds to browse"
            } else {
                "Empty slots show requests"
            };
            return format!("{title} · {press} to trade {give} for {get} · {hint}");
        }
        if let Some(ingredient) = q.ingredient {
            let payment = if q.cost.count == 1 {
                "an emerald".to_owned()
            } else {
                label(q.cost)
            };
            return format!(
                "{title} · Hold {payment} and carry {} for {get} · Leave room",
                label(ingredient)
            );
        }
        if hand.is_some_and(|s| s.covers(q.cost)) {
            return format!("{title} · Make room for {get}");
        }
        let hint = if q.cost.id == 388 {
            "Move emeralds to browse"
        } else if hand.is_some_and(|s| s.id == 388) {
            "Trade to unlock more offers"
        } else {
            "Switch slots for requests · Hold emeralds to buy"
        };
        return format!("{title} · Hold {give} for {get} · {hint}");
    }
    if emeralds && village.farmers.iter().any(|stock| stock.id == e.id) {
        if compact {
            return "No sale · Try an earlier slot".into();
        }
        return format!("{title} · No sale here · Move emeralds to an earlier slot");
    }
    let Some(offer) =
        look.profession
            .offer_with_orders(hand, village.orders_for(e.id), emeralds, e.sold_out())
    else {
        return format!("{title} · Sold out · Restocks at work");
    };
    let offer = offer.discounted(grateful, village.hero_level);
    if let Some((cost, goods)) = hand.and_then(|s| offer.exchange(s, emeralds)) {
        if compact {
            return format!("{press} · {} → {}", label(cost), label(goods));
        }
        return format!(
            "{title} · {press} to trade {} for {}",
            label(cost),
            label(goods)
        );
    }
    if offer.buys.is_quarry() {
        return format!("{title} · Buys {} for 1 emerald", label(offer.buys));
    }
    let coin = if emeralds { "emerald" } else { "gold nugget" };
    if compact {
        // Legacy workbenches can use either currency. Both numbers refer
        // to the same coin, so name it once above the two exchange rates.
        return format!(
            "{coin} · {} → 1 · {} → {}",
            label(offer.buys),
            offer.price,
            label(offer.sells)
        );
    }
    format!(
        "{title} · Buys {} for 1 {coin} · Sells {} for {} {coin}{}",
        label(offer.buys),
        label(offer.sells),
        offer.price,
        if offer.price == 1 { "" } else { "s" }
    )
}

fn ease(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

// The same transition drives the camera and the overlay, regardless
// of whether a completed rest was allowed to advance the sky.
fn wake_tick(notice: Option<(Feedback, u64)>) -> Option<u64> {
    match notice {
        Some((Feedback::Morning | Feedback::Rested | Feedback::NoSkip, at)) => Some(at),
        _ => None,
    }
}

// The foreground fade replaces the HUD. Keep the visibility test for
// timed journal notices and the fade itself on the same animation frame.
fn sleep_overlay(
    interaction: Interaction,
    fraction: impl Fn(u64, u64) -> f32,
) -> Option<(f32, bool)> {
    if let Activity::Resting { started, .. } = interaction.activity {
        return Some((fraction(started, REST_TICKS), true));
    }
    let wake = fraction(wake_tick(interaction.notice)?, 14);
    (wake < 1.).then_some((1. - wake, false))
}

// Keep screen-reader announcements and the on-screen HUD in sync.
fn sleep_caption(note: Option<Feedback>) -> std::borrow::Cow<'static, str> {
    match note {
        Some(Feedback::Waiting(ready, required)) => {
            format!("Waiting for sleepers · {ready}/{required}").into()
        }
        _ => "Resting".into(),
    }
}

#[cfg(any(target_arch = "wasm32", test))]
fn rest_description(note: Option<Feedback>, action: &str) -> String {
    format!("{} · {action} to wake", sleep_caption(note))
}

#[test]
fn rest_descriptions_include_the_live_count_and_input_for_the_device() {
    assert_eq!(
        rest_description(None, "Right-click"),
        "Resting · Right-click to wake"
    );
    assert_eq!(
        rest_description(Some(Feedback::Waiting(1, 3)), "Tap Use"),
        "Waiting for sleepers · 1/3 · Tap Use to wake"
    );
}

fn notice_text(note: Feedback) -> &'static str {
    use Feedback::*;
    match note {
        Hold => "Hold to finish",
        Ate(_, _) => "Meal finished",
        Waiting(_, _) => "Waiting for sleepers",
        Full => "Food full · 20/20",
        Drank => "Milk · Effects cleared",
        FinishedBottle => "Drink finished",
        DrewWater => "Collected water",
        PouredWater => "Poured water",
        Milked => "Bucket filled · Milk",
        StewReady => "Bowl filled · Mushroom stew",
        Dyed => "Dye applied",
        SignGlow(true) => "Glow ink applied",
        SignGlow(false) => "Glow ink removed",
        Sheared => "Sheared",
        NeedsGrass => "Let the sheep graze to regrow its wool",
        NeedsAdult => "Wait for this animal to grow up",
        SameDye => "The fleece is already this color",
        NeedsMooshroom => "Try this on a mooshroom",
        Fed => "Fed · Ready to pair",
        Ready => "Already fed · Ready to pair",
        Born => "New offspring",
        Recovering => "Recently bred · Let this animal rest",
        Healed => "Wolf fed",
        Grew => "Fed · Growing faster",
        Tamed => "The wolf trusts you",
        Taming => "The wolf is still wary",
        NotOwner => "Only the owner can do that",
        NoLandmark => "No matching landmark nearby",
        FedSittingWolf => "Fed · Wolf is sitting",
        DebugStick(..) => "Debug Stick",
        DebugBlocked => "That change is blocked",
        CommandCart(_) => "Use /logic cart day|night|clear|inspect",
        WolfFull => "Already fed · Wolf is sitting",
        BedSite => "Beds need two clear spaces on level ground",
        AimBed => "Aim a little higher at the mattress",
        AnchorSet => "Respawn set at Nether anchor",
        ParrotLost => "Your parrot died after eating a cookie",
        AnchorMissing => "Anchor missing, empty or blocked · Returned to world spawn",
        BedBlocked => "Bed is missing a half or there’s no room to wake",
        TooFar => "Move closer to the bed",
        Occupied => "Someone is already sleeping here",
        NoSkip => "Rested · Night skip disabled",
        NightOnly => "Respawn set · Sleep at night or during a storm",
        Unsafe => "You may not rest now, there are monsters nearby",
        Interrupted => "Rest interrupted",
        Morning => "Good morning",
        Rested => "Rested · Time is paused",
    }
}

pub(super) fn is_drink(id: u16) -> bool {
    matches!(id, 335 | 373 | 620 | 677)
}

fn too_full(id: u16, food: u8) -> bool {
    food >= 20 && !rustcraft_survival::life::can_eat_full(id)
}

fn meal_prompt(id: u16, touch: bool, shortcut: Option<&str>, use_hint: &str) -> String {
    let drink = is_drink(id);
    if touch {
        return if drink { "Hold Drink" } else { "Hold Eat" }.into();
    }
    // A clear block ray can still hit a vehicle or an animal.
    let hold = if let Some(key) = shortcut {
        format!("Hold {key}")
    } else {
        let name = if use_hint == "Right-click" {
            "right-click"
        } else {
            use_hint
        };
        format!("Aim away · Hold {name}")
    };
    let verb = if drink { "drink" } else { "eat" };
    format!("{hold} to {verb}")
}

fn bottle_prompt(action: &str, stack: Stack) -> String {
    let bottle = rustcraft_survival::labels::name(Some(Stack { count: 1, ..stack }));
    format!("{action} · {bottle}")
}

fn held_meal_prompt(
    stack: Stack,
    touch: bool,
    shortcut: Option<&str>,
    press: Option<&str>,
) -> String {
    let prompt = if !touch && shortcut.is_none() && press.is_none() {
        "Assign an Eat key".to_owned()
    } else {
        meal_prompt(stack.id, touch, shortcut, press.unwrap_or_default())
    };
    if stack.id == 677 {
        bottle_prompt(&prompt, stack)
    } else {
        prompt
    }
}

fn farm_prompt(
    block: rustcraft_voxel::Block,
    stack: Option<Stack>,
    sneaking: bool,
    press: &str,
) -> Option<String> {
    use rustcraft_voxel::Block;
    if block == Block::Farmland
        && stack
            .and_then(rustcraft_survival::placement::block)
            .is_some_and(|crop| {
                crop.crop_age().is_some() || matches!(crop, Block::PumpkinStem | Block::MelonStem)
            })
    {
        return Some(format!("{press} on top to plant"));
    }
    if sneaking && stack.is_some() {
        return None;
    }
    match block.compost_level()? {
        8 => Some(format!("{press} to collect bone meal")),
        _ if !stack.is_some_and(Stack::compostable) => None,
        7 => Some("Composting…".into()),
        _ => Some(format!("{press} to compost")),
    }
}

fn current_notice(note: Feedback, stack: Option<rustcraft_survival::Stack>, food: u8) -> bool {
    match note {
        Feedback::DebugStick(..) | Feedback::DebugBlocked => {
            return stack.is_some_and(|s| s.id == 837);
        }
        Feedback::BedSite => return stack.is_some_and(|s| matches!(s.id, 26 | 355 | 4173)),
        Feedback::AimBed => return stack.is_none(),
        _ => {}
    }
    let Some(hand) = stack.filter(|s| consumable_stack(*s)) else {
        return !matches!(note, Feedback::Hold | Feedback::Full);
    };
    let full = too_full(hand.id, food);
    match note {
        Feedback::Hold => !full,
        Feedback::Full => full,
        _ => true,
    }
}

#[test]
fn debug_feedback_tracks_the_hand_that_used_the_stick() {
    let mut actor = Explorer::default();
    actor.gear.offhand = Some(Stack::one(837));
    actor.pack.items.belt[3] = Some(Stack::one(4));
    let notices = [Feedback::DebugBlocked, Feedback::DebugStick(0, 0, false)];
    for note in notices {
        actor.interaction.hand = rustcraft_survival::life::Hand::Off;
        assert!(current_notice(note, actor.interaction_stack(3), 20));
        actor.interaction.hand = rustcraft_survival::life::Hand::Main;
        assert!(!current_notice(note, actor.interaction_stack(3), 20));
    }
}

// A server reply can describe the meal from the previous selection. Keep the
// acknowledged transaction intact but never animate the newly selected stack.
fn presented_interaction(
    mut interaction: Interaction,
    selected: usize,
    held: Option<Stack>,
) -> Interaction {
    if let Activity::Eating { slot, item, .. } = interaction.activity
        && (selected != usize::from(slot)
            || !held.is_some_and(|s| s.id == item && consumable_stack(s)))
    {
        interaction.activity = Activity::Idle;
    }
    interaction
}

#[test]
fn delayed_meals_never_raise_the_new_selection_or_animate_a_splash_bottle() {
    for id in [260, 366, 335, 373] {
        let meal = Interaction {
            activity: Activity::Eating {
                started: 20,
                slot: 2,
                item: id,
            },
            ..Interaction::default()
        };
        let stack = Some(Stack::one(id));
        let shown = presented_interaction(meal, 2, stack);
        assert_eq!(shown.gesture(36).meal_tick, Some(16));
        assert_eq!(shown.activity, meal.activity);
        for (slot, replacement) in [
            (0, stack),
            (0, Some(Stack::one(4))),
            (2, Some(Stack::one(4))),
            (2, None),
            (
                2,
                Some(Stack {
                    meta: 0x4000,
                    ..Stack::one(373)
                }),
            ),
        ] {
            let paused = presented_interaction(meal, slot, replacement);
            assert_eq!(paused.activity, Activity::Idle);
            assert_eq!(paused.gesture(36).meal_tick, None);
        }
        assert!(meal.eating());
    }
}

impl Desktop {
    pub(super) fn displayed_interaction(&self) -> Interaction {
        let slot = self.player.slot;
        presented_interaction(
            self.explorer.interaction,
            slot,
            self.explorer.stack_in(self.explorer.interaction.hand, slot),
        )
    }
    fn visible_notice(&self) -> Option<Feedback> {
        self.explorer
            .interaction
            .message(self.life.time)
            .filter(|n| {
                current_notice(
                    *n,
                    self.explorer
                        .stack_in(self.explorer.interaction.hand, self.player.slot),
                    if self.explorer.mode == Mode::Creative {
                        0
                    } else {
                        self.explorer.vitals.food
                    },
                )
            })
    }
    #[cfg(target_arch = "wasm32")]
    pub(super) fn interaction_label(&self) -> std::borrow::Cow<'static, str> {
        if self.menu != Menu::Play {
            return "".into();
        }
        let interaction = self.displayed_interaction();
        match interaction.activity {
            Activity::Idle => self.visible_notice().map_or("", notice_text).into(),
            Activity::Resting { .. } => rest_description(
                interaction.message(self.life.time),
                self.prefs.use_hint(crate::survival_ui::touch()),
            )
            .into(),
            other => other.label().into(),
        }
    }

    pub(super) fn action_fraction(&self, started: u64, ticks: u64) -> f32 {
        let sub = if self.online.playing {
            0.
        } else {
            ((self.tick % STEPS_PER_TICK) as f32 + self.elapsed * PHYSICS_HZ)
                / STEPS_PER_TICK as f32
        };
        ((self.life.time.saturating_sub(started) as f32 + sub) / ticks as f32).clamp(0., 1.)
    }

    pub(super) fn recline(&self) -> f32 {
        if !self.prefs.view_bobbing || !matches!(self.menu, Menu::Play | Menu::Paused) {
            return 0.;
        }
        if let Activity::Resting { started, .. } = self.explorer.interaction.activity {
            ease(self.action_fraction(started, REST_TICKS) * 3.5)
        } else if let Some(at) = wake_tick(self.explorer.interaction.notice) {
            1. - ease(self.action_fraction(at, 14))
        } else {
            0.
        }
    }

    pub(super) fn sleep_transition(&self) -> Option<(f32, bool)> {
        sleep_overlay(self.explorer.interaction, |at, ticks| {
            self.action_fraction(at, ticks)
        })
    }

    pub(super) fn sleep_hud(&self, ctx: &egui::Context) -> bool {
        let Some((t, closing)) = self.sleep_transition() else {
            return false;
        };
        let area = ctx.screen_rect();
        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, "rest".into()));
        let shade = if closing { ease(t * 1.25) } else { ease(t) };
        p.rect_filled(
            area,
            0.,
            Color32::from_rgba_unmultiplied(4, 7, 18, (255. * shade) as u8),
        );
        if closing && !self.hide_hud {
            let mut center = area.center();
            if self.view_mode != super::view::ViewMode::FirstPerson {
                center.y += 0.25 * area.height();
            }
            let ink = Color32::from_rgb(247, 235, 206);
            let hint = Color32::from_rgb(190, 208, 224);
            let radius = 92_f32.min(area.width() * 0.25);
            // The crescent travels along the same arc as the elapsed night.
            let orbit = |u: f32| {
                center
                    + egui::vec2(
                        (u * 2. - 1.) * radius,
                        -30. - (std::f32::consts::PI * u).sin() * 30.,
                    )
            };
            for i in 0..=20 {
                let u = i as f32 / 20.;
                if (t - u).abs() * radius * 2. > 13. {
                    p.circle_filled(
                        orbit(u),
                        if i % 5 == 0 { 2. } else { 1. },
                        if u <= t {
                            ink
                        } else {
                            hint.gamma_multiply(0.55)
                        },
                    );
                }
            }
            let moon = orbit(t);
            p.circle_filled(moon, 9., ink);
            p.circle_filled(
                moon + egui::vec2(4., -3.),
                7.6,
                Color32::from_rgb(18, 25, 47),
            );
            let caption = sleep_caption(self.explorer.interaction.message(self.life.time));
            let wake = format!(
                "{} to wake",
                self.prefs.use_hint(crate::survival_ui::touch())
            );
            for (y, label, font, color) in [
                (1., caption.as_ref(), 21., ink),
                (30., wake.as_str(), 14., hint),
            ] {
                let at = center + egui::vec2(0., y);
                p.text(
                    at + egui::vec2(0., 1.5),
                    Align2::CENTER_CENTER,
                    label,
                    FontId::proportional(font),
                    Color32::BLACK,
                );
                p.text(
                    at,
                    Align2::CENTER_CENTER,
                    label,
                    FontId::proportional(font),
                    color,
                );
            }
        }
        true
    }

    pub(super) fn held_feedback(
        &mut self,
        paint: &egui::Painter,
        area: Rect,
        target: Option<[i32; 3]>,
        block: rustcraft_voxel::Block,
    ) -> Option<Rect> {
        if !matches!(self.explorer.station, Station::Closed) || self.explorer.vitals.health == 0 {
            return None;
        }
        let activity = self.displayed_interaction();
        let stack = if activity.eating() {
            self.explorer.stack_in(activity.hand, self.player.slot)
        } else {
            self.explorer.pack.items.belt[self.player.slot].or(self.explorer.gear.offhand)
        };
        let food = self.explorer.vitals.food;
        let touch = crate::survival_ui::touch();
        let gamepad = !touch && super::pad_ui::navigation(paint.ctx()).active;
        let press = if gamepad {
            self.prefs.controller.use_button()
        } else {
            self.prefs.use_hint(touch)
        };
        let sneak = if touch {
            "Down"
        } else if gamepad {
            self.prefs.controller.sneak_button()
        } else {
            self.prefs.hint(crate::preferences::Binding::Sneak)
        };
        let shortcut = self
            .prefs
            .button(crate::preferences::Binding::Eat)
            .filter(|_| !gamepad)
            .map(crate::preferences::Button::name);
        let craft = matches!(
            self.explorer.mount,
            Some(rustcraft_survival::life::Ride::Craft(_))
        );
        let hold = if gamepad {
            Some(press)
        } else {
            self.prefs.held_use_hint()
        };
        let hint = |s| held_meal_prompt(s, touch, shortcut, hold);
        let creative = self.explorer.mode == Mode::Creative;
        let alternative = |main: String| {
            if (touch || shortcut.is_some())
                && let Some(s) = stack.filter(|s| consumable_stack(*s))
                && (creative || !too_full(s.id, food))
            {
                format!("{main} · {}", hint(s))
            } else {
                main
            }
        };
        #[cfg(not(target_arch = "wasm32"))]
        let compact: Option<f32> = None;
        #[cfg(target_arch = "wasm32")]
        let compact = super::view::touch_gap(paint.ctx());
        let mut meter = None;
        let notice = self.visible_notice();
        let label = if let Activity::Eating {
            started, item: id, ..
        } = activity.activity
        {
            meter = Some(self.action_fraction(started, meal_ticks(id)));
            if let Some(s) = stack.filter(|s| matches!(s.id, 373 | 677)) {
                bottle_prompt("Drinking", s)
            } else {
                let action = if is_drink(id) { "Drinking" } else { "Eating" };
                format!("{action} · {}", item(id).map_or("Meal", |d| d.name))
            }
        } else if self.menu == Menu::Play
            && !self.chat.open
            && !self.input.opening_inventory()
            && let Some(hint) = fishing::reel_hint(
                &self.life,
                &mut self.world,
                self.online
                    .playing
                    .then_some((&self.furnishings, self.subjects.as_slice())),
                &self.explorer,
                &self.player,
                press,
            )
        {
            hint
        } else if let Some(note) = notice.filter(|n| *n != Feedback::Hold) {
            use Feedback::*;
            match note {
                Ate(id, gain) if touch => format!(
                    "{} +{gain} · Food {food}/20",
                    item(id).map_or("Meal", |d| d.name)
                ),
                Ate(id, gain) => format!(
                    "{}   +{gain}   ·   Food {food}/20",
                    item(id).map_or("Meal", |d| d.name)
                ),
                CommandCart(status) => format!("{status} · /logic cart day|night|clear"),
                DebugStick(state, index, changed) => {
                    rustcraft_survival::life::logic::debug_notice(state, index, changed)
                }
                Waiting(ready, required) => format!("Waiting for sleepers · {ready}/{required}"),
                other => notice_text(other).to_owned(),
            }
        } else if rowing(
            &self.life,
            &self.explorer,
            self.player.feet,
            self.online.playing.then_some(&self.subjects),
        ) {
            // The driver can still see the last action's receipt. Their
            // hands become available for a new action when they coast.
            return None;
        } else if let Some(s) = stack.filter(|s| s.id == 421) {
            if let Some(text) = self.explorer.books.tag_name(s) {
                format!("{press} to name a mob · {text}")
            } else if s.meta == 0 {
                "Name Tag · Write a name at an anvil".to_owned()
            } else {
                "Name Tag".to_owned()
            }
        } else if let Some((text, charge)) = self.horse_hint(
            target,
            stack,
            touch,
            super::pad_ui::navigation(paint.ctx()).active,
        ) {
            meter = charge;
            text
        } else if (self.explorer.mount.is_none() || craft)
            && let Some(e) = {
                let p = self.aiming_view();
                ActorView::villager_target(&self.subjects, &mut self.world, &p, target)
            }
            && !self
                .life
                .mill
                .as_ref()
                .is_some_and(|m| m.trader == Some(e.id))
        {
            let local;
            let view = if self.online.playing {
                &self.remote.village
            } else {
                local = self.life.village_view(
                    self.player.feet,
                    self.explorer.owner,
                    std::slice::from_ref(e),
                );
                &local
            };
            use rustcraft_survival::life::{Body, Creature};
            if matches!(e.body, Body::Creature(Creature::WanderingTrader)) {
                visitor_prompt(
                    view.trader_offer(e, self.player.slot),
                    view.traders
                        .iter()
                        .find(|t| t.id == e.id)
                        .and_then(|t| t.browsing),
                    self.player.slot,
                    (
                        self.explorer.pack.items.belt[self.player.slot],
                        self.explorer.gear.offhand,
                    ),
                    self.explorer.mode,
                    press,
                )
            } else {
                village_prompt(
                    e,
                    (
                        &self.explorer.pack.items,
                        self.player.slot,
                        self.explorer.gear.offhand,
                    ),
                    self.explorer.mode,
                    (
                        press,
                        sneak,
                        if self.explorer.mount.is_none() && !self.explorer.flying {
                            self.input.descend
                        } else {
                            self.player.sneaking
                        },
                    ),
                    view,
                    (
                        self.explorer.journey.emerald_market(self.world.generator()),
                        self.world.generator(),
                    ),
                    compact.is_some_and(|gap| gap * paint.ctx().zoom_factor() < 240.),
                )
            }
        } else if (self.explorer.mount.is_none() || craft)
            && let Some(food_stack) = stack
            && let Some(kind) = {
                let p = self.aiming_view();
                ActorView::feeding_target(&self.subjects, &mut self.world, &p, target, food_stack)
            }
        {
            use rustcraft_survival::life::Creature::*;
            let name = match kind {
                Bee => "bee",
                Chicken => "chicken",
                Sheep => "sheep",
                Cow => "cow",
                Mooshroom => "mooshroom",
                Pig => "pig",
                Horse => "horse",
                Wolf => "wolf",
                _ => "animal",
            };
            alternative(format!("{press} to feed {name}"))
        } else if let Some(hint) = farm_prompt(block, stack, self.player.sneaking, press) {
            alternative(hint)
        } else if !(self.player.sneaking && stack.is_some())
            && let Some(kind) = rustcraft_survival::workshop::Kind::from_id(block.launch_id())
        {
            alternative(format!("{press} to open {}", kind.title()))
        } else if let Some(hand) = stack
            && let Some(hint) =
                rustcraft_survival::life::equipment::cauldron_hint(block, hand, press)
        {
            alternative(hint)
        } else if craft && !stack.is_some_and(consumable_stack) {
            format!("{sneak} to dismount")
        } else {
            let s = stack?;
            let id = s.id;
            if consumable_stack(s) {
                if !creative && too_full(id, food) {
                    "Food full · 20/20".to_owned()
                } else {
                    hint(s)
                }
            } else if !creative
                && self.explorer.mount.is_none()
                && matches!(id, 296 | 295 | 361 | 362 | 684 | 687 | 688 | 124)
            {
                let animal = match id {
                    296 => "animals",
                    124 => "sheep",
                    _ => "chickens",
                };
                format!("Aim at {animal} to feed them")
            } else {
                return None;
            }
        };
        let mounted = craft
            || matches!(
                self.explorer.mount,
                Some(rustcraft_survival::life::Ride::Horse(_))
            );
        let (text, size) = feedback_layout(
            paint,
            area,
            label,
            compact,
            meter.is_some(),
            self.brief_message().is_some(),
        );
        let belt_top = compact.and_then(|_| {
            paint
                .ctx()
                .memory(|m| m.area_rect("survival_belt").map(|r| r.top()))
        });
        let center = feedback_position(area, mounted, compact.map(|_| size.y), belt_top);
        #[cfg(target_arch = "wasm32")]
        let center = if mounted && let Some(hint) = capture_hint(paint.ctx().zoom_factor()) {
            let y = clear_hint(area, Rect::from_center_size(center, size), hint);
            Pos2::new(center.x, y)
        } else {
            center
        };
        let rect = Rect::from_center_size(center, size);
        paint.rect_filled(rect, 4., Color32::from_black_alpha(205));
        paint.galley(center - text.size() * 0.5, text, Color32::WHITE);
        if let Some(value) = meter {
            let line = Rect::from_min_max(
                rect.left_bottom() + egui::vec2(5., -4.),
                rect.right_bottom() - egui::vec2(5., 1.),
            );
            paint.rect_filled(line, 1., Color32::from_rgb(69, 55, 45));
            paint.rect_filled(
                Rect::from_min_size(line.min, egui::vec2(line.width() * value, line.height())),
                1.,
                Color32::from_rgb(253, 182, 82),
            );
        }
        compact.map(|_| rect)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_survival::Stack;
    use rustcraft_voxel::Generator;

    fn preview(
        e: &rustcraft_survival::life::Actor,
        hand: Option<Stack>,
        mode: Mode,
        press: &str,
        view: &rustcraft_survival::life::recovery::VillageView,
        emeralds: bool,
        slot: usize,
    ) -> String {
        let mut items = rustcraft_survival::Inventory::default();
        items.belt[slot] = hand;
        village_prompt(
            e,
            (&items, slot, None),
            mode,
            (press, "Shift", false),
            view,
            (emeralds, Generator::Fields),
            false,
        )
    }

    #[test]
    fn explorer_map_prompts_only_offer_payment_where_landmarks_exist() {
        use rustcraft_survival::life::{
            Body, Creature, Form,
            recovery::VillageView,
            villagers::{Origin, Outfit, Profession},
        };
        let mut life = Life::default();
        life.entity([0.; 3], Body::Creature(Creature::Villager), 20);
        let e = &mut life.entities[0];
        e.form = Form::Villager {
            outfit: Outfit {
                origin: Origin::Plains,
                profession: Profession::Cartographer,
            },
            exhausted: false,
        };
        let view = VillageView {
            farmers: vec![
                serde_json::from_value(serde_json::json!({"id":e.id,"level":5,"sold_out":0}))
                    .unwrap(),
            ],
            ..Default::default()
        };
        // The first three legacy sales are a blank map and two banners.
        let mut items = rustcraft_survival::Inventory::default();
        items.belt[3] = Some(Stack {
            count: 8,
            ..Stack::one(388)
        });
        items.bag[0] = Some(Stack::one(345));
        for compact in [true, false] {
            let prompt = |generator| {
                village_prompt(
                    e,
                    (&items, 3, None),
                    Mode::Survival,
                    ("Use", "Down", false),
                    &view,
                    (true, generator),
                    compact,
                )
            };
            let blocked = prompt(Generator::FieldsWilderness);
            assert!(
                blocked.contains("landmarks") && !blocked.contains("Use"),
                "{blocked}"
            );
            assert!(prompt(Generator::Fields).contains("Use"));
        }
    }

    #[test]
    fn armorer_prompt_identifies_the_selected_sale_even_when_blocked_or_sold() {
        use rustcraft_survival::life::{
            Body, Creature, Life,
            recovery::VillageView,
            villagers::{Origin, Outfit, Profession},
        };
        let mut life = Life::default();
        life.entity([0.; 3], Body::Creature(Creature::Villager), 20);
        let e = &mut life.entities[0];
        e.id = 19;
        e.form = rustcraft_survival::life::Form::Villager {
            outfit: Outfit {
                origin: Origin::Plains,
                profession: Profession::Armorer,
            },
            exhausted: false,
        };
        for (sneak, compact) in [("Down", true), ("R3", false), ("Z", false)] {
            let show = |sneaking, count, sold_out: u16, expanded_armorer| {
                let view = VillageView {
                    farmers: vec![serde_json::from_value(serde_json::json!({
                        "id":e.id,"level":5,"sold_out":sold_out,"expanded_armorer":expanded_armorer
                    })).unwrap()],
                    ..Default::default()
                };
                let mut items = rustcraft_survival::Inventory::default();
                items.belt[8] = Some(Stack {
                    count,
                    ..Stack::one(388)
                });
                village_prompt(
                    e,
                    (&items, 8, None),
                    Mode::Survival,
                    ("Tap Use", sneak, sneaking),
                    &view,
                    (true, Generator::Fields),
                    compact,
                )
            };
            let normal = show(false, 30, 0, true);
            assert!(
                normal.contains("9/10 · Tap Use")
                    && normal.contains("Diamond Helmet")
                    && normal.contains(&format!("{sneak} for 10")),
                "{normal}"
            );
            let tenth = show(true, 30, 0, true);
            assert!(
                tenth.contains("10/10 · Tap Use")
                    && tenth.contains("Diamond Chestplate")
                    && tenth.contains("×30")
                    && tenth.contains("Stand for 9"),
                "{tenth}"
            );
            let short = show(true, 29, 0, true);
            assert!(short.contains("10/10 · Blocked") && !short.contains("Tap Use"));
            assert!(show(true, 30, 512, true).contains("10/10 · Sold out"));
            assert!(!show(true, 30, 0, false).contains("/10"));
        }
    }

    #[test]
    fn lectern_prompts_identify_the_enchantment_and_both_inputs() {
        use rustcraft_survival::life::{
            Body, Creature, Life,
            recovery::VillageView,
            villagers::{Origin, Outfit, Profession},
        };
        let mut life = Life::default();
        life.entity([0.; 3], Body::Creature(Creature::Villager), 20);
        let e = &mut life.entities[0];
        e.form = rustcraft_survival::life::Form::Villager {
            outfit: Outfit {
                origin: Origin::Plains,
                profession: Profession::Librarian,
            },
            exhausted: false,
        };
        let view = VillageView {
            farmers: vec![
                serde_json::from_value(serde_json::json!({"id":e.id,"level":1,"sold_out":0}))
                    .unwrap(),
            ],
            ..Default::default()
        };
        let offer = view.market_offer(e, 0, Some(Stack::one(388))).unwrap();
        assert_eq!(offer.goods.id, 403);
        let mut items = rustcraft_survival::Inventory::default();
        items.belt[0] = Some(offer.cost);
        for has_book in [false, true] {
            items.bag[0] = has_book.then_some(Stack::one(340));
            for compact in [false, true] {
                let text = village_prompt(
                    e,
                    (&items, 0, None),
                    Mode::Survival,
                    ("Tap Use", "Down", false),
                    &view,
                    (true, Generator::Fields),
                    compact,
                );
                assert!(
                    text.contains(&format!("Emerald ×{}", offer.cost.count)),
                    "{text}"
                );
                assert!(
                    text.contains("Book")
                        && text.contains(offer.goods.spells().names().next().unwrap().0),
                    "{text}"
                );
                assert_eq!(text.contains("Tap Use"), has_book, "{text}");
                let left = items.belt[0].take();
                let from_left = village_prompt(
                    e,
                    (&items, 0, left),
                    Mode::Survival,
                    ("Tap Use", "Down", false),
                    &view,
                    (true, Generator::Fields),
                    compact,
                );
                assert_eq!(from_left, text);
                items.belt[0] = left;
            }
        }
    }

    #[test]
    fn fisherman_prompts_show_the_full_cost_and_only_offer_actions_when_both_inputs_fit() {
        use rustcraft_survival::life::{
            Body, Creature, Life,
            recovery::VillageView,
            villagers::{Origin, Outfit, Profession},
        };
        let mut life = Life::default();
        life.entity([0.; 3], Body::Creature(Creature::Villager), 20);
        let e = &mut life.entities[0];
        e.form = rustcraft_survival::life::Form::Villager {
            outfit: Outfit {
                origin: Origin::Plains,
                profession: Profession::Fisherman,
            },
            exhausted: false,
        };
        let mut view = VillageView::default();
        let pay = Some(Stack::one(388));
        let slot = (1..100)
            .find_map(|id| {
                e.id = id;
                view.farmers = vec![
                    serde_json::from_value(serde_json::json!({"id":id,"level":1,"sold_out":0}))
                        .unwrap(),
                ];
                (0..9).find(|&slot| {
                    view.market_offer(e, slot, pay)
                        .is_some_and(|q| q.goods.id == 350)
                })
            })
            .unwrap();
        let show = |items: &rustcraft_survival::Inventory| {
            village_prompt(
                e,
                (items, slot, None),
                Mode::Survival,
                ("Tap Use", "Down", false),
                &view,
                (true, Generator::Fields),
                false,
            )
        };
        let mut items = rustcraft_survival::Inventory::default();
        items.belt[slot] = pay;
        let short = show(&items);
        assert!(short.contains("emerald") && short.contains("Cod") && !short.contains("Tap Use"));
        items.bag[0] = Some(Stack {
            count: 6,
            ..Stack::one(349)
        });
        let ready = show(&items);
        assert!(ready.contains("Tap Use to trade Emerald + ") && ready.contains("Cooked Cod"));
        let touch = |inventory: &rustcraft_survival::Inventory| {
            village_prompt(
                e,
                (inventory, slot, None),
                Mode::Survival,
                ("Tap Use", "Down", false),
                &view,
                (true, Generator::Fields),
                true,
            )
        };
        let quote = touch(&items);
        assert!(
            quote.contains("Tap Use") && quote.contains("Emerald + Raw Cod ×6 → Cooked Cod ×6"),
            "{quote}"
        );
        items.bag[0] = None;
        let missing = touch(&items);
        assert!(!missing.contains("Tap Use") && missing.contains("Raw Cod ×6"));

        // Promotion adds the longer salmon listing. Exercise both sides
        // of the exchange, then browse past the last sale.
        e.id = 7;
        view.farmers = vec![
            serde_json::from_value(serde_json::json!({"id":7,"level":2,"sold_out":0})).unwrap(),
        ];
        let browse = |slot, count| {
            let mut pack = rustcraft_survival::Inventory::default();
            pack.belt[slot] = pay;
            if count > 0 {
                pack.bag[0] = Some(Stack {
                    count,
                    ..Stack::one(rustcraft_survival::fish::RAW_SALMON)
                });
            }
            village_prompt(
                e,
                (&pack, slot, None),
                Mode::Survival,
                ("Tap Use", "Down", false),
                &view,
                (true, Generator::Fields),
                true,
            )
        };
        let short = browse(2, 0);
        let salmon = browse(2, 6);
        let end = browse(8, 0);
        for price in [&short, &salmon] {
            assert!(
                price.contains("Emerald + Raw Salmon ×6 → Cooked Salmon ×6"),
                "{price}"
            );
        }
        assert!(!short.contains("Tap Use") && salmon.contains("Tap Use"));
        assert!(end.contains("earlier slot") && !end.contains("Tap Use"));
        let legacy = |emeralds| {
            village_prompt(
                e,
                (&items, slot, None),
                Mode::Survival,
                ("Tap Use", "Down", false),
                &VillageView::default(),
                (emeralds, Generator::Fields),
                true,
            )
        };
        let nuggets = legacy(false);
        let emerald = legacy(true);
        assert!(
            nuggets.contains("gold nugget · String ×20 → 1 · 1 → Cooked Cod ×6"),
            "{nuggets}"
        );
        assert!(
            emerald.contains("Tap Use · Emerald → Cooked Cod ×6"),
            "{emerald}"
        );
        let ctx = egui::Context::default();
        super::super::theme::configure_theme(&ctx);
        let zoom = 0.65;
        ctx.set_zoom_factor(zoom);
        let _ = ctx.run(Default::default(), |ctx| {
            let area = Rect::from_min_size(Pos2::ZERO, egui::vec2(320., 240.) / zoom);
            for label in [&quote, &missing, &short, &salmon, &end, &nuggets, &emerald] {
                let (text, size) = feedback_layout(
                    &ctx.debug_painter(),
                    area,
                    label.clone(),
                    Some(114. / zoom),
                    false,
                    false,
                );
                let center = feedback_position(area, false, Some(size.y), Some(175. / zoom));
                let rect = Rect::from_center_size(center, size) * zoom;
                assert!(rect.left() > 98. && rect.right() < 222.);
                assert!(
                    rect.top() > 127. && rect.bottom() < 175.,
                    "{rect:?} {}",
                    text.text()
                );
                // A player can earn a milestone before reading a quote.
                // At minimum height reserve a separate row for the award.
                let (_, tight) = feedback_layout(
                    &ctx.debug_painter(),
                    area,
                    label.clone(),
                    Some(114. / zoom),
                    false,
                    true,
                );
                let center = feedback_position(area, false, Some(tight.y), Some(130. / zoom));
                let panel = Rect::from_center_size(center, tight) * zoom;
                assert!(
                    panel.top() > 76. && panel.bottom() < 113.,
                    "{panel:?} {label}"
                );
                // A golden apple adds a timer and another row of hearts.
                for height in [240., 256.] {
                    let area = Rect::from_min_size(Pos2::ZERO, egui::vec2(320., height) / zoom);
                    let top = height - 96.;
                    let center = feedback_position(area, false, Some(size.y), Some(top / zoom));
                    let panel = Rect::from_center_size(center, size) * zoom;
                    assert!(
                        panel.top() > 62. && panel.bottom() < top,
                        "{panel:?} {}",
                        text.text()
                    );
                    assert!(panel.bottom() < height / 2. - 7. || panel.top() > height / 2. + 7.);
                }
            }
        });
    }

    #[test]
    fn compact_meal_notices_clear_the_sight_and_controls_for_passengers_too() {
        // A two-line bottle prompt at 320 × 240, using the minimum UI zoom.
        let zoom = 0.65;
        let area = Rect::from_min_size(Pos2::ZERO, egui::vec2(320., 240.) / zoom);
        let size = egui::vec2(110., 34.) / zoom;
        for riding in [false, true] {
            let center = feedback_position(area, riding, Some(size.y), None);
            let panel = Rect::from_center_size(center, size) * zoom;
            assert!(panel.top() > 127. && panel.bottom() < 163., "{panel:?}");
            assert!(panel.left() > 98. && panel.right() < 222.);
        }
    }

    #[test]
    fn horse_jump_feedback_stays_above_the_rider_and_below_the_target() {
        for (w, h) in [
            (600., 280.),
            (480., 340.),
            (320., 560.),
            (1280., 720.),
            (2560., 1440.),
        ] {
            let area = Rect::from_min_size(egui::pos2(40., 30.), egui::vec2(w, h));
            let center = feedback_position(area, true, None, None);
            assert!(center.y - 16. >= area.top() + 46.);
            assert!(center.y + 24. < area.center().y);
            assert!(feedback_position(area, false, None, None).y > area.center().y);
            let height = if w < 420. { 49. } else { 31. };
            let panel = Rect::from_center_size(center, egui::vec2(360., height));
            let top = (h * 0.12).max(76.);
            let bottom = top + if w < 480. { 64. } else { 41. };
            let y = clear_hint(area, panel, (top, bottom)) - area.top();
            assert!(y - height / 2. >= bottom || y + height / 2. <= top);
            assert!(y + height / 2. < h / 2.);
        }
    }

    #[test]
    fn visiting_trader_prompts_agree_with_stock_price_and_hotbar_slot() {
        use rustcraft_survival::{
            labels::name,
            life::{Body, Creature, Life},
        };
        let mut life = Life::default();
        life.entity([0.; 3], Body::Creature(Creature::WanderingTrader), 20);
        let e = &life.entities[0];
        let mut view = life.village_view([0.; 3], 0, &life.visible([0.; 3]));
        for slot in 0..9 {
            let show =
                |q, hand| visitor_prompt(q, None, slot, (hand, None), Mode::Survival, "Tap Use");
            let quote = view.trader_offer(e, slot).unwrap();
            let cost = quote.cost;
            let paid = show(Some(quote), Some(cost));
            assert!(paid.contains("Tap Use") && paid.contains(&format!("Slot {}/9", slot + 1)));
            let empty = show(Some(quote), None);
            assert!(empty.contains("Tap Use to browse"));
            let offhand = |left| {
                visitor_prompt(
                    Some(quote),
                    None,
                    slot,
                    (None, Some(left)),
                    Mode::Survival,
                    "Tap Use",
                )
            };
            assert_eq!(offhand(cost), paid);
            assert_eq!(offhand(Stack::one(264)), empty);
            let browsing = visitor_prompt(
                Some(quote),
                Some(true),
                slot,
                (None, None),
                Mode::Survival,
                "Use",
            );
            assert!(browsing.contains("Browsing") && browsing.contains("Use to close"));
            let busy = visitor_prompt(
                Some(quote),
                Some(false),
                slot,
                (Some(cost), None),
                Mode::Survival,
                "Use",
            );
            assert!(busy.contains("another player") && !busy.contains("Use"));
            let need = show(Some(quote), Some(Stack::one(264)));
            for text in [&paid, &need, &empty, &browsing] {
                assert!(
                    text.contains(&name(Some(cost))) && text.contains(&name(Some(quote.goods)))
                );
            }
            assert!(!need.contains("Tap Use") && need.contains("Switch slots"));
            if cost.count > 1 {
                assert_eq!(
                    show(
                        Some(quote),
                        Some(Stack {
                            count: cost.count - 1,
                            ..cost
                        })
                    ),
                    need
                );
            }
            assert_eq!(
                show(
                    Some(quote),
                    Some(Stack {
                        meta: cost.meta ^ 1,
                        ..cost
                    })
                ),
                need
            );
            view.traders[0].sold_out |= 1 << slot;
            let closed = show(view.trader_offer(e, slot), Some(cost));
            assert!(closed.contains("sold out") && !closed.contains("Tap Use"));
            assert_eq!(show(None, None), "Wandering Trader");
            assert_eq!(
                visitor_prompt(
                    Some(quote),
                    None,
                    slot,
                    (Some(cost), None),
                    Mode::Creative,
                    "Use"
                ),
                "Wandering Trader · Trade in Survival"
            );
        }
    }

    #[test]
    fn rescue_prompts_follow_the_actual_patient_and_local_offer() {
        use rustcraft_survival::life::{
            Body, Creature, Life,
            recovery::{Patient, VillageView},
            villagers::{Origin, Outfit, Profession},
        };
        let mut life = Life::default();
        life.entity([0.; 3], Body::Creature(Creature::Zombie), 20);
        let e = &mut life.entities[0];
        e.form = rustcraft_survival::life::Form::Infected(Outfit {
            origin: Origin::Swamp,
            profession: Profession::Armorer,
        });
        let mut village = VillageView::default();
        let apple = Some(Stack::one(322));
        fn hint(
            e: &rustcraft_survival::life::Actor,
            hand: Option<Stack>,
            view: &VillageView,
        ) -> String {
            preview(e, hand, Mode::Survival, "Tap Use", view, false, 0)
        }
        assert_eq!(
            hint(e, apple, &village),
            "Swamp · Armorer · Zombie Villager"
        );
        village.patients.push(Patient {
            id: e.id,
            ..Default::default()
        });
        assert!(hint(e, apple, &village).contains("Splash Weakness"));
        village.patients[0].weak = true;
        assert!(hint(e, None, &village).ends_with("Give a golden apple"));
        assert!(hint(e, apple, &village).ends_with("Tap Use to cure"));
        village.patients[0].remaining = 2001;
        assert!(hint(e, apple, &village).ends_with("Curing · 101s"));
        e.form = rustcraft_survival::life::Form::Villager {
            outfit: e.zombie_villager().unwrap(),
            exhausted: false,
        };
        e.body = Body::Creature(Creature::Villager);
        village.patients.clear();
        let hand = Some(Stack {
            count: 4,
            ..Stack::one(371)
        });
        assert!(hint(e, hand, &village).ends_with("5 gold nuggets"));
        village.grateful.push(e.id);
        let offer = hint(e, hand, &village);
        assert!(offer.contains("Grateful") && offer.contains("Gold Nugget ×4"));
    }

    #[test]
    fn a_masons_quote_tracks_resource_identity_and_a_short_stack() {
        use rustcraft_survival::life::{
            Body, Creature, Life,
            villagers::{Origin, Outfit, Profession},
        };
        let mut life = Life::default();
        for _ in 0..32 {
            life.entity([0.; 3], Body::Creature(Creature::Villager), 20);
            life.entities.last_mut().unwrap().form = rustcraft_survival::life::Form::Villager {
                outfit: Outfit {
                    origin: Origin::Desert,
                    profession: Profession::Mason,
                },
                exhausted: false,
            };
        }
        let mut state = serde_json::to_value(&life).unwrap();
        for e in &life.entities {
            state["careers"][e.id.to_string()] = serde_json::json!({
                "site":null,"traded":true,"last_supply":null,"used":0,"experience":150
            });
        }
        let life: Life = serde_json::from_value(state).unwrap();
        let mut view = life.village_view([0.; 3], 0, &life.visible([0.; 3]));
        let stone = Stack {
            id: 161,
            meta: 2,
            count: 16,
        };
        let mason = life
            .entities
            .iter()
            .find(|e| {
                view.orders_for(e.id).is_some()
                    && Profession::Mason
                        .offer_with_orders(Some(stone), view.orders_for(e.id), true, false)
                        .unwrap()
                        .buys
                        == stone
            })
            .unwrap();
        let hint = |stack, view: &rustcraft_survival::life::recovery::VillageView| {
            preview(mason, Some(stack), Mode::Survival, "Use", view, true, 0)
        };
        assert!(hint(stone, &view).ends_with("Use to trade Andesite ×16 for Emerald"));
        let short = Stack { count: 15, ..stone };
        assert!(hint(short, &view).ends_with("Buys Andesite ×16 for 1 emerald"));
        assert!(!hint(Stack { meta: 5, ..stone }, &view).contains("Use to trade"));
        view.grateful.push(mason.id);
        assert!(hint(short, &view).ends_with("Use to trade Andesite ×15 for Emerald"));
        view.orders.clear();
        assert!(!hint(stone, &view).contains("Use to trade"));
    }

    #[test]
    fn farmer_prompts_follow_stock_and_hide_stew_doses() {
        use rustcraft_survival::life::{
            Body, Creature, Life,
            recovery::VillageView,
            villagers::{Origin, Outfit, Profession},
        };
        let mut life = Life::default();
        life.entity([0.; 3], Body::Creature(Creature::Villager), 20);
        let e = &mut life.entities[0];
        e.form = rustcraft_survival::life::Form::Villager {
            outfit: Outfit {
                origin: Origin::Plains,
                profession: Profession::Farmer,
            },
            exhausted: false,
        };
        let view = |sold_out: u16| {
            let mut v = VillageView::default();
            v.farmers.push(
                serde_json::from_value(serde_json::json!({
                    "id":e.id,"level":4,"sold_out":sold_out
                }))
                .unwrap(),
            );
            v
        };
        let pay = Some(Stack::one(388));
        let open = view(0);
        let slot = (0..9)
            .find(|&slot| {
                open.market_offer(e, slot, pay)
                    .is_some_and(|q| q.goods.id == 682)
            })
            .unwrap();
        let hint = |hand, v| preview(e, hand, Mode::Survival, "Use", v, true, slot);
        let label = hint(pay, &open);
        let unavailable = preview(e, pay, Mode::Survival, "Use", &open, true, 8);
        assert!(unavailable.contains("earlier slot") && !unavailable.contains("Use"));
        assert!(label.contains(&format!("Slot {}/9", slot + 1)));
        assert!(
            label.ends_with("Use to trade Emerald for Suspicious Stew · Move emeralds to browse")
        );
        assert!(hint(None, &open).contains("Hold emeralds to buy"));
        let closed = hint(pay, &view(1 << 11));
        assert!(closed.contains("sold out") && !closed.contains("Use"));
    }

    #[test]
    fn villager_prompt_shows_the_exchange_and_hides_offers_for_children() {
        use rustcraft_survival::life::{
            Body, Creature, Life,
            villagers::{Origin, Outfit, Profession},
        };
        let mut life = Life::default();
        life.entity([0.; 3], Body::Creature(Creature::Villager), 20);
        let e = &mut life.entities[0];
        e.form = rustcraft_survival::life::Form::Villager {
            outfit: Outfit {
                origin: Origin::Desert,
                profession: Profession::Farmer,
            },
            exhausted: false,
        };
        let coins = Some(Stack::one(371));
        let hint = preview(
            e,
            coins,
            Mode::Survival,
            "Tap Use",
            &Default::default(),
            false,
            0,
        );
        assert_eq!(
            hint,
            "Desert · Farmer · Tap Use to trade Gold Nugget for Bread ×6"
        );
        let jewels = Some(Stack::one(388));
        assert_eq!(
            preview(
                e,
                jewels,
                Mode::Survival,
                "Tap Use",
                &Default::default(),
                true,
                0
            ),
            "Desert · Farmer · Tap Use to trade Emerald for Bread ×6"
        );
        assert_eq!(
            preview(
                e,
                coins,
                Mode::Survival,
                "Tap Use",
                &Default::default(),
                true,
                0
            ),
            "Desert · Farmer · Buys Wheat ×20 for 1 emerald · Sells Bread ×6 for 1 emerald"
        );
        let wheat = Some(Stack {
            count: 20,
            ..Stack::one(296)
        });
        let rewarded = rustcraft_survival::life::recovery::VillageView {
            hero_level: 5,
            ..Default::default()
        };
        assert_eq!(
            preview(e, wheat, Mode::Survival, "Tap Use", &rewarded, true, 0),
            "Desert · Farmer · Tap Use to trade Wheat ×9 for Emerald"
        );
        assert_eq!(
            preview(
                e,
                wheat,
                Mode::Survival,
                "Right-click",
                &Default::default(),
                false,
                0
            ),
            "Desert · Farmer · Right-click to trade Wheat ×20 for Gold Nugget"
        );
        assert_eq!(
            preview(
                e,
                None,
                Mode::Survival,
                "Right-click",
                &Default::default(),
                false,
                0
            ),
            "Desert · Farmer · Buys Wheat ×20 for 1 gold nugget · Sells Bread ×6 for 1 gold nugget"
        );
        assert!(
            preview(
                e,
                coins,
                Mode::Creative,
                "Tap Use",
                &Default::default(),
                false,
                0
            )
            .contains("Trade in Survival")
        );
        let outfit = e.villager().unwrap();
        e.form = rustcraft_survival::life::Form::Villager {
            outfit,
            exhausted: true,
        };
        assert!(
            preview(
                e,
                coins,
                Mode::Survival,
                "Tap Use",
                &Default::default(),
                false,
                0
            )
            .contains("Sold out")
        );
        e.body = Body::Young(Creature::Villager);
        assert!(
            preview(
                e,
                coins,
                Mode::Survival,
                "Tap Use",
                &Default::default(),
                false,
                0
            )
            .contains("child")
        );
    }

    #[test]
    fn placement_and_aim_hints_leave_with_the_hand_that_triggered_them() {
        for id in [26, 355, 4173] {
            let bed = Some(Stack::one(id));
            assert!(current_notice(Feedback::BedSite, bed, 20));
            assert!(!current_notice(Feedback::AimBed, bed, 20));
        }
        let food = Some(Stack::one(366));
        assert!(!current_notice(Feedback::BedSite, food, 0));
        assert!(!current_notice(Feedback::AimBed, food, 0));
        assert!(!current_notice(Feedback::BedSite, None, 20));
        assert!(current_notice(Feedback::AimBed, None, 20));
        assert_ne!(
            notice_text(Feedback::AimBed),
            notice_text(Feedback::BedSite)
        );
    }

    #[test]
    fn sleep_keeps_notices_hidden_until_the_wake_overlay_has_cleared() {
        let mut rest = Interaction {
            activity: Activity::Resting {
                started: 10,
                head: [0, 80, 0],
                foot: [0, 80, 1],
                day: 0,
                health: 20,
            },
            ..Default::default()
        };
        let at = |interaction, now: u64| {
            sleep_overlay(interaction, |start, ticks| {
                (now.saturating_sub(start) as f32 / ticks as f32).min(1.)
            })
        };
        // A player can wait in a multiplayer bed beyond the normal timer.
        assert_eq!(at(rest, 10), Some((0., true)));
        assert_eq!(at(rest, 500), Some((1., true)));
        rest.activity = Activity::Idle;
        for outcome in [Feedback::Morning, Feedback::Rested, Feedback::NoSkip] {
            rest.notice = Some((outcome, 500));
            assert_eq!(at(rest, 500), Some((1., false)));
            assert!(at(rest, 513).is_some());
            assert_eq!(at(rest, 514), None);
        }
        rest.notice = Some((Feedback::Interrupted, 500));
        assert_eq!(at(rest, 500), None);
    }

    #[test]
    fn completed_rests_share_the_wake_transition_even_without_a_time_change() {
        use Feedback::*;
        for outcome in [Morning, Rested, NoSkip] {
            assert_eq!(wake_tick(Some((outcome, 101))), Some(101));
        }
        for other in [Interrupted, NightOnly, Unsafe, Waiting(1, 2), BedBlocked] {
            assert_eq!(wake_tick(Some((other, 101))), None);
        }
        assert_eq!(wake_tick(None), None);
    }

    #[test]
    fn seed_and_carrot_prompts_follow_the_target_and_actual_composter_rules() {
        use rustcraft_voxel::Block;
        for id in [295, 361, 362, 585, 659, 684, 687, 688] {
            let stack = Some(Stack::one(id));
            for use_hint in ["Right-click", "Tap Use", "LT"] {
                let hint = |b| farm_prompt(b, stack, false, use_hint);
                assert_eq!(
                    hint(Block::Farmland),
                    Some(format!("{use_hint} on top to plant")),
                    "{id}"
                );
                assert_eq!(
                    hint(Block::composter(6)),
                    Some(format!("{use_hint} to compost"))
                );
                assert_eq!(hint(Block::composter(7)).as_deref(), Some("Composting…"));
                assert_eq!(
                    hint(Block::composter(8)),
                    Some(format!("{use_hint} to collect bone meal"))
                );
                assert_eq!(hint(Block::Stone), None);
                assert_eq!(farm_prompt(Block::Composter, stack, true, use_hint), None);
            }
        }
        assert_eq!(
            farm_prompt(Block::Composter, Some(Stack::one(661)), false, "LT"),
            None
        );
        assert_eq!(
            farm_prompt(Block::composter(8), None, true, "LT").as_deref(),
            Some("LT to collect bone meal")
        );
    }

    #[test]
    fn a_target_never_prompts_a_player_to_deposit_their_meal() {
        assert_eq!(
            meal_prompt(366, false, Some("F"), "Right-click"),
            "Hold F to eat"
        );
        assert_eq!(
            meal_prompt(335, false, None, "Right-click"),
            "Aim away · Hold right-click to drink"
        );
        assert_eq!(meal_prompt(366, true, None, "Right-click"), "Hold Eat");
        assert_eq!(
            meal_prompt(373, true, Some("F"), "Right-click"),
            "Hold Drink"
        );
        assert_eq!(
            meal_prompt(366, false, None, "Right-click"),
            "Aim away · Hold right-click to eat"
        );
    }

    #[test]
    fn ominous_bottles_and_suspicious_stew_stay_available_at_full_hunger() {
        for (id, prompt) in [(677, "Hold Drink"), (682, "Hold Eat")] {
            let held = Some(Stack::one(id));
            assert!(current_notice(Feedback::Hold, held, 20));
            assert!(!current_notice(Feedback::Full, held, 20));
            assert_eq!(meal_prompt(id, true, None, "Right-click"), prompt);
        }
    }

    #[test]
    fn ominous_bottle_prompts_show_the_selected_strength_for_one_serving() {
        for (meta, rank) in ["", " II", " III", " IV", " V"].into_iter().enumerate() {
            let stack = Stack {
                id: 677,
                meta: meta as u64,
                count: 64,
            };
            let name = format!("Ominous Bottle{rank}");
            assert_eq!(
                held_meal_prompt(stack, false, None, None),
                format!("Assign an Eat key · {name}")
            );
            assert_eq!(
                held_meal_prompt(stack, true, None, None),
                format!("Hold Drink · {name}")
            );
            assert_eq!(
                held_meal_prompt(stack, false, Some("F"), None),
                format!("Hold F to drink · {name}")
            );
            assert_eq!(
                held_meal_prompt(stack, false, None, Some("LT")),
                format!("Aim away · Hold LT to drink · {name}")
            );
            assert_eq!(
                bottle_prompt("Drinking", stack),
                format!("Drinking · {name}")
            );
        }
        assert_eq!(
            held_meal_prompt(Stack::one(335), true, None, None),
            "Hold Drink"
        );
    }

    #[test]
    fn honey_stays_drinkable_at_full_hunger_and_uses_the_longer_lift() {
        let bottle = Some(Stack::one(620));
        assert!(current_notice(Feedback::Hold, bottle, 20));
        assert!(!current_notice(Feedback::Full, bottle, 20));
        assert_eq!(meal_prompt(620, true, None, "Right-click"), "Hold Drink");
        assert_eq!(
            meal_prompt(620, false, Some("F"), "Right-click"),
            "Hold F to drink"
        );
        assert_eq!(
            meal_prompt(620, false, None, "Right-click"),
            "Aim away · Hold right-click to drink"
        );

        let meal = Interaction {
            activity: Activity::Eating {
                started: 10,
                slot: 1,
                item: 620,
            },
            ..Default::default()
        };
        let shown = presented_interaction(meal, 1, bottle);
        assert_eq!(meal_ticks(620), 40);
        for (now, phase) in [(10, 0), (30, 16), (42, 25), (49, 31), (50, 32)] {
            assert_eq!(shown.gesture(now).meal_tick, Some(phase));
        }
        let switched = presented_interaction(meal, 1, Some(Stack::one(374)));
        assert_eq!(switched.gesture(30).meal_tick, None);
    }

    #[test]
    fn meal_prompts_expire_when_the_selected_stack_or_hunger_changes() {
        let chicken = Some(Stack::one(366));
        for stack in [None, Some(Stack::one(1))] {
            assert!(!current_notice(Feedback::Hold, stack, 0));
            assert!(!current_notice(Feedback::Full, stack, 20));
            assert!(current_notice(Feedback::Ate(366, 6), stack, 6));
        }
        for id in [322, 335, 373] {
            assert!(!current_notice(Feedback::Full, Some(Stack::one(id)), 20));
        }
        assert!(current_notice(Feedback::Hold, chicken, 0));
        assert!(current_notice(Feedback::Full, chicken, 20));
        assert!(!current_notice(Feedback::Full, chicken, 19));
        assert!(!current_notice(Feedback::Hold, chicken, 20));
    }
}
