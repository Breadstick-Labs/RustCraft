//! Opt-in, one connection per process. No payloads, keys, addresses or player data.
use rustcraft_net::{Edit, Input};
use rustcraft_survival::life::Command;
use std::sync::{Mutex, OnceLock};
use web_time::Instant;

struct Event(u64, &'static str, u64, u64);
static EVENTS: Mutex<Vec<Event>> = Mutex::new(Vec::new());
static START: OnceLock<Instant> = OnceLock::new();

pub fn begin() {
    START.get_or_init(Instant::now);
    // PRESENT_HOOK
}

pub fn now() -> u64 {
    START.get_or_init(Instant::now).elapsed().as_micros() as u64
}

pub fn mark(kind: &'static str, a: u64, b: u64) {
    let t = now();
    let mut events = EVENTS.lock().unwrap();
    if events.len() < 200_000 {
        events.push(Event(t, kind, a, b));
    }
}

/// Physical browser route only. The script supplies the timestamp of
/// the latest pointer or key press using the browser's monotonic clock.
#[cfg(target_arch = "wasm32")]
pub fn input_age() -> u64 {
    let age = js_sys::Reflect::get(&js_sys::global(), &"inputAge".into())
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(0.);
    (age * 1000.) as u64
}

fn control(kind: &'static str, direction: u64) {
    #[cfg(target_arch = "wasm32")]
    let age = if direction == 0 { 0 } else { input_age() };
    #[cfg(not(target_arch = "wasm32"))]
    let age = 0;
    mark(kind, direction, age);
}

pub fn input(kind: &'static str, i: Input) {
    let action = match (i.edit, i.command) {
        (Some(Edit::Mine(_)), _) => 2,
        (Some(Edit::Place(_)), _) | (_, Some(Command::Use)) => 1,
        (_, Some(Command::Inventory)) => 3,
        (_, Some(Command::Close)) => 4,
        _ => 0,
    };
    if kind == "send" || action != 0 {
        mark(kind, action, direction(i.movement[1].into()));
    }
}

pub fn finish() {
    use std::fmt::Write;
    let mut out = String::from("us,event,a,b\n");
    for Event(t, k, a, b) in EVENTS.lock().unwrap().iter() {
        writeln!(out, "{t},{k},{a},{b}").unwrap();
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(path) = std::env::var_os("RUSTCRAFT_INTERACTION_TRACE") {
        use std::io::Write;
        let mut f = std::fs::File::create_new(path).expect("new trace file");
        f.write_all(out.as_bytes()).unwrap();
    }
    #[cfg(target_arch = "wasm32")]
    js_sys::Reflect::set(&js_sys::global(), &"rustcraftTrace".into(), &out.into()).unwrap();
}

/// Relative motion on the trace fixture's straight, north-facing route.
/// Neither world coordinates nor identity leave the client.
#[derive(Default)]
pub struct Walk {
    jumping: bool,
    axis: u64,
    last: Option<glam::Vec3>,
}

fn direction(step: f32) -> u64 {
    if step > 0. {
        1
    } else if step < 0. {
        2
    } else {
        0
    }
}

impl Walk {
    pub fn control(&mut self, input: Input) {
        if input.jump && !self.jumping {
            control("jump", 1);
        }
        self.jumping = input.jump;
        let axis = direction(input.movement[1].into());
        if axis != self.axis {
            self.axis = axis;
            control("axis", axis);
        }
    }

    pub fn draw(&mut self, position: glam::Vec3) {
        if let Some(previous) = self.last.replace(position) {
            if position.y > previous.y + 0.0005 {
                mark("rise", 1, 0);
            }
            let distance = previous.z - position.z;
            if distance.abs() >= 0.0005 {
                mark(
                    "stride",
                    direction(distance),
                    (distance.abs() * 1000.).round() as u64,
                );
            }
        }
    }
}

/// Compare consecutive draw samples on the peer fixture. Keep identity
/// and positions in memory. The trace records only stride and blend.
pub fn peer(id: Option<(u64, u64)>, from: [f32; 3], to: [f32; 3], blend: f32) {
    use glam::Vec3;
    type Sample = ((u64, u64), Vec3);
    static LAST: Mutex<Option<Sample>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap();
    let Some(id) = id else {
        *last = None;
        return;
    };
    let position = Vec3::from(from).lerp(to.into(), blend);
    if let Some((previous, at)) = last.replace((id, position))
        && previous == id
    {
        let distance = (position.distance(at) * 1000.).round() as u64;
        mark("peer", distance, (blend * 1000.).round() as u64);
    }
}

/// The diagnostic route turns a few degrees either side of north.
/// Compare input with the actual view vector of the next drawn frame.
pub fn look(horizontal: f32) {
    static LAST: Mutex<u64> = Mutex::new(0);
    let value = direction(horizontal);
    if std::mem::replace(&mut *LAST.lock().unwrap(), value) != value && value != 0 {
        control("look", value);
    }
}

pub fn camera(east: f32) {
    static LAST: Mutex<Option<f32>> = Mutex::new(None);
    if let Some(previous) = LAST.lock().unwrap().replace(east)
        && (east - previous).abs() > 0.00001
    {
        mark("turn", direction(east - previous), 0);
    }
}
