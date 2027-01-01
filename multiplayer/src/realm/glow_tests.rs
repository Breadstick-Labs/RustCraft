//! Exercise glow squid and configured cages across reloads and transports.
use super::*;
use crate::{
    Request,
    client::{Client, Target},
    host::{Config, RunningHost},
};
use rustcraft_survival::{
    Stack,
    life::{Body, CageView, Creature, SpawnSpec},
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
        l.configured_egg(CAGE, w.block_state(CAGE)).unwrap().meta,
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

fn check_view(f: &Frame) {
    assert!(f.fish.valid(&f.entities));
    let mut adult = 0;
    let mut young = 0;
    for e in &f.entities {
        match e.body {
            Body::Creature(Creature::GlowSquid) => adult += 1,
            Body::Young(Creature::GlowSquid) => young += 1,
            _ => (),
        }
    }
    assert_eq!((adult, young), (1, 1));
    assert_eq!(
        f.cages,
        [CageView {
            cell: CAGE,
            occupant: SpawnSpec::Adult(Creature::GlowSquid)
        }]
    );
}

#[test]
fn glow_squid_and_configured_cage_survive_reload_and_reject_invalid_fish_views() -> Result<()> {
    assert_eq!(postcard::to_allocvec(&Creature::GlowSquid)?, [26]);
    assert_eq!(postcard::to_allocvec(&Creature::Pufferfish)?, [25]);
    let id = [71; 32];
    let root = tempfile::tempdir()?;
    let previous = super::coral_tests::previous_landscape(root.path(), 49)?;
    let mut r = Realm::open(root.path(), "49", Some(&previous))?;
    r.join(id, "Player".into(), 2)?;
    harbor(&mut r);
    r.explorers.get_mut(&id).unwrap().pack.items.belt[0] = Some(egg());
    check_view(&r.frame(&id, &mut Baseline::default())?);
    r.checkpoint().write()?;
    drop(r);
    let mut r = Realm::open(root.path(), "49", None)?;
    r.join(id, "Player".into(), 2)?;
    r.online.get_mut(&id).unwrap().relocate(FEET);
    let layer = &r.layers[&Dimension::Overworld];
    assert!(layer.life.valid_fish());
    let mut f = r.frame(&id, &mut Baseline::default())?;
    check_view(&f);
    assert_eq!(f.explorer.pack.items.belt[0], Some(egg()));
    f.cages.push(f.cages[0]);
    assert!(!CageView::valid(&f.cages));
    f.cages.pop();
    f.entities.iter_mut().find(|e| e.glow_squid()).unwrap().form =
        rustcraft_survival::life::Form::GlowSquid {
            dark_ticks: 127,
            ink: true,
        };
    assert!(!f.fish.valid(&f.entities));
    Ok(())
}

#[tokio::test]
async fn current_quic_and_browser_peers_share_one_glow_squid_world() -> Result<()> {
    let root = tempfile::tempdir()?;
    let config = Config {
        bind: "127.0.0.1:0".parse()?,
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
    let mut web = horse_tests::join(&host, 81, "Observer").await?;
    host.with_realm(harbor).await;
    let request = || Request {
        input: Input::default(),
        chat: None,
    };
    for _ in 0..2 {
        check_view(&quic.exchange(Input::default()).await?);
        check_view(&browser::exchange(&mut web, request()).await?);
    }
    drop((web, quic));
    host.shutdown().await
}
