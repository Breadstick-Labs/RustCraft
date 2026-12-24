//! Write disposable, browser-importable worlds without accessing the save library.
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use rustcraft_survival::{
    Stack,
    life::{Body, Creature},
    progress::Mode,
};
use rustcraft_voxel::{Block, vehicles::VehicleKind};

#[test]
#[ignore = "Generate browser riding courses in RUSTCRAFT_TEST_RIDES"]
fn browser_riding_courses() -> anyhow::Result<()> {
    let root = PathBuf::from(std::env::var("RUSTCRAFT_TEST_RIDES")?);
    for (name, seed, kind) in [
        ("river", 61, VehicleKind::Boat),
        ("raft", 61, VehicleKind::WoodBoat(641)),
        ("station", 22, VehicleKind::Cart),
        ("cart_chest", 22, VehicleKind::ChestCart),
        ("cart_furnace", 22, VehicleKind::FurnaceCart),
        ("cart_block", 22, VehicleKind::FurnaceCart),
        ("cart_tnt", 22, VehicleKind::TntCart),
        ("cart_loop", 79, VehicleKind::FurnaceCart),
        ("cart_drop", 22, VehicleKind::Cart),
        ("cart_push", 22, VehicleKind::Cart),
    ] {
        let (mut slot, mut world) = Slot::create(&root, name.into(), seed)?;
        let info = &mut slot.info;
        info.explorer.owner = 827;
        info.life.rules.spawn_animals = false;
        info.life.rules.spawn_monsters = false;
        info.player.slot = 0;
        for a in -6..=38 {
            for b in -5_i32..=5 {
                let (x, z) = if kind.boat() { (b, -a) } else { (a, b) };
                world.set(x, 114, z, Block::Stone);
                for y in 115..=124 {
                    world.set(x, y, z, Block::Air);
                }
                if kind.boat() {
                    world.set(
                        x,
                        115,
                        z,
                        match (a, b.abs()) {
                            (1..=21, 0..=2) | (28..=34, 0..=2) => Block::Water,
                            (22..=24, 0..=2) => Block::PackedIce,
                            (25..=27, 0..=2) => Block::BlueIce,
                            _ => Block::Stone,
                        },
                    );
                } else if name != "cart_loop" && a >= 0 && b == 0 {
                    world.set(
                        x,
                        115,
                        z,
                        match a {
                            9 => Block::DetectorRail,
                            12..=15 => Block::PoweredRail,
                            32 => Block::ActivatorRail,
                            _ => Block::Rail,
                        },
                    );
                }
            }
        }
        if kind.boat() {
            info.player.relocate([0.5, 116., 0.5]);
            info.player.yaw = 0.;
            info.player.pitch = -1.43_f32.atan2(2.);
            world.set(0, 116, -5, Block::LilyPad);
            world.set(3, 116, -7, Block::Lever);
            world.set(3, 116, -10, Block::Chest);
            info.life
                .fleet
                .launch(&mut world, kind, [0, 115, -2], [0., 0., -1.])
                .unwrap();
        } else if name == "cart_loop" {
            info.player.relocate([16., 119., 5.5]);
            info.player.yaw = 0.;
            info.player.pitch = -5.1_f32.atan2(7.5);
            world.set(16, 118, 5, Block::Stone);
            world.set(15, 118, 5, Block::Stone);
            train_loop(&mut world, &mut info.life);
        } else {
            info.player.relocate([-1.5, 115., 0.5]);
            info.player.yaw = std::f32::consts::FRAC_PI_2;
            info.player.pitch = -1.18_f32.atan2(2.);
            for x in 19..=23 {
                for z in -2..=2 {
                    world.set(x, 118, z, Block::Stone);
                    if z.abs() == 2 {
                        for y in 115..118 {
                            world.set(x, y, z, Block::Stone);
                        }
                    }
                }
            }
            for x in [6, 13, 32] {
                world.set(x, 115, 1, Block::Lever);
            }
            world.set(16, 115, 1, Block::Chest);
            match name {
                "cart_chest" => info.explorer.pack.items.belt[0] = Some(Stack::one(407)),
                "cart_furnace" => info.explorer.pack.items.belt[0] = Some(Stack::one(263)),
                "cart_drop" => info
                    .life
                    .entity([0.5, 118., 0.5], Body::Creature(Creature::Cow), 8),
                "cart_push" => {
                    info.player.relocate([0.5, 115., -1.18]);
                    info.player.yaw = std::f32::consts::PI;
                    info.life
                        .entity([0.5, 115., -0.46], Body::Creature(Creature::Cow), 8);
                }
                "cart_tnt" => {
                    info.explorer.mode = Mode::Creative;
                    info.player.relocate([0.5, 115., 4.5]);
                    info.player.yaw = 0.;
                    info.player.pitch = -1.42_f32.atan2(3.);
                    for (z, block) in [(0, Block::ActivatorRail), (1, Block::Lever)] {
                        world.set(0, 115, z, block);
                        info.life
                            .machines
                            .edit(&mut world, [0, 115, z], [1., 0., 0.], [0, -1, 0]);
                    }
                    assert_eq!(
                        info.player.target(&mut world).unwrap().cell.to_array(),
                        [0, 115, 1]
                    );
                }
                _ => (),
            }
            let look = [1., 0., 0.];
            let id = info
                .life
                .fleet
                .launch(&mut world, kind, [0, 115, 0], look)
                .unwrap();
            if name == "cart_block" {
                info.player.relocate([6.5, 115., 0.5]);
                info.player.yaw = -std::f32::consts::FRAC_PI_2;
                info.player.pitch = -0.31;
                assert!(info.life.fleet.fuel(id, look));
                info.life
                    .fleet
                    .launch(&mut world, VehicleKind::Cart, [2, 115, 0], look)
                    .unwrap();
            }
        }
        slot.save(&world)?;
        let mut terrain = Vec::new();
        world.snapshot().write_to(&mut terrain)?;
        let record =
            serde_json::json!({"info":slot.info,"terrain":STANDARD.encode(terrain),"others":{}});
        fs::write(
            root.join(format!("{name}.json")),
            serde_json::to_vec(&record)?,
        )?;
    }
    Ok(())
}

// Place both tracks through Use. Pre-baking the four corners would hide
// a failure to join the return track beside an already connected rail.
fn train_loop(world: &mut World, life: &mut rustcraft_survival::life::Life) {
    use rustcraft_survival::life::{Aim, Command, Explorer};
    let mut actor = Explorer::default();
    for (x, z, sign) in (11..=20)
        .map(|x| (x, -3, 1.))
        .chain((11..=20).rev().map(|x| (x, -2, -1.)))
    {
        actor.pack.items.belt[0] = Some(Stack::one(66));
        let aim = Aim {
            feet: [x as f32 + 0.5, 115., z as f32 + 2.5],
            direction: [sign, -0.5, 0.],
            slot: 0,
            hit: Some(([x, 114, z], [x, 115, z])),
            can_place: true,
        };
        assert_eq!(
            life.act(world, &mut actor, aim, false, Some(Command::Use))
                .changed,
            Some([x, 115, z])
        );
        life.machines.tick(world, life.time);
        life.time += 1;
    }
    let look = [1., 0., 0.];
    let engine = life
        .fleet
        .launch(world, VehicleKind::FurnaceCart, [12, 115, -3], look)
        .unwrap();
    assert!(life.fleet.fuel(engine, look));
    life.fleet
        .launch(world, VehicleKind::ChestCart, [13, 115, -3], look)
        .unwrap();
    life.fleet
        .launch(world, VehicleKind::Cart, [14, 115, -3], look)
        .unwrap();
    life.entity([14.5, 115., -2.5], Body::Creature(Creature::Pig), 10);
}
