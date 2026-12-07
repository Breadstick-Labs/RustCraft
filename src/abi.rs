//! C-compatible entry points used by the standalone browser application.
use crate::geology::{EMPTY, GLASS, GRAVEL, LAVA};
use crate::replay::Lab;
use crate::save::{MAX_BYTES, MAX_SEED, decode, encode};
use crate::world::{DAY_TICKS, H, Stroke, W, World};
use std::cell::RefCell;

thread_local! {
    static LAB: RefCell<Lab> = RefCell::new(Lab::from_world(World::generate("Faultglass")));
}

#[unsafe(no_mangle)]
pub extern "C" fn advance() {
    LAB.with_borrow_mut(Lab::step);
}

#[unsafe(no_mangle)]
pub extern "C" fn seek(tick: u32) {
    LAB.with_borrow_mut(|lab| lab.seek(tick));
}

#[unsafe(no_mangle)]
pub extern "C" fn reset() {
    LAB.with_borrow_mut(|lab| *lab = Lab::from_world(World::generate(&lab.world.terrain.seed)));
}

#[unsafe(no_mangle)]
pub extern "C" fn tick() -> u32 {
    LAB.with_borrow(|lab| lab.world.tick)
}

#[unsafe(no_mangle)]
pub extern "C" fn day_phase() -> f64 {
    f64::from(tick() % DAY_TICKS) / f64::from(DAY_TICKS)
}

#[unsafe(no_mangle)]
pub extern "C" fn latest() -> u32 {
    LAB.with_borrow(|lab| lab.latest)
}

#[unsafe(no_mangle)]
pub extern "C" fn oldest() -> u32 {
    LAB.with_borrow(Lab::oldest)
}

#[unsafe(no_mangle)]
pub extern "C" fn cells() -> *const u8 {
    LAB.with_borrow(|lab| lab.world.cells.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn bonds() -> *const u8 {
    LAB.with_borrow(|lab| lab.world.bonds.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn heat() -> *const u8 {
    LAB.with_borrow(|lab| lab.world.heat.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn width() -> usize {
    W
}

#[unsafe(no_mangle)]
pub extern "C" fn height() -> usize {
    H
}

#[unsafe(no_mangle)]
pub extern "C" fn ground(x: usize) -> usize {
    LAB.with_borrow(|lab| lab.world.terrain.ground[x.min(W - 1)] as usize)
}

#[unsafe(no_mangle)]
pub extern "C" fn spawn_x() -> usize {
    LAB.with_borrow(|lab| lab.world.terrain.spawn)
}

#[unsafe(no_mangle)]
pub extern "C" fn spawn_y() -> usize {
    ground(spawn_x()) - 1
}

#[unsafe(no_mangle)]
pub extern "C" fn paint(x: i32, y: i32, radius: i32, kind: u8) {
    if (0..W as i32).contains(&x)
        && (0..H as i32).contains(&y)
        && matches!(kind, EMPTY..=LAVA | GRAVEL..=GLASS)
    {
        LAB.with_borrow_mut(|lab| {
            lab.paint(Stroke {
                x,
                y,
                radius: radius.clamp(1, 16),
                kind,
            })
        });
    }
}

// JS only writes to this bounded scratch buffer. Restore replaces the running lab
// after all validation succeeds and starts a fresh rewind window at the saved tick.
thread_local! {
    static TRANSFER: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

#[unsafe(no_mangle)]
pub extern "C" fn transfer_buffer(len: usize) -> *mut u8 {
    if len == 0 || len > MAX_BYTES {
        return std::ptr::null_mut();
    }
    TRANSFER.with_borrow_mut(|b| {
        b.resize(len, 0);
        b.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn transfer_ptr() -> *const u8 {
    TRANSFER.with_borrow(|b| b.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn new_world() -> bool {
    TRANSFER.with_borrow(|b| {
        if b.len() > MAX_SEED || b.is_empty() {
            return false;
        }
        let Ok(seed) = std::str::from_utf8(b) else {
            return false;
        };
        LAB.with_borrow_mut(|lab| *lab = Lab::from_world(World::generate(seed)));
        true
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn snapshot() -> usize {
    TRANSFER.with_borrow_mut(|b| {
        *b = LAB.with_borrow(|lab| encode(&lab.world));
        b.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn restore() -> bool {
    TRANSFER.with_borrow(|b| {
        let Ok(world) = decode(b) else {
            return false;
        };
        LAB.with_borrow_mut(|lab| *lab = Lab::from_world(world));
        true
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn seed_text() -> usize {
    TRANSFER.with_borrow_mut(|b| {
        b.clear();
        LAB.with_borrow(|lab| b.extend(lab.world.terrain.seed.as_bytes()));
        b.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn fingerprint() -> u32 {
    LAB.with_borrow(|lab| {
        let bytes = encode(&lab.world);
        u32::from_le_bytes(bytes[bytes.len() - 4..].try_into().unwrap())
    })
}
