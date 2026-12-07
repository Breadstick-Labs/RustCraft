//! Egui delivers input and elapsed wall time; Bevy owns fixed-step gameplay.
use bevy_app::{App, Update};
use bevy_ecs::prelude::*;
use faultglass::expedition::{Expedition, Movement};
use std::time::Duration;

const STEP: Duration = Duration::from_nanos(1_000_000_000 / 30);

#[derive(Resource)]
struct WorldState(Expedition);

#[derive(Resource, Default)]
struct Controls(Movement);

fn simulate(mut game: ResMut<WorldState>, controls: Res<Controls>) {
    game.0.step(controls.0);
}

pub struct Session {
    app: App,
    remaining: Duration,
}

impl Session {
    pub fn new(game: Expedition) -> Self {
        let mut app = App::new();
        app.insert_resource(WorldState(game))
            .init_resource::<Controls>()
            .add_systems(Update, simulate);
        Self {
            app,
            remaining: Duration::ZERO,
        }
    }

    pub fn game(&self) -> &Expedition {
        &self.app.world().resource::<WorldState>().0
    }

    pub fn edit<R>(&mut self, apply: impl FnOnce(&mut Expedition) -> R) -> R {
        apply(&mut self.app.world_mut().resource_mut::<WorldState>().0)
    }

    pub fn advance(&mut self, elapsed: Duration, input: Movement) {
        self.remaining += elapsed.min(STEP * 3);
        self.app.world_mut().resource_mut::<Controls>().0 = input;
        while self.remaining >= STEP {
            self.app.update();
            self.remaining -= STEP;
        }
    }
}
