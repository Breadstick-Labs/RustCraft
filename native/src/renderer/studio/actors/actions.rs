//! One set of compatibility checks for CLI options, exported catalog
//! rows and posed residents. Resolve age and motion before default gear.
pub(super) mod barrage;
#[cfg(not(target_arch = "wasm32"))]
pub(super) mod controls;
pub(super) mod spells;
use super::*;
use crate::avatars::CreatureModel;
use rustcraft_survival::life::{ArmorMaterial, MobKit, MobSignal, ShotKind, Weapon};
use serde_json::json;

const MATERIALS: [&str; 7] = [
    "Leather",
    "Chain",
    "Iron",
    "Gold",
    "Diamond",
    "Netherite",
    "Copper",
];
const SLOTS: [&str; 4] = ["helmet", "chest", "legs", "boots"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Attack {
    Melee,
    Thrust,
    Throw,
    Volley,
    Drink,
    Cast,
}

impl Attack {
    fn available(self, actor: Actor) -> bool {
        match self {
            Self::Cast => spells::caster(actor).is_some(),
            Self::Volley => barrage::caster(actor).is_some(),
            Self::Drink => barrage::caster(actor) == Some(Creature::Witch),
            _ => soldier(actor).is_some_and(|k| supported(k, self.default_weapon(k))),
        }
    }
    fn default_weapon(self, kind: Creature) -> Weapon {
        let inherited = MobKit::default().weapon(kind);
        match self {
            Self::Cast => inherited,
            Self::Volley => Weapon::Crossbow,
            Self::Drink => Weapon::Potion,
            Self::Melee if kind == Creature::Piglin => Weapon::GoldenSword,
            Self::Melee if inherited == Weapon::Bow => Weapon::Bare,
            Self::Melee => inherited,
            Self::Thrust if kind == Creature::Pigman => Weapon::GoldenSpear,
            Self::Thrust => Weapon::IronSpear,
            Self::Throw if kind == Creature::Drowned => Weapon::Trident,
            Self::Throw => Weapon::IceBall,
        }
    }

    pub(super) fn period(self, actor: Actor) -> u32 {
        match self {
            Self::Cast => spells::period(actor),
            Self::Volley => barrage::period(actor),
            Self::Drink => 60,
            // Stationary Hard target ten blocks away.
            Self::Throw if actor.name() == "Drowned" => 40,
            Self::Throw => 24,
            _ => display::FRAMES,
        }
    }

    fn accepts(self, w: Weapon) -> bool {
        match self {
            Self::Cast => false,
            Self::Volley => w == Weapon::Crossbow,
            Self::Drink => w == Weapon::Potion,
            Self::Thrust => w.spear(),
            Self::Throw => matches!(w, Weapon::Trident | Weapon::IceBall),
            Self::Melee => {
                !w.spear()
                    && !matches!(
                        w,
                        Weapon::Bow
                            | Weapon::Trident
                            | Weapon::IceBall
                            | Weapon::Crossbow
                            | Weapon::Potion
                    )
            }
        }
    }

    /// The two throwers have different attack intervals. Treat the frame
    /// number as a cycle position so rewinding to zero includes recovery.
    fn pose(self, actor: Actor, frame: u32) -> MobSignal {
        use MobSignal::*;
        let f = frame % self.period(actor);
        match self {
            Self::Cast => spells::pose(actor, frame),
            Self::Volley => barrage::pose(actor, frame),
            Self::Drink if (10..=42).contains(&f) => Drink((f - 10).min(31) as u8),
            Self::Drink => Rest,
            Self::Melee => match f {
                0..=7 | 62.. => Rest,
                28..=35 => Strike((f - 28) as u8),
                48..=55 => Strike((f - 48) as u8),
                _ => Follow,
            },
            Self::Thrust => match f {
                0..=7 | 62.. => Rest,
                8..=35 => Draw((f - 8).min(20) as u8),
                36..=43 => Strike((f - 36) as u8),
                44..=45 => Draw(20),
                46..=53 => Strike((f - 46) as u8),
                _ => Follow,
            },
            Self::Throw => {
                let period = self.period(actor);
                let age = (f + period - 16) % period;
                if age < 8 {
                    Strike(age as u8)
                } else if age >= period - 20 {
                    Draw((age + 20 - period) as u8)
                } else {
                    Follow
                }
            }
        }
    }

    pub(super) fn enact(self, actor: Actor, frame: u32, life: &mut Life) {
        let signal = self.pose(actor, frame);
        if self == Self::Cast {
            return spells::enact(actor, frame, signal, life);
        }
        if matches!(self, Self::Volley | Self::Drink) {
            return barrage::enact(actor, signal, life);
        }
        let e = &mut life.entities[0];
        let young = matches!(e.body, Body::Young(_));
        // Aim at an observer's eyes. The throw follows a distinct arc to
        // one third of their height at the ten-block rehearsal mark.
        let eye = soldier(actor)
            .expect("combat actor")
            .species()
            .dimensions(young)[2];
        let pitch = if self == Self::Throw {
            (1.62 - eye).atan2(10.)
        } else if young {
            0.08
        } else {
            -0.11
        };
        *e = e.clone().with_mob_pose(signal, 0., pitch, false);
        if self == Self::Throw
            && let MobSignal::Strike(age @ 0..=1) = signal
        {
            let kind = if e.weapon() == Weapon::Trident {
                ShotKind::Trident
            } else {
                ShotKind::IceBall
            };
            let muzzle = eye - 0.1;
            let origin = Vec3::from(e.at) + Vec3::Y * muzzle;
            let rise = if kind == ShotKind::Trident { 0.2 } else { 0.12 };
            let line = Vec3::new(0., 0.6 - muzzle + 10. * rise, -10.);
            let velocity = (line.normalize() * 1.6).to_array();
            life.entity(origin.into(), Body::Shot { kind, velocity }, 1);
            if age == 1 {
                life.entities.last_mut().unwrap().stage_bow_step();
            }
        }
    }
}

fn supported(k: Creature, w: Weapon) -> bool {
    use Weapon::*;
    match w {
        Bow => CreatureModel::archer(k),
        Trident | FishingRod => k == Creature::Drowned,
        FungusRod => k == Creature::Pigman,
        IceBall => k == Creature::Frostbite,
        Crossbow => k == Creature::Piglin,
        Potion | Totem => false,
        w if w.spear() => matches!(
            k,
            Creature::Zombie | Creature::Husk | Creature::Pigman | Creature::Piglin
        ),
        _ => true,
    }
}

pub(super) fn soldier(actor: Actor) -> Option<Creature> {
    match actor {
        Actor::Mob(Mob::Creature {
            kind: Creature::Piglin,
            young: false,
            ..
        }) => Some(Creature::Piglin),
        Actor::Mob(Mob::Creature { kind, .. }) if CreatureModel::soldier(kind) => Some(kind),
        _ => None,
    }
}

pub(super) fn describe(actor: Actor, row: &mut serde_json::Value) {
    for (key, a) in [
        ("volley", Attack::Volley),
        ("drink", Attack::Drink),
        ("cast", Attack::Cast),
    ] {
        if a.available(actor) {
            row[key] = json!(true);
            row[format!("{key}_frames")] = json!(a.period(actor));
        }
    }
    if barrage::hands(actor) {
        row["left"] = json!(true);
    }
    let Some(k) = soldier(actor) else { return };
    let choices: Vec<_> = Weapon::ALL
        .iter()
        .copied()
        .filter(|&w| supported(k, w))
        .collect();
    row["weapons"] = json!(choices.iter().map(|w| w.name()).collect::<Vec<_>>());
    row["materials"] = json!(MATERIALS);
    row["left"] = json!(true);
    if k == Creature::Drowned {
        row["shell"] = json!(true);
    }
    if actor.archer() {
        row["shoot_weapons"] = json!(["Bow"]);
    }
    for (key, a) in [
        ("volley", Attack::Volley),
        ("melee", Attack::Melee),
        ("thrust", Attack::Thrust),
        ("throw", Attack::Throw),
    ] {
        let allowed: Vec<_> = choices
            .iter()
            .filter(|&&w| a.accepts(w))
            .map(|w| w.name())
            .collect();
        if allowed.is_empty() {
            continue;
        }
        row[key] = json!(true);
        row[format!("{key}_frames")] = json!(a.period(actor));
        row[format!("{key}_weapons")] = json!(allowed);
    }
}

impl Display {
    pub(super) fn equip(&mut self, key: &str, value: &str) -> Result<()> {
        ensure!(
            soldier(self.actor).is_some() || key == "left" && barrage::hands(self.actor),
            "This actor cannot equip {key}"
        );
        match key {
            "shell" => {
                ensure!(
                    soldier(self.actor) == Some(Creature::Drowned) && !self.kit.has_shell(),
                    "Only Drowned can hold one shell"
                );
                self.kit = self.kit.with_shell(true);
            }
            "left" if !self.kit.left_handed() => self.kit = self.kit.with_left_handed(true),
            "weapon" if self.kit == self.kit_without_weapon() => {
                let weapon = Weapon::ALL
                    .iter()
                    .find(|w| w.name() == value)
                    .context("Unknown weapon")?;
                self.kit = self.kit.with_weapon(*weapon);
            }
            _ => {
                let slot = SLOTS
                    .iter()
                    .position(|&s| s == key)
                    .context("Duplicate equipment option")?;
                ensure!(
                    self.kit.armor(slot) == ArmorMaterial::None,
                    "Duplicate {key}"
                );
                let i = MATERIALS
                    .iter()
                    .position(|&name| name == value)
                    .context("Unknown armor material")?;
                self.kit = self.kit.with_armor(slot, ArmorMaterial::ALL[i + 1]);
            }
        }
        Ok(())
    }

    fn kit_without_weapon(self) -> MobKit {
        (0..4).fold(
            MobKit::default()
                .with_left_handed(self.kit.left_handed())
                .with_shell(self.kit.has_shell()),
            |kit, i| kit.with_armor(i, self.kit.armor(i)),
        )
    }

    pub(super) fn resolve_attack(&mut self) -> Result<()> {
        if self.attack.is_none() && self.kit == MobKit::default() {
            return Ok(());
        }
        if let Some(a) = self.attack {
            ensure!(
                a.available(self.actor),
                "This actor does not support this action"
            );
        }
        if soldier(self.actor).is_none() {
            ensure!(
                self.kit == MobKit::default()
                    || barrage::hands(self.actor)
                        && self.kit == MobKit::default().with_left_handed(true),
                "Unsupported equipment for this form"
            );
            return Ok(());
        }
        let kind = soldier(self.actor).context("This form cannot use combat gear")?;
        if let Some(a) = self.attack {
            ensure!(
                !self.shoot && !self.walk && !self.swim && !self.curing && self.exercise.is_none(),
                "Select one action"
            );
            if self.kit == self.kit_without_weapon() {
                self.kit = self.kit.with_weapon(a.default_weapon(kind));
            }
            ensure!(
                a.accepts(self.kit.weapon(kind)),
                "Incompatible motion and weapon"
            );
        }
        let w = self.kit.weapon(kind);
        ensure!(
            supported(kind, w) && (!self.shoot || w == Weapon::Bow),
            "Unsupported weapon for this pose"
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use MobSignal::*;

    fn parse(mob: &str, args: &str) -> Result<Display> {
        Display::parse(
            &format!("mob:{mob}"),
            &args.split_whitespace().map(Into::into).collect::<Vec<_>>(),
        )
    }

    #[test]
    fn drowned_shell_and_main_hand_are_independent_studio_options() {
        let a = parse("Drowned", "shell left throw").unwrap();
        let b = parse("Drowned", "weapon Trident throw left shell").unwrap();
        assert!(a.kit.has_shell() && a.kit.left_handed());
        assert_eq!(a.kit, b.kit);
        assert!(parse("Drowned", "weapon FishingRod shell").is_ok());
        assert!(parse("Drowned", "shell shell").is_err());
        assert!(parse("Zombie", "shell").is_err());
    }

    #[test]
    fn catalog_weapon_combinations_match_cli_in_both_orders() {
        let mut actors = 0;
        for actor in Actor::all() {
            let mut row = json!({});
            describe(actor, &mut row);
            let Some(options) = row["weapons"].as_array() else {
                continue;
            };
            actors += 1;
            let name = actor.name();
            let kind = soldier(actor).unwrap();
            for w in Weapon::ALL {
                let cmd = format!("weapon {}", w.name());
                assert_eq!(
                    parse(name, &cmd).is_ok(),
                    options.contains(&json!(w.name()))
                );
                for action in ["shoot", "melee", "throw", "thrust", "volley", "drink"] {
                    let valid = row[format!("{action}_weapons")]
                        .as_array()
                        .is_some_and(|list| list.contains(&json!(w.name())));
                    for args in [
                        format!("{cmd} {action} left"),
                        format!("{action} left {cmd}"),
                    ] {
                        let parsed = parse(name, &args);
                        assert_eq!(parsed.is_ok(), valid, "{name} {args}");
                        if let Ok(d) = parsed {
                            assert_eq!(d.kit.weapon(kind), *w);
                            assert!(d.kit.left_handed());
                        }
                    }
                }
            }
        }
        assert_eq!(actors, 12); // eleven species and a patient
        for (mob, args) in [
            ("Horse", "helmet Copper"),
            ("Horse", "left"),
            ("Cow", "melee"),
            ("Zombie", "left left"),
            ("Zombie", "helmet Iron helmet Copper"),
            ("Zombie", "weapon Bare weapon Bare"),
            ("Zombie", "boots Unknown"),
            ("Zombie", "thrust melee"),
            ("Zombie", "melee walk"),
            ("Zombie", "helmet"),
            ("Frostbite", "throw frame 24"),
            ("Drowned", "throw frame 40"),
            ("Parched", "shoot frame 70"),
            ("Skeleton", "shoot melee"),
        ] {
            assert!(parse(mob, args).is_err(), "{mob} {args}");
        }
        let d = parse(
            "Zombie",
            "helmet Copper chest Diamond left thrust legs Gold boots Netherite",
        )
        .unwrap();
        assert_eq!(d.kit.weapon(Creature::Zombie), Weapon::IronSpear);
        assert_eq!(
            std::array::from_fn(|i| d.kit.armor(i)),
            [
                ArmorMaterial::Copper,
                ArmorMaterial::Diamond,
                ArmorMaterial::Gold,
                ArmorMaterial::Netherite
            ]
        );
    }

    #[test]
    fn throws_separate_gaze_from_weapon_specific_trajectory() {
        for (name, adult, child) in [("Drowned", 0.096, 0.1925), ("Frostbite", 0.016, 0.1125)] {
            for (args, muzzle, slope) in [("throw", 1.64, adult), ("young throw", 0.675, child)] {
                let d = parse(name, args).unwrap();
                let (mut life, _) = d.actor.at_origin(64, 16);
                life.entities[0].kit = d.kit;
                Attack::Throw.enact(d.actor, 16, &mut life);
                let aim = life.entities[0].aim_pitch().unwrap();
                assert!((aim - (1.52_f32 - muzzle).atan2(10.)).abs() < 0.013);
                let shot = &life.entities[1];
                let v = Vec3::from(shot.projectile_sample().unwrap().0);
                assert!((shot.at[1] - muzzle).abs() < 1e-5);
                assert!((v.length() - 1.6).abs() < 1e-5);
                assert!((v.y / -v.z - slope).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn contact_and_release_frames_are_repeatable_across_the_seam() {
        let actor = parse("Zombie", "thrust").unwrap().actor;
        for (frame, expected) in [
            (7, Rest),
            (8, Draw(0)),
            (35, Draw(20)),
            (36, Strike(0)),
            (43, Strike(7)),
            (44, Draw(20)),
            (46, Strike(0)),
            (54, Follow),
            (80, Rest),
        ] {
            assert_eq!(Attack::Thrust.pose(actor, frame), expected);
        }
        for frame in [28, 48] {
            assert_eq!(Attack::Melee.pose(actor, frame), Strike(0));
            assert_eq!(Attack::Melee.pose(actor, frame + 7), Strike(7));
        }
        for (name, period, kind) in [
            ("Frostbite", 24, ShotKind::IceBall),
            ("Drowned", 40, ShotKind::Trident),
        ] {
            let d = parse(name, "throw").unwrap();
            assert_eq!(d.frames(), period);
            let action = d.attack.unwrap();
            for f in 0..period {
                assert_eq!(action.pose(d.actor, f), action.pose(d.actor, f + period));
                let (mut life, _) = d.actor.at_origin(64, f);
                life.entities[0].kit = d.kit;
                action.enact(d.actor, f, &mut life);
                assert_eq!(life.entities[0].mob_signal(), action.pose(d.actor, f));
                assert_eq!(
                    life.entities.len(),
                    if matches!(f, 16 | 17) { 2 } else { 1 }
                );
                if let Some(shot) = life.entities.get(1) {
                    assert!(matches!(shot.body,Body::Shot{kind:k,..} if k==kind));
                    let (v, age) = shot.projectile_sample().unwrap();
                    assert_eq!(age, f - 16);
                    assert!(v[2] < -1.5);
                    if age == 0 {
                        assert_eq!(shot.at, [0., 1.64, 0.]);
                    } else {
                        assert!(shot.at[2] < -1.5);
                    }
                }
            }
            assert_eq!(action.pose(d.actor, 15), Draw(19));
            assert_eq!(action.pose(d.actor, 16), Strike(0));
            assert_eq!(action.pose(d.actor, 23), Strike(7));
        }
    }
}
