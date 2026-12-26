use super::*;
use rustcraft_survival::encounter::RaidView;
use rustcraft_voxel::Block;
use serde_json::json;

#[test]
fn raid_meter_is_local_to_a_village_and_trade_rewards_follow_the_owner() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "710", None)?;
    let winner = [33; 32];
    let other = [24; 32];
    realm.join(winner, "Winner".into(), 2)?;
    realm.join(other, "Neighbor".into(), 2)?;
    let owner = realm.explorers[&winner].owner;
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.world.set(0, 115, 0, Block::Stone);
    layer.world.set(0, 116, 0, Block::Bed);
    // Resume a countdown and a personal discount from a previous victory.
    let mut state = serde_json::to_value(&layer.life)?;
    state["raids"] = json!([{"center":[0,116,0],"level":1,"groups":5,"cooldown":150}]);
    state["relics"] = json!({
        "waves":[], "eggs":[], "claims":[], "vaults":[], "omens":{},
        "heroes":{ (owner.to_string()): [0,0,0,0,32000] }
    });
    layer.life = serde_json::from_value(state)?;
    let check = |realm: &mut Realm| -> Result<()> {
        let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
        assert_eq!(layer.world.get(0, 116, 0), Block::Bed);
        for (id, x, close, level) in [
            (winner, 95.5, true, 5),
            (other, 95.5, true, 0),
            (other, 96., false, 0),
            (winner, 96., false, 5),
        ] {
            realm
                .online
                .get_mut(&id)
                .unwrap()
                .player
                .relocate([x, 116., 0.5]);
            let frame = realm.frame(&id, &mut Baseline::default())?;
            let copy = Frame::from_scene(frame.decode_scene()?).unwrap();
            assert_eq!(
                copy.encounter.raid,
                close.then_some(RaidView::Ongoing(32767))
            );
            assert_eq!(copy.village.hero_level, level);
            let mut forged = frame.decode_scene()?;
            forged.frame.village.hero_level = 6;
            assert!(Frame::from_scene(forged).is_none());
        }
        Ok(())
    };
    check(&mut realm)?;
    realm.checkpoint().write()?;
    drop(realm);
    let mut realm = Realm::open(dir.path(), "ignored", None)?;
    realm.join(other, "Neighbor".into(), 2)?;
    realm.join(winner, "Winner".into(), 2)?;
    check(&mut realm)
}

#[test]
fn ravager_riders_agree_for_two_viewers_before_and_after_rejoining() -> Result<()> {
    use rustcraft_survival::life::{Body, Creature::*};
    use rustcraft_voxel::Column;
    let players = [[24; 32], [33; 32]];
    let feet = [[1.5, 116., 1.5], [1.5, 116., 2.5]];
    for wave in [5, 7] {
        let dir = tempfile::tempdir()?;
        let mut game = Realm::open(dir.path(), "710", None)?;
        let join = |game: &mut Realm| -> Result<()> {
            for (i, id) in players.into_iter().enumerate() {
                game.join(id, format!("Visitor{i}"), 2)?;
                game.online.get_mut(&id).unwrap().player.relocate(feet[i]);
            }
            Ok(())
        };
        join(&mut game)?;
        let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
        let w = &mut layer.world;
        for x in -1..=1 {
            for z in -1..=1 {
                w.install(ChunkPos { x, z }, Column::empty_for(w.generator()));
            }
        }
        for x in 0..16 {
            for z in 0..16 {
                w.set(x, 115, z, Block::Stone);
            }
        }
        w.set(0, 116, 0, Block::Bed);
        layer
            .life
            .entity([1.5, 116., 0.5], Body::Creature(Villager), 20);
        let mut disk = serde_json::to_value(&layer.life)?;
        disk["raids"] = json!([{
            "center":[0,116,0],"level":1,"groups":7,"cooldown":1,
            "wave":wave-1,"site":[8,116,8]
        }]);
        layer.life = serde_json::from_value(disk)?;
        layer.life.tick(w, &feet);
        let expected: &[rustcraft_survival::life::Creature] = if wave == 5 {
            &[Pillager]
        } else {
            &[Evoker, Vindicator]
        };
        let mut prior = None;
        for restart in [false, true] {
            if restart {
                game.checkpoint().write()?;
                drop(game);
                game = Realm::open(dir.path(), "restored", None)?;
                join(&mut game)?;
            }
            for id in players {
                let frame = game.frame(&id, &mut Baseline::default())?;
                let shown = Frame::from_scene(frame.decode_scene()?).unwrap();
                let pairs = &shown.horses.jockeys;
                assert_eq!(pairs.len(), expected.len());
                assert_eq!(prior.get_or_insert_with(|| pairs.clone()), pairs);
                for (pair, kind) in pairs.iter().zip(expected) {
                    let find = |id| shown.entities.iter().find(|e| e.id == id).unwrap();
                    assert!(matches!(find(pair.mount).body, Body::Creature(Ravager)));
                    assert!(matches!(find(pair.rider).body,Body::Creature(k) if k == *kind));
                }
                let mut invalid = frame.decode_scene()?;
                invalid.frame.horses.jockeys[0].rider = pairs[0].mount;
                assert!(Frame::from_scene(invalid).is_none());
            }
        }
    }
    Ok(())
}
