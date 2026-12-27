//! Seed a stopped, disposable dedicated world. All movement, aim, firing,
//! snapshots and saves after the initial placement belong to the server.
use anyhow::Result;
use rustcraft_net::{
    Frame,
    host::{Config, RunningHost},
};
use rustcraft_survival::life::{ActorView, Body, Creature, Life};
use rustcraft_voxel::{Block, World};
use std::{fs, path::Path};

pub async fn skeleton(folder: &Path) -> Result<Config> {
    // The skeleton spots the player on spawn and its first shot lands.
    let seed = 1093;
    let [x, y, z] = rustcraft_voxel::spawn(seed);
    let mut world = World::new(seed);
    for i in x - 12..=x + 12 {
        for j in z - 18..=z + 7 {
            world.set(i, y - 1, j, Block::Stone);
            for k in y..=y + 4 {
                world.set(i, k, j, Block::Air);
            }
        }
    }
    let path = folder.join("archery.rcvox");
    world.save(&path)?;
    let config = Config {
        bind: "127.0.0.1:0".parse()?,
        name: "Field".into(),
        seed: seed.to_string(),
        folder: folder.join("host"),
        import: Some(path),
        capacity: 2,
        code: String::new(),
        lan: false,
    };
    RunningHost::start(config.clone()).await?.shutdown().await?;
    let index = config.folder.join("level.rcnet");
    let bytes = fs::read(&index)?;
    assert_eq!(bytes[0], 4);
    let mut save: serde_json::Value = serde_json::from_slice(&bytes[1..])?;
    let mut life = Life::default();
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    life.set_world_time(15000);
    life.entity(
        [x as f32 + 0.5, y as f32, z as f32 - 11.5],
        Body::Creature(Creature::Skeleton),
        20,
    );
    save["life"] = serde_json::to_value(life)?;
    let mut updated = vec![bytes[0]];
    serde_json::to_writer(&mut updated, &save)?;
    fs::write(index, updated)?;
    Ok(config)
}

pub fn archer(f: &Frame) -> &ActorView {
    f.entities
        .iter()
        .find(|e| matches!(e.body, Body::Creature(Creature::Skeleton)))
        .expect("one visible skeleton")
}

pub fn shot(f: &Frame) -> Option<&ActorView> {
    let mut arrows = f
        .entities
        .iter()
        .filter(|e| matches!(e.body, Body::Missile { arrow: true, .. }));
    let first = arrows.next();
    assert!(arrows.next().is_none(), "one shaft for the first release");
    first
}
