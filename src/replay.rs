//! Bounded rewind history, brush input replay, and timeline branching.
use crate::world::{CELL_COUNT, Stroke, World};
use std::collections::VecDeque;

const WINDOW: u32 = 300; // Ten seconds at 30 ticks per second.
const INTERVAL: u32 = 10;

pub(crate) struct Lab {
    pub(crate) world: World,
    frames: VecDeque<World>, // Captured before this tick's brush input.
    edits: VecDeque<(u32, Stroke)>,
    touched: Vec<bool>,
    pub(crate) latest: u32,
}

impl Lab {
    pub(crate) fn from_world(world: World) -> Self {
        let latest = world.tick;
        Self {
            frames: VecDeque::from([world.clone()]),
            world,
            edits: VecDeque::new(),
            touched: vec![false; CELL_COUNT],
            latest,
        }
    }

    pub(crate) fn paint(&mut self, stroke: Stroke) {
        let now = self.world.tick;
        if now < self.latest {
            self.frames.retain(|f| f.tick <= now);
            self.edits.retain(|&(t, _)| t <= now);
            self.latest = now;
        }
        self.world.paint(stroke);
        self.edits.push_back((now, stroke));
    }

    fn replay_edits(&mut self) {
        let now = self.world.tick;
        for &(_, stroke) in self.edits.iter().filter(|(t, _)| *t == now) {
            self.world.paint(stroke);
        }
    }

    pub(crate) fn step(&mut self) {
        if self.world.tick == u32::MAX {
            return;
        }
        self.world.advance(&mut self.touched);
        if self.world.tick <= self.latest {
            self.replay_edits();
            return;
        }
        self.latest = self.world.tick;
        if self.latest.is_multiple_of(INTERVAL) {
            self.frames.push_back(self.world.clone());
            let oldest = self.latest.saturating_sub(WINDOW);
            while self.frames.front().is_some_and(|f| f.tick < oldest) {
                self.frames.pop_front();
            }
            while self.edits.front().is_some_and(|(t, _)| *t < oldest) {
                self.edits.pop_front();
            }
        }
    }

    pub(crate) fn oldest(&self) -> u32 {
        self.latest.saturating_sub(WINDOW).max(self.frames[0].tick)
    }

    pub(crate) fn seek(&mut self, tick: u32) {
        let target = tick.clamp(self.oldest(), self.latest);
        let frame = self.frames.iter().rev().find(|f| f.tick <= target).unwrap();
        self.world.clone_from(frame);
        self.replay_edits();
        while self.world.tick < target {
            self.step();
        }
    }
}
