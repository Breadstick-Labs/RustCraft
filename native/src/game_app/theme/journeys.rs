//! Exercise real menu input and painted hit areas without a GPU or a network peer.
use super::*;
use crate::{
    online::{Mode, Online},
    preferences::Preferences,
    skin::{Wardrobe, ranger},
};
use egui::{Context, Event, FullOutput, Pos2, Rect, Vec2, vec2};

struct Screen {
    ctx: Context,
    size: Vec2,
}

impl Screen {
    fn new(size: Vec2) -> Self {
        let ctx = Context::default();
        configure_theme(&ctx);
        ctx.style_mut(|style| style.animation_time = 0.001);
        Self { ctx, size }
    }

    fn frame(&self, events: Vec<Event>, draw: &mut impl FnMut(&Context)) -> FullOutput {
        self.ctx.run(
            egui::RawInput {
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
                ..Default::default()
            },
            draw,
        )
    }

    fn visible(&self, output: &FullOutput, label: &str) -> Rect {
        let screen = Rect::from_min_size(Pos2::ZERO, self.size);
        output
            .shapes
            .iter()
            .find_map(|shape| {
                let egui::Shape::Text(text) = &shape.shape else {
                    return None;
                };
                let r = text.visual_bounding_rect();
                (text.galley.text() == label && shape.clip_rect.intersect(screen).contains_rect(r))
                    .then_some(r)
            })
            .unwrap_or_else(|| panic!("{label} clipped or missing at {:?}", self.size))
    }

    fn settle(&self, draw: &mut impl FnMut(&Context)) -> FullOutput {
        self.frame(vec![], draw);
        self.frame(vec![], draw)
    }

    fn click(&self, label: &str, draw: &mut impl FnMut(&Context)) {
        let pos = self.visible(&self.settle(draw), label).center();
        let button = |pressed| Event::PointerButton {
            pos,
            pressed,
            button: egui::PointerButton::Primary,
            modifiers: Default::default(),
        };
        self.frame(vec![Event::PointerMoved(pos)], draw);
        self.frame(vec![button(true)], draw);
        self.frame(vec![button(false)], draw);
    }
}

#[test]
fn pick_change_and_reopen_a_character_on_compact_and_wide_screens() {
    for size in [vec2(480., 340.), vec2(360., 640.), vec2(1280., 720.)] {
        let screen = Screen::new(size);
        let root = tempfile::tempdir().unwrap();
        let mut picker = Wardrobe::new(&screen.ctx, ranger());
        let mut selection = String::new();
        for (label, key) in [
            ("Shore scout", "coast"),
            ("Orchard hand", "grove"),
            ("Lantern keeper", ""),
        ] {
            picker.show(root.path());
            let mut draw = |ctx: &Context| {
                picker.panel(ctx, root.path(), &mut selection);
            };
            screen.click(label, &mut draw);
            screen.click("Turn around", &mut draw);
            screen.click("Done", &mut draw);
            assert!(!picker.open);
            assert_eq!(selection, key);
            assert_eq!(picker.pixels, crate::skin::load(root.path(), key).unwrap());
        }
    }
}

#[test]
fn settings_tabs_switch_contents_and_restore_without_resetting_the_outfit() {
    let root = tempfile::tempdir().unwrap();
    for size in [vec2(320., 480.), vec2(700., 320.), vec2(1280., 720.)] {
        let screen = Screen::new(size);
        let mut prefs = Preferences::default();
        prefs.skin.push_str("grove");
        prefs.music = 0.12;
        let mut closed = false;
        let mut draw = |ctx: &Context| {
            closed |= prefs.panel(ctx, root.path(), None);
        };
        screen.click("Audio", &mut draw);
        let audio = screen.settle(&mut draw);
        screen.visible(&audio, "Music");
        screen.click("Packs", &mut draw);
        screen.visible(&screen.settle(&mut draw), "Classic");
        screen.click(
            if size.x < 388. {
                "Reset"
            } else {
                "Restore defaults"
            },
            &mut draw,
        );
        screen.click("Done", &mut draw);
        assert!(closed);
        assert_eq!(prefs.music, Preferences::default().music);
        assert_eq!(prefs.skin, "grove");
    }
}

#[test]
fn native_host_and_join_render_in_the_same_frame_and_back_out_offline() {
    let root = tempfile::tempdir().unwrap();
    let mut online = Online::new(root.path());
    let screen = Screen::new(vec2(1280., 960.));
    for (mode, title, submit) in [
        (Mode::Join, "Join game", "Direct connect"),
        (Mode::Host, "Host game", "Start hosting"),
    ] {
        online.show(mode);
        let mut draw = |ctx: &Context| online.panels(ctx);
        let output = screen.settle(&mut draw);
        for label in [title, "Player name", submit] {
            screen.visible(&output, label);
        }
        for color in [stone::SLATE, stone::FACE, stone::MOSS] {
            assert!(
                output.shapes.iter().any(|s| {
                    // egui groups the panel with its shadow.
                    let shape = match &s.shape {
                        egui::Shape::Vec(parts) => parts.last().unwrap(),
                        shape => shape,
                    };
                    matches!(shape, egui::Shape::Rect(r) if r.fill == color)
                }),
                "{title} missing {color:?}"
            );
        }
        if title == "Join game" {
            screen.click(submit, &mut draw);
            screen.visible(
                &screen.settle(&mut draw),
                "Enter the game address shown by the host.",
            );
        }
        screen.click("Back", &mut draw);
        assert!(!online.open);
    }
}
