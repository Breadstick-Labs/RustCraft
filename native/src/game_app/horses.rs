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
    rear: impl IntoIterator<Item = u8>,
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
    let mut passengers = 0;
    let aboard = rear.into_iter().any(|n| {
        passengers += 1;
        n == 0
    });
    if aboard || kind == Creature::Strider && h.rider == Some(0) && h.jockey.is_some() {
        return (
            format!("{vitals}  ·  Passenger  ·  {leave} to dismount"),
            None,
        );
    }
    if h.rider == Some(0) && kind == Creature::Strider {
        return (
            format!(
                "{vitals}  ·  Steer with Warped Fungus on a Stick  ·  {use_item} to boost  ·  {leave} to dismount"
            ),
            None,
        );
    }
    if h.rider == Some(0) {
        let task = if !h.tame {
            "Stay aboard to tame"
        } else if kind == Creature::HappyGhast {
            "Fly where you look  ·  Hold jump to climb"
        } else if !TackSlot::Saddle.allowed(kind) {
            "Follows its own path"
        } else if h.tack.saddle.is_none() {
            "Open inventory to saddle"
        } else if kind.nautilus() || kind.camel() {
            "Hold jump, release to dash"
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
        (Creature::Strider | Creature::HappyGhast, _, _) => species.to_owned(),
        (_, _, true) => format!("Tame {species}"),
        _ => format!("Wild {species}"),
    };
    let saddle = TackSlot::Saddle.allowed(kind);
    let line = match stack.map(|s| s.id) {
        Some(708) if kind == Creature::HappyGhast && h.tack.harness().is_none() => {
            format!("{use_item} to fit harness")
        }
        _ if kind == Creature::HappyGhast && h.tack.harness().is_none() => {
            "Needs a harness".to_owned()
        }
        _ if kind == Creature::HappyGhast && passengers == 3 => "Occupied".to_owned(),
        _ if kind == Creature::HappyGhast && stack.is_none_or(|s| !matches!(s.id, 359 | 383)) => {
            format!("{use_item} to ride")
        }
        Some(329)
            if kind == Creature::CamelHusk
                && !young
                && h.rider.is_none()
                && h.tack.saddle.is_none() =>
        {
            format!("{use_item} to saddle")
        }
        _ if kind.camel() && h.jockey.is_some() => "Occupied".to_owned(),
        Some(_) if stack.is_some_and(|s| kind.accepts_food_stack(s)) => {
            format!("{use_item} to feed")
        }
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
        _ if kind.camel()
            && h.rider.is_some()
            && passengers == 0
            && stack.is_none_or(|s| !matches!(s.id, 329 | 359 | 383)) =>
        {
            format!("{use_item} to ride behind")
        }
        _ if h.rider.is_some() => "Occupied".to_owned(),
        _ if kind == Creature::SkeletonHorse && !h.tame => "Cannot be tamed by riding".to_owned(),
        Some(54)
            if h.tame
                && kind.pack_slots() != 0
                && h.cargo_slots == 0
                && stack.is_some_and(|s| s.meta == 0) =>
        {
            format!("{use_item} to attach chest")
        }
        Some(329) if h.tame && saddle && h.tack.saddle.is_none() => format!("{use_item} to saddle"),
        _ if kind == Creature::Strider && h.jockey.is_some() => "Occupied".to_owned(),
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
            && stack.and_then(|s| TackSlot::accepts_for(kind, s)) == Some(TackSlot::Armor) =>
        {
            format!("{use_item} to equip")
        }
        Some(359) if h.tack.armor.is_some() || h.tack.saddle.is_some() => {
            format!("{use_item} to remove gear")
        }
        _ if kind == Creature::Strider && h.tack.saddle.is_none() => "Needs a saddle".to_owned(),
        _ if kind == Creature::Strider => format!("{use_item} to ride"),
        _ if h.jockey.is_some() => "Occupied".to_owned(),
        _ if h.tame
            && (saddle || TackSlot::can_decorate(kind))
            && stack.is_none_or(|s| {
                (kind.nautilus() || kind.camel())
                    && !matches!(s.id, 359 | 383)
                    && TackSlot::accepts_for(kind, s).is_none()
            }) =>
        {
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
        let horse = |e: &rustcraft_survival::life::ActorView| {
            matches!(
                e.body,
                Body::Creature(kind) | Body::Young(kind) if kind.tack_mount()
            )
        };
        let e = match self.explorer.mount {
            Some(Ride::Horse(id)) => self.subjects.iter().find(|e| e.id == id && horse(e))?,
            None if self.subjects.iter().any(horse) => {
                let mut p = self.player;
                p.feet = (glam::Vec3::from(p.feet) + self.remote.offset).to_array();
                rustcraft_survival::life::ActorView::nearest(
                    &self.subjects,
                    &mut self.world,
                    &p,
                    target,
                )
                .filter(|e| e.mount_kind().is_some())?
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
        let mut animal = *view.animal(e.id)?;
        if animal.jockey.is_none() {
            let links = if self.online.playing {
                view.jockeys.as_slice()
            } else {
                self.life.jockeys()
            };
            // Only the lower Strider is occupied by the pair itself. Once
            // aboard the upper one, show the passenger hint until it detaches.
            let mut pair = links.iter().filter_map(|j| {
                if j.mount == e.id {
                    Some(j.rider)
                } else {
                    (kind == Creature::Strider && animal.rider == Some(0) && j.rider == e.id)
                        .then_some(j.mount)
                }
            });
            animal.jockey = pair.next();
            // One monster yields the front seat to a player. Occupied
            // saddles remain protected from shears.
            if kind == Creature::CamelHusk
                && animal.rider.is_none()
                && pair.next().is_none()
                && hand.is_none_or(|s| s.id != 359)
            {
                animal.jockey = None;
            }
        }
        Some(prompt(
            kind,
            &animal,
            e.health,
            matches!(e.body, Body::Young(_)),
            hand,
            view.passengers(e.id),
            (touch, pad, &self.prefs),
        ))
    }
}

#[test]
fn hints_distinguish_ownership_age_buttons_charge_and_an_empty_hand() {
    use rustcraft_survival::alchemy::{CARROT, GOLDEN_CARROT};

    let prefs = crate::preferences::Preferences::default();
    let prompt = |kind, h: &Appearance, hp, young, stack, touch| {
        prompt(kind, h, hp, young, stack, None, (touch, false, &prefs))
    };
    let mut h = Appearance {
        id: 3,
        tack: Default::default(),
        cargo_slots: 0,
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
    let mut ghast = Appearance {
        rider: None,
        max_health: 20,
        ..h
    };
    for (stack, message) in [
        (None, "Needs a harness"),
        (Some(Stack::one(329)), "Needs a harness"),
        (Some(Stack::one(708)), "Tap Use to fit harness"),
    ] {
        let line = prompt(Creature::HappyGhast, &ghast, 20, false, stack, true).0;
        assert!(line.contains(message), "{line}");
        assert!(!line.contains("Tame"));
    }
    ghast.tack.armor = Some(Stack::one(708));
    let sky = |rider, rear: &[u8]| {
        self::prompt(
            Creature::HappyGhast,
            &Appearance { rider, ..ghast },
            20,
            false,
            None,
            rear.iter().copied(),
            (true, false, &prefs),
        )
    };
    for (driver, seats, text) in [
        (None, &[][..], "Tap Use to ride"),
        (Some(0), &[][..], "Hold jump to climb"),
        (Some(2), &[1, 3][..], "Tap Use to ride"),
        (Some(2), &[1, 3, 4][..], "Occupied"),
        (Some(2), &[1, 3, 0][..], "Passenger"),
    ] {
        let (hint, charge) = sky(driver, seats);
        assert!(hint.contains(text), "{hint}");
        assert_eq!(charge, None);
    }
    assert!(
        prompt(
            Creature::HappyGhast,
            &ghast,
            20,
            false,
            Some(Stack::one(359)),
            false
        )
        .0
        .contains("Right-click to remove gear")
    );
    for kind in [
        Creature::Donkey,
        Creature::Mule,
        Creature::Llama,
        Creature::TraderLlama,
        Creature::Horse,
    ] {
        for (young, slots, allowed) in [(false, 0, true), (true, 0, false), (false, 15, false)] {
            let shown = Appearance {
                cargo_slots: slots,
                rider: None,
                ..h
            };
            let text = prompt(kind, &shown, 21, young, Some(Stack::one(54)), true).0;
            assert_eq!(
                text.contains("Tap Use to attach chest"),
                allowed && kind != Creature::Horse,
                "{text}"
            );
        }
    }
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
    for kind in [
        Creature::Nautilus,
        Creature::ZombieNautilus,
        Creature::Camel,
        Creature::CamelHusk,
    ] {
        let (text, meter) = prompt(kind, &h, 12, false, None, true);
        assert!(text.contains("release to dash") && text.contains("Down to dismount"));
        assert_eq!(meter, Some(0.7));
    }
    let (label, meter) = prompt(
        Creature::Strider,
        &h,
        19,
        false,
        Some(Stack::one(707)),
        false,
    );
    assert!(label.contains("Warped Fungus on a Stick") && label.contains("boost"));
    assert_eq!(meter, None);
    let mut upper = h;
    upper.jockey = Some(42);
    let label = prompt(Creature::Strider, &upper, 19, false, None, true).0;
    assert!(label.contains("Passenger") && label.contains("Down to dismount"));
    assert!(!label.contains("Steer"));
    upper.jockey = None;
    upper.rider = None;
    assert!(
        prompt(Creature::Strider, &upper, 19, false, None, true)
            .0
            .contains("to ride")
    );
    let mut camel = h;
    camel.rider = Some(1);
    let position = |rear| {
        self::prompt(
            Creature::Camel,
            &camel,
            32,
            false,
            None,
            rear,
            (true, false, &prefs),
        )
    };
    assert!(position(None).0.contains("ride behind"));
    assert!(position(Some(2)).0.contains("Occupied"));
    let (text, meter) = position(Some(0));
    assert!(text.contains("Passenger") && text.contains("Down to dismount"));
    assert_eq!(meter, None);
    let gamepad = self::prompt(
        Creature::Horse,
        &h,
        25,
        false,
        None,
        None,
        (false, true, &prefs),
    );
    assert!(gamepad.0.contains(prefs.controller.sneak_button()));
    h.charge = 0;
    h.tack.saddle = None;
    let (text, meter) = prompt(Creature::Llama, &h, 23, false, None, true);
    assert!(text.contains("own path") && !text.contains("saddle"));
    assert_eq!(meter, None);
    h.rider = None;
    h.jockey = Some(42);
    assert!(
        prompt(
            Creature::ZombieNautilus,
            &h,
            15,
            false,
            Some(Stack::one(276)),
            false
        )
        .0
        .contains("Occupied")
    );
    assert!(
        prompt(Creature::Strider, &h, 20, false, None, false)
            .0
            .contains("Occupied")
    );
    assert!(
        prompt(
            Creature::Strider,
            &h,
            20,
            false,
            Some(Stack::one(329)),
            false
        )
        .0
        .contains("to saddle")
    );
    assert!(
        prompt(
            Creature::CamelHusk,
            &h,
            32,
            false,
            Some(Stack::one(329)),
            false
        )
        .0
        .contains("to saddle")
    );
    assert!(
        prompt(Creature::CamelHusk, &h, 32, false, None, false)
            .0
            .contains("Occupied")
    );
    h.jockey = None;
    for kind in [
        Creature::Horse,
        Creature::Donkey,
        Creature::Mule,
        Creature::Llama,
        Creature::TraderLlama,
        Creature::SkeletonHorse,
        Creature::ZombieHorse,
        Creature::Nautilus,
        Creature::ZombieNautilus,
    ] {
        let hint = |id| prompt(kind, &h, 23, false, Some(Stack::one(id)), false).0;
        assert_eq!(hint(276).contains("Right-click to ride"), kind.nautilus());
        if kind.nautilus() {
            for id in [276, 1] {
                let sword_or_block = Some(Stack::one(id));
                assert_eq!(
                    prompt(kind, &h, 23, false, sword_or_block, true),
                    prompt(kind, &h, 23, false, None, true)
                );
            }
            for id in [329, 349, 359, 383, 529] {
                assert!(!hint(id).contains("Right-click to ride"), "{id}");
            }
        }
        assert_eq!(
            hint(329).contains("to saddle"),
            TackSlot::Saddle.allowed(kind)
        );
        for id in [512, 513, 417, 418, 419, 514, 526, 527, 528, 529, 530] {
            assert_eq!(
                hint(id).contains("to equip"),
                TackSlot::accepts_for(kind, Stack::one(id)) == Some(TackSlot::Armor),
                "{kind:?} {id}"
            );
        }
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
