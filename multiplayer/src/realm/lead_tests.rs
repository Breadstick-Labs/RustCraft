//! Both players see the same rope across transports.
use super::*;
use crate::{
    Request,
    client::{Client, Target},
    host::{Config, RunningHost},
};
use rustcraft_survival::{
    Stack,
    life::{Body, Creature},
};
use rustcraft_voxel::Block;

#[tokio::test]
async fn cow_tether_survives_a_host_restart_and_is_visible_on_both_transports() -> Result<()> {
    let root = tempfile::tempdir()?;
    let course = root.path().join("uplands.rcvox");
    World::with_generator(64, rustcraft_voxel::Generator::Uplands).save(&course)?;
    let config = Config {
        bind: "127.0.0.1:0".parse()?,
        advertised: None,
        directory: None,
        seed: "64".into(),
        folder: root.path().join("pasture"),
        import: Some(course),
        capacity: 2,
        code: String::new(),
        name: "Pasture".into(),
        lan: false,
    };
    let host = RunningHost::start_with_web(
        config.clone(),
        Default::default(),
        true,
        Default::default(),
        Some("127.0.0.1:0".parse()?),
    )
    .await?;
    let (mut native, _) = Client::connect(
        Target::direct(host.address, String::new()),
        "Farmer",
        root.path(),
    )
    .await?;
    let mut web = horse_tests::join(&host, 8, "Observer").await?;
    host.with_realm(|realm| {
        for (id, user) in &mut realm.online {
            if user.name == "Observer" {
                user.relocate([3.5, 116., 0.5]);
            } else {
                user.relocate([0.5, 116., 0.5]);
                realm.explorers.get_mut(id).unwrap().pack.items.belt[0] = Some(Stack::one(420));
            }
        }
        let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
        for x in -3..=5 {
            for z in -4..=2 {
                layer.world.set(x, 115, z, Block::Stone);
                for y in 116..=120 {
                    layer.world.set(x, y, z, Block::Air);
                }
            }
        }
        layer.life.rules.spawn_animals = false;
        layer.life.rules.spawn_monsters = false;
        layer
            .life
            .entity([0.5, 116., -1.5], Body::Creature(Creature::Cow), 10);
    })
    .await;
    let use_lead = Input {
        pitch: -0.4,
        command: Some(Command::Use),
        ..Default::default()
    };
    let owner = native.exchange(use_lead).await?;
    assert_eq!(owner.leads.len(), 1);
    assert!(owner.leads[0].local);
    assert!(owner.explorer.pack.items.belt[0].is_none());
    let observer = browser::exchange(
        &mut web,
        Request {
            input: Input::default(),
            chat: None,
        },
    )
    .await?;
    assert_eq!(observer.leads.len(), 1);
    let rope = observer.leads[0];
    assert!(!rope.local && !rope.knot);
    assert_eq!(rope.to, owner.leads[0].to);
    assert_eq!(rope.from[1], owner.leads[0].from[1]);
    drop(web);
    drop(native);
    host.shutdown().await?;

    let host = RunningHost::start(config).await?;
    let (mut native, _) = Client::connect(
        Target::direct(host.address, String::new()),
        "Farmer",
        root.path(),
    )
    .await?;
    let restored = native.exchange(Input::default()).await?;
    assert_eq!(restored.leads.len(), 1);
    assert!(restored.leads[0].local);
    let [x, _, z] = restored.leads[0].from;
    let dx = x - restored.player.feet[0];
    let dz = z - restored.player.feet[2];
    let released = native
        .exchange(Input {
            yaw: dx.atan2(-dz),
            pitch: (-0.8f32).atan2(dx.hypot(dz)),
            ..use_lead
        })
        .await?;
    assert!(released.leads.is_empty());
    assert_eq!(
        released
            .entities
            .iter()
            .filter(|e| matches!(
                e.body,
                Body::Drop(Stack {
                    id: 420,
                    count: 1,
                    ..
                })
            ))
            .count(),
        1
    );
    host.shutdown().await
}
