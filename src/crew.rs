//! Multiple explorers share a single authoritative island and fixed-step solver.
use crate::{
    expedition::{Expedition, HEIGHT, Movement, WIDTH},
    player::{BODY_H, BODY_W, ITEMS, Player, UNIT},
    save,
};

pub struct Member(Player);

impl Member {
    pub fn spawn(world: &Expedition) -> Self {
        Self(Player::spawn(&world.0.world))
    }
    pub fn from_world(world: &Expedition) -> Self {
        Self(world.0.player.clone())
    }
    pub fn restore(bytes: &[u8]) -> Option<Self> {
        let mut slice = bytes;
        let p = save::read_player(&mut slice)?;
        slice.is_empty().then_some(Self(p))
    }
    pub fn record(&self) -> Vec<u8> {
        let mut out = Vec::new();
        save::write_player(&mut out, &self.0);
        out
    }
    pub fn position(&self) -> (f32, f32) {
        (self.0.x as f32 / UNIT as f32, self.0.y as f32 / UNIT as f32)
    }
    pub fn occupies(&self, x: i32, y: i32) -> bool {
        x >= self.0.x.div_euclid(UNIT)
            && x <= (self.0.x + BODY_W * UNIT - 1).div_euclid(UNIT)
            && y >= self.0.y.div_euclid(UNIT)
            && y <= (self.0.y + BODY_H * UNIT - 1).div_euclid(UNIT)
    }
    pub fn step(&mut self, world: &Expedition, input: Movement) {
        self.0
            .step(&world.0.world, input.walk, input.swim, input.jump);
    }
    pub fn select(&mut self, slot: u8) {
        if usize::from(slot) < ITEMS.len() {
            self.0.selected = usize::from(slot);
        }
    }
    pub fn mine(&mut self, world: &mut Expedition, x: i32, y: i32) -> u32 {
        self.0.mine(&mut world.0.world, x, y)
    }
    pub fn place(&mut self, world: &mut Expedition, x: i32, y: i32) -> bool {
        self.0.place(&mut world.0.world, x, y)
    }
    pub fn snapshot(&self, world: &Expedition) -> Vec<u8> {
        save::encode(&world.0.world, &self.0)
    }
}

impl Expedition {
    pub fn step_terrain(&mut self) {
        if self.tick() != u32::MAX {
            self.0.world.advance(&mut self.0.touched);
        }
    }

    /// Apply display planes and the recipient's authoritative player record to a client replica.
    pub fn apply_frame(
        &mut self,
        tick: u32,
        member: Member,
        changes: &[(u32, u8, u8)],
    ) -> Result<(), &'static str> {
        if tick < self.tick()
            || changes
                .iter()
                .any(|&(i, k, _)| i as usize >= WIDTH * HEIGHT || k > crate::geology::GLASS)
        {
            return Err("Invalid terrain update");
        }
        for &(i, material, heat) in changes {
            self.0.world.cells[i as usize] = material;
            self.0.world.heat[i as usize] = heat;
        }
        self.0.world.tick = tick;
        self.0.player = member.0;
        Ok(())
    }
}
