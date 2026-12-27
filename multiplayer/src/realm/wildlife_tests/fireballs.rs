use super::*;
use rustcraft_survival::life::ShotKind;

const STRIKER: (Id, &str) = ([4; 32], "Striker");
const WITNESS: (Id, &str) = ([2; 32], "Viewer");

fn fireball_lane(realm: &mut Realm, kind: Creature) -> Result<()> {
    for (id, name) in [STRIKER, WITNESS] {
        realm.join(id, name.into(), 2)?;
    }
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    for x in 5..=11 {
        for z in -15..=15 {
            for y in 115..=120 {
                let wall = matches!(y, 115 | 120) || matches!(x, 5 | 11);
                layer
                    .world
                    .set(x, y, z, if wall { Block::Stone } else { Block::Air });
            }
        }
    }
    layer.life.entity(
        [8.5, 116., -7.5],
        Body::Creature(kind),
        if kind == Creature::Ghast { 10 } else { 20 },
    );
    for (id, z) in [(STRIKER.0, 8.5), (WITNESS.0, 13.5)] {
        realm
            .online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([8.5, 116., z]);
    }
    Ok(())
}

#[test]
fn a_reflected_fireball_keeps_one_owner_when_the_observers_rejoin_in_reverse() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "Fire", None)?;
    let attacker = STRIKER;
    let witness = WITNESS;
    fireball_lane(&mut realm, Creature::Ghast)?;
    let observed = |r: &Realm| -> Result<_> {
        let mut reports = Vec::new();
        for (id, _) in [attacker, witness] {
            let f = r.frame(&id, &mut Baseline::default())?;
            let peer: Frame = postcard::from_bytes(&postcard::to_allocvec(&f)?)?;
            reports.push(peer.entities.iter().find_map(|e| match e.body {
                Body::Shot {
                    kind: ShotKind::Fireball,
                    velocity,
                } => Some((e.id, e.at, velocity)),
                _ => None,
            }));
        }
        assert_eq!(reports[0], reports[1]);
        Ok(reports[0])
    };
    for _ in 0..34 {
        realm.step();
    }
    let incoming = observed(&realm)?.unwrap();
    assert!(incoming.2[2] > 0.);
    let press = Input {
        command: Some(Command::Attack),
        ..Default::default()
    };
    realm.input(
        &attacker.0,
        postcard::from_bytes(&postcard::to_allocvec(&press)?)?,
    )?;
    realm.step();
    let returning = observed(&realm)?.unwrap();
    assert_eq!(returning.0, incoming.0);
    assert!(returning.2[2] < 0.);
    realm.checkpoint().write()?;
    drop(realm);
    let mut realm = Realm::open(dir.path(), "ignored", None)?;
    for (id, name) in [witness, attacker] {
        realm.join(id, name.into(), 2)?;
    }
    assert_eq!(observed(&realm)?, Some(returning));
    for _ in 0..15 {
        realm.step();
    }
    assert_eq!(observed(&realm)?, None);
    let mut drop_id = None;
    for (id, expected) in [(witness.0, 0), (attacker.0, 1)] {
        let f = realm.frame(&id, &mut Baseline::default())?;
        let peer: Frame = postcard::from_bytes(&postcard::to_allocvec(&f)?)?;
        assert_eq!(peer.explorer.journal.kills, expected);
        let records: Vec<_> = peer
            .entities
            .iter()
            .filter(|e| matches!(e.body,Body::Drop(s) if s==Stack::one(2268)))
            .map(|e| e.id)
            .collect();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0], *drop_id.get_or_insert(records[0]));
        assert_eq!(peer.explorer.vitals.health, 20);
        assert!(
            !peer
                .entities
                .iter()
                .any(|e| e.health > 0 && matches!(e.body, Body::Creature(Creature::Ghast)))
        );
    }
    Ok(())
}

#[test]
fn blaze_fireball_charge_and_second_volley_match_after_the_host_restarts() -> Result<()> {
    use rustcraft_survival::life::MobSignal;
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "Fire", None)?;
    fireball_lane(&mut realm, Creature::Blaze)?;
    for t in 1..=248 {
        if matches!(t, 74 | 88) {
            let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
            for x in 6..=10 {
                for y in 116..=119 {
                    layer
                        .world
                        .set(x, y, 4, if t == 74 { Block::Stone } else { Block::Air });
                }
            }
        }
        realm.step();
        if t == 78 {
            realm.checkpoint().write()?;
            drop(realm);
            realm = Realm::open(dir.path(), "ignored", None)?;
            for (id, name) in [WITNESS, STRIKER] {
                realm.join(id, name.into(), 2)?;
            }
        }
        let expected = match t {
            61 | 67 | 73 | 248 => MobSignal::Strike(0),
            81 | 87 => MobSignal::Draw(20),
            88 | 187 => MobSignal::Follow,
            188 => MobSignal::Draw(0),
            239 => MobSignal::Draw(17),
            _ => continue,
        };
        let mut reports = Vec::new();
        for (id, _) in [STRIKER, WITNESS] {
            let f = realm.frame(&id, &mut Baseline::default())?;
            let peer: Frame = postcard::from_bytes(&postcard::to_allocvec(&f)?)?;
            let caster = peer
                .entities
                .iter()
                .find(|e| matches!(e.body, Body::Creature(Creature::Blaze)))
                .unwrap();
            assert_eq!(caster.mob_signal(), expected, "tick {t}");
            let shot = peer
                .entities
                .iter()
                .filter_map(|e| match e.body {
                    Body::Shot {
                        kind: ShotKind::SmallFireball,
                        velocity,
                    } => Some((e.id, e.at, velocity)),
                    _ => None,
                })
                .max_by_key(|shot| shot.0);
            if expected == MobSignal::Strike(0) {
                assert!(shot.unwrap().2[2] > 0.);
            }
            reports.push(shot);
        }
        assert_eq!(reports[0], reports[1], "tick {t}");
    }
    Ok(())
}
