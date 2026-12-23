use super::*;
use rustcraft_survival::life::Body;
use rustcraft_voxel::{Block, vehicles::VehicleKind};

const A: Id = [31; 32];
const B: Id = [32; 32];
const PAD: [i32; 3] = [15, 116, 0];

struct Client {
    id: Id,
    view: Baseline,
    world: World,
}

impl Client {
    fn join(game: &mut Realm, id: Id, name: &str) -> Result<Self> {
        let (arrival, view) = game.join(id, name.into(), 2)?;
        Ok(Self {
            id,
            view,
            world: World::with_generator(arrival.seed, arrival.generator),
        })
    }

    fn read(&mut self, game: &Realm) -> Result<Frame> {
        let packet = postcard::to_allocvec(&game.frame(&self.id, &mut self.view)?)?;
        let frame: Frame = postcard::from_bytes(&packet)?;
        for p in &frame.patches {
            let edits = p
                .cells
                .iter()
                .map(|&(i, b)| (i, Block::from_state_id(b).unwrap()))
                .collect::<Vec<_>>();
            assert!(self.world.apply_edits(ChunkPos { x: p.x, z: p.z }, &edits));
        }
        Ok(frame)
    }

    fn check(&mut self, block: Block, high: bool) {
        assert_eq!(self.world.get(15, 116, 0), block);
        assert_eq!(
            self.world.get(15, 116, 1),
            if high {
                Block::LitWire
            } else {
                Block::RedstoneWire
            }
        );
    }
}

fn arena(game: &mut Realm, sensor: Block) -> Result<[Client; 2]> {
    let clients = [
        Client::join(game, A, "Walker")?,
        Client::join(game, B, "Partner")?,
    ];
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    for x in 12..=17 {
        for z in -1..=4 {
            layer.world.set(x, 115, z, Block::Stone);
        }
    }
    for (at, b) in [
        (PAD, sensor),
        ([16, 116, 0], Block::Stone),
        ([15, 116, 1], Block::RedstoneWire),
        ([15, 116, -1], Block::NoteBlock),
    ] {
        layer.life.change(&mut layer.world, at, b);
        layer
            .life
            .machines
            .edit(&mut layer.world, at, [1., 0., 0.], [0, -1, 0]);
    }
    Ok(clients)
}

#[test]
fn walking_against_a_wall_then_jumping_on_the_deadline_allows_a_partner_to_take_over() -> Result<()>
{
    for handoff in [false, true] {
        let dir = tempfile::tempdir()?;
        let mut game = Realm::open(dir.path(), "7326", None)?;
        let mut clients = arena(&mut game, Block::StonePlate)?;
        game.online
            .get_mut(&A)
            .unwrap()
            .player
            .relocate([14.5, 116., 0.5]);
        game.online
            .get_mut(&B)
            .unwrap()
            .player
            .relocate([14.89, 116., 1.5]);
        for t in 1..=43 {
            // A clips against the wall. At the deadline A jumps away
            // and B can just reach the opposite corner of the same plate.
            let dx = match t {
                1..=21 => 1,
                22..=29 => -1,
                _ => 0,
            };
            let dz = match (handoff, t) {
                (true, 21..=22) => 1,
                (true, 23..=24) => -1,
                _ => 0,
            };
            game.input(
                &A,
                Input {
                    movement: [dx, 0],
                    jump: t == 22,
                    ..Default::default()
                },
            )?;
            game.input(
                &B,
                Input {
                    movement: [0, dz],
                    ..Default::default()
                },
            )?;
            game.step();
            let feet = game.online[&A].player.feet;
            match t {
                2 => assert!(feet[0] < 15.),
                21 => assert!((15.6..15.72).contains(&feet[0])),
                22 => assert!(feet[1] > 116.25 && feet[1] < 117.),
                _ => {}
            }
            let high = (2..22).contains(&t) || handoff && (22..42).contains(&t);
            for client in &mut clients {
                let frame = client.read(&game)?;
                let walker = if client.id == A {
                    frame.player.feet
                } else {
                    frame.peers[0].feet
                };
                assert_eq!(walker, feet);
                assert_eq!(frame.notes.len(), usize::from((2..12).contains(&t)));
                client.check(
                    if high {
                        Block::DownStonePlate
                    } else {
                        Block::StonePlate
                    },
                    high,
                );
            }
        }
    }
    Ok(())
}

#[test]
fn a_detector_stays_occupied_while_both_players_are_away_and_the_server_restarts() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "7326", None)?;
    let mut clients = arena(&mut game, Block::DetectorRail)?;
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    let id = layer
        .life
        .fleet
        .launch(&mut layer.world, VehicleKind::ChestCart, PAD, [1., 0., 0.])
        .unwrap();
    for x in 174..=176 {
        for z in 2..=3 {
            layer.world.set(x, 115, z, Block::Stone);
        }
    }
    for tick in 1..=61 {
        if tick == 21 {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "7326", None)?;
            clients = [
                Client::join(&mut game, A, "Walker")?,
                Client::join(&mut game, B, "Partner")?,
            ];
        }
        let away = (2..=42).contains(&tick);
        if matches!(tick, 1 | 2 | 43) {
            for (who, z) in [(A, 2.5), (B, 3.5)] {
                game.online.get_mut(&who).unwrap().player.relocate([
                    if away { 175.5 } else { 15.5 },
                    116.,
                    z,
                ]);
            }
        }
        if tick == 44 {
            let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
            assert!(!layer.life.fleet.break_vehicle(id).is_empty());
        }
        game.step();
        let layer = &game.layers[&Dimension::Overworld];
        assert_eq!(layer.life.machines.signal(PAD) > 0, tick < 61);
        if tick == 20 {
            assert!(layer.world.loaded(ChunkPos::at(15, 0)).is_none());
        }
        for client in &mut clients {
            let frame = client.read(&game)?;
            assert_eq!(frame.notes.len(), usize::from(tick == 1));
            let cart = frame
                .entities
                .iter()
                .any(|e| matches!(e.body, Body::Vehicle(VehicleKind::ChestCart, _)));
            assert_eq!(cart, !away && tick < 44);
            if !away {
                let block = if tick < 61 {
                    Block::ActiveDetectorRail
                } else {
                    Block::DetectorRail
                };
                client.check(block, tick < 61);
            }
        }
    }
    Ok(())
}
