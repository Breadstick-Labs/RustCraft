//! The water and the opaque actor passes must agree on the boat's draft.
use super::*;
use anyhow::Result;
use image::RgbaImage;
use rustcraft_voxel::{Column, vehicles::VehicleKind};

fn channel(stage: &mut Stage, fill: Block) {
    let order = [POS, ChunkPos::at(8, 16)];
    let world = &mut stage.world;
    world.install(order[1], Column::empty_for(world.generator()));
    for x in 0..16 {
        for z in 10..=21 {
            world.set(x, Y - 1, z, Block::Stone);
            world.set(x, Y, z, fill);
        }
    }
    for p in order {
        let sides = terrain::neighbors(p).map(|n| world.loaded(n));
        let (quads, light) = terrain::column_quads(p, world.loaded(p).unwrap(), sides);
        stage
            .gpu
            .columns
            .upload(&stage.state.device, p, &quads, light);
    }
    stage.gpu.columns.set_order(POS, &order);
}

fn changed(a: &RgbaImage, b: &RgbaImage, x: u32) -> usize {
    // Two equal-sized patches, one inside the gunwales and one alongside.
    let mut count = 0;
    for u in x - 20..x + 20 {
        for v in 80..160 {
            if a[(u, v)]
                .0
                .into_iter()
                .zip(b[(u, v)].0)
                .any(|(a, b)| a.abs_diff(b) > 8)
            {
                count += 1;
            }
        }
    }
    count
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn a_floating_boat_hides_the_water_under_its_floor_across_a_chunk_seam() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    println!("Adapter {:?}", state.adapter.get_info());
    for look in Look::ALL {
        let mut stage = Stage::new(
            &egui::Context::default(),
            state.clone(),
            &Art::builtin(look),
        );
        channel(&mut stage, Block::Water);
        let mut life = Life::default();
        life.set_world_time(6000);
        life.fleet
            .launch(
                &mut stage.world,
                VehicleKind::Boat,
                [8, Y, 15],
                [0., 0., 1.],
            )
            .unwrap();
        let at = Vec3::from(life.fleet.views().next().unwrap().at);
        let focus = at + Vec3::Y * 0.12;
        let eye = focus + Vec3::new(0., 2.45, 1.);
        let empty = elixirs::actors_from(&mut stage, &life, None, focus, eye)?;
        life.entities = life.visible(eye.to_array());
        let afloat = elixirs::actors_from(&mut stage, &life, None, focus, eye)?;
        // Hold the visible pose fixed while draining the terrain under it.
        channel(&mut stage, Block::Air);
        let dry = elixirs::actors_from(&mut stage, &life, None, focus, eye)?;
        if let Some(dir) = std::env::var_os("RUSTCRAFT_ACTOR_SCREENSHOTS") {
            for (name, image) in [("water", &empty), ("afloat", &afloat), ("dry", &dry)] {
                image.save(Path::new(&dir).join(format!("boat-{look:?}-{name}.png")))?;
            }
        }
        let hull = changed(&empty, &afloat, 160);
        let inside = changed(&dry, &afloat, 160);
        let outside = changed(&dry, &afloat, 48);
        println!(
            "{look:?} changed pixels in 40x80 patches: hull={hull} inside={inside} outside={outside}"
        );
        assert!(hull > 3000 && outside > 3000);
        assert!(inside < 32);
    }
    Ok(())
}
