use anyhow::{Result, ensure};
use rustcraft_net::{
    Input,
    client::{Client, Target},
    host::{Config, RunningHost},
};
use rustcraft_voxel::{Block, World};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn imported_voxels_are_shared_and_private_direct_access_is_throttled() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let owner = folder.path().join("owner");
    let guest = folder.path().join("guest");
    let file = folder.path().join("import.rcvox");
    let mut world = World::new(91);
    world.set(1, 100, 1, Block::Log);
    world.set(0, -64, 0, Block::SpiderSpawner);
    world.set(15, 319, 15, Block::SporeBlossom);
    world.save(&file)?;
    let code = "canyon-4928";
    let host = RunningHost::start(Config {
        bind: "127.0.0.1:0".parse()?,
        advertised: None,
        directory: None,
        name: "Private island".into(),
        seed: "Unused".into(),
        folder: folder.path().join("host"),
        import: Some(file),

        capacity: 2,
        code: code.into(),
        lan: true,
    })
    .await?;
    let direct = || Target::direct(host.address, code.into());
    let skin = vec![127; rustcraft_net::SKIN_BYTES];
    let (_guest, guest_save) =
        Client::connect_with_skin(direct(), "Guest", &guest, skin.clone()).await?;
    ensure!(guest_save.seed == 91);
    let (mut owner_client, owner_save) = Client::connect(direct(), "Owner", &owner).await?;
    ensure!(owner_save.seed == 91);
    let frame = owner_client.exchange(Input::default()).await?;
    ensure!(frame.peers[0].skin.as_ref() == Some(&skin));
    let next = owner_client.exchange(Input::default()).await?;
    ensure!(next.peers[0].skin.as_ref().is_some_and(Vec::is_empty));
    ensure!(frame.patches.iter().any(|c| c.x == 0
        && c.z == 0
        && c.cells.contains(&(
            (100 - frame.generator.min_y()) as u32 * 256 + 17,
            Block::Log.state_id()
        ))));
    ensure!(frame.patches.iter().any(|c| c.x == 0
        && c.z == 0
        && c.cells.contains(&(0, Block::SpiderSpawner.state_id()))
        && c.cells.contains(&(98_303, Block::SporeBlossom.state_id()))));
    let other = folder.path().join("other");
    let reject = Client::connect(direct(), "Other", &other)
        .await
        .err()
        .unwrap();
    ensure!(reject.to_string().contains("full"));
    for _ in 0..6 {
        let error = Client::connect(
            Target::direct(host.address, "invalid!".into()),
            "Other",
            &other,
        )
        .await
        .err()
        .unwrap();
        ensure!(error.to_string().contains("valid join code"));
    }
    let reject = Client::connect(direct(), "Other", &other)
        .await
        .err()
        .unwrap();
    ensure!(reject.to_string().contains("Too many unsuccessful joins"));
    ensure!(owner_client.exchange(Input::default()).await?.peers.len() == 1);
    host.shutdown().await
}
