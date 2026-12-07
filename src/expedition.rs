//! Owned, safe host interface for a deterministic expedition.
use crate::{
    game::Game,
    player, save,
    world::{self, World},
};

pub const WIDTH: usize = world::W;
pub const HEIGHT: usize = world::H;
pub const DAY_LENGTH: u32 = world::DAY_TICKS;
pub const MAX_SAVE_BYTES: usize = save::MAX_BYTES;
pub const ITEM_MATERIALS: [u8; 7] = player::ITEMS;

#[derive(Clone, Copy, Default, Debug)]
pub struct Movement {
    pub walk: i32,
    pub swim: i32,
    pub jump: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Explorer {
    pub x: f32,
    pub y: f32,
    pub facing: i32,
    pub health: u32,
    pub breath: u32,
    pub selected: usize,
    pub inventory: [u32; 7],
    pub deaths: u32,
    pub rescue: bool,
}

pub struct Expedition(pub(crate) Game);

impl Expedition {
    pub fn seeded(seed: &str) -> Result<Self, &'static str> {
        if !(1..=save::MAX_SEED).contains(&seed.len()) {
            return Err("Seeds must contain 1 to 16,384 UTF-8 bytes.");
        }
        Ok(Self(Game::new(World::generate(seed))))
    }

    pub fn restore(bytes: &[u8]) -> Result<Self, &'static str> {
        save::decode(bytes).map(Self)
    }

    pub fn snapshot(&self) -> Vec<u8> {
        save::encode(&self.0.world, &self.0.player)
    }

    pub fn seed(&self) -> &str {
        &self.0.world.terrain.seed
    }

    pub fn tick(&self) -> u32 {
        self.0.world.tick
    }

    pub fn materials(&self) -> &[u8] {
        &self.0.world.cells
    }

    pub fn heat(&self) -> &[u8] {
        &self.0.world.heat
    }

    pub fn ground(&self, x: usize) -> i32 {
        self.0.world.terrain.ground[x.min(WIDTH - 1)] as i32
    }

    pub fn spawn_column(&self) -> usize {
        self.0.world.terrain.spawn
    }

    pub fn explorer(&self) -> Explorer {
        let p = &self.0.player;
        Explorer {
            x: p.x as f32 / player::UNIT as f32,
            y: p.y as f32 / player::UNIT as f32,
            facing: p.facing,
            health: p.health,
            breath: p.breath,
            inventory: p.inventory,
            selected: p.selected,
            deaths: p.deaths,
            rescue: p.rescue,
        }
    }

    pub fn step(&mut self, input: Movement) {
        self.0.advance(input.walk, input.swim, input.jump);
    }

    pub fn can_reach(&self, x: i32, y: i32) -> bool {
        self.0.player.in_reach(x, y)
    }

    pub fn mine(&mut self, x: i32, y: i32) -> u32 {
        self.0.player.mine(&mut self.0.world, x, y)
    }

    pub fn place(&mut self, x: i32, y: i32) -> bool {
        self.0.player.place(&mut self.0.world, x, y)
    }

    pub fn select(&mut self, slot: usize) {
        if slot < ITEM_MATERIALS.len() {
            self.0.player.selected = slot;
        }
    }
}
