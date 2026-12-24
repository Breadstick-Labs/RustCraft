//! Disposable scenes used by the native framebuffer smoke test.
use super::{Desktop, view::ViewMode};
use crate::controller::Player;
use eframe::egui;
use rustcraft_survival::life::{Aim, Command, Station};
use rustcraft_voxel::Block;

impl Desktop {
    pub(super) fn preview_world(&mut self, ctx: &egui::Context) {
        self.wardrobe.open = false;
        let selection = std::env::var("RUSTCRAFT_PREVIEW_SCENE").unwrap_or_default();
        let scene = selection.as_str();
        let farm = matches!(scene, "irrigation" | "irrigation-side" | "wheat");
        self.new_world.seed = if farm { "64" } else { "Native smoke" }.into();
        self.create(ctx);
        // Capture any palette item against the same horizon, in the same
        // slot, with the real player camera and Creative HUD. Zero is empty.
        if let Some(id) = scene.strip_prefix("hand-") {
            let (id, meta) = id.split_once('-').unwrap_or((id, "0"));
            let id = id.parse::<u16>().expect("item ID");
            let meta = meta.parse::<u16>().expect("item variant");
            self.explorer.mode = rustcraft_survival::progress::Mode::Creative;
            self.player.slot = 0;
            self.player.pitch = 0.;
            self.explorer.pack.items.belt[0] = (id != 0).then(|| {
                let index = rustcraft_survival::creative::PALETTE
                    .iter()
                    .position(|&pair| pair == (id, meta))
                    .expect("Creative item");
                rustcraft_survival::creative::stack(index).unwrap()
            });
        }
        if scene == "underwater" {
            let [x, y, z] = self.player.feet.map(|v| v.floor() as i32);
            for i in -6..=6 {
                for j in -10..=3 {
                    self.world.set(x + i, y - 1, z + j, Block::Sand);
                    for h in 0..4 {
                        self.world.set(x + i, y + h, z + j, Block::Water);
                    }
                }
            }
            self.player.yaw = 0.;
            self.player.pitch = -0.24;
        }
        if farm {
            self.irrigation(scene);
            self.reset_scene();
        }
        if scene == "motion" {
            // A single frame can catch all three transitions. Let the real
            // environment and machine ticks advance after removing support.
            let [x, y, z] = self.player.feet.map(|n| n.floor() as i32);
            self.player
                .relocate([x as f32 + 0.5, y as f32, z as f32 + 0.5]);
            self.player.yaw = 0.;
            self.player.pitch = 0.14;
            self.explorer.mode = rustcraft_survival::progress::Mode::Creative;
            for i in -6..=6 {
                for j in -8..=0 {
                    for h in -1..=7 {
                        self.world.set(
                            x + i,
                            y + h,
                            z + j,
                            if h < 0 { Block::Grass } else { Block::Air },
                        );
                    }
                }
            }
            for (h, material) in [
                (3, Block::Stone),
                (4, Block::Sand),
                (5, Block::Gravel),
                (6, Block::Sand),
            ] {
                self.world.set(x, y + h, z - 6, material);
            }
            self.life
                .change(&mut self.world, [x, y + 3, z - 6], Block::Air);
            self.life
                .change(&mut self.world, [x - 3, y + 4, z - 6], Block::Water);
            let target = [x + 2, y, z - 3];
            self.world.set(x + 2, y, z - 3, Block::Tnt);
            self.explorer.pack.items.belt[0] = Some(rustcraft_survival::Stack::one(259));
            self.life.act(
                &mut self.world,
                &mut self.explorer,
                Aim {
                    feet: self.player.feet,
                    direction: [0.53, -0.28, -0.8],
                    slot: 0,
                    can_place: true,
                    hit: Some((target, [x + 2, y, z - 2])),
                },
                false,
                Some(Command::Use),
            );
            self.reset_scene();
        }
        if matches!(scene, "cabin" | "interior") {
            self.cabin(scene == "interior");
        }
        if matches!(scene, "inventory" | "outfit") {
            use rustcraft_survival::Stack;
            self.explorer.station = Station::Pack;
            if scene == "outfit" {
                self.explorer.gear.armor = [306, 307, 300, 301].map(|id| Some(Stack::one(id)));
            }
            for (i, id) in [58, 4, 20, 5, 50, 107, 45, 260, 17].into_iter().enumerate() {
                self.explorer.pack.items.belt[i] = Some(Stack {
                    count: 2 + i as u8 * 3,
                    ..Stack::one(id)
                });
            }
            for (i, id) in [35, 355, 266, 318, 98, 324, 54, 85, 264, 47, 65, 61, 325, 40]
                .into_iter()
                .enumerate()
            {
                self.explorer.pack.items.bag[i] = Some(Stack::one(id));
            }
            self.explorer.pack.grid.slots[0] = Some(Stack::one(17));
        }
        if scene == "palette" {
            self.explorer.mode = rustcraft_survival::progress::Mode::Creative;
            self.explorer.station = Station::Pack;
        }
        if scene == "meadow" {
            use rustcraft_survival::life::{Body, Creature::*};
            let [x, y, z] = self.player.feet;
            self.player.yaw = 0.;
            self.player.pitch = -0.21;
            for i in -8..=8 {
                for j in -9..=1 {
                    self.world.set(
                        x.floor() as i32 + i,
                        y.floor() as i32 - 1,
                        z.floor() as i32 + j,
                        Block::Grass,
                    );
                    for k in 0..5 {
                        self.world.set(
                            x.floor() as i32 + i,
                            y.floor() as i32 + k,
                            z.floor() as i32 + j,
                            Block::Air,
                        );
                    }
                }
            }
            for (i, kind) in [Pig, Chicken, Cow, Sheep].into_iter().enumerate() {
                self.life.entity(
                    [x - 3. + i as f32 * 2., y, z - 4.],
                    Body::Creature(kind),
                    10,
                );
            }
            self.hide_hud = true;
        }
        if scene == "items" {
            use rustcraft_survival::Stack;
            let [x, y, z] = self.player.feet;
            self.player.yaw = 0.;
            self.player.pitch = -0.34;
            for i in -8..=8 {
                for j in -7..=0 {
                    for k in -1..=3 {
                        self.world.set(
                            x.floor() as i32 + i,
                            y.floor() as i32 + k,
                            z.floor() as i32 + j,
                            if k < 0 { Block::Planks } else { Block::Air },
                        );
                    }
                }
            }
            for (i, id) in [264, 266, 260, 58, 44, 17, 331, 340, 326]
                .into_iter()
                .enumerate()
            {
                self.explorer.pack.items.belt[i] = Some(Stack::one(id));
                self.life
                    .drop_stack([x - 3.2 + i as f32 * 0.8, y + 0.12, z - 3.], Stack::one(id));
            }
            self.player.slot = 0;
        }
        if scene == "builder" {
            for (i, id) in [58, 4, 5, 44, 53, 50, 17, 56, 20].into_iter().enumerate() {
                self.explorer.pack.items.belt[i] = Some(rustcraft_survival::Stack::one(id));
            }
            self.player.slot = 0;
        }
        if matches!(scene, "pickaxe" | "grip" | "sword" | "food") {
            for (index, id) in [278, 267, 260, 17, 257, 275, 269, 261, 264]
                .into_iter()
                .enumerate()
            {
                self.explorer.pack.items.belt[index] = Some(rustcraft_survival::Stack::one(id));
            }
            self.player.slot = match scene {
                "sword" => 1,
                "food" => 2,
                _ => 0,
            };
            self.player.pitch = -0.21;
            if scene == "grip" {
                self.view_mode = ViewMode::Facing;
            }
        }
        if scene == "pickups" {
            let [x, y, z] = self.player.feet.map(|v| v.floor() as i32);
            self.player
                .relocate([x as f32 + 0.5, y as f32, z as f32 + 0.5]);
            self.player.yaw = 0.;
            self.player.pitch = -0.54;
            for dx in -4..=4 {
                for dz in -6..=1 {
                    self.world.set(x + dx, y - 1, z + dz, Block::Grass);
                    for dy in 0..=4 {
                        self.world.set(x + dx, y + dy, z + dz, Block::Air);
                    }
                }
            }
            self.reset_scene();
        }
        if scene == "demo" {
            for (index, id) in [257, 267, 260, 17, 58, 275, 269, 261, 264]
                .into_iter()
                .enumerate()
            {
                self.explorer.pack.items.belt[index] = Some(rustcraft_survival::Stack::one(id));
            }
            self.player.slot = 0;
            let [x, y, z] = self.player.feet.map(|v| v.floor() as i32);
            for dx in 2..=6 {
                for dz in -2_i32..=3 {
                    let step = match (dx, dz) {
                        (2, -1 | 1) | (4, -1) | (5, 0 | 1) => -1,
                        (3, 2) | (4, 1) | (6, -2) => 1,
                        _ => 0,
                    };
                    let height = (dx - 3).clamp(0, 2) - (dz.abs() / 2) + step;
                    for dy in -3..=height {
                        self.world.set(
                            x + dx,
                            y + dy,
                            z + dz,
                            if dy == height && dx > 4 {
                                Block::Grass
                            } else {
                                Block::Stone
                            },
                        );
                    }
                    for dy in height + 1..=3 {
                        self.world.set(x + dx, y + dy, z + dz, Block::Air);
                    }
                }
            }
            self.world
                .set(x + 4, y + 1, z + 1, Block::from_launch_id(15).unwrap());
            self.world
                .set(x + 4, y, z - 1, Block::from_launch_id(15).unwrap());
            self.world
                .set(x + 3, y, z, Block::from_launch_id(56).unwrap());
            self.world
                .set(x + 4, y, z + 1, Block::from_launch_id(16).unwrap());
            self.world
                .set(x + 3, y - 1, z - 1, Block::from_launch_id(56).unwrap());
            self.reset_scene();
        }
        if scene == "mining" {
            self.explorer.pack.items.belt[0] = Some(rustcraft_survival::Stack::one(274));
            self.player.slot = 0;
            self.player.yaw = 0.;
            self.player.pitch = -0.04;
            let [x, y, z] = self.player.feet.map(|v| v.floor() as i32);
            for i in -2..=2 {
                for j in 0..=2 {
                    self.world.set(x + i, y + j, z - 3, Block::Stone);
                }
            }
            self.reset_scene();
        }
        if scene == "character" {
            self.view_mode = ViewMode::Facing;
            self.explorer.pack.items.belt[self.player.slot] =
                Some(rustcraft_survival::Stack::one(58));
            self.player.pitch = 0.;
        }
        if scene == "archery" {
            self.explorer.pack.items.belt[0] = Some(rustcraft_survival::Stack::one(261));
            self.explorer.pack.items.belt[1] = Some(rustcraft_survival::Stack::one(262));
            self.player.slot = 0;
            self.input.command = Some(Command::Use);
        }
        if scene == "fieldcraft" {
            crate::preview::fieldcraft(
                &mut self.world,
                &mut self.life,
                &mut self.explorer,
                &mut self.player,
            );
            self.reset_scene();
        }
        if matches!(scene, "end" | "nether")
            && let Some(slot) = self.slot.as_mut()
        {
            // Cross a real portal in the disposable world. This exercises the
            // same layer handoff as an ordinary save.
            let end = scene == "end";
            self.player.relocate([0.5, 100., 0.5]);
            if end {
                self.world.set(0, 99, 0, Block::Stone);
                self.world.set(0, 100, 0, Block::EndPortal);
                self.world.set(0, 101, 0, Block::Air);
            } else {
                self.life.gates.push(rustcraft_voxel::portals::build_gate(
                    &mut self.world,
                    [0, 100, 0],
                ));
            }
            let mut state = slot.state(
                &mut self.world,
                &mut self.life,
                &mut self.player,
                &mut self.explorer,
            );
            for _ in 0..if end { 1 } else { 80 } {
                state.advance(self.embedded.as_mut().unwrap());
            }
            assert_eq!(
                state.explorer.journey.dimension,
                if end {
                    rustcraft_survival::travel::Dimension::End
                } else {
                    rustcraft_survival::travel::Dimension::Nether
                }
            );
            self.player = Player::in_world(&self.world);
            if scene == "end" {
                let y = (1..125)
                    .rev()
                    .find(|&y| self.world.get(32, y, -18).is_solid())
                    .unwrap_or(63);
                self.player.feet = [32.5, y as f32 + 1., -17.5];
                self.player.yaw = -2.52;
                self.player.pitch = 0.46;
            } else {
                self.player.feet = crate::controller::Player::in_world(&self.world).feet;
                self.player.pitch = 0.;
            }
            self.reset_scene();
        }
    }

    // Capture at 30 fps, independently of the 20 Hz simulation clock.
    pub(super) fn demo_frame(&mut self, ctx: &egui::Context) {
        let smoke = self.smoke.as_mut().expect("capture in progress");
        let frame = smoke.demo_frames.saturating_sub(30);
        smoke.demo_frames += 1;
        if smoke.pickups {
            // Watch five separate drops settle before walking within reach.
            if frame == 5 {
                let [x, y, z] = self.player.feet;
                for i in -2..=2 {
                    self.life.drop_stack(
                        [x + i as f32 * 0.09, y + 0.6, z - 2.6],
                        rustcraft_survival::Stack::one(45),
                    );
                }
            }
            let mut input = super::input::FrameInput::default();
            if (82..95).contains(&frame) {
                input.walk = glam::Vec2::Y;
            }
            self.advance_private(ctx, 1. / 30., input);
            return;
        }
        let ease = |start: f32, end: f32| {
            let t = ((frame as f32 - start) / (end - start)).clamp(0., 1.);
            t * t * (3. - 2. * t)
        };
        let look = ease(5., 84.) - ease(166., 238.);
        self.player.yaw = 0.24 + (std::f32::consts::FRAC_PI_2 - 0.24) * look;
        self.player.pitch = -0.19 - 0.17 * look - 0.19 * (ease(137., 159.) - ease(166., 214.));
        self.input.mine_held = (90..135).contains(&frame);
        if frame == 90 {
            self.input.command = Some(Command::Attack);
        }
        self.advance_private(
            ctx,
            1. / 30.,
            super::input::FrameInput {
                edit: self
                    .input
                    .mine_held
                    .then_some(super::input::EditIntent::Mine),
                ..Default::default()
            },
        );
    }

    /// Flood two real rows across the x=0 seam. Both the waterline and the
    /// harvested items in the screenshot come from the normal simulation.
    fn irrigation(&mut self, scene: &str) {
        use rustcraft_voxel::Block::*;
        let profile = scene == "irrigation-side";
        let y = self.player.feet[1].floor().min(110.) as i32;
        self.life.set_world_time(3300);
        self.explorer.mode = rustcraft_survival::progress::Mode::Creative;
        self.hide_hud = true;
        self.player.relocate([3.7, y as f32 + 2., 1.5]);
        self.player.yaw = -0.53;
        self.player.pitch = -0.36;
        for z in -12..=3 {
            for x in -11..=10 {
                self.world
                    .set(x, y - 1, z, if z >= -3 { Grass } else { Dirt });
                self.world.set(x, y, z, if z >= -3 { Air } else { Grass });
                for h in 1..=8 {
                    self.world.set(x, y + h, z, Air);
                }
            }
        }
        if profile {
            self.player.relocate([0.8, y as f32, 1.1]);
            self.player.yaw = -0.12;
            self.player.pitch = -0.16;
        } else {
            self.world.set(3, y, 1, Planks);
            self.world.set(3, y + 1, 1, Planks);
        }
        if scene == "wheat" {
            self.player.relocate([0.4, y as f32, 0.6]);
            self.player.yaw = -0.06;
            self.player.pitch = -0.21;
            for x in -4..=3 {
                self.world.set(x, y - 1, -5, Water);
                self.world.set(x, y, -5, Air);
                for z in [-4, -6, -7] {
                    self.world.set(x, y - 1, z, Farmland);
                    self.world.set(x, y, z, Block::wheat((x + 4) as u8));
                }
            }
            return;
        }
        for z in [-5, -4] {
            let device = [-5, y, z];
            let button = [-6, y, z];
            for (p, b) in [(device, Dispenser), (button, StoneButton)] {
                self.life.change(&mut self.world, p, b);
                self.life
                    .machines
                    .edit(&mut self.world, p, [1., 0., 0.], [0, -1, 0]);
            }
            self.life
                .machines
                .load_dispenser(&mut self.world, device, 326, 0, 1);
            for x in -4..=4 {
                self.world.set(x, y, z, Air);
                self.world.set(
                    x,
                    y - 1,
                    z,
                    if (-3..=3).contains(&x) {
                        Farmland
                    } else {
                        Planks
                    },
                );
                if (-3..=3).contains(&x) {
                    self.life.change(&mut self.world, [x, y, z], Wheat);
                }
            }
            self.life
                .machines
                .interact(&mut self.world, button, self.life.time);
        }
        for x in -5..=5 {
            self.world.set(x, y, -3, if profile { Glass } else { Slab });
        }
        // The rear irrigation ditch keeps the cane alive when the field drains.
        for x in -4..=3 {
            self.world.set(x, y, -7, Water);
        }
        for (x, height) in [(-4, 2), (-3, 3), (-1, 1), (0, 2), (2, 2), (3, 3)] {
            for h in 1..=height {
                self.world.set(x, y + h, -6, SugarCane);
            }
        }
        for (x, height) in [(-6, 2), (0, 3), (4, 2), (6, 1)] {
            self.world.set(x, y, -8, Sand);
            for h in 1..=height {
                self.world.set(x, y + h, -8, Cactus);
            }
        }
        for _ in 0..45 {
            self.life.tick(&mut self.world, &[self.player.feet]);
            self.life.take_changes();
        }
    }

    fn cabin(&mut self, interior: bool) {
        use rustcraft_voxel::Block::*;
        let [cx, cy, cz] = self.player.feet.map(|v| v.floor() as i32);
        self.life.set_world_time(3300);
        let mut set = |x, y, z, b| {
            self.world.set(cx + x, cy + y, cz + z, b);
        };
        for x in -12i32..=14 {
            for z in -10..=14 {
                set(x, -1, z, if x == 0 && z > 0 { Gravel } else { Grass });
                for y in 0..=11 {
                    set(x, y, z, Air);
                }
            }
        }
        for x in -4i32..=4 {
            for z in -6..=0 {
                set(x, -1, z, Planks);
                if z == 0 || z == -6 || x.abs() == 4 {
                    for y in 0..=3 {
                        let beam = matches!(z, 0 | -6) && x.abs() == 4;
                        let window = (y == 1 || y == 2)
                            && (x.abs() == 2 || x.abs() == 3 || (x.abs() == 4 && z == -3));
                        set(
                            x,
                            y,
                            z,
                            if beam || y == 3 {
                                Log
                            } else if window {
                                Glass
                            } else if y == 0 {
                                Cobblestone
                            } else {
                                Planks
                            },
                        );
                    }
                }
            }
        }
        for x in -5i32..=5 {
            let h = 8 - x.abs();
            for z in -7..=1 {
                let facing = [-x.signum() as f32, 0., 0.];
                set(
                    x,
                    h,
                    z,
                    if x == 0 {
                        BrickSlab
                    } else {
                        BrickStairs.facing(facing)
                    },
                );
                if z == 0 || z == -6 {
                    for y in 4..h {
                        set(
                            x,
                            y,
                            z,
                            if x == 0 && y == 5 {
                                Glass
                            } else if y == 4 || x == 0 {
                                Log
                            } else {
                                Planks
                            },
                        );
                    }
                }
            }
        }
        for x in [-1, 1] {
            set(x, 2, 1, Torch.attached([0, 0, -1]).unwrap());
            for i in 2..=4 {
                set(x * i, 0, 2, if i % 2 == 0 { Rose } else { Flower });
            }
        }
        for y in 0..=2 {
            set(5, y, -2, Ladder.attached([-1, 0, 0]).unwrap());
        }
        for x in -5..=5 {
            set(x, 0, 4, if x == 0 { FenceGate } else { Fence });
        }
        for z in 1..=3 {
            for x in [-5, 5] {
                set(x, 0, z, Fence);
            }
        }
        set(0, 0, 0, Air);
        set(0, 1, 0, Air);
        self.explorer.pack.items.belt[0] = Some(rustcraft_survival::Stack::one(324));
        let aim = Aim {
            feet: [cx as f32 + 0.5, cy as f32, cz as f32 + 2.5],
            direction: [0., 0., -1.],
            slot: 0,
            can_place: true,
            hit: Some(([cx, cy - 1, cz], [cx, cy, cz])),
        };
        self.life.act(
            &mut self.world,
            &mut self.explorer,
            aim,
            false,
            Some(Command::Use),
        );
        self.player
            .relocate([cx as f32 + 6.7, cy as f32, cz as f32 + 11.5]);
        self.player.yaw = -0.46;
        self.player.pitch = 0.13;
        if interior {
            for (x, y, z, b) in [
                (-3, 0, -5, Chest),
                (-3, 0, -2, Bookshelf),
                (-3, 1, -2, Bookshelf),
                (-3, 2, -2, Torch),
                (-1, 0, -5, Planks),
                (-1, 1, -5, Torch),
                (1, 0, -5, LitFurnace),
                (2, 0, -5, CraftingTable),
                (3, 0, -5, Bookshelf),
                (3, 1, -5, Torch),
                (0, 2, -5, Torch.attached([0, 0, -1]).unwrap()),
                (3, 0, -3, Trapdoor.attached([1, 0, 0]).unwrap()),
                (3, -1, -3, Ladder.attached([1, 0, 0]).unwrap()),
                (3, -2, -3, Air),
            ] {
                self.world.set(cx + x, cy + y, cz + z, b);
            }
            let at = [cx - 2, cy, cz - 4];
            self.explorer.pack.items.belt[0] = Some(rustcraft_survival::Stack::one(355));
            let result = self.life.act(
                &mut self.world,
                &mut self.explorer,
                Aim {
                    feet: [cx as f32, cy as f32, cz as f32 - 2.],
                    hit: Some(([cx - 2, cy - 1, cz - 4], at)),
                    ..aim
                },
                false,
                Some(Command::Use),
            );
            assert_eq!(result.changed, Some(at));
            assert!(self.world.get(cx - 2, cy, cz - 5).is_bed_head());
            self.player
                .relocate([cx as f32 + 1.25, cy as f32, cz as f32 - 0.55]);
            self.player.yaw = -0.24;
            self.player.pitch = -0.21;
            self.life.set_world_time(10900);
        }
        self.hide_hud = true;
    }
}
