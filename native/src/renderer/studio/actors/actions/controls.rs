//! Native Workbench. Each motion can select its default weapon, so every
//! action is reachable from any other one. Keep armor and hand on a switch.
use super::*;
use display::Exercise;
use egui::Ui;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Orbit,
    Walk,
    Swim,
    Hover,
    Shoot,
    Exercise(Exercise),
    Attack(Attack),
}

impl Mode {
    fn active(d: &Display) -> Self {
        if let Some(a) = d.attack {
            Self::Attack(a)
        } else if let Some(e) = d.exercise {
            Self::Exercise(e)
        } else if d.walk {
            Self::Walk
        } else if d.shoot {
            Self::Shoot
        } else if d.swim {
            Self::Swim
        } else if d.hover {
            Self::Hover
        } else {
            Self::Orbit
        }
    }

    fn modes(actor: Actor) -> impl Iterator<Item = Self> {
        [
            Self::Orbit,
            Self::Walk,
            Self::Swim,
            Self::Hover,
            Self::Shoot,
        ]
        .into_iter()
        .chain(Exercise::ALL.map(Self::Exercise))
        .chain(
            [
                Attack::Melee,
                Attack::Thrust,
                Attack::Throw,
                Attack::Volley,
                Attack::Drink,
                Attack::Cast,
            ]
            .map(Self::Attack),
        )
        .filter(move |&m| m.available(actor))
    }

    fn label(self) -> &'static str {
        match self {
            Self::Orbit => "Turntable",
            Self::Walk => "Walk",
            Self::Swim => "Swim",
            Self::Hover => "Hover",
            Self::Shoot => "Shoot",
            Self::Exercise(Exercise::Watch) => "Watch",
            Self::Exercise(Exercise::Sit) => "Sit",
            Self::Exercise(Exercise::Tempt) => "Tempt",
            Self::Exercise(Exercise::Flee) => "Flee",
            Self::Exercise(Exercise::Prime) => "Prime",
            Self::Exercise(Exercise::Cancel) => "Cancel",
            Self::Exercise(Exercise::Hop) => "Hop",
            Self::Exercise(Exercise::Ignite) => "Ignite",
            Self::Exercise(Exercise::Feign) => "Play dead",
            Self::Exercise(Exercise::Deliver) => "Deliver",
            Self::Exercise(Exercise::Dance) => "Dance",
            Self::Exercise(Exercise::Roost) => "Roost",
            Self::Exercise(Exercise::Breach) => "Breach",
            Self::Exercise(Exercise::Curl) => "Curl",
            Self::Exercise(Exercise::Beg) => "Beg",
            Self::Exercise(Exercise::Bite) => "Bite",
            Self::Exercise(Exercise::Pounce) => "Pounce",
            Self::Exercise(Exercise::Nap) => "Nap",
            Self::Exercise(Exercise::Hiss) => "Hiss",
            Self::Exercise(Exercise::Flight) => "Flight",
            Self::Exercise(Exercise::Mimic) => "Mimic",
            Self::Exercise(Exercise::Lift) => "Lift",
            Self::Exercise(Exercise::Offer) => "Offer",
            Self::Exercise(Exercise::Rear) => "Rear",
            Self::Exercise(Exercise::Leap) => "Leap",
            Self::Exercise(Exercise::Shake) => "Shake",
            Self::Exercise(Exercise::Ram) => "Ram",
            Self::Attack(Attack::Volley) => "Volley",
            Self::Attack(Attack::Drink) => "Drink",
            Self::Attack(Attack::Cast) => "Cast",
            Self::Attack(Attack::Melee) => "Melee",
            Self::Attack(Attack::Throw) => "Throw",
            Self::Attack(Attack::Thrust) => "Thrust",
        }
    }

    fn available(self, actor: Actor) -> bool {
        match self {
            Self::Orbit => true,
            Self::Walk => actor.walks(),
            Self::Swim => actor.swims(),
            Self::Hover => actor.hovers(),
            Self::Shoot => actor.archer(),
            Self::Exercise(e) => e.supports(actor),
            Self::Attack(a) => a.available(actor),
        }
    }

    fn accepts(self, k: Creature, w: Weapon) -> bool {
        supported(k, w)
            && match self {
                Self::Shoot => w == Weapon::Bow,
                Self::Attack(a) => a.accepts(w),
                _ => true,
            }
    }

    fn select(self, d: &mut Display) {
        d.walk = self == Self::Walk;
        d.swim = self == Self::Swim;
        d.hover = self == Self::Hover;
        d.shoot = self == Self::Shoot;
        d.exercise = if let Self::Exercise(e) = self {
            Some(e)
        } else {
            None
        };
        d.attack = if let Self::Attack(a) = self {
            Some(a)
        } else {
            None
        };
        if let Some(k) = soldier(d.actor) {
            if !self.accepts(k, d.kit.weapon(k)) {
                d.kit = d.kit_without_weapon();
            }
            if d.attack.is_some() {
                d.curing = false;
            }
            // Use the same default when the current weapon is incompatible
            // as the CLI would choose with no explicit weapon argument.
            d.resolve_attack().expect("compatible Workbench mode");
        }
        d.frame %= d.frames();
    }
}

pub(in super::super) fn refresh(d: &mut Display) {
    if soldier(d.actor) != Some(Creature::Drowned) {
        d.kit = d.kit.with_shell(false);
    }
    if soldier(d.actor).is_none() && !barrage::hands(d.actor) {
        d.kit = MobKit::default();
    }
    let mode = Mode::active(d);
    if !mode.available(d.actor) || d.attack.is_some() && d.curing {
        Mode::Orbit.select(d);
    } else {
        d.frame %= d.frames();
    }
}

pub(in super::super) fn show(ui: &mut Ui, d: &mut Display) {
    // A tadpole learns to walk at maturity. A young archer can watch
    // or carry a bow, but only the adult has a staged shooting cycle.
    refresh(d);
    let mut mode = Mode::active(d);
    if Mode::modes(d.actor).nth(1).is_some() {
        ui.horizontal_wrapped(|ui| {
            for option in Mode::modes(d.actor) {
                ui.selectable_value(&mut mode, option, option.label());
            }
        });
        if mode != Mode::active(d) {
            mode.select(d);
        }
    }
    let Some(k) = soldier(d.actor) else {
        if barrage::hands(d.actor) {
            let mut left = d.kit.left_handed();
            ui.checkbox(&mut left, "Left handed");
            d.kit = d.kit.with_left_handed(left);
        }
        return;
    };
    ui::heading(ui, "EQUIPMENT");
    let mut weapon = d.kit.weapon(k);
    egui::ComboBox::from_label("Weapon")
        .width(126.)
        .selected_text(weapon.name())
        .show_ui(ui, |ui| {
            for &w in Weapon::ALL {
                if mode.accepts(k, w) {
                    ui.selectable_value(&mut weapon, w, w.name());
                }
            }
        });
    if weapon != d.kit.weapon(k) {
        d.kit = d.kit.with_weapon(weapon);
    }
    let mut left = d.kit.left_handed();
    ui.checkbox(&mut left, "Left handed");
    d.kit = d.kit.with_left_handed(left);
    if k == Creature::Drowned {
        let mut shell = d.kit.has_shell();
        ui.checkbox(&mut shell, "Nautilus shell");
        d.kit = d.kit.with_shell(shell);
    }
    for (i, label) in ["Helmet", "Chest", "Legs", "Boots"].into_iter().enumerate() {
        let mut material = d.kit.armor(i);
        let name = |m: ArmorMaterial| {
            if m == ArmorMaterial::None {
                "None"
            } else {
                MATERIALS[m as usize - 1]
            }
        };
        egui::ComboBox::from_label(label)
            .width(126.)
            .selected_text(name(material))
            .show_ui(ui, |ui| {
                for m in ArmorMaterial::ALL {
                    ui.selectable_value(&mut material, m, name(m));
                }
            });
        d.kit = d.kit.with_armor(i, material);
    }
    if ui.button("Reset equipment").clicked() {
        d.kit = MobKit::default();
        mode.select(d);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twenty_steps_match_the_active_walk_cycle() {
        use std::f32::consts::TAU;
        for (name, weapon, distance) in [
            ("mob:Zombie", Weapon::IronSword, 1.75),
            ("mob:Husk", Weapon::Bare, 1.75),
            ("mob:Skeleton", Weapon::StoneSword, 1.75),
            ("mob:Parched", Weapon::Bow, TAU / 6.),
        ] {
            let mut d = Display::new(Actor::parse(name).unwrap());
            Mode::Walk.select(&mut d);
            d.kit = d.kit.with_weapon(weapon);
            assert!((d.approach(20, false) - distance).abs() < 1e-5);
            if weapon != Weapon::Bow {
                assert!((d.approach(20, true) - 0.5 * distance).abs() < 1e-5);
            }
            let step = d.approach(1, false);
            assert!((d.approach(39, false) - d.approach(20, false) + step - distance).abs() < 1e-5);
        }
    }

    #[test]
    fn motion_picker_reaches_each_form_and_respects_its_cli_choices() {
        for base in Actor::all() {
            let mut choices = vec![base];
            if let Actor::Mob(Mob::Creature { kind, look, .. }) = base
                && young_form(kind)
                && !look.adult_only()
            {
                choices.push(Actor::Mob(Mob::Creature {
                    kind,
                    look,
                    young: true,
                }));
            }
            for actor in choices {
                let mut d = Display::new(actor);
                let mut row = json!({});
                describe(actor, &mut row);
                for a in [
                    Attack::Melee,
                    Attack::Throw,
                    Attack::Thrust,
                    Attack::Volley,
                    Attack::Drink,
                    Attack::Cast,
                ] {
                    let m = Mode::Attack(a);
                    assert_eq!(
                        m.available(actor),
                        row[m.label().to_ascii_lowercase()] == true
                    );
                }
                for from in Mode::modes(actor) {
                    from.select(&mut d);
                    for m in Mode::modes(actor) {
                        let mut next = d;
                        if soldier(actor).is_some() {
                            next.kit = next
                                .kit
                                .with_armor(0, ArmorMaterial::Copper)
                                .with_left_handed(true);
                        }
                        next.frame = 79;
                        m.select(&mut next);
                        assert_eq!(Mode::active(&next), m);
                        assert!(next.frame < next.frames());
                        refresh(&mut next);
                        assert_eq!(Mode::active(&next), m);
                        if let Some(k) = soldier(actor) {
                            assert!(m.accepts(k, next.kit.weapon(k)));
                            assert!(next.kit.left_handed());
                            assert_eq!(next.kit.armor(0), ArmorMaterial::Copper);
                            next.resolve_attack().unwrap();
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn changing_form_clears_incompatible_poses_and_preserves_gear() {
        let mut d = Display::new(Actor::Mob(Mob::new(Creature::Skeleton)));
        Mode::Shoot.select(&mut d);
        d.kit = d.kit.with_armor(3, ArmorMaterial::Gold);
        d.actor = Actor::Mob(Mob::Creature {
            kind: Creature::Skeleton,
            young: true,
            look: Default::default(),
        });
        refresh(&mut d);
        assert_eq!(Mode::active(&d), Mode::Orbit);
        assert_eq!(d.kit.armor(3), ArmorMaterial::Gold);
        let mut d = Display::new(Actor::parse("mob:ZombieVillager").unwrap());
        Mode::Attack(Attack::Melee).select(&mut d);
        d.curing = true;
        refresh(&mut d);
        assert_eq!(Mode::active(&d), Mode::Orbit);
        assert!(d.curing);
        Mode::Attack(Attack::Melee).select(&mut d);
        assert!(!d.curing);
    }
    #[test]
    fn workbench_pointer_switches_grip_armor_and_attack_in_a_narrow_panel() {
        use egui::{Event, Modifiers, PointerButton, Pos2, Rect, Shape};
        let ctx = egui::Context::default();
        ctx.style_mut(|s| s.animation_time = 0.);
        let mut d = Display::new(Actor::Mob(Mob::new(Creature::Husk)));
        let frame = |d: &mut Display, events| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(228., 640.))),
                events,
                ..Default::default()
            };
            ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| show(ui, d));
            })
            .shapes
            .into_iter()
            .filter_map(|s| match s.shape {
                Shape::Text(text) => Some((
                    text.galley.text().to_owned(),
                    text.pos + 0.5 * text.galley.size(),
                )),
                _ => None,
            })
            .collect::<Vec<_>>()
        };
        let click = |d: &mut Display, label: &str| {
            frame(d, vec![]);
            let labels = frame(d, vec![]);
            let pos = labels
                .iter()
                .find(|(s, _)| s == label)
                .unwrap_or_else(|| panic!("missing {label} in {labels:?}"))
                .1;
            assert!(pos.x < 228.);
            frame(d, vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                frame(
                    d,
                    vec![Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    }],
                );
            }
        };
        for label in [
            "Thrust",
            "Left handed",
            "IronSpear",
            "CopperSpear",
            "None",
            "Diamond",
        ] {
            click(&mut d, label);
        }
        assert!(d.kit.left_handed());
        assert_eq!(d.kit.armor(0), ArmorMaterial::Diamond);
        assert_eq!(d.kit.weapon(Creature::Husk), Weapon::CopperSpear);
        click(&mut d, "Melee");
        assert_eq!(d.kit.weapon(Creature::Husk), Weapon::Bare);
        assert_eq!(d.kit.armor(0), ArmorMaterial::Diamond);
        click(&mut d, "Reset equipment");
        assert!(!d.kit.left_handed());
        assert_eq!(d.kit.armor(0), ArmorMaterial::None);
    }
}
