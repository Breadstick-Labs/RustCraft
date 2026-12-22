//! The species has no new scene extension. The preceding protocol must
//! still consume the entire frame without observing a new enum member.
use super::*;
use crate::{
    GLOW_SQUID_PROTOCOL, INSCRIPTION_PROTOCOL, Request,
    client::{Client, Target},
    host::{Config, RunningHost},
};
use rustcraft_survival::{
    ItemSet, Stack,
    life::{Body, Creature},
};
use rustcraft_voxel::Block;

const CAGE: [i32; 3] = [0, 116, -2];
const FEET: [f32; 3] = [0.5, 116., 0.5];

fn aim() -> Aim {
    Aim {
        feet: FEET,
        hit: Some((CAGE, [0, 116, -1])),
        direction: [0., -0.5, -0.85],
        can_place: false,
        slot: 0,
    }
}
fn egg() -> Stack {
    Stack {
        meta: 125,
        ..Stack::one(383)
    }
}

fn harbor(r: &mut Realm) {
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    let (w, l) = (&mut layer.world, &mut layer.life);
    l.rules.spawn_animals = false;
    l.rules.spawn_monsters = false;
    for x in -4i32..=4 {
        for z in -5..=3 {
            for y in 115..=121 {
                let b = if y == 115 {
                    Block::Stone
                } else if x.abs() >= 2 && z <= 0 && y <= 118 {
                    Block::Water
                } else {
                    Block::Air
                };
                w.set(x, y, z, b);
            }
        }
    }
    assert!(l.change(w, CAGE, Block::SquidSpawner));
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = Some(egg());
    l.act(w, &mut actor, aim(), false, Some(Command::Use));
    assert_eq!(
        l.configured_egg(CAGE, Block::SquidSpawner).unwrap().meta,
        125
    );
    l.entity([2.5, 117., -2.5], Body::Creature(Creature::GlowSquid), 10);
    l.entity([-2.5, 117., -2.5], Body::Young(Creature::GlowSquid), 10);
    assert!(l.valid_fish());
    layer.revision += 1;
    for p in w.edited_positions() {
        layer.revisions.insert(p, layer.revision);
    }
    for p in r.online.values_mut() {
        p.relocate(FEET);
    }
}

fn check_view(f: &Frame, tier: ItemSet) {
    assert_eq!(f.explorer.item_set, tier);
    let current = tier.supports_glow_squid();
    assert!(f.fish.valid(&f.entities));
    let mut adult = 0;
    let mut young = 0;
    let mut proxy = 0;
    for e in &f.entities {
        match e.body {
            Body::Creature(Creature::GlowSquid) => adult += 1,
            Body::Young(Creature::GlowSquid) => young += 1,
            Body::Creature(Creature::Squid) => {
                assert_eq!(e.fleece, 0);
                proxy += 1;
            }
            _ => (),
        }
    }
    assert_eq!(
        (adult, young, proxy),
        if current { (1, 1, 0) } else { (0, 0, 2) }
    );
    assert_eq!(
        f.fish.cage(CAGE).map(|egg| egg.meta),
        current.then_some(125)
    );
}

#[test]
fn previous_visitors_keep_their_brewing_abilities_but_cannot_mine_or_edit_hidden_cages()
-> Result<()> {
    assert_eq!(GLOW_SQUID_PROTOCOL, INSCRIPTION_PROTOCOL | (1 << 12));
    assert_eq!(
        crate::previous_protocol(GLOW_SQUID_PROTOCOL),
        Some(INSCRIPTION_PROTOCOL)
    );
    assert_eq!(postcard::to_allocvec(&Creature::GlowSquid)?, [26]);
    assert_eq!(postcard::to_allocvec(&Creature::Pufferfish)?, [25]);
    let id = [71; 32];
    let root = tempfile::tempdir()?;
    let previous = super::coral_tests::previous_landscape(root.path(), 49)?;
    let mut r = Realm::open(root.path(), "49", Some(&previous))?;
    r.join(id, "Player".into(), 2)?;
    harbor(&mut r);
    let old = crate::wire::item_set(INSCRIPTION_PROTOCOL);
    assert!(old.supports_stands() && old.supports_hoppers() && old.supports_inscriptions());
    assert!(!old.supports_glow_squid());
    r.check_legacy(&id, old)?;
    r.set_item_set(id, old);
    let layer = &r.layers[&Dimension::Overworld];
    for command in [
        Command::Use,
        Command::RepeatUse,
        Command::Attack,
        Command::PickBlock,
    ] {
        let (mine, cmd) = legacy::action(
            &layer.life,
            &r.explorers[&id],
            &layer.world,
            &aim(),
            true,
            Some(command),
        );
        assert!(!mine && cmd.is_none(), "{command:?}");
    }
    let frame = r.frame(&id, &mut Baseline::default())?;
    let mut old_frame = frame.with_protocol(INSCRIPTION_PROTOCOL);
    let mut warned = false;
    old_frame.legacy_view(old, &mut warned);
    assert!(warned);
    check_view(&old_frame, ItemSet::Inscriptions);
    for stack in [Stack::one(602), egg()] {
        r.explorers.get_mut(&id).unwrap().pack.items.belt[0] = Some(stack);
        assert!(r.check_legacy(&id, old).is_err());
        r.check_legacy(&id, ItemSet::Coral)?;
        r.check_legacy(&id, ItemSet::Current)?;
    }
    r.set_item_set(id, ItemSet::Current);
    r.checkpoint().write()?;
    drop(r);
    let mut r = Realm::open(root.path(), "49", None)?;
    r.join(id, "Player".into(), 2)?;
    r.online.get_mut(&id).unwrap().relocate(FEET);
    assert!(r.check_legacy(&id, old).is_err());
    let layer = &r.layers[&Dimension::Overworld];
    assert!(layer.life.valid_fish());
    let mut f = r.frame(&id, &mut Baseline::default())?;
    check_view(&f, ItemSet::Current);
    assert_eq!(f.explorer.pack.items.belt[0], Some(egg()));
    f.fish.cages.push((CAGE, 125));
    assert!(!f.fish.valid(&f.entities));
    f.fish.cages.clear();
    f.entities
        .iter_mut()
        .find(|e| e.glow_squid())
        .unwrap()
        .fleece = 255;
    assert!(!f.fish.valid(&f.entities));
    Ok(())
}

#[tokio::test]
async fn current_and_earlier_quic_and_browser_peers_share_one_glow_squid_world() -> Result<()> {
    let root = tempfile::tempdir()?;
    let config = Config {
        bind: "127.0.0.1:0".parse()?,
        advertised: None,
        directory: None,
        seed: "49".into(),
        folder: root.path().join("harbor"),
        import: Some(super::coral_tests::previous_landscape(root.path(), 49)?),
        capacity: 4,
        code: String::new(),
        name: "Harbor".into(),
        lan: false,
    };
    let host = RunningHost::start_with_web(
        config,
        Default::default(),
        true,
        Default::default(),
        Some("127.0.0.1:0".parse()?),
    )
    .await?;
    let (mut quic, _) = Client::connect(
        Target::direct(host.address, String::new()),
        "Swimmer",
        root.path(),
    )
    .await?;
    let (mut old_quic, _) = Client::connect_version(
        Target::direct(host.address, String::new()),
        &root.path().join("past"),
        INSCRIPTION_PROTOCOL,
    )
    .await?;
    let mut web = horse_tests::join(&host, 81, "Observer", GLOW_SQUID_PROTOCOL).await?;
    let mut old_web = horse_tests::join(&host, 82, "Earlier", INSCRIPTION_PROTOCOL).await?;
    host.with_realm(harbor).await;
    let request = || Request {
        input: Input::default(),
        chat: None,
    };
    for _ in 0..2 {
        check_view(&quic.exchange(Input::default()).await?, ItemSet::Current);
        check_view(
            &browser::exchange_version(&mut web, request(), GLOW_SQUID_PROTOCOL).await?,
            ItemSet::GlowSquid,
        );
        check_view(
            &old_quic.exchange(Input::default()).await?,
            ItemSet::Inscriptions,
        );
        check_view(
            &browser::exchange_version(&mut old_web, request(), INSCRIPTION_PROTOCOL).await?,
            ItemSet::Inscriptions,
        );
    }
    drop((web, old_web, quic, old_quic));
    host.shutdown().await
}
