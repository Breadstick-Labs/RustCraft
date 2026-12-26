//! Animate the local hand and the transition between rest and waking.
//! The simulation chooses the checkpoint, wake position and time of day.
use super::{
    Desktop, Menu,
    play::{PHYSICS_HZ, STEPS_PER_TICK},
};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect};
use rustcraft_survival::{
    Stack, item,
    life::{
        Activity, Feedback, Interaction, REST_TICKS, Station, consumable, consumable_stack,
        meal_ticks,
    },
    progress::Mode,
};

fn feedback_position(area: Rect, riding: bool) -> Pos2 {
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
    slot: usize,
    hand: Option<Stack>,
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
    let title = format!("Trader · Slot {}/9", slot + 1);
    let give = name(Some(offer.cost));
    let get = name(Some(offer.goods));
    if offer.sold_out {
        format!("{title} · {get} sold out · Switch slots")
    } else if hand.is_some_and(|s| {
        s.id == offer.cost.id && s.meta == offer.cost.meta && s.count >= offer.cost.count
    }) {
        format!("{title} · {press} to trade {give} for {get}")
    } else {
        format!("{title} · Hold {give} for {get} · Switch slots for offers")
    }
}

fn village_prompt(
    e: &rustcraft_survival::life::Entity,
    items: &rustcraft_survival::Inventory,
    mode: Mode,
    press: &str,
    village: &rustcraft_survival::life::recovery::VillageView,
    emeralds: bool,
    slot: usize,
) -> String {
    use rustcraft_survival::{labels::tooltip::trade_label as label, life::Body};
    let hand = items.belt.get(slot).copied().flatten();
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
        let title = format!("{title} · Slot {}/9", slot + 1);
        let give = match q.ingredient {
            Some(fish) => format!("{} + {}", label(q.cost), label(fish)),
            None => label(q.cost),
        };
        let get = label(if q.goods.id == 682 {
            Stack::one(682)
        } else {
            q.goods
        });
        if q.sold_out {
            return format!("{title} · {give} for {get} sold out · Restocks at work");
        }
        if q.exchange(items, slot).is_some() {
            let hint = if q.cost.id == 388 {
                "Move emeralds to browse"
            } else {
                "Empty slots show requests"
            };
            return format!("{title} · {press} to trade {give} for {get} · {hint}");
        }
        if let Some(fish) = q.ingredient {
            return format!(
                "{title} · Hold an emerald and carry {} for {get} · Leave room",
                label(fish)
            );
        }
        if hand.is_some_and(|s| {
            s.valid() && s.id == q.cost.id && s.meta == q.cost.meta && s.count >= q.cost.count
        }) {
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
        return format!("{title} · No sale here · Move emeralds to an earlier slot");
    }
    let Some(offer) =
        look.profession
            .offer_with_orders(hand, village.orders_for(e.id), emeralds, e.sold_out())
    else {
        return format!("{title} · Sold out · Restocks at work");
    };
    let offer = offer.quote(grateful);
    if let Some((cost, goods)) = hand.and_then(|s| offer.exchange(s, emeralds)) {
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
        WolfFull => "Stand your wolf up to breed",
        BedSite => "Beds need two clear spaces on level ground",
        AimBed => "Aim a little higher at the mattress",
        AnchorSet => "Respawn set at Nether anchor",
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

fn current_notice(note: Feedback, stack: Option<rustcraft_survival::Stack>, food: u8) -> bool {
    match note {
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
            self.explorer.pack.items.belt[slot],
        )
    }
    fn visible_notice(&self) -> Option<Feedback> {
        self.explorer
            .interaction
            .message(self.life.time)
            .filter(|n| {
                current_notice(
                    *n,
                    self.explorer.pack.items.belt[self.player.slot],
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

    pub(super) fn sleep_hud(&self, ctx: &egui::Context) -> bool {
        let interaction = self.explorer.interaction;
        let (t, closing) = if let Activity::Resting { started, .. } = interaction.activity {
            (self.action_fraction(started, REST_TICKS), true)
        } else if let Some(at) = wake_tick(interaction.notice) {
            let wake = self.action_fraction(at, 14);
            if wake >= 1. {
                return false;
            }
            (1. - wake, false)
        } else {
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
            let caption = sleep_caption(interaction.message(self.life.time));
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
    ) {
        if !matches!(self.explorer.station, Station::Closed) || self.explorer.vitals.health == 0 {
            return;
        }
        let activity = self.displayed_interaction();
        let stack = self.explorer.pack.items.belt[self.player.slot];
        let held = stack.map(|s| s.id);
        let food = self.explorer.vitals.food;
        let touch = crate::survival_ui::touch();
        let press = self.prefs.use_hint(touch);
        let shortcut = self
            .prefs
            .button(crate::preferences::Binding::Eat)
            .map(crate::preferences::Button::name);
        let craft = matches!(
            self.explorer.mount,
            Some(rustcraft_survival::life::Ride::Craft(_))
        );
        let hint = |id| meal_prompt(id, touch, shortcut, press);
        let alternative = |main: String, id| {
            if (touch || shortcut.is_some()) && stack.is_some_and(consumable_stack) {
                format!("{main} · {}", meal_prompt(id, touch, shortcut, press))
            } else {
                main
            }
        };
        let mut meter = None;
        let notice = self.visible_notice();
        let label = if let Activity::Eating {
            started, item: id, ..
        } = activity.activity
        {
            meter = Some(self.action_fraction(started, meal_ticks(id)));
            if id == 373 {
                format!("Drinking · {}", rustcraft_survival::labels::name(stack))
            } else {
                let action = if is_drink(id) { "Drinking" } else { "Eating" };
                format!("{action} · {}", item(id).map_or("Meal", |d| d.name))
            }
        } else if let Some(note) = notice.filter(|n| *n != Feedback::Hold) {
            use Feedback::*;
            match note {
                Ate(id, gain) => format!(
                    "{}   +{gain}   ·   Food {food}/20",
                    item(id).map_or("Meal", |d| d.name)
                ),
                Waiting(ready, required) => format!("Waiting for sleepers · {ready}/{required}"),
                other => notice_text(other).to_owned(),
            }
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
                self.life.villager_target(&mut self.world, &p, target)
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
            let action = if !touch && super::pad_ui::navigation(paint.ctx()).active {
                self.prefs.controller.use_button()
            } else {
                press
            };
            use rustcraft_survival::life::{Body, Creature};
            if matches!(e.body, Body::Creature(Creature::WanderingTrader)) {
                visitor_prompt(
                    view.trader_offer(e, self.player.slot),
                    self.player.slot,
                    stack,
                    self.explorer.mode,
                    action,
                )
            } else {
                village_prompt(
                    e,
                    &self.explorer.pack.items,
                    self.explorer.mode,
                    action,
                    view,
                    self.explorer.journey.emerald_market(self.world.generator()),
                    self.player.slot,
                )
            }
        } else if (self.explorer.mount.is_none() || craft)
            && let Some(food_stack) = stack
            && let Some(kind) = {
                let p = self.aiming_view();
                self.life
                    .feeding_target_stack(&mut self.world, &p, target, food_stack)
            }
        {
            use rustcraft_survival::life::Creature::*;
            let id = food_stack.id;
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
            let feed = format!("{press} to feed {name}");
            if consumable(id) && food < 20 {
                alternative(feed, id)
            } else {
                feed
            }
        } else if !(self.player.sneaking && stack.is_some())
            && let Some(kind) = rustcraft_survival::workshop::Kind::from_id(block.launch_id())
        {
            let action = if super::pad_ui::navigation(paint.ctx()).active {
                self.prefs.controller.use_button()
            } else {
                press
            };
            format!("{action} to open {}", kind.title())
        } else if let Some(hand) = stack
            && let Some(hint) =
                rustcraft_survival::life::equipment::cauldron_hint(block, hand, press)
        {
            alternative(hint, hand.id)
        } else if craft && !stack.is_some_and(consumable_stack) {
            let leave = if touch {
                "Down"
            } else if super::pad_ui::navigation(paint.ctx()).active {
                self.prefs.controller.sneak_button()
            } else {
                self.prefs.hint(crate::preferences::Binding::Sneak)
            };
            format!("{leave} to dismount")
        } else if (self.explorer.mode != Mode::Creative || notice == Some(Feedback::Hold))
            && let Some(id) = held
        {
            if stack.is_some_and(consumable_stack) {
                if self.explorer.mode != Mode::Creative && too_full(id, food) {
                    "Food full · 20/20".to_owned()
                } else {
                    hint(id)
                }
            } else if self.explorer.mount.is_none()
                && matches!(id, 296 | 295 | 361 | 362 | 684 | 687 | 688 | 124)
            {
                let animal = match id {
                    296 => "animals",
                    124 => "sheep",
                    _ => "chickens",
                };
                format!("Aim at {animal} to feed them")
            } else {
                return;
            }
        } else {
            return;
        };
        let mounted = craft
            || matches!(
                self.explorer.mount,
                Some(rustcraft_survival::life::Ride::Horse(_))
            );
        let center = feedback_position(area, mounted);
        let font = FontId::proportional(if area.width() < 420. { 12. } else { 14. });
        let text = paint.layout(
            label,
            font,
            Color32::from_rgb(251, 242, 221),
            (area.width() - 48.).max(120.),
        );
        let size = text.size() + egui::vec2(20., 14.);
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_survival::Stack;

    fn preview(
        e: &rustcraft_survival::life::Entity,
        hand: Option<Stack>,
        mode: Mode,
        press: &str,
        view: &rustcraft_survival::life::recovery::VillageView,
        emeralds: bool,
        slot: usize,
    ) -> String {
        let mut items = rustcraft_survival::Inventory::default();
        items.belt[slot] = hand;
        village_prompt(e, &items, mode, press, view, emeralds, slot)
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
        e.fleece = Outfit {
            origin: Origin::Plains,
            profession: Profession::Fisherman,
        }
        .code();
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
            village_prompt(e, items, Mode::Survival, "Tap Use", &view, true, slot)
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
            let center = feedback_position(area, true);
            assert!(center.y - 16. >= area.top() + 46.);
            assert!(center.y + 24. < area.center().y);
            assert!(feedback_position(area, false).y > area.center().y);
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
        let mut view = life.village_view([0.; 3], 0, &life.entities);
        for slot in 0..9 {
            let show = |q, hand| visitor_prompt(q, slot, hand, Mode::Survival, "Tap Use");
            let quote = view.trader_offer(e, slot).unwrap();
            let cost = quote.cost;
            let paid = show(Some(quote), Some(cost));
            assert!(paid.contains("Tap Use") && paid.contains(&format!("Slot {}/9", slot + 1)));
            let need = show(Some(quote), None);
            for text in [&paid, &need] {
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
                visitor_prompt(Some(quote), slot, Some(cost), Mode::Creative, "Use"),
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
        e.fleece = Outfit {
            origin: Origin::Swamp,
            profession: Profession::Armorer,
        }
        .code();
        let mut village = VillageView::default();
        let apple = Some(Stack::one(322));
        fn hint(
            e: &rustcraft_survival::life::Entity,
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
            life.entities.last_mut().unwrap().fleece = Outfit {
                origin: Origin::Desert,
                profession: Profession::Mason,
            }
            .code();
        }
        let mut state = serde_json::to_value(&life).unwrap();
        for e in &life.entities {
            state["careers"][e.id.to_string()] = serde_json::json!({
                "site":null,"traded":true,"last_supply":null,"used":0,"experience":150
            });
        }
        let life: Life = serde_json::from_value(state).unwrap();
        let mut view = life.village_view([0.; 3], 0, &life.entities);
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
        e.fleece = Outfit {
            origin: Origin::Plains,
            profession: Profession::Farmer,
        }
        .code();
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
        e.fleece = Outfit {
            origin: Origin::Desert,
            profession: Profession::Farmer,
        }
        .code();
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
        e.fleece |= 128;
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
