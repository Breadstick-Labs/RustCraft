//! Validate sign state and share both faces across transports.
use super::*;
use rustcraft_survival::Stack;
use rustcraft_voxel::Block;

#[test]
fn sign_frames_restore_text_dyes_glow_and_the_active_writing_side() -> Result<()> {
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
    let boards = (scene, f.furnishings.signs.inscriptions(&f.explorer));
    let lit = postcard::to_allocvec(&(&boards, f.furnishings.signs.glowing_faces()))?;
    let (extended, rest) = postcard::take_from_bytes(&lit)?;
    assert!(rest.is_empty());
    let viewer = Frame::with_glow_ink(extended).unwrap();
    assert!(viewer.explorer.editing_back());
    assert_eq!(viewer.furnishings.signs[&p], line);
    assert_eq!(viewer.furnishings.signs.dye(&p, false), 4);
    assert_eq!(viewer.furnishings.signs.dye(&p, true), 12);
    assert_eq!(
        viewer.furnishings.signs.face(&p, true).unwrap(),
        &std::array::from_fn(|_| "水".repeat(15))
    );
    assert!(viewer.furnishings.signs.glowing(&p, true));
    assert!(!viewer.furnishings.signs.glowing(&p, false));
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
fn sign_inventory_and_unloaded_beams_survive_checkpoint() -> Result<()> {
    let root = tempfile::tempdir()?;
    let previous = super::coral_tests::previous_landscape(root.path(), 111)?;
    let mut r = Realm::open(root.path(), "111", Some(&previous))?;
    let id = [68; 32];
    r.join(id, "Reader".into(), 1)?;
    let stack = Stack::one(323);
    let held = [
        Stack { count: 2, ..stack },
        Stack { meta: 1, ..stack },
        Stack::one(600),
        Stack::one(214),
        Stack::one(452),
        Stack::one(601),
    ];
    for (slot, item) in held.into_iter().enumerate() {
        r.explorers.get_mut(&id).unwrap().pack.items.belt[slot] = Some(item);
    }
    let blocks = [
        Block::StandingSign,
        Block::OakHangingSign,
        Block::OakWallHangingSign,
        Block::WetIronChainX,
    ];
    let world = &mut r.layers.get_mut(&Dimension::Overworld).unwrap().world;
    for (i, block) in blocks.into_iter().enumerate() {
        world.set(-17, 115 + i as i32, 16, block);
    }
    world.unload(ChunkPos::at(-17, 16));
    r.checkpoint().write()?;
    drop(r);
    let mut reopened = Realm::open(root.path(), "111", None)?;
    reopened.join(id, "Reader".into(), 1)?;
    let frame = reopened.frame(&id, &mut Baseline::default())?;
    for (slot, item) in held.into_iter().enumerate() {
        assert_eq!(frame.explorer.pack.items.belt[slot], Some(item));
    }
    let world = &mut reopened
        .layers
        .get_mut(&Dimension::Overworld)
        .unwrap()
        .world;
    for (i, block) in blocks.into_iter().enumerate() {
        assert_eq!(world.get(-17, 115 + i as i32, 16), block);
    }
    Ok(())
}

/// Both transports must see the same text and dyes on both sides of the board.
#[tokio::test]
async fn paired_sign_editors_share_both_faces_across_restart() -> Result<()> {
    use crate::{
        Request,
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
    async fn send(web: &mut browser::Browser, input: Input) -> Result<Frame> {
        browser::exchange(web, Request { input, chat: None }).await
    }
    fn edit(value: &str) -> Command {
        Command::EditSign {
            row: 0,
            expected: line(""),
            text: line(value),
        }
    }
    fn expect(frame: &Frame) {
        let signs = &frame.furnishings.signs;
        assert_eq!(signs[&BOARD][0], "South");
        assert_eq!(signs.face(&BOARD, true).unwrap()[0], "North");
        assert_eq!(signs.dye(&BOARD, false), 4);
        assert_eq!(signs.dye(&BOARD, true), 12);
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
    let target = Target::direct(host.address, String::new());
    let (mut front, _) = Client::connect(target, "South", dir.path()).await?;
    let mut back = horse_tests::join(&host, 82, "North").await?;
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
                name => panic!("unexpected player {name}"),
            };
            online.relocate([0.5, 116., z]);
            r.explorers.get_mut(id).unwrap().pack.items.belt[1] = Some(Stack {
                meta,
                ..Stack::one(351)
            });
        }
    })
    .await;
    let a = front.exchange(aim(false, 0, Command::Use)).await?;
    let b = send(&mut back, aim(true, 0, Command::Use)).await?;
    assert_eq!(a.explorer.station, Station::Sign(BOARD));
    assert_eq!(b.explorer.station, Station::Sign(BOARD));
    assert!(!a.explorer.editing_back() && b.explorer.editing_back());
    let full = front.exchange(aim(false, 0, edit("ABCDEFGHIJK"))).await?;
    assert!(full.furnishings.signs[&BOARD][0].is_empty());
    front.exchange(aim(false, 0, edit("South"))).await?;
    send(&mut back, aim(true, 0, edit("North"))).await?;
    front.exchange(aim(false, 0, Command::Close)).await?;
    send(&mut back, aim(true, 0, Command::Close)).await?;
    let a = front.exchange(aim(false, 1, Command::Use)).await?;
    assert_eq!(a.explorer.pack.items.belt[1], None);
    let b = send(&mut back, aim(true, 1, Command::Use)).await?;
    assert_eq!(b.explorer.pack.items.belt[1], None);
    expect(&b);
    expect(&front.exchange(Input::default()).await?);
    drop((front, back));
    host.shutdown().await?;
    let resumed = start(config).await?;
    let mut saved = horse_tests::join(&resumed, 82, "North").await?;
    expect(&send(&mut saved, Input::default()).await?);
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
fn pours_waterlog_oak_signs_behind_a_clicked_face() {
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
            let mut life = Life::default();
            w.set(0, 116, -2, b);
            life.furnishings.signs.insert(SITE, Default::default());
            let mut actor = Explorer::default();
            actor.pack.items.belt[0] = Some(held);
            let result = life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
            assert_eq!(result.changed, Some(SITE));
            assert_eq!(w.get(0, 116, -2), b.with_waterlogged(true));
            assert_eq!(actor.pack.items.belt[0], Some(Stack::one(325)));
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
    }
    Ok(())
}
