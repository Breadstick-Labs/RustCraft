//! Animate the local hand and the transition between rest and waking.
//! The simulation chooses the checkpoint, wake position and time of day.
use super::{
    Desktop, Menu,
    play::{PHYSICS_HZ, STEPS_PER_TICK},
};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect};
use rustcraft_survival::{
    item,
    life::{Activity, Feedback, MEAL_TICKS, REST_TICKS, Station, consumable, consumable_stack},
    progress::Mode,
};

fn ease(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

// Keep screen-reader announcements and the on-screen HUD in sync.
fn notice_text(note: Feedback) -> &'static str {
    use Feedback::*;
    match note {
        Hold => "Hold to finish",
        Ate(_, _) => "Meal finished",
        Waiting(_, _) => "Waiting for sleepers",
        Full => "Food full · 20/20",
        Drank => "Milk · Effects cleared",
        FinishedBottle => "Drink finished",
        Milked => "Bucket filled · Milk",
        StewReady => "Bowl filled · Mushroom stew",
        Dyed => "Fleece dyed",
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
        BedBlocked => "Bed is missing a half or there’s no room to wake",
        TooFar => "Move closer to the bed",
        Occupied => "Someone is already sleeping here",
        NoSkip => "Rested · Night skip disabled",
        NightOnly => "Respawn set · Sleep at night or during a storm",
        Unsafe => "Respawn set · Too dangerous to sleep here",
        Interrupted => "Rest interrupted",
        Morning => "Good morning",
        Rested => "Rested · Time is paused",
    }
}

impl Desktop {
    #[cfg(target_arch = "wasm32")]
    pub(super) fn interaction_label(&self) -> &'static str {
        let interaction = self.explorer.interaction;
        match interaction.activity {
            Activity::Idle => interaction.message(self.life.time).map_or("", notice_text),
            other => other.label(),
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
        } else if let Some((Feedback::Morning | Feedback::Rested, at)) =
            self.explorer.interaction.notice
        {
            1. - ease(self.action_fraction(at, 14))
        } else {
            0.
        }
    }

    pub(super) fn sleep_hud(&self, ctx: &egui::Context) -> bool {
        let interaction = self.explorer.interaction;
        let (t, closing) = if let Activity::Resting { started, .. } = interaction.activity {
            (self.action_fraction(started, REST_TICKS), true)
        } else if let Some((Feedback::Morning | Feedback::Rested, at)) = interaction.notice {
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
            let center = area.center();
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
            let caption = match interaction.message(self.life.time) {
                Some(Feedback::Waiting(ready, required)) => {
                    format!("Waiting for sleepers · {ready}/{required}")
                }
                _ => "Resting".to_owned(),
            };
            for (y, label, font, color) in [
                (1., caption.as_str(), 21., ink),
                (
                    30.,
                    if crate::survival_ui::touch() {
                        "Tap Use to wake"
                    } else {
                        "Right-click to wake"
                    },
                    14.,
                    hint,
                ),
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
        let activity = self.explorer.interaction;
        let stack = self.explorer.pack.items.belt[self.player.slot];
        let held = stack.map(|s| s.id);
        let food = self.explorer.vitals.food;
        let touch = crate::survival_ui::touch();
        let hold = if touch {
            "Hold Use"
        } else if self.prefs.eat_shortcut() {
            "Hold right-click or F"
        } else {
            "Hold right-click"
        };
        let hint = |id| {
            let verb = if matches!(id, 335 | 373) {
                "drink"
            } else {
                "eat"
            };
            format!("{hold} to {verb}")
        };
        let press = if touch { "Tap Use" } else { "Right-click" };
        let mut meter = None;
        let notice = activity.message(self.life.time);
        let label = if let Activity::Eating {
            started, item: id, ..
        } = activity.activity
        {
            meter = Some(self.action_fraction(started, MEAL_TICKS));
            if id == 373 {
                format!("Drinking · {}", rustcraft_survival::labels::name(stack))
            } else {
                let action = if id == 335 { "Drinking" } else { "Eating" };
                format!("{action} · {}", item(id).map_or("Meal", |d| d.name))
            }
        } else if let Some(note) = notice {
            use Feedback::*;
            match note {
                Hold => hint(held.unwrap_or(0)),
                Ate(id, gain) => format!(
                    "{}   +{gain}   ·   Food {food}/20",
                    item(id).map_or("Meal", |d| d.name)
                ),
                Waiting(ready, required) => format!("Waiting for sleepers · {ready}/{required}"),
                other => notice_text(other).to_owned(),
            }
        } else if let Some(id) = held
            && let Some(kind) = {
                let mut p = self.player;
                p.feet = (glam::Vec3::from(p.feet) + self.remote.offset).to_array();
                self.life.feeding_target(&mut self.world, &p, target, id)
            }
        {
            use rustcraft_survival::life::Creature::*;
            let name = match kind {
                Chicken => "chicken",
                Sheep => "sheep",
                Cow => "cow",
                Mooshroom => "mooshroom",
                Pig => "pig",
                Wolf => "wolf",
                _ => "animal",
            };
            if consumable(id) && !touch && self.prefs.eat_shortcut() && food < 20 {
                format!("{press} to feed {name} · Hold F to eat")
            } else {
                format!("{press} to feed {name}")
            }
        } else if let Some(hand) = self.explorer.pack.items.belt[self.player.slot]
            && let Some(hint) =
                rustcraft_survival::life::equipment::cauldron_hint(block, hand, press)
        {
            hint
        } else if self.explorer.mode != Mode::Creative
            && let Some(id) = held
        {
            if stack.is_some_and(consumable_stack) {
                if food == 20 && !matches!(id, 322 | 335 | 373) {
                    "Food full · 20/20".to_owned()
                } else {
                    hint(id)
                }
            } else if id == 296 || matches!(id, 295 | 361 | 362 | 124) {
                let animal = match id {
                    296 => "animals",
                    124 => "sheep",
                    _ => "chickens",
                };
                format!("{press} to feed {animal}")
            } else {
                return;
            }
        } else {
            return;
        };
        let center = Pos2::new(
            area.center().x,
            area.center().y + (area.height() * 0.16).clamp(40., 94.),
        );
        let font = FontId::proportional(if area.width() < 420. { 12. } else { 14. });
        let text = paint.layout(
            label,
            font,
            Color32::from_rgb(251, 242, 221),
            (area.width() - 48.).max(120.),
        );
        let rect = Rect::from_center_size(center, text.size() + egui::vec2(20., 14.));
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
