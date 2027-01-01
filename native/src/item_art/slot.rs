//! Shared slot counts, equipment durability and bundle capacity in play and Studio.
use eframe::egui::{self, Align2, Color32};
use rustcraft_survival::{Slot, Stack, labels::durability};

// Leave a visible mark even when one unit is narrower than a pixel.
fn bar_width(track: f32, fraction: f32) -> f32 {
    if fraction > 0. {
        (track * fraction).max(2.).min(track)
    } else {
        0.
    }
}

#[test]
fn first_and_last_points_are_visible_even_on_compact_slots() {
    for track in [15., 19., 34.] {
        assert_eq!(bar_width(track, 1.), track);
        assert!(bar_width(track, 1560. / 1561.) < track);
        assert_eq!(bar_width(track, 0.5), track / 2.);
        assert_eq!(bar_width(track, 1. / 1561.), 2.);
        assert_eq!(bar_width(track, 0.), 0.);
    }
}

const PACKED: Color32 = Color32::from_rgb(93, 177, 255);
const FULL: Color32 = Color32::from_rgb(255, 102, 82);

pub(crate) fn paint_bar(painter: &egui::Painter, rect: egui::Rect, stack: Stack) {
    let (fraction, color) = if let Some(used) = stack.bundle_weight() {
        if used == 0 {
            return;
        }
        // A bundle fills toward capacity. A separate color distinguishes
        // full from nearly full even on a small touch hotbar.
        (
            f32::from(used) / 64.,
            if used == 64 { FULL } else { PACKED },
        )
    } else if stack.damage() > 0
        && let Some(points) = durability(stack)
    {
        let remaining = f32::from(points.remaining) / f32::from(points.total);
        (
            remaining,
            Color32::from_rgb(
                (210. * (1. - remaining)) as u8,
                (100. + 120. * remaining) as u8,
                69,
            ),
        )
    } else {
        return;
    };
    let track = (rect.width() - 6.).max(0.);
    let base = rect.left_bottom() + egui::vec2(3., -4.);
    for (width, tint) in [(track, Color32::BLACK), (bar_width(track, fraction), color)] {
        painter.rect_filled(
            egui::Rect::from_min_size(base, egui::vec2(width, 2.)),
            0.,
            tint,
        );
    }
}

pub(crate) fn paint_slot(
    painter: &egui::Painter,
    rect: egui::Rect,
    index: Slot,
    value: Option<Stack>,
) {
    let side = rect.width();
    if let Some(s) = value {
        crate::item_art::icon(painter, rect.shrink(side * 0.1), s);
        if s.count > 1 {
            let anchor = rect.right_bottom() - egui::vec2(3., 2.);
            let n = s.count.to_string();
            painter.text(
                anchor + egui::vec2(1., 1.),
                Align2::RIGHT_BOTTOM,
                &n,
                egui::FontId::monospace((side * 0.32).clamp(10., 21.)),
                Color32::BLACK,
            );
            painter.text(
                anchor,
                Align2::RIGHT_BOTTOM,
                n,
                egui::FontId::monospace((side * 0.32).clamp(10., 21.)),
                Color32::WHITE,
            );
        }
        paint_bar(painter, rect, s);
    } else if matches!(index, Slot::Armor(_) | Slot::Offhand) {
        let placeholder = if let Slot::Armor(i) = index {
            306 + u16::from(i)
        } else {
            700
        };
        crate::item_art::icon(painter, rect.shrink(side * 0.11), Stack::one(placeholder));
        painter.rect_filled(
            rect.shrink((side / 18.).round() * 2.),
            0.,
            Color32::from_rgba_unmultiplied(139, 139, 139, 161),
        );
    }
}

#[test]
fn bundle_bars_follow_actual_weight_and_clear_after_unpacking() {
    use rustcraft_survival::life::{Aim, Command, Explorer, Life, Station};
    let mut actor = Explorer::default();
    actor.station = Station::Pack;
    actor.pack.items.belt[0] = Some(Stack::one(783));
    let mut world = rustcraft_voxel::World::new(17);
    let mut life = Life::default();
    let aim = Aim {
        feet: [0.5, 115., 0.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: None,
        can_place: false,
    };
    let ctx = egui::Context::default();
    let bar = |bundle: Stack, slot| {
        let output = ctx.run(Default::default(), |ctx| {
            let painter = ctx.layer_painter(egui::LayerId::background());
            let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(38.));
            paint_slot(&painter, rect, slot, Some(bundle));
        });
        output.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Rect(r) if r.fill == FULL || r.fill == PACKED => {
                Some((r.rect.width(), r.fill))
            }
            _ => None,
        })
    };
    assert_eq!(bar(Stack::one(783), Slot::Belt(0)), None);
    for (item, expected) in [
        (Some((264, 1)), Some((2., PACKED))),
        (Some((4, 31)), Some((16., PACKED))),
        // Eight snowballs take up half the capacity.
        (Some((332, 8)), Some((32., FULL))),
        (None, Some((16., PACKED))),
        (None, Some((2., PACKED))),
        (None, None),
    ] {
        actor.pack.cursor = item.map(|(id, count)| Stack {
            count,
            ..Stack::one(id)
        });
        let click = Command::Click(Slot::Belt(0), item.is_none());
        life.act(&mut world, &mut actor, aim, false, Some(click));
        let bundle = actor.pack.items.belt[0].unwrap();
        for slot in [Slot::Belt(0), Slot::Offhand] {
            assert_eq!(bar(bundle, slot), expected);
        }
        assert_eq!(bar(bundle.public_cargo(), Slot::Belt(0)), None);
    }
}
