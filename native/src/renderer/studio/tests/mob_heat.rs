//! Keep the hurt tint and attached fire independently visible above lava.
use super::*;
use anyhow::Result;
use image::RgbaImage;
use rustcraft_survival::life::{Creature, Entity};

fn render(stage: &mut Stage, before: &Entity, after: &Entity) -> Result<RgbaImage> {
    stage.gpu.actors.clear();
    let mut frame = Life::default();
    frame.time = 6000;
    frame.entities.push(before.clone());
    let focus = FEET + 0.9 * Vec3::Y;
    let eye = focus + Vec3::new(0., 0.6, 3.5);
    let _ = elixirs::actors_from(stage, &frame, None, focus, eye)?;
    frame.time += 1;
    frame.entities[0] = after.clone();
    elixirs::actors_from(stage, &frame, None, focus, eye)
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn a_cow_visibly_flashes_and_burns_on_first_lava_contact() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    println!("Adapter {:?}", state.adapter.get_info());
    for look in Look::ALL {
        let mut stage = Stage::new(
            &egui::Context::default(),
            state.clone(),
            &Art::builtin(look),
        );
        for (name, block) in [("source", Block::Lava), ("stream", Block::lava(2))] {
            stage.world.set(7, Y, 8, Block::Lava);
            stage.world.set(8, Y, 8, block);
            mesh(&stage.state, &stage.world, &mut stage.gpu.columns);
            let mut live = Life::default();
            live.time = 6000;
            live.rules.spawn_animals = false;
            live.rules.spawn_monsters = false;
            live.entity(FEET.to_array(), Body::Creature(Creature::Cow), 10);
            let observer = (FEET + Vec3::Z * 4.).to_array();
            let mut before = live.visible(observer).remove(0);
            live.tick(&mut stage.world, &[observer]);
            let after = live.visible(observer).remove(0);
            assert_eq!((before.id, before.health), (after.id, 10));
            assert_eq!(after.health, 6);
            assert!(!before.on_fire() && after.on_fire());
            let hit = render(&mut stage, &before, &after)?;

            // Replay the same visible pair without the HP transition. Changing
            // only the previous health leaves the flame animation identical.
            before.health = after.health;
            let fire = render(&mut stage, &before, &after)?;
            let unlit = after.clone().with_mob_pose(
                after.mob_signal(),
                after.aim_yaw().unwrap_or_default(),
                after.aim_pitch().unwrap_or_default(),
                false,
            );
            let control = render(&mut stage, &before, &unlit)?;
            if let Some(dir) = std::env::var_os("RUSTCRAFT_ACTOR_SCREENSHOTS") {
                for (label, frame) in [("hit", &hit), ("fire", &fire), ("control", &control)] {
                    frame.save(Path::new(&dir).join(format!("cow-{look:?}-{name}-{label}.png")))?;
                }
            }
            let hurt = hit
                .pixels()
                .zip(fire.pixels())
                .filter(|(q, p)| q[0] > p[0] && q[1] < p[1] && q[2] < p[2])
                .count();
            let flames = fire
                .pixels()
                .zip(control.pixels())
                .filter(|(q, p)| q[0] > 180 && q[1] > 85 && q[2] < 80 && q[0].abs_diff(p[0]) > 20)
                .count();
            println!("{look:?} {name} redder pixels={hurt} fire pixels={flames}");
            assert!(hurt > 100 && flames > 100);
        }
    }
    Ok(())
}
