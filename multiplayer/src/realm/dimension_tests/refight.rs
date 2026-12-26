use super::*;
use rustcraft_survival::{Stack, dragon::Phase};

fn place(realm: &mut Realm, id: &[u8; 32], y: i32, [x, z]: [i32; 2]) -> Result<()> {
    realm.online.get_mut(id).unwrap().player.relocate([
        (x * 5) as f32 + 0.5,
        y as f32 + 1.,
        (z * 5) as f32 + 0.5,
    ]);
    realm.explorers.get_mut(id).unwrap().reset_fall();
    realm.input(
        id,
        Input {
            command: Some(Command::Use),
            yaw: (-(x as f32)).atan2(z as f32),
            pitch: -0.68,
            ..Default::default()
        },
    )
}

#[test]
fn dragon_refight_shared_ring_survives_restart_and_mirrors_to_both_clients() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "Night lights", None)?;
    let first = [4; 32];
    let second = [9; 32];
    let (_, mut reader) = realm.join(first, "Aster".into(), 2)?;
    realm.join(second, "Birch".into(), 2)?;
    for (x, id) in [(0, &first), (1, &second)] {
        let w = &mut realm.layers.get_mut(&Dimension::Overworld).unwrap().world;
        w.set(x, 119, 0, Block::EndPortal);
        w.set(x, 118, 0, Block::Stone);
        realm.online.get_mut(id).unwrap().player.feet = [x as f32 + 0.5, 119., 0.5];
        realm.explorers.get_mut(id).unwrap().pack.items.belt[0] = Some(Stack {
            count: 3,
            ..Stack::one(724)
        });
    }
    realm.step();
    realm.step();
    // Even before the first kill the optional field must round-trip in a packet.
    let frame = realm.frame(&first, &mut reader)?;
    let received: crate::Frame = postcard::from_bytes(&postcard::to_allocvec(&frame)?)?;
    assert_eq!(received.encounter.dragon.unwrap().health, 200);
    let d = realm
        .layers
        .get_mut(&Dimension::End)
        .unwrap()
        .life
        .encounter
        .dragon
        .as_mut()
        .unwrap();
    d.hit(200, true);
    d.phase = Phase::Dying(199);
    realm.step();
    let w = &mut realm.layers.get_mut(&Dimension::End).unwrap().world;
    let y = (0..120)
        .find(|&y| w.get(1, y, 0) == Block::EndPortal)
        .unwrap();
    for [x, z] in [[5, 0], [-5, 0], [0, 5], [0, -5]] {
        w.set(x, y, z, Block::Stone);
    }
    for id in [&first, &second] {
        place(&mut realm, id, y, [1, 0])?;
    }
    realm.step();
    let count = |r: &Realm| {
        [&first, &second]
            .into_iter()
            .map(|id| r.explorers[id].pack.items.belt[0].map_or(0, |s| s.count))
            .sum::<u8>()
    };
    assert_eq!(count(&realm), 5);
    place(&mut realm, &first, y, [-1, 0])?;
    place(&mut realm, &second, y, [0, -1])?;
    realm.step();
    assert_eq!(count(&realm), 3);
    realm.checkpoint().write()?;
    drop(realm);
    let mut realm = Realm::open(dir.path(), "Night lights", None)?;
    let (_, mut a) = realm.join(first, "Aster".into(), 2)?;
    let (_, mut b) = realm.join(second, "Birch".into(), 2)?;
    for (id, cursor) in [(&first, &mut a), (&second, &mut b)] {
        let d = realm.frame(id, cursor)?.encounter.dragon.unwrap();
        assert_eq!(d.summoning_crystals().count(), 3);
        assert!(d.ritual_target(0).is_none());
    }
    place(&mut realm, &second, y, [0, 1])?;
    realm.step();
    assert_eq!(count(&realm), 2);
    for (id, cursor) in [(&first, &mut a), (&second, &mut b)] {
        let frame = realm.frame(id, cursor)?;
        let received: crate::Frame = postcard::from_bytes(&postcard::to_allocvec(&frame)?)?;
        let d = received.encounter.dragon.unwrap();
        assert_eq!(d.summoning_crystals().count(), 4);
        assert_eq!(d.ritual_target(0), Some([0., 128., 0.]));
        assert_eq!(d.phase, Phase::Finished);
    }
    // Fast-forward only the ritual. The Realm awards the second victory,
    // opens the gate, distributes its block updates and resolves both trips.
    let layer = realm.layers.get_mut(&Dimension::End).unwrap();
    let d = layer.life.encounter.dragon.as_mut().unwrap();
    for _ in 0..604 {
        if d.phase == Phase::Flying {
            break;
        }
        d.tick(&mut layer.world, &[]);
    }
    assert!(d.hit(200, true));
    d.phase = Phase::Dying(199);
    let [[x, y, z], far] =
        rustcraft_voxel::structures::gateway_pair(layer.world.seed(), 2).unwrap();
    realm.step();
    let arrival = [x as f32 + 1.5, y as f32, z as f32 + 0.5];
    for (id, cursor) in [(&first, &mut a), (&second, &mut b)] {
        realm.online.get_mut(id).unwrap().player.relocate(arrival);
        let frame = realm.frame(id, cursor)?;
        let received: crate::Frame = postcard::from_bytes(&postcard::to_allocvec(&frame)?)?;
        assert_eq!(received.encounter.dragon.unwrap().phase, Phase::Finished);
        assert!(received.patches.into_iter().any(|p| {
            p.x == x.div_euclid(16)
                && p.z == z.div_euclid(16)
                && p.cells
                    .iter()
                    .any(|&(_, v)| Block::from_state_id(v) == Some(Block::EndGateway))
        }));
    }
    assert_eq!(realm.layers[&Dimension::End].world.edited_block(far), None);
    realm.online.get_mut(&first).unwrap().player.relocate([
        arrival[0] - 1.,
        arrival[1],
        arrival[2],
    ]);
    realm.step();
    let outer = realm.frame(&first, &mut a)?.player.feet;
    assert_eq!(
        [outer[0], outer[2]],
        [far[0] as f32 + 1.5, far[2] as f32 + 0.5]
    );
    realm.checkpoint().write()?;
    drop(realm);
    let mut realm = Realm::open(dir.path(), "Night lights", None)?;
    let (_, mut a) = realm.join(first, "Aster".into(), 2)?;
    let (_, mut b) = realm.join(second, "Birch".into(), 2)?;
    let trigger = [arrival[0] - 1., arrival[1], arrival[2]];
    realm
        .online
        .get_mut(&first)
        .unwrap()
        .player
        .relocate([outer[0] - 1., outer[1], outer[2]]);
    realm
        .online
        .get_mut(&second)
        .unwrap()
        .player
        .relocate(trigger);
    realm.step();
    assert_eq!(realm.frame(&first, &mut a)?.player.feet, arrival);
    // The independent return works, but the outbound cooldown is persisted
    // and shared across the two players.
    assert_eq!(realm.frame(&second, &mut b)?.player.feet, trigger);
    Ok(())
}
