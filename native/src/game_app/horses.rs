//! Use the same occluded body pick and server snapshot as the station.
use super::Desktop;
use rustcraft_survival::{
    Stack,
    life::{Body, Creature, Ride, horses::Appearance},
};

fn prompt(
    h: &Appearance,
    hp: u8,
    young: bool,
    stack: Option<Stack>,
    touch: bool,
    pad: bool,
    prefs: &crate::preferences::Preferences,
) -> (String, Option<f32>) {
    let leave = if touch {
        "Down"
    } else if pad {
        prefs.controller.sneak_button()
    } else {
        prefs.hint(crate::preferences::Binding::Sneak)
    };
    let use_item = if pad && !touch {
        prefs.controller.use_button()
    } else {
        prefs.use_hint(touch)
    };
    let vitals = format!("{hp}/{} HP", h.max_health);
    if h.rider == Some(0) {
        let task = if !h.tame {
            "Stay aboard to tame"
        } else if h.tack.saddle.is_none() {
            "Open inventory to saddle"
        } else {
            "Hold jump, release to leap"
        };
        return (
            format!("{vitals}  ·  {task}  ·  {leave} to dismount"),
            h.tack.saddle.is_some().then_some(f32::from(h.charge) / 10.),
        );
    }
    let name = if young {
        "Foal"
    } else if h.tame {
        "Tame horse"
    } else {
        "Wild horse"
    };
    let line = match stack.map(|s| s.id) {
        Some(id) if Creature::Horse.accepts_food(id) => format!("{use_item} to feed"),
        Some(383) if stack.is_some_and(|s| s.meta == 100) => format!("{use_item} for a foal"),
        _ if young => "Feed to help it grow".to_owned(),
        _ if h.rider.is_some() => "Occupied".to_owned(),
        Some(329) if h.tame && h.tack.saddle.is_none() => format!("{use_item} to saddle"),
        Some(417..=419 | 512..=514) if h.tame && h.tack.armor.is_none() => {
            format!("{use_item} to equip")
        }
        Some(359) if h.tack.armor.is_some() || h.tack.saddle.is_some() => {
            format!("{use_item} to remove gear")
        }
        None if h.tame => format!("{use_item} to ride  ·  Sneak and use for gear"),
        None => format!("{use_item} to try taming"),
        _ => "Use an empty hand to ride".to_owned(),
    };
    (format!("{name}  ·  {vitals}  ·  {line}"), None)
}

impl Desktop {
    pub(super) fn horse_hint(
        &mut self,
        target: Option<[i32; 3]>,
        hand: Option<Stack>,
        touch: bool,
        pad: bool,
    ) -> Option<(String, Option<f32>)> {
        let horse = |e: &rustcraft_survival::life::Entity| {
            matches!(
                e.body,
                Body::Creature(Creature::Horse) | Body::Young(Creature::Horse)
            )
        };
        let e = match self.explorer.mount {
            Some(Ride::Horse(id)) => self.life.entities.iter().find(|e| e.id == id && horse(e))?,
            None if self.life.entities.iter().any(horse) => {
                let mut p = self.player;
                p.feet = (glam::Vec3::from(p.feet) + self.remote.offset).to_array();
                self.life.horse_target(&mut self.world, &p, target)?
            }
            _ => return None,
        };
        let local;
        let view = if self.online.playing {
            &self.remote.horses
        } else {
            local = self.life.horse_view(
                self.player.feet,
                std::slice::from_ref(e),
                &self.explorer,
                [],
            );
            &local
        };
        Some(prompt(
            view.animal(e.id)?,
            e.health,
            matches!(e.body, Body::Young(_)),
            hand,
            touch,
            pad,
            &self.prefs,
        ))
    }
}

#[test]
fn hints_distinguish_ownership_age_buttons_charge_and_an_empty_hand() {
    use rustcraft_survival::alchemy::{CARROT, GOLDEN_CARROT};

    let prefs = crate::preferences::Preferences::default();
    let mut h = Appearance {
        id: 3,
        tack: Default::default(),
        tame: false,
        max_health: 27,
        charge: 0,
        grazing: false,
        airborne: false,
        rider: None,
    };
    assert!(
        prompt(&h, 21, false, None, false, false, &prefs)
            .0
            .contains("taming")
    );
    assert!(
        prompt(&h, 21, true, None, false, false, &prefs)
            .0
            .contains("Foal")
    );
    for id in [CARROT, GOLDEN_CARROT, 260, 296, 322, 353] {
        for young in [false, true] {
            for (touch, action) in [(false, "Right-click to feed"), (true, "Tap Use to feed")] {
                let (label, _) = prompt(&h, 21, young, Some(Stack::one(id)), touch, false, &prefs);
                assert!(label.contains(action), "{id} {label}");
            }
        }
    }
    h.rider = Some(0);
    assert!(
        prompt(&h, 25, false, None, false, false, &prefs)
            .0
            .contains("Stay aboard")
    );
    h.tame = true;
    assert!(
        prompt(&h, 25, false, None, false, false, &prefs)
            .0
            .contains("to saddle")
    );
    h.tack.saddle = Some(Stack::one(329));
    h.charge = 7;
    let (label, meter) = prompt(&h, 25, false, None, false, false, &prefs);
    assert!(label.contains("Shift") && label.contains("25/27 HP"));
    assert_eq!(meter, Some(0.7));
    let (label, _) = prompt(&h, 25, false, None, false, true, &prefs);
    assert!(label.contains(prefs.controller.sneak_button()));
    h.rider = Some(1);
    assert!(
        prompt(&h, 25, false, None, false, false, &prefs)
            .0
            .contains("Occupied")
    );
}
