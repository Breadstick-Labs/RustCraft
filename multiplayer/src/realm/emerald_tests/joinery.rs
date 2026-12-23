//! Matching native and browser clients share edits on historical terrain.
use super::*;
use rustcraft_survival::ItemSet;

#[tokio::test]
async fn joinery_admission_and_snapshot_agree_across_both_transports() -> Result<()> {
    for g in [Generator::Bamboo, Generator::BambooWilderness] {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let host = start(root, Some(World::with_generator(64, g)), Mode::Creative).await?;
        let (mut web, ok) = join(&host, PROTOCOL).await?;
        assert!(matches!(ok,Welcome::Ready(arrival) if arrival.generator==g));
        let (mut native, _) =
            Client::connect(Target::direct(host.address, String::new()), "Board", root).await?;
        for frame in [
            native.exchange(Input::default()).await?,
            reply(&mut web, Input::default()).await?,
        ] {
            assert_eq!(frame.generator, g);
            assert_eq!(frame.explorer.item_set, ItemSet::Current);
        }
        drop((native, web));
        host.shutdown().await?;
    }
    Ok(())
}

#[tokio::test]
async fn joinery_preserves_waterlogged_fences_and_stacked_doors_across_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let mut world = World::with_generator(64, Generator::Quarry);
    let at = [0, 116, 0];
    let b = Block::from_item(85, 12).unwrap().with_waterlogged(true);
    for x in -1..=6 {
        for z in -1..=5 {
            for y in 114..=119 {
                world.set(x, y, z, if y == 114 { Block::Stone } else { Block::Air });
            }
        }
    }
    world.set(0, 116, 0, b);
    let host = start(root, Some(world), Mode::Creative).await?;
    let (mut web, welcome) = join(&host, PROTOCOL).await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    let (mut native, _) =
        Client::connect(Target::direct(host.address, String::new()), "Gate", root).await?;
    let id = SigningKey::from_bytes(&[61; 32]).verifying_key().to_bytes();
    host.with_realm(|realm| {
        for (&key, p) in &mut realm.online {
            p.relocate([if key == id { 0.5 } else { 4.5 }, 115., 3.5]);
            let a = realm.explorers.get_mut(&key).unwrap();
            a.reset_fall();
            a.pack.items.belt[0] = Some(Stack::one(4));
        }
        let door = Stack::one(324);
        realm.give(id, Stack { count: 2, ..door }).unwrap();
        realm.give(id, door).unwrap();
    })
    .await;
    let doors = Some(Stack {
        count: 3,
        ..Stack::one(324)
    });
    let guest = reply(&mut web, Input::default()).await?;
    assert_eq!(guest.explorer.pack.items.belt[1], doors);
    let full = native.exchange(Input::default()).await?;
    for frame in [guest, full] {
        assert_eq!(patch(&frame, at), Some(b.state_id()));
    }
    let picked = reply(&mut web, command(Command::PickBlock)).await?;
    assert_eq!(
        picked.explorer.pack.items.belt[0],
        Some(Stack {
            meta: 12,
            ..Stack::one(85)
        })
    );
    drop((native, web));
    host.shutdown().await?;
    let resumed = start(root, None, Mode::Creative).await?;
    let (mut web, ok) = join(&resumed, PROTOCOL).await?;
    assert!(matches!(ok, Welcome::Ready(_)));
    let full = reply(&mut web, Input::default()).await?;
    assert_eq!(patch(&full, at), Some(b.state_id()));
    assert_eq!(full.explorer.pack.items.belt[1], doors);
    drop(web);
    resumed.shutdown().await
}
