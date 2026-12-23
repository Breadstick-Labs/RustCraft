use super::*;
use egui::{Event, Modifiers, PointerButton};

const AT: Cell = [5, 119, 5];

#[test]
fn reload_saved_powers_on_close_replacement_or_obstruction() {
    use rustcraft_voxel::{Block, World};
    let mut world = World::new(77);
    world.set(5, 119, 5, Block::BeaconHasteRegen);
    for h in 1..=4 {
        for x in 5 - h..=5 + h {
            for z in 5 - h..=5 + h {
                world.set(x, 119 - h, z, Block::IronBlock);
            }
        }
    }
    let mut palette = Palette::default();
    let mut actor = Explorer::default();
    actor.station = Station::Beacon(AT);
    let mut preview = |actor: &Explorer, world: &World| {
        palette.beacon(actor, world);
        let s = &mut palette.panel.beacon;
        let result = s
            .source
            .map(|(_, info)| (info.tier, s.primary, s.secondary));
        s.primary = 3;
        result
    };
    assert_eq!(preview(&actor, &world), Some((4, 2, 2)));
    assert_eq!(preview(&actor, &world), Some((4, 3, 2)));
    actor.station = Station::Closed;
    assert_eq!(preview(&actor, &world), None);
    actor.station = Station::Beacon(AT);
    assert_eq!(preview(&actor, &world), Some((4, 2, 2)));
    world.set(5, 119, 5, Block::BeaconStrengthII);
    assert_eq!(preview(&actor, &world), Some((4, 5, 1)));
    world.set(5, 120, 5, Block::Stone);
    assert_eq!(preview(&actor, &world), Some((0, 5, 1)));
}

fn pointer(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn powers_and_payment_use_the_rendered_station_and_deposit() {
    for (size, touch) in [(vec2(320., 568.), true), (vec2(960., 720.), false)] {
        let ctx = egui::Context::default();
        let wardrobe = crate::skin::Wardrobe::new(&ctx, crate::skin::ranger());
        let mut actor = Explorer::default();
        actor.station = Station::Beacon(AT);
        let mut state = inventory::Panel::default();
        state.touch = touch;
        let screen = Rect::from_min_size(Pos2::ZERO, size);
        let mut frame = |actor: &Explorer, tier, events: Vec<Event>| {
            state.beacon.refresh(
                AT,
                Beacon {
                    tier,
                    ..Default::default()
                },
            );
            let mut cmd = None;
            let out = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    cmd = inventory::panel(ctx, actor, &wardrobe, 0, None, None, &mut state);
                },
            );
            (cmd, out)
        };
        for _ in 0..3 {
            frame(&actor, 1, vec![]);
        }
        let (_, out) = frame(&actor, 1, vec![]);
        let center = |text: &str| {
            out.shapes
                .iter()
                .find_map(|s| {
                    if let egui::Shape::Text(t) = &s.shape
                        && t.galley.text() == text
                    {
                        let rect = Rect::from_min_size(t.pos, t.galley.size());
                        assert!(
                            screen.intersect(s.clip_rect).contains_rect(rect),
                            "{size:?} {text}"
                        );
                        return Some(rect.center());
                    }
                    None
                })
                .unwrap_or_else(|| panic!("no {text} on {size:?}"))
        };
        let slots: Vec<_> = out
            .shapes
            .iter()
            .filter_map(|s| {
                if let egui::Shape::Rect(r) = &s.shape
                    && r.rect.size() == Vec2::splat(side(&ctx))
                    && r.stroke.width > 0.
                    && screen.intersect(s.clip_rect).contains_rect(r.rect)
                {
                    return Some(r.rect.center());
                }
                None
            })
            .collect();
        assert_eq!(slots.len(), 37);
        let pay = center("Pay 1");
        let mut click = |actor: &Explorer, tier, pos| {
            assert!(
                frame(
                    actor,
                    tier,
                    vec![Event::PointerMoved(pos), pointer(pos, true)]
                )
                .0
                .is_none()
            );
            frame(actor, tier, vec![pointer(pos, false)]).0
        };
        assert!(matches!(
            click(&actor, 1, slots[0]),
            Some(Command::Click(Slot::Grid(0), false))
        ));
        assert!(click(&actor, 1, center("Speed")).is_none());
        assert!(click(&actor, 1, pay).is_none());
        actor.pack.grid.slots[0] = Some(Stack::one(331));
        assert!(click(&actor, 1, pay).is_none());
        let payment = Stack::one(265);
        actor.pack.grid.slots[0] = Some(payment);
        for label in ["Resistance", "Jump Boost", "Strength", "Level II", "Regen"] {
            assert!(click(&actor, 1, center(label)).is_none());
        }
        assert!(
            matches!(click(&actor,1,pay),Some(Command::Beacon{at:AT,primary:1,secondary:0,expected}) if expected==payment)
        );
        for (label, primary) in [
            ("Speed", 1),
            ("Haste", 2),
            ("Resistance", 3),
            ("Jump Boost", 4),
            ("Strength", 5),
        ] {
            assert!(click(&actor, 4, center(label)).is_none());
            for (label, secondary) in [("Level II", 1), ("Regen", 2), ("None", 0)] {
                assert!(click(&actor, 4, center(label)).is_none());
                assert!(
                    matches!(click(&actor,4,pay),Some(Command::Beacon{at:AT,primary:p,secondary:s,expected}) if (p,s,expected)==(primary,secondary,payment)),
                    "{size:?} {primary} {secondary}"
                );
            }
        }
        assert!(matches!(
            click(&actor, 4, center("Cancel")),
            Some(Command::Close)
        ));
        assert!(
            frame(
                &actor,
                4,
                vec![Event::PointerMoved(pay), pointer(pay, true)]
            )
            .0
            .is_none()
        );
        actor.pack.grid.slots[0] = Some(Stack::one(264));
        assert!(frame(&actor, 4, vec![pointer(pay, false)]).0.is_none());
    }
}

#[test]
fn hud_distinguishes_haste_from_conduit_and_ignores_expired_or_hidden_doses() {
    use Effect::*;
    let mut actor = Explorer::default();
    let ctx = egui::Context::default();
    let tiles = |actor: &Explorer| {
        let out = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| status(ui, actor));
        });
        out.shapes
            .into_iter()
            .filter(
                |s| matches!(&s.shape,egui::Shape::Rect(r) if r.stroke.color==Color32::LIGHT_BLUE),
            )
            .count()
    };
    for effect in [ConduitPower, Haste, Haste, Speed] {
        actor.gear.effects.push(rustcraft_survival::alchemy::Dose {
            effect,
            amplifier: 0,
            ticks: if effect == Speed { 0 } else { 40 },
            splash: false,
        });
    }
    assert_eq!(tiles(&actor), 2);
    actor.gear.effects.truncate(1);
    assert_eq!(tiles(&actor), 1);
    actor.gear.effects[0].ticks = 0;
    assert_eq!(tiles(&actor), 0);
}
