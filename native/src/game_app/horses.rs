//! Use the same occluded body pick and server snapshot as the station.
use super::Desktop;
use rustcraft_survival::{
    Stack,
    life::{
        Body, Creature, Ride,
        horses::{Appearance, TackSlot},
    },
};

fn prompt(
    kind: Creature,
    h: &Appearance,
    hp: u16,
    young: bool,
    stack: Option<Stack>,
    (touch, pad, prefs): (bool, bool, &crate::preferences::Preferences),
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
        } else if !TackSlot::Saddle.allowed(kind) {
            "Follows its own path"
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
    let species = kind.species().name;
    let name = match (kind, young, h.tame) {
        (Creature::Horse, true, _) => "Foal".to_owned(),
        (_, true, _) => format!("Young {species}"),
        (_, _, true) => format!("Tame {species}"),
        _ => format!("Wild {species}"),
    };
    let saddle = TackSlot::Saddle.allowed(kind);
    let line = match stack.map(|s| s.id) {
        Some(id) if kind.accepts_food(id) => format!("{use_item} to feed"),
        Some(383)
            if stack
                .and_then(|s| rustcraft_survival::eggs::from_meta(s.meta))
                .is_some_and(|egg| egg.kind == kind) =>
        {
            format!("{use_item} for a baby")
        }
        _ if young && matches!(kind, Creature::ZombieHorse | Creature::SkeletonHorse) => {
            "Too young to ride".to_owned()
        }
        _ if young => "Feed to help it grow".to_owned(),
        _ if h.rider.is_some() => "Occupied".to_owned(),
        _ if kind == Creature::SkeletonHorse && !h.tame => "Cannot be tamed by riding".to_owned(),
        Some(329) if h.tame && saddle && h.tack.saddle.is_none() => format!("{use_item} to saddle"),
        Some(171)
            if h.tame
                && TackSlot::can_decorate(kind)
                && h.tack.armor.is_none()
                && stack.is_some_and(|s| {
                    TackSlot::accepts_for(kind, Stack { count: 1, ..s }).is_some()
                }) =>
        {
            format!("{use_item} to fit carpet")
        }
        _ if h.tame
            && TackSlot::Armor.allowed(kind)
            && h.tack.armor.is_none()
            && stack.and_then(TackSlot::accepts) == Some(TackSlot::Armor) =>
        {
            format!("{use_item} to equip")
        }
        Some(359) if h.tack.armor.is_some() || h.tack.saddle.is_some() => {
            format!("{use_item} to remove gear")
        }
        None if h.tame && (saddle || TackSlot::can_decorate(kind)) => {
            format!("{use_item} to ride  ·  Sneak and use for gear")
        }
        None if h.tame => format!("{use_item} to ride"),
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
                Body::Creature(kind) | Body::Young(kind) if kind.horse_mount()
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
        let (Body::Creature(kind) | Body::Young(kind)) = e.body else {
            return None;
        };
        Some(prompt(
            kind,
            view.animal(e.id)?,
            e.health,
            matches!(e.body, Body::Young(_)),
            hand,
            (touch, pad, &self.prefs),
        ))
    }
}

#[test]
fn hints_distinguish_ownership_age_buttons_charge_and_an_empty_hand() {
    use rustcraft_survival::alchemy::{CARROT, GOLDEN_CARROT};

    let prefs = crate::preferences::Preferences::default();
    let prompt = |kind, h: &Appearance, hp, young, stack, touch| {
        prompt(kind, h, hp, young, stack, (touch, false, &prefs))
    };
    let mut h = Appearance {
        id: 3,
        tack: Default::default(),
        tame: false,
        max_health: 27,
        charge: 0,
        grazing: false,
        airborne: false,
        jockey: None,
        rider: None,
    };
    assert!(
        prompt(Creature::Horse, &h, 21, false, None, false)
            .0
            .contains("taming")
    );
    assert!(
        prompt(Creature::Horse, &h, 21, true, None, false)
            .0
            .contains("Foal")
    );
    for id in [CARROT, GOLDEN_CARROT, 260, 296, 322, 353, 701, 4099] {
        for young in [false, true] {
            for (touch, action) in [(false, "Right-click to feed"), (true, "Tap Use to feed")] {
                let (label, _) =
                    prompt(Creature::Horse, &h, 21, young, Some(Stack::one(id)), touch);
                assert!(label.contains(action), "{id} {label}");
            }
        }
    }
    h.rider = Some(0);
    assert!(
        prompt(Creature::Horse, &h, 25, false, None, false)
            .0
            .contains("Stay aboard")
    );
    h.tame = true;
    assert!(
        prompt(Creature::Horse, &h, 25, false, None, false)
            .0
            .contains("to saddle")
    );
    h.tack.saddle = Some(Stack::one(329));
    h.charge = 7;
    let (label, meter) = prompt(Creature::Horse, &h, 25, false, None, false);
    assert!(label.contains("Shift") && label.contains("25/27 HP"));
    assert_eq!(meter, Some(0.7));
    let gamepad = self::prompt(Creature::Horse, &h, 25, false, None, (false, true, &prefs));
    assert!(gamepad.0.contains(prefs.controller.sneak_button()));
    h.charge = 0;
    h.tack.saddle = None;
    let (text, meter) = prompt(Creature::Llama, &h, 23, false, None, true);
    assert!(text.contains("own path") && !text.contains("saddle"));
    assert_eq!(meter, None);
    h.rider = None;
    for kind in [
        Creature::Horse,
        Creature::Donkey,
        Creature::Mule,
        Creature::Llama,
        Creature::TraderLlama,
        Creature::SkeletonHorse,
        Creature::ZombieHorse,
    ] {
        let hint = |id| prompt(kind, &h, 23, false, Some(Stack::one(id)), false).0;
        assert_eq!(
            hint(329).contains("to saddle"),
            TackSlot::Saddle.allowed(kind)
        );
        assert_eq!(
            hint(417).contains("to equip"),
            TackSlot::Armor.allowed(kind)
        );
        assert_eq!(
            hint(171).contains("fit carpet"),
            TackSlot::can_decorate(kind)
        );
        if TackSlot::can_decorate(kind) {
            let carpet = Some(Stack {
                id: 171,
                count: 12,
                meta: 9,
            });
            assert!(
                prompt(kind, &h, 23, false, carpet, true)
                    .0
                    .contains("Tap Use to fit carpet")
            );
            assert!(
                !prompt(kind, &h, 23, true, carpet, true)
                    .0
                    .contains("fit carpet")
            );
            assert!(
                prompt(kind, &h, 23, false, None, false)
                    .0
                    .contains("Sneak and use")
            );
        }
        for id in [40, 296, 701, 4099] {
            assert_eq!(hint(id).contains("to feed"), kind.accepts_food(id));
        }
    }
    h.tame = false;
    assert!(
        !prompt(Creature::SkeletonHorse, &h, 4, false, None, false)
            .0
            .contains("try taming")
    );
    h.rider = Some(1);
    assert!(
        prompt(Creature::Horse, &h, 25, false, None, false)
            .0
            .contains("Occupied")
    );
}
