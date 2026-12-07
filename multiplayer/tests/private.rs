use anyhow::{Result, ensure};
use faultglass::expedition::Expedition;
use faultglass_net::{
    Input,
    client::{Client, Target},
    host::{Config, RunningHost},
    identity,
};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn imported_explorer_is_reserved_and_private_direct_access_is_throttled() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let owner = folder.path().join("owner");
    let guest = folder.path().join("guest");
    let owner_key = identity::player_key(&owner)?.verifying_key().to_bytes();
    let original = include_bytes!("../../tests/fixtures/edited-v2.faultglass");
    let imported = Expedition::restore(original)
        .map_err(anyhow::Error::msg)?
        .explorer();
    ensure!(imported.inventory.iter().sum::<u32>() > 0);
    let file = folder.path().join("import.faultglass");
    std::fs::write(&file, original)?;
    let code = "canyon-4928";
    let host = RunningHost::start(Config {
        bind: "127.0.0.1:0".parse()?,
        advertised: None,
        directory: None,
        name: "Private island".into(),
        seed: "Unused".into(),
        folder: folder.path().join("host"),
        import: Some(file),
        reserved_owner: Some(owner_key),
        capacity: 2,
        code: code.into(),
        lan: true,
    })
    .await?;
    let direct = || Target::direct(host.address, code.into());
    let (_guest, guest_save) = Client::connect(direct(), "Guest", &guest).await?;
    ensure!(
        Expedition::restore(&guest_save)
            .map_err(anyhow::Error::msg)?
            .explorer()
            .inventory
            == [0; 7]
    );
    let (mut owner_client, owner_save) = Client::connect(direct(), "Owner", &owner).await?;
    ensure!(
        Expedition::restore(&owner_save)
            .map_err(anyhow::Error::msg)?
            .explorer()
            .inventory
            == imported.inventory
    );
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
