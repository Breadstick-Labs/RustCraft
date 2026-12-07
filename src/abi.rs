//! C-compatible entry points used by the standalone browser application.
use crate::game::Game;
use crate::player::{ITEMS, UNIT};
use crate::save::{MAX_BYTES, MAX_SEED, decode, encode, geology_snapshot};
use crate::world::{DAY_TICKS, H, W, World};
use std::cell::RefCell;

thread_local! {
    static GAME: RefCell<Game> = RefCell::new(Game::new(World::generate("Faultglass")));
}

#[unsafe(no_mangle)]
pub extern "C" fn advance(walk: i32, swim: i32, jump: bool) {
    GAME.with_borrow_mut(|g| g.advance(walk, swim, jump));
}

#[unsafe(no_mangle)]
pub extern "C" fn mine(x: i32, y: i32) -> u32 {
    GAME.with_borrow_mut(|g| g.player.mine(&mut g.world, x, y))
}
#[unsafe(no_mangle)]
pub extern "C" fn place(x: i32, y: i32) -> bool {
    GAME.with_borrow_mut(|g| g.player.place(&mut g.world, x, y))
}
#[unsafe(no_mangle)]
pub extern "C" fn in_reach(x: i32, y: i32) -> bool {
    GAME.with_borrow(|g| g.player.in_reach(x, y))
}
#[unsafe(no_mangle)]
pub extern "C" fn inventory(slot: usize) -> u32 {
    GAME.with_borrow(|g| g.player.inventory.get(slot).copied().unwrap_or(0))
}
#[unsafe(no_mangle)]
pub extern "C" fn select_item(slot: usize) {
    if slot < ITEMS.len() {
        GAME.with_borrow_mut(|g| g.player.selected = slot);
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn selected() -> usize {
    GAME.with_borrow(|g| g.player.selected)
}
#[unsafe(no_mangle)]
pub extern "C" fn player_x() -> f64 {
    GAME.with_borrow(|g| f64::from(g.player.x) / f64::from(UNIT))
}
#[unsafe(no_mangle)]
pub extern "C" fn player_y() -> f64 {
    GAME.with_borrow(|g| f64::from(g.player.y) / f64::from(UNIT))
}
#[unsafe(no_mangle)]
pub extern "C" fn facing() -> i32 {
    GAME.with_borrow(|g| g.player.facing)
}
#[unsafe(no_mangle)]
pub extern "C" fn health() -> u32 {
    GAME.with_borrow(|g| g.player.health)
}
#[unsafe(no_mangle)]
pub extern "C" fn breath() -> u32 {
    GAME.with_borrow(|g| g.player.breath)
}
#[unsafe(no_mangle)]
pub extern "C" fn deaths() -> u32 {
    GAME.with_borrow(|g| g.player.deaths)
}
#[unsafe(no_mangle)]
pub extern "C" fn rescue_rope() -> bool {
    GAME.with_borrow(|g| g.player.rescue)
}
#[unsafe(no_mangle)]
pub extern "C" fn tick() -> u32 {
    GAME.with_borrow(|game| game.world.tick)
}

#[unsafe(no_mangle)]
pub extern "C" fn day_phase() -> f64 {
    f64::from(tick() % DAY_TICKS) / f64::from(DAY_TICKS)
}

#[unsafe(no_mangle)]
pub extern "C" fn cells() -> *const u8 {
    GAME.with_borrow(|game| game.world.cells.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn bonds() -> *const u8 {
    GAME.with_borrow(|game| game.world.bonds.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn heat() -> *const u8 {
    GAME.with_borrow(|game| game.world.heat.as_ptr())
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
    GAME.with_borrow(|game| game.world.terrain.ground[x.min(W - 1)] as usize)
}

#[unsafe(no_mangle)]
pub extern "C" fn spawn_x() -> usize {
    GAME.with_borrow(|game| game.world.terrain.spawn)
}

// JS only writes to this bounded scratch buffer. Restore replaces the running game
// after all validation succeeds.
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
        GAME.with_borrow_mut(|game| *game = Game::new(World::generate(seed)));
        true
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn snapshot() -> usize {
    TRANSFER.with_borrow_mut(|b| {
        *b = GAME.with_borrow(|game| encode(&game.world, &game.player));
        b.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn restore() -> bool {
    TRANSFER.with_borrow(|b| {
        let Ok(world) = decode(b) else {
            return false;
        };
        GAME.with_borrow_mut(|game| *game = world);
        true
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn seed_text() -> usize {
    TRANSFER.with_borrow_mut(|b| {
        b.clear();
        GAME.with_borrow(|game| b.extend(game.world.terrain.seed.as_bytes()));
        b.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn fingerprint() -> u32 {
    GAME.with_borrow(|game| {
        let bytes = geology_snapshot(&game.world);
        u32::from_le_bytes(bytes[bytes.len() - 4..].try_into().unwrap())
    })
}
