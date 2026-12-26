//! Headless survival journeys. Only the starting terrain, supplies and herd
//! are fixtures. Follow each input through targeting, contact and live ticks.
use rustcraft_survival::{
    Slot, Stack,
    alchemy::Effect,
    life::{Aim, Body, Command, Creature, Explorer, Feedback, Life, Outcome, Station},
    orchard::{BAKED_POTATO, POTATO},
    placement,
};
use rustcraft_voxel::{Block, World, player::Player};

mod food;
mod harvest;

struct Game {
    world: World,
    life: Life,
    actor: Explorer,
    player: Player,
}

fn stack(id: u16, count: u8) -> Option<Stack> {
    Some(Stack {
        count,
        ..Stack::one(id)
    })
}

impl Game {
    fn new(seed: u64) -> Self {
        let mut world = World::new(seed);
        for x in 3..=13 {
            for z in 2..=12 {
                world.set(x, 115, z, Block::Stone);
                for y in 116..=119 {
                    world.set(x, y, z, Block::Air);
                }
            }
        }
        let mut life = Life::default();
        life.rules.spawn_animals = false;
        life.rules.spawn_monsters = false;
        life.set_world_time(6000);
        let mut actor = Explorer::default();
        actor.owner = 42;
        actor.vitals.food = 15;
        actor.vitals.saturation = 0.;
        let mut player = Player::new(seed);
        player.feet = [8.5, 116., 8.5];
        player.yaw = 0.;
        Self {
            world,
            life,
            actor,
            player,
        }
    }

    fn reload(&mut self) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("world");
        let seed = self.world.seed();
        let time = self.life.time;
        self.world.save(&path).unwrap();
        let saved = serde_json::to_vec(&(&self.life, &self.actor, &self.player)).unwrap();
        self.world = World::load(&path).unwrap();
        (self.life, self.actor, self.player) = serde_json::from_slice(&saved).unwrap();
        assert_eq!((self.world.seed(), self.life.time), (seed, time));
    }

    fn step(&mut self, command: Option<Command>) -> Outcome {
        let p = &self.player;
        self.life.tick_players(&mut self.world, [(&self.actor, p)]);
        self.life
            .tick_actor(&mut self.world, &mut self.actor, p.feet, false);
        let target = placement::target(&mut self.world, p, self.actor.pack.items.belt[p.slot]);
        let aim = Aim {
            feet: p.feet,
            direction: p.forward().into(),
            slot: p.slot,
            hit: target.map(|t| t.hit),
            can_place: target.is_some_and(|t| t.clear_of(p)),
        };
        let mining = matches!(command, Some(Command::Attack));
        self.life
            .act(&mut self.world, &mut self.actor, aim, mining, command)
    }

    fn wait(&mut self, ticks: u64) {
        for _ in 0..ticks {
            self.step(None);
        }
    }

    fn press(&mut self, slot: usize, cmd: Command) -> Outcome {
        self.player.slot = slot;
        self.step(Some(cmd))
    }

    fn notice(&self) -> Option<Feedback> {
        self.actor.interaction.message(self.life.time)
    }

    fn inventory(&self, slots: &[Option<Stack>]) {
        let pack = &self.actor.pack;
        assert_eq!(&pack.items.belt[..slots.len()], slots);
        assert!(pack.items.belt[slots.len()..].iter().all(Option::is_none));
        assert!(pack.items.bag.iter().all(Option::is_none));
        assert!(pack.grid.slots.iter().all(Option::is_none));
        assert_eq!(pack.cursor, None);
        // Ignore unrelated underground drops outside the play area.
        for e in &self.life.entities {
            if matches!(e.body, Body::Drop(_)) {
                assert!(e.at[1] < 115., "uncollected {:?} at {:?}", e.body, e.at);
            }
        }
    }
}

#[test]
fn field_to_baked_potato() {
    const FIELD: [i32; 3] = [8, 116, 7];
    const STOVE: [i32; 3] = [10, 116, 8];
    // Two- and four-potato harvests straddle the first whole point of furnace XP.
    for (seed, checkpoint, harvest, meal_left) in [(2, 1, 2, 2), (39, 199, 4, 3)] {
        eprintln!("seed {seed}, reload after {checkpoint} cooking ticks");
        let mut g = Game::new(seed);
        g.world.set(8, 115, 7, Block::Farmland);
        g.world.set(10, 116, 8, Block::Furnace);
        g.actor.pack.items.belt[0] = stack(POTATO, 1);
        g.actor.pack.items.belt[1] = Some(Stack {
            id: 351,
            meta: 15,
            count: 5,
        });
        g.actor.pack.items.belt[2] = stack(263, 1);
        g.player.pitch = -1.02;
        assert_eq!(g.press(0, Command::Use).changed, Some(FIELD));
        assert_eq!(g.actor.pack.items.belt[0], None);
        assert_eq!(g.world.get(8, 116, 7), Block::Potatoes);
        let mut meal = 5;
        while g.world.get(8, 116, 7) != Block::Potatoes7 {
            assert!(meal > 1, "crop did not mature");
            assert_eq!(g.press(1, Command::Use).changed, Some(FIELD));
            meal -= 1;
        }
        // A ripe crop must reject further bone meal.
        assert_eq!(g.press(1, Command::Use).changed, None);
        assert_eq!(meal, meal_left);
        let remaining = Some(Stack {
            id: 351,
            meta: 15,
            count: meal,
        });
        assert_eq!(g.actor.pack.items.belt[1], remaining);
        assert_eq!(g.press(0, Command::Attack).changed, Some(FIELD));
        assert_eq!(g.world.get(8, 116, 7), Block::Air);
        let drop = g.life.entities.iter().find_map(|e| match e.body {
            Body::Drop(s) if s.id == POTATO => Some(s),
            _ => None,
        });
        assert_eq!(drop, stack(POTATO, harvest));
        g.wait(9);
        assert_eq!(g.actor.pack.items.belt[0], None);
        g.wait(1);
        g.inventory(&[stack(POTATO, harvest), remaining, stack(263, 1)]);

        g.player.yaw = std::f32::consts::FRAC_PI_2;
        g.player.pitch = -0.5;
        g.press(0, Command::Use);
        assert_eq!(g.actor.station, Station::Furnace(STOVE));
        g.press(0, Command::MoveStack(Slot::Belt(0), Slot::Fuel));
        assert_eq!(g.actor.pack.items.belt[0], stack(POTATO, harvest));
        g.press(0, Command::QuickMove(Slot::Belt(0)));
        g.press(0, Command::QuickMove(Slot::Belt(2)));
        g.press(0, Command::Close);
        g.wait(checkpoint - 1);
        g.reload();
        // A tick with nobody near the stove neither loads it nor spends
        // cooking progress or fuel, even with one tick left in a recipe.
        assert!(g.world.loaded_block(STOVE).is_none());
        g.life.tick(&mut g.world, &[]);
        assert!(g.world.loaded_block(STOVE).is_none());
        let [x, y, z] = STOVE;
        assert_eq!(g.world.get(x, y, z), Block::Furnace.furnace_state(true));
        assert_eq!(
            u64::from(g.life.furnace_at(STOVE).unwrap().cook_ticks),
            checkpoint
        );
        g.wait(199 - checkpoint);
        let f = g.life.furnace_at(STOVE).unwrap();
        assert_eq!(
            (f.input, f.fuel, f.output),
            (stack(POTATO, harvest), None, None)
        );
        // A lump of coal starts at 1,600 ticks on the first cooking tick.
        assert_eq!((f.cook_ticks, f.burn_left), (199, 1600 - 198));
        g.wait(1);
        assert_eq!(
            g.life.furnace_at(STOVE).unwrap().output,
            stack(BAKED_POTATO, 1)
        );
        // Two servings bank 14/20 XP. In the four-potato case neither pair
        // earns a whole point alone, so the first pair's credit must survive.
        g.wait(200);
        assert_eq!(
            g.life.furnace_at(STOVE).unwrap().output,
            stack(BAKED_POTATO, 2)
        );
        g.reload();
        assert_eq!(g.world.get(x, y, z), Block::Furnace.furnace_state(true));
        g.wait(200 * u64::from(harvest - 2));
        let f = g.life.furnace_at(STOVE).unwrap();
        assert_eq!((f.input, f.output), (None, stack(BAKED_POTATO, harvest)));
        g.press(0, Command::Use);
        g.press(0, Command::QuickMove(Slot::SmeltResult));
        g.press(0, Command::QuickMove(Slot::SmeltResult));
        g.press(0, Command::Close);
        assert_eq!(g.life.furnace_at(STOVE).unwrap().output, None);
        assert_eq!(g.actor.gear.progress, u32::from(harvest) * 7 / 20);
        g.inventory(&[stack(BAKED_POTATO, harvest), remaining]);

        g.press(0, Command::Eat);
        g.wait(30);
        g.press(0, Command::EndMeal);
        assert_eq!(g.notice(), Some(Feedback::Hold));
        assert_eq!((g.actor.vitals.food, g.actor.vitals.saturation), (15, 0.));
        g.inventory(&[stack(BAKED_POTATO, harvest), remaining]);
        g.press(0, Command::Eat);
        g.wait(32);
        assert_eq!(g.notice(), Some(Feedback::Ate(BAKED_POTATO, 5)));
        g.press(0, Command::Eat);
        assert_eq!(g.notice(), Some(Feedback::Full));
        assert_eq!((g.actor.vitals.food, g.actor.vitals.saturation), (20, 6.));
        assert_eq!(g.actor.journal.used[&BAKED_POTATO], 1);
        g.inventory(&[stack(BAKED_POTATO, harvest - 1), remaining]);
    }
}

#[test]
fn cowherd_to_milk_cure() {
    const WHEAT: u16 = 296;
    const BUCKET: u16 = 325;
    const MILK: u16 = 335;
    const EYE: u16 = 375;
    for (seed, checkpoint) in [(39, 5), (64, 49)] {
        eprintln!("seed {seed}, reload after {checkpoint} courtship ticks");
        let mut g = Game::new(seed);
        for x in [7.5, 9.5] {
            g.life
                .entity([x, 116., 6.5], Body::Creature(Creature::Cow), 10);
        }
        g.actor.pack.items.belt[0] = stack(WHEAT, 3);
        g.actor.pack.items.belt[1] = stack(BUCKET, 1);
        g.actor.pack.items.belt[2] = stack(EYE, 1);
        g.player.pitch = -0.38;
        g.player.yaw = -0.5_f32.atan();
        g.press(0, Command::Use);
        assert_eq!(g.notice(), Some(Feedback::Fed));
        g.press(0, Command::Use);
        assert_eq!(g.notice(), Some(Feedback::Ready));
        assert_eq!(g.actor.pack.items.belt[0], stack(WHEAT, 2));
        g.player.yaw = 0.5_f32.atan();
        g.press(0, Command::Use);
        assert_eq!(g.notice(), Some(Feedback::Fed));
        g.press(1, Command::Use);
        assert_eq!(g.notice(), Some(Feedback::Milked));
        g.wait(checkpoint - 1);
        g.reload();
        g.wait(49 - checkpoint);
        assert_eq!(g.life.courting_animals(&g.life.entities).len(), 2);
        assert!(
            !g.life
                .entities
                .iter()
                .any(|e| matches!(e.body, Body::Young(_)))
        );
        g.wait(1);
        assert_eq!(g.notice(), Some(Feedback::Born));
        let herd = |life: &Life| {
            let mut cows = life
                .entities
                .iter()
                .filter_map(|e| match e.body {
                    Body::Creature(Creature::Cow) => Some((false, e.id, e.health)),
                    Body::Young(Creature::Cow) => Some((true, e.id, e.health)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            cows.sort_unstable();
            cows
        };
        let family = herd(&g.life);
        assert!(matches!(
            family.as_slice(),
            [(false, _, 10), (false, _, 10), (true, _, 10)]
        ));
        assert!(g.life.courting_animals(&g.life.entities).is_empty());
        assert_eq!(g.actor.journal.used[&WHEAT], 2);
        g.inventory(&[stack(WHEAT, 1), stack(MILK, 1), stack(EYE, 1)]);

        g.press(2, Command::Eat);
        g.wait(32);
        assert_eq!(g.actor.gear.active(Effect::Poison), Some(0));
        assert_eq!(g.actor.vitals.food, 17);
        g.press(1, Command::Eat);
        g.wait(16);
        assert!(g.actor.interaction.eating());
        // A checkpoint keeps poison and the filled container, never held input.
        g.reload();
        g.wait(16);
        assert!(!g.actor.interaction.eating());
        assert_eq!(g.actor.gear.active(Effect::Poison), Some(0));
        assert!(g.actor.vitals.health < 20);
        g.inventory(&[stack(WHEAT, 1), stack(MILK, 1)]);
        g.press(1, Command::Eat);
        g.wait(32);
        assert_eq!(g.notice(), Some(Feedback::Drank));
        assert!(g.actor.gear.effects.is_empty());
        assert_eq!(g.actor.vitals.health, 17);
        g.wait(50);
        assert_eq!(g.actor.vitals.health, 17);
        assert_eq!(g.actor.journal.used[&MILK], 1);
        g.inventory(&[stack(WHEAT, 1), stack(BUCKET, 1)]);
        assert_eq!(herd(&g.life), family);
    }
}
