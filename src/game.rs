//! A live expedition owns one world, one explorer and one reusable physics buffer.
use crate::player::Player;
use crate::world::{CELL_COUNT, World};

pub(crate) struct Game {
    pub(crate) world: World,
    pub(crate) player: Player,
    pub(crate) touched: Vec<bool>,
}
impl Game {
    pub(crate) fn new(world: World) -> Self {
        let player = Player::spawn(&world);
        Self::from_parts(world, player)
    }
    pub(crate) fn from_parts(world: World, player: Player) -> Self {
        Self {
            world,
            player,
            touched: vec![false; CELL_COUNT],
        }
    }
    pub(crate) fn advance(&mut self, walk: i32, swim: i32, jump: bool) {
        if self.world.tick == u32::MAX {
            return;
        }
        self.world.advance(&mut self.touched);
        self.player.step(&self.world, walk, swim, jump);
    }
}
