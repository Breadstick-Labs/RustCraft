//! Drive both native title screens with pointer and keyboard events. Each client owns
//! its own profile and uses the production LAN discovery and QUIC transport.
use crate::app::Desktop;
use eframe::{
    App,
    egui::{self, Event, Key, Modifiers, PointerButton, Pos2, Rect, Vec2, epaint::Shape},
};
use std::{
    path::Path,
    thread,
    time::{Duration, Instant},
};

struct Window {
    game: Desktop,
    ctx: egui::Context,
    frame: eframe::Frame,
    labels: Vec<(String, Pos2)>,
}

impl Window {
    fn new(profile: &Path) -> Self {
        let mut window = Self {
            game: Desktop::new(profile.join("worlds"), false),
            ctx: egui::Context::default(),
            frame: eframe::Frame::_new_kittest(),
            labels: vec![],
        };
        // Let auto-sized windows settle before addressing their controls.
        for _ in 0..3 {
            window.render(vec![]);
        }
        window
    }

    fn render(&mut self, events: Vec<Event>) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1080., 760.))),
            events,
            ..Default::default()
        };
        let output = self
            .ctx
            .run(input, |ctx| self.game.update(ctx, &mut self.frame));
        self.labels.clear();
        fn collect(shape: &Shape, labels: &mut Vec<(String, Pos2)>) {
            match shape {
                Shape::Text(text) => labels.push((
                    text.galley.job.text.clone(),
                    text.pos + text.galley.size() * 0.5,
                )),
                Shape::Vec(shapes) => {
                    for s in shapes {
                        collect(s, labels);
                    }
                }
                _ => {}
            }
        }
        for item in output.shapes {
            collect(&item.shape, &mut self.labels);
        }
    }

    fn click(&mut self, label: &str) {
        self.render(vec![]);
        let pos = self
            .labels
            .iter()
            .find(|(text, _)| text == label)
            .unwrap_or_else(|| panic!("Missing {label} among {:?}", self.labels))
            .1;
        self.render(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.render(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
        self.render(vec![]);
    }

    fn replace(&mut self, current: &str, next: &str) {
        self.click(current);
        let select = Event::Key {
            key: Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers {
                command: true,
                ctrl: true,
                ..Default::default()
            },
        };
        self.render(vec![select, Event::Text(next.into())]);
    }

    fn wait_for(&mut self, label: &str) -> String {
        let deadline = Instant::now() + Duration::from_secs(12);
        loop {
            self.render(vec![]);
            if let Some((text, _)) = self.labels.iter().find(|(text, _)| text.starts_with(label)) {
                return text.clone();
            }
            assert!(
                Instant::now() < deadline,
                "Waiting for {label}: {:?}",
                self.labels
            );
            thread::sleep(Duration::from_millis(20));
        }
    }
}

#[test]
fn host_and_join_from_native_menus_over_lan() {
    let temp = tempfile::tempdir().unwrap();
    let mut host = Window::new(&temp.path().join("host"));
    let mut guest = Window::new(&temp.path().join("guest"));
    let name = format!("Test {}", uuid::Uuid::new_v4().simple());
    host.click("Host Game");
    host.replace("My island", &name);
    host.click("Server settings");
    host.replace("0.0.0.0:45210", "0.0.0.0:0");
    host.click("Start hosting");
    host.wait_for("1 online");
    guest.click("Join Game");
    guest.click("Find LAN games");
    let listing = guest.wait_for(&name);
    guest.click(&listing);
    guest.wait_for("2 online");
    host.wait_for("2 online");
    guest.click("Leave game");
    host.wait_for("1 online");
    host.click("Leave game");
}
