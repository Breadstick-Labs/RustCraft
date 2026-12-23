use super::*;
use rustcraft_survival::Stack;

#[test]
fn carried_maps_keep_their_origin_across_portals_teleports_and_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "Crossings", None)?;
    let (a, b) = ([61; 32], [62; 32]);
    let (_, mut reader) = realm.join(a, "Reader".into(), 2)?;
    realm.join(b, "Host".into(), 2)?;
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    for x in 0..=3 {
        layer.world.set(x, 118, 0, Block::Stone);
    }
    for (id, x) in [(a, 0.5), (b, 3.5)] {
        realm
            .online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([x, 119., 0.5]);
    }
    realm.explorers.get_mut(&a).unwrap().pack.items.belt[0] = Some(Stack::one(358));
    realm.step();
    let frame = realm.frame(&a, &mut reader)?;
    let original = frame.explorer.pack.items.belt[0].unwrap();
    assert_eq!(original.map_dimension(), Some(Dimension::Overworld));
    assert_eq!(frame.explorer.chart.len(), 31 * 31);

    // A pre-upgrade bag sheet has only the local sheet number.
    realm.explorers.get_mut(&a).unwrap().pack.items.bag[0] = Some(Stack {
        meta: 1,
        ..original
    });
    realm.checkpoint().write()?;
    drop(realm);
    let mut realm = Realm::open(dir.path(), "Other", None)?;
    let (_, mut reader) = realm.join(a, "Reader".into(), 2)?;
    realm.join(b, "Host".into(), 2)?;
    realm
        .layers
        .get_mut(&Dimension::Overworld)
        .unwrap()
        .world
        .set(0, 119, 0, Block::EndPortal);
    realm.step();
    let frame = realm.frame(&a, &mut reader)?;
    assert_eq!(frame.generator, Generator::CURRENT.end());
    assert_eq!(frame.explorer.pack.items.bag[0], Some(original));
    assert!(frame.explorer.chart.is_empty());
    realm.explorers.get_mut(&a).unwrap().pack.items.belt[1] = Some(Stack::one(358));
    realm.input(
        &a,
        Input {
            slot: 1,
            ..Default::default()
        },
    )?;
    realm.step();
    let frame = realm.frame(&a, &mut reader)?;
    let other = frame.explorer.pack.items.belt[1].unwrap();
    assert_eq!(other.map_dimension(), Some(Dimension::End));
    assert_eq!(other.meta as u16, original.meta as u16);
    assert_eq!(frame.explorer.chart.len(), 31 * 31);
    realm.input(&a, Input::default())?;
    for _ in 0..11 {
        realm.step();
    }
    assert!(realm.frame(&a, &mut reader)?.explorer.chart.is_empty());
    realm.checkpoint().write()?;
    drop(realm);

    let mut realm = Realm::open(dir.path(), "Other", None)?;
    let (_, mut reader) = realm.join(a, "Reader".into(), 2)?;
    realm.join(b, "Host".into(), 2)?;
    realm.teleport_to(a, b)?;
    realm.step();
    let frame = realm.frame(&a, &mut reader)?;
    assert_eq!(frame.explorer.pack.items.belt[0], Some(original));
    assert_eq!(frame.explorer.pack.items.belt[1], Some(other));
    assert_eq!(frame.explorer.chart.len(), 31 * 31);
    assert_eq!(frame.peers.len(), 1);
    Ok(())
}
