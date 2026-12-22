//! Scene compatibility. The old reader must consume
//! exactly the negotiated prefix even when the back contains four rows.
use super::*;
use crate::{HOPPER_PROTOCOL, INSCRIPTION_PROTOCOL};
use rustcraft_survival::{ItemSet, Stack};
use rustcraft_voxel::Block;

#[test]
fn historical_sign_packets_stay_plain_and_the_extension_restores_one_writing_side() -> Result<()> {
    assert_eq!(INSCRIPTION_PROTOCOL, HOPPER_PROTOCOL | (1 << 13));
    assert_eq!(
        crate::previous_protocol(INSCRIPTION_PROTOCOL),
        Some(HOPPER_PROTOCOL)
    );
    assert_eq!(crate::wire::item_set(HOPPER_PROTOCOL), ItemSet::Hoppers);
    assert_eq!(
        crate::wire::item_set(INSCRIPTION_PROTOCOL),
        ItemSet::Inscriptions
    );
    assert_eq!(ItemSet::default(), ItemSet::Current);
    let root = tempfile::tempdir()?;
    let mut r = Realm::open(root.path(), "111", None)?;
    let id = [63; 32];
    r.join(id, "Writer".into(), 1)?;
    let p = [0, 115, -16];
    let eye = [0.5, 115., -18.5];
    r.online.get_mut(&id).unwrap().relocate(eye);
    let actor = r.explorers.get_mut(&id).unwrap();
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    let world = &mut layer.world;
    let life = &mut layer.life;
    life.change(world, p, Block::StandingSign);
    let line: [String; 4] = ["South".into(), String::new(), String::new(), String::new()];
    life.furnishings.signs.insert(p, line.clone());
    let plain = postcard::to_allocvec(&vec![(p, line.clone())])?;
    assert_eq!(postcard::to_allocvec(&life.furnishings.signs)?, plain);
    let aim = Aim {
        feet: eye,
        direction: [0., 0., 1.],
        hit: Some((p, [0, 115, -17])),
        slot: 0,
        can_place: true,
    };
    life.act(world, actor, aim, false, Some(Command::Use));
    assert!(actor.editing_back());
    for i in 0..4 {
        life.act(
            world,
            actor,
            aim,
            false,
            Some(Command::WriteSign(i, ['水'; 15])),
        );
    }
    life.act(world, actor, aim, false, Some(Command::Close));
    let front = Aim {
        feet: [0.5, 115., -13.5],
        direction: [0., 0., -1.],
        hit: Some((p, [0, 115, -15])),
        ..aim
    };
    for (side, meta) in [(front, 4), (aim, 12)] {
        actor.pack.items.belt[0] = Some(Stack {
            meta,
            ..Stack::one(351)
        });
        life.act(world, actor, side, false, Some(Command::Use));
        assert!(actor.pack.items.belt[0].is_none());
    }
    actor.pack.items.belt[0] = Some(Stack::one(602));
    life.act(world, actor, aim, false, Some(Command::Use));
    assert!(actor.pack.items.belt[0].is_none());
    life.act(world, actor, aim, false, Some(Command::Use));
    let f = r.frame(&id, &mut Baseline::default())?;
    assert!(f.explorer.editing_back());
    assert_eq!(postcard::to_allocvec(&f.furnishings.signs)?, plain);
    let village = (&f, &f.collections, &f.leads, &f.village);
    let horses = ((village, f.explorer.journey.home_emeralds), &f.horses);
    let elixirs = (((horses, &f.fish), &f.village.orders), &f.elixirs);
    let scene = (elixirs, &f.brewing);
    let before = postcard::to_allocvec(&scene)?;
    let (snapshot, rest) = postcard::take_from_bytes(&before)?;
    assert!(rest.is_empty());
    let old = Frame::with_stand(snapshot)
        .unwrap()
        .with_protocol(HOPPER_PROTOCOL);
    assert_eq!(old.explorer.item_set, ItemSet::Hoppers);
    assert!(!old.explorer.editing_back());
    assert!(old.furnishings.signs.face(&p, true).is_none());
    assert_eq!(old.furnishings.signs[&p], line);
    assert_eq!(old.furnishings.signs.dye(&p, false), 0);
    assert_eq!(old.furnishings.signs.dye(&p, true), 0);
    let text = f.furnishings.signs.inscriptions(&f.explorer);
    let bytes = postcard::to_allocvec(&(scene, text))?;
    assert!(bytes.starts_with(&before));
    let (snapshot, rest) = postcard::take_from_bytes(&bytes)?;
    assert!(rest.is_empty());
    let current = Frame::with_inscriptions(snapshot)
        .unwrap()
        .with_protocol(INSCRIPTION_PROTOCOL);
    assert!(current.explorer.editing_back());
    assert_eq!(current.furnishings.signs[&p], line);
    assert_eq!(current.furnishings.signs.dye(&p, false), 4);
    assert_eq!(current.furnishings.signs.dye(&p, true), 12);
    assert_eq!(
        current.furnishings.signs.face(&p, true).unwrap(),
        &std::array::from_fn(|_| "水".repeat(15))
    );
    assert!(!current.furnishings.signs.glowing(&p, true));
    assert!(!crate::supports_glow_ink(INSCRIPTION_PROTOCOL));
    assert!(crate::supports_glow_ink(crate::GLOW_SQUID_PROTOCOL));
    assert!(crate::supports_glow_ink(crate::CORAL_PROTOCOL));
    assert!(crate::supports_glow_ink(crate::COPPER_PROTOCOL));
    assert!(crate::supports_glow_ink(crate::APIARY_PROTOCOL));
    let boards = (scene, f.furnishings.signs.inscriptions(&f.explorer));
    let lit = postcard::to_allocvec(&(&boards, f.furnishings.signs.glowing_faces()))?;
    assert!(lit.starts_with(&bytes));
    let (extended, rest) = postcard::take_from_bytes(&lit)?;
    assert!(rest.is_empty());
    let viewer = Frame::with_glow_ink(extended).unwrap();
    assert!(viewer.furnishings.signs.glowing(&p, true));
    assert!(!viewer.furnishings.signs.glowing(&p, false));
    assert_eq!(viewer.furnishings.signs.dye(&p, true), 12);
    for bad in [
        vec![(p, [false, false])],
        vec![(p, [false, true]); 2],
        vec![([5, 6, 7], [true, false])],
    ] {
        let bytes = postcard::to_allocvec(&(&boards, bad))?;
        assert!(Frame::with_glow_ink(postcard::from_bytes(&bytes)?).is_none());
    }
    let invalid: [rustcraft_survival::furnishings::InscriptionView; 4] = [
        (vec![(p, line.clone()), (p, line.clone())], true, vec![]),
        (vec![], true, vec![(p, [1, 2]), (p, [2, 3])]),
        (vec![], true, vec![(p, [16, 0])]),
        (vec![], true, vec![([13, 114, 10], [0, 4])]),
    ];
    for tail in invalid {
        let bad = postcard::to_allocvec(&(scene, tail))?;
        assert!(Frame::with_inscriptions(postcard::from_bytes(&bad)?).is_none());
    }
    Ok(())
}

#[test]
fn old_visitors_cannot_load_a_saved_beam_or_a_stack_of_signs() -> Result<()> {
    let root = tempfile::tempdir()?;
    let previous = super::coral_tests::previous_landscape(root.path(), 111)?;
    let mut r = Realm::open(root.path(), "111", Some(&previous))?;
    let id = [68; 32];
    r.join(id, "Reader".into(), 1)?;
    let stack = Stack::one(323);
    let actor = r.explorers.get_mut(&id).unwrap();
    actor.pack.items.belt[0] = Some(stack);
    r.check_legacy(&id, ItemSet::Hoppers)?;
    for held in [
        Stack { count: 2, ..stack },
        Stack { meta: 1, ..stack },
        Stack::one(600),
        Stack::one(214),
        Stack::one(452),
        Stack::one(601),
    ] {
        r.explorers.get_mut(&id).unwrap().pack.items.belt[0] = Some(held);
        assert!(r.check_legacy(&id, ItemSet::Hoppers).is_err());
        r.check_legacy(&id, ItemSet::Inscriptions)?;
        r.check_legacy(&id, ItemSet::Current)?;
    }
    r.explorers.get_mut(&id).unwrap().pack.items.belt[0] = None;
    for b in [
        Block::StandingSign,
        Block::OakHangingSign,
        Block::OakWallHangingSign,
        Block::WetIronChainX,
    ] {
        let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
        layer.world.set(-17, 115, 16, b);
        layer.world.unload(ChunkPos::at(-17, 16));
        assert_eq!(
            r.check_legacy(&id, ItemSet::Hoppers).is_err(),
            matches!(b.launch_id(), 213 | 214)
        );
        r.check_legacy(&id, ItemSet::Inscriptions)?;
        r.check_legacy(&id, ItemSet::Current)?;
    }
    Ok(())
}

#[test]
fn old_sign_readers_never_receive_unsupported_landing_events() -> Result<()> {
    use rustcraft_voxel::{
        machines::{DeviceEvent, DeviceSound::*},
        wood::Sound,
    };
    let root = tempfile::tempdir()?;
    let mut r = Realm::open(root.path(), "72", None)?;
    let id = [100; 32];
    r.join(id, "Listener".into(), 1)?;
    for items in [
        ItemSet::Original,
        ItemSet::Joinery,
        ItemSet::Stillroom,
        ItemSet::Switches,
        ItemSet::Garden,
        ItemSet::Hoppers,
    ] {
        let mut f = r.frame(&id, &mut Baseline::default())?;
        f.devices = [BeamFall(Sound::Bamboo), ChainFall, Lever(true)]
            .map(|sound| DeviceEvent {
                tick: f.simulation_clock,
                at: [0; 3],
                sound,
            })
            .to_vec();
        let mut warned = false;
        f.legacy_view(items, &mut warned);
        assert_eq!(f.devices.len(), 1);
        assert_eq!(f.devices[0].sound, Lever(true));
    }
    Ok(())
}

/// Both transports must append exactly the same tail. Older readers see
/// the harmless oak proxy and cannot open the newer board for writing.
#[tokio::test]
async fn paired_sign_editors_survive_restart_and_protect_earlier_readers() -> Result<()> {
    use crate::{
        Request, Welcome,
        client::{Client, Target},
        host::{Config, RunningHost},
    };
    use std::f32::consts::PI;

    const BOARD: [i32; 3] = [0, 117, -2];
    const SUPPORT: [i32; 3] = [0, 118, -2];
    fn aim(back: bool, slot: u8, command: Command) -> Input {
        Input {
            yaw: if back { PI } else { 0. },
            pitch: -0.10,
            slot,
            command: Some(command),
            ..Input::default()
        }
    }
    fn line(text: &str) -> [char; 15] {
        let mut line = ['\0'; 15];
        for (cell, ch) in line.iter_mut().zip(text.chars()) {
            *cell = ch;
        }
        line
    }
    async fn send(web: &mut browser::Browser, protocol: u32, input: Input) -> Result<Frame> {
        browser::exchange_version(web, Request { input, chat: None }, protocol).await
    }
    fn edit(value: &str) -> Command {
        Command::EditSign {
            row: 0,
            expected: line(""),
            text: line(value),
        }
    }
    fn expect(frame: &Frame, expected: ItemSet) {
        assert_eq!(frame.explorer.item_set, expected);
        let signs = &frame.furnishings.signs;
        assert_eq!(signs[&BOARD][0], "South");
        if expected.supports_inscriptions() {
            assert_eq!(signs.face(&BOARD, true).unwrap()[0], "North");
            assert_eq!(signs.dye(&BOARD, false), 4);
            assert_eq!(signs.dye(&BOARD, true), 12);
        } else {
            assert_eq!(frame.explorer.item_set, ItemSet::Hoppers);
            assert!(matches!(frame.explorer.station, Station::Closed));
            assert!(signs.face(&BOARD, true).is_none());
            assert_eq!(signs.dye(&BOARD, false), 0);
            assert_eq!(signs.dye(&BOARD, true), 0);
        }
    }
    let dir = tempfile::tempdir()?;
    let config = Config {
        bind: "127.0.0.1:0".parse()?,
        advertised: None,
        directory: None,
        seed: "49".into(),
        folder: dir.path().join("road"),
        import: Some(super::coral_tests::previous_landscape(dir.path(), 49)?),
        capacity: 4,
        code: String::new(),
        name: "Crossroads".into(),
        lan: false,
    };
    let start = |cfg| {
        RunningHost::start_with_web(
            cfg,
            Default::default(),
            true,
            Default::default(),
            Some("127.0.0.1:0".parse().unwrap()),
        )
    };
    let host = start(config.clone()).await?;
    let target = || Target::direct(host.address, String::new());
    let (mut front, _) = Client::connect(target(), "South", dir.path()).await?;
    let mut back = horse_tests::join(&host, 82, "North", INSCRIPTION_PROTOCOL).await?;
    let mut reader = horse_tests::join(&host, 83, "Previous", HOPPER_PROTOCOL).await?;
    let (mut prior, welcome) =
        Client::connect_version(target(), &dir.path().join("old"), HOPPER_PROTOCOL).await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    host.with_realm(|r| {
        let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
        layer.life.rules.spawn_monsters = false;
        layer.life.rules.spawn_animals = false;
        let w = &mut layer.world;
        for x in -1..=1 {
            for z in -6..=3 {
                for y in 115..=119 {
                    w.set(x, y, z, if y == 115 { Block::Stone } else { Block::Air });
                }
            }
        }
        w.set(SUPPORT[0], SUPPORT[1], SUPPORT[2], Block::Stone);
        assert!(layer.life.change(w, BOARD, Block::OakHangingSign));
        layer.life.furnishings.attachments.insert(BOARD, SUPPORT);
        layer
            .life
            .furnishings
            .signs
            .insert(BOARD, Default::default());
        layer.revision += 1;
        for pos in w.edited_positions() {
            layer.revisions.insert(pos, layer.revision);
        }
        for (id, online) in &mut r.online {
            let (z, meta) = match online.name.as_str() {
                "South" => (1.5, 4),
                "North" => (-4.5, 12),
                "Previous" => (-5.5, 0),
                _ => (2.5, 0),
            };
            online.relocate([0.5, 116., z]);
            if meta != 0 {
                r.explorers.get_mut(id).unwrap().pack.items.belt[1] = Some(Stack {
                    meta,
                    ..Stack::one(351)
                });
            }
        }
    })
    .await;
    let a = front.exchange(aim(false, 0, Command::Use)).await?;
    let b = send(&mut back, INSCRIPTION_PROTOCOL, aim(true, 0, Command::Use)).await?;
    assert_eq!(a.explorer.station, Station::Sign(BOARD));
    assert_eq!(b.explorer.station, Station::Sign(BOARD));
    assert!(!a.explorer.editing_back() && b.explorer.editing_back());
    let full = front.exchange(aim(false, 0, edit("ABCDEFGHIJK"))).await?;
    assert!(full.furnishings.signs[&BOARD][0].is_empty());
    front.exchange(aim(false, 0, edit("South"))).await?;
    send(&mut back, INSCRIPTION_PROTOCOL, aim(true, 0, edit("North"))).await?;
    front.exchange(aim(false, 0, Command::Close)).await?;
    send(
        &mut back,
        INSCRIPTION_PROTOCOL,
        aim(true, 0, Command::Close),
    )
    .await?;
    let a = front.exchange(aim(false, 1, Command::Use)).await?;
    assert_eq!(a.explorer.pack.items.belt[1], None);
    let b = send(&mut back, INSCRIPTION_PROTOCOL, aim(true, 1, Command::Use)).await?;
    assert_eq!(b.explorer.pack.items.belt[1], None);
    expect(&b, ItemSet::Inscriptions);
    for cmd in [Command::Use, Command::WriteSign(0, line("overwrite"))] {
        expect(&prior.exchange(aim(false, 0, cmd)).await?, ItemSet::Hoppers);
        expect(
            &send(&mut reader, HOPPER_PROTOCOL, aim(true, 0, cmd)).await?,
            ItemSet::Hoppers,
        );
    }
    expect(&front.exchange(Input::default()).await?, ItemSet::Current);
    drop((front, back, reader, prior));
    host.shutdown().await?;
    let resumed = start(config).await?;
    let mut saved = horse_tests::join(&resumed, 82, "North", INSCRIPTION_PROTOCOL).await?;
    expect(
        &send(&mut saved, INSCRIPTION_PROTOCOL, Input::default()).await?,
        ItemSet::Inscriptions,
    );
    resumed
        .with_realm(|r| {
            let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
            assert_eq!(layer.world.get(0, 117, -2), Block::OakHangingSign);
            assert_eq!(
                layer.life.furnishings.attachments.get(&BOARD),
                Some(&SUPPORT)
            );
        })
        .await;
    drop(saved);
    resumed.shutdown().await
}

#[test]
fn old_pours_cannot_upgrade_an_oak_sign_behind_a_clicked_face() {
    use rustcraft_survival::fish::Fish;
    const SITE: [i32; 3] = [0, 116, -2];
    const FEET: [f32; 3] = [0.5, 116., 0.5];
    let wall = [0, 116, -3];
    let aim = Aim {
        feet: FEET,
        hit: Some((wall, SITE)),
        direction: [0., -0.4, -0.9],
        slot: 0,
        can_place: true,
    };
    let mut w = World::with_generator(21, rustcraft_voxel::Generator::Bamboo);
    w.set(0, 116, -3, Block::Stone);
    for b in [Block::StandingSign, Block::WallSign] {
        for held in [Stack::one(326), Fish::Cod.bucket(3).unwrap()] {
            for tier in [
                ItemSet::Garden,
                ItemSet::Hoppers,
                ItemSet::Inscriptions,
                ItemSet::GlowSquid,
                ItemSet::Coral,
                ItemSet::Current,
            ] {
                let mut life = Life::default();
                w.set(0, 116, -2, b);
                life.furnishings.signs.insert(SITE, Default::default());
                let mut actor = Explorer::default();
                actor.item_set = tier;
                actor.pack.items.belt[0] = Some(held);
                let (_, cmd) = legacy::action(&life, &actor, &w, &aim, false, Some(Command::Use));
                let expected = matches!(
                    tier,
                    ItemSet::Inscriptions | ItemSet::GlowSquid | ItemSet::Coral | ItemSet::Current
                );
                assert_eq!(cmd.is_some(), expected);
                let result = life.act(&mut w, &mut actor, aim, false, cmd);
                assert_eq!(result.changed, expected.then_some(SITE));
                assert_eq!(w.get(0, 116, -2), b.with_waterlogged(expected));
                assert_eq!(
                    actor.pack.items.belt[0],
                    Some(if expected { Stack::one(325) } else { held })
                );
            }
        }
    }
}

#[test]
fn ink_feedback_reaches_the_writer_without_a_block_revision() -> Result<()> {
    use rustcraft_survival::life::FieldAction;
    const A: Id = [40; 32];
    const B: Id = [41; 32];
    const SITE: [i32; 3] = [0, 116, -2];
    let dir = tempfile::tempdir()?;
    let mut r = Realm::open(dir.path(), "49", None)?;
    r.join(A, "Writer".into(), 2)?;
    r.join(B, "Reader".into(), 2)?;
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    for z in -4..=3 {
        for y in 115..=120 {
            layer
                .world
                .set(0, y, z, if y == 115 { Block::Stone } else { Block::Air });
        }
    }
    assert!(
        layer
            .life
            .change(&mut layer.world, SITE, Block::StandingSign)
    );
    layer.life.furnishings.signs.insert(
        SITE,
        ["Hello".into(), String::new(), String::new(), String::new()],
    );
    r.online
        .get_mut(&A)
        .unwrap()
        .player
        .relocate([0.5, 116., 0.8]);
    r.online
        .get_mut(&B)
        .unwrap()
        .player
        .relocate([0.5, 116., 2.5]);
    r.step();
    let column = ChunkPos::at(SITE[0], SITE[2]);
    let revision = r.layers[&Dimension::Overworld]
        .revisions
        .get(&column)
        .copied();
    let mut expected = vec![];
    for (id, glow) in [(602, true), (601, false)] {
        r.explorers.get_mut(&A).unwrap().pack.items.belt[0] = Some(Stack::one(id));
        r.input(
            &A,
            Input {
                pitch: -0.4,
                command: Some(Command::Use),
                ..Default::default()
            },
        )?;
        r.step();
        let layer = &r.layers[&Dimension::Overworld];
        assert!(r.explorers[&A].pack.items.belt[0].is_none());
        assert_eq!(layer.life.furnishings.signs.glowing(&SITE, false), glow);
        assert_eq!(layer.revisions.get(&column).copied(), revision);
        let frame = r.frame(&A, &mut Baseline::default())?;
        assert!(frame.placement.is_none());
        assert_eq!(
            frame.interaction.message(layer.life.time),
            Some(rustcraft_survival::life::Feedback::SignGlow(glow))
        );
        expected.push(FieldAction::Ink { glow });
        assert_eq!(
            frame.field_actions.iter().map(|x| x.1).collect::<Vec<_>>(),
            expected
        );
        let reader = r.frame(&B, &mut Baseline::default())?;
        assert!(reader.field_actions.is_empty());
        assert!(reader.interaction.notice.is_none());
        let mut prior = r.frame(&A, &mut Baseline::default())?;
        prior.legacy_view(ItemSet::Inscriptions, &mut false);
        assert!(prior.field_actions.is_empty());
        assert!(prior.interaction.notice.is_none());
    }
    Ok(())
}
