use super::*;
use rustcraft_survival::{
    Stack,
    life::{Aim, Command, Ride, horses::SEAT},
    progress::Mode,
};

/// Drive the same world ticks and visible copies that feed the client.
/// Capture the desktop queue without opening an output device.
struct Listener {
    audio: Audio,
    rx: mpsc::Receiver<Tone>,
}

impl Listener {
    fn new() -> Self {
        let (tx, rx) = mpsc::sync_channel(8);
        Self {
            audio: Audio {
                tx: Some(tx),
                ..Default::default()
            },
            rx,
        }
    }

    fn hear(&mut self, life: &Life, player: &Player, gain: f32) -> Option<Sound> {
        let view = life.visible(player.feet);
        assert_eq!(view.len(), 1);
        let village = VillageView::default();
        self.audio.listener_yaw(player.yaw);
        let frame =
            |audio: &mut Audio| audio.wildlife(&view, life.time, player.feet, gain, &village);
        frame(&mut self.audio);
        let first = self.rx.try_recv().ok();
        frame(&mut self.audio);
        assert!(self.rx.try_recv().is_err(), "repeated frame echoed");
        let tone = first?;
        let (Cue::Wildlife(voice) | Cue::Positioned(voice, _)) = tone.cue else {
            panic!("unexpected cue")
        };
        assert!(matches!(view[0].body, Body::Creature(k) | Body::Young(k) if k == voice.kind));
        let samples = crate::audio::render(tone);
        assert!(samples.iter().all(|s| s.is_finite()));
        assert!(samples.iter().any(|s| s.abs() > 0.0001));
        Some(voice.sound)
    }
}

fn yard(seed: u64, kind: Creature) -> (World, Life, Explorer, Player) {
    let mut world = World::new(seed);
    for x in 3..=13 {
        for z in 2..=12 {
            world.set(x, 115, z, Block::Stone);
            for y in 116..=119 {
                world.set(x, y, z, Block::Air);
            }
        }
    }
    let mut life = Life::default();
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    life.set_world_time(6000);
    life.entity(
        [8.5, 116., 6.5],
        Body::Creature(kind),
        if kind == Horse { 15 } else { 3 },
    );
    let mut actor = Explorer::default();
    actor.owner = 42;
    let mut player = Player::new(seed);
    player.feet = [8.5, 116., 8.5];
    player.yaw = 0.;
    (world, life, actor, player)
}

#[test]
fn hoofbeats_follow_saddled_strides_even_on_alternate_frames() {
    for saddled in [false, true] {
        let (mut world, mut life, mut rider, mut player) = yard(63, Horse);
        let mut aim = Aim {
            feet: player.feet,
            direction: [0., -0.28, -0.96],
            slot: 0,
            hit: None,
            can_place: true,
        };
        rider.pack.items.belt[0] = Some(Stack {
            count: 10,
            ..Stack::one(322)
        });
        for _ in 0..10 {
            life.act(&mut world, &mut rider, aim, false, Some(Command::Use));
        }
        assert!(rider.pack.items.belt[0].is_none());
        aim.feet = life
            .act(&mut world, &mut rider, aim, false, Some(Command::Use))
            .teleport
            .unwrap();
        let tame = |life: &Life, rider: &Explorer, feet| {
            life.horse_view(feet, &life.visible(feet), rider, [])
                .animal(1)
                .unwrap()
                .tame
        };
        for _ in 0..600 {
            life.tick(&mut world, &[aim.feet]);
            aim.feet = life
                .act(&mut world, &mut rider, aim, false, None)
                .teleport
                .unwrap();
            if tame(&life, &rider, aim.feet) {
                break;
            }
        }
        assert!(tame(&life, &rider, aim.feet));
        life.depart(&mut rider, aim.feet);
        // Line up the two runs on the same straight stretch after training.
        life.entities[0].at = [8.5, 116., 10.5];
        aim.feet = [8.5, 116., 12.5];
        if saddled {
            rider.pack.items.belt[0] = Some(Stack::one(329));
            life.act(&mut world, &mut rider, aim, false, Some(Command::Use));
            assert!(rider.pack.items.belt[0].is_none());
        }
        player.feet = life
            .act(&mut world, &mut rider, aim, false, Some(Command::Use))
            .teleport
            .unwrap();
        assert_eq!(rider.mount, Some(Ride::Horse(1)));
        let mut nearby = Listener::new();
        let mut sparse = Listener::new();
        for t in 0..=16 {
            if t > 0 {
                life.control_horse(&rider, &player, Some(([0., 1.], false)));
                life.tick_players(&mut world, [(&rider, &player)]);
                aim.feet = player.feet;
                player.feet = life
                    .act(&mut world, &mut rider, aim, false, None)
                    .teleport
                    .unwrap();
            }
            let [x, y, z] = life.entities[0].at;
            assert_eq!(player.feet, [x, y + SEAT, z]);
            let expected = (saddled && matches!(t, 4 | 12)).then_some(Sound::Motion);
            assert_eq!(nearby.hear(&life, &player, 1.), expected, "step {t}");
            if t % 2 == 0 {
                assert_eq!(sparse.hear(&life, &player, 1.), expected, "sparse step {t}");
            }
        }
        assert_eq!(player.feet[2] < 5., saddled);
    }
}

#[test]
fn fish_sound_on_land_impulses_and_swim_silently() {
    for kind in [Cod, Salmon, TropicalFish, Pufferfish] {
        for wet in [false, true] {
            let (mut world, mut life, mut actor, player) = yard(831, kind);
            actor.mode = Mode::Creative;
            if wet {
                for x in 4..13 {
                    for z in 3..12 {
                        world.set(x, 116, z, Block::Water);
                    }
                }
            }
            let mut nearby = Listener::new();
            assert_eq!(nearby.hear(&life, &player, 1.), None);
            for t in 1..=42 {
                let before = life.entities[0].at;
                life.tick_players(&mut world, [(&actor, &player)]);
                let flop = !wet && t % 10 == 1;
                assert_eq!(life.entities[0].at[1] - before[1] > 0.35, flop);
                assert_eq!(
                    nearby.hear(&life, &player, 1.),
                    flop.then_some(Sound::Motion),
                    "{kind:?} t={t}"
                );
            }
            assert_ne!(life.entities[0].at[2], 6.5);
        }
    }
}

#[test]
fn pufferfish_calls_follow_danger_and_recovery_without_replaying_a_muted_stage() {
    for creative in [false, true] {
        let (mut world, mut life, mut actor, mut player) = yard(831, Pufferfish);
        if creative {
            actor.mode = Mode::Creative;
        }
        for (x, z) in [(7, 6), (9, 6), (8, 5), (8, 7)] {
            world.set(x, 116, z, Block::Stone);
        }
        world.set(8, 116, 6, Block::Water);
        let mut nearby = Listener::new();
        let mut muted = Listener::new();
        for t in 0..=158 {
            if t == 50 {
                player.feet[2] = 12.5;
            }
            let expected = match t {
                2 | 42 if !creative => Some(Sound::Inflate),
                113 | 153 if !creative => Some(Sound::Deflate),
                _ => None,
            };
            assert_eq!(nearby.hear(&life, &player, 1.), expected, "t={t}");
            let silent = t == 2;
            assert_eq!(
                muted.hear(&life, &player, if silent { 0. } else { 1. }),
                expected.filter(|_| !silent)
            );
            if t == 40 {
                nearby.audio.reset_wildlife();
                assert_eq!(nearby.hear(&life, &player, 1.), None);
            }
            life.tick_players(&mut world, [(&actor, &player)]);
        }
    }
}

#[test]
fn the_pillow_silences_a_call_without_losing_the_resident() {
    for body in [Body::Creature(Villager), Body::Young(Villager)] {
        let (mut world, mut life, _, player) = yard(7, Villager);
        life.rules.advance_time = false;
        life.set_world_time(15000);
        life.time = 99;
        life.entities[0].body = body;
        life.entities[0].at[2] = 5.5;
        life.entities[0].health = 20;
        world.set(8, 116, 6, Block::BedHeadNorth);
        world.set(8, 116, 7, Block::BedFootNorth);
        life.tick(&mut world, &[player.feet]);
        let mut sleeper = life.visible(player.feet).pop().unwrap();
        assert!(sleeper.villager_sleeping());
        let mut nearby = Listener::new();
        // The first call for this resident falls at tick 256. The same
        // listener history follows a wake just before the scheduled call.
        let mut awake = Listener::new();
        for _ in 100..255 {
            assert_eq!(nearby.hear(&life, &player, 1.), None);
            assert_eq!(awake.hear(&life, &player, 1.), None);
            life.tick(&mut world, &[player.feet]);
        }
        let mut day = life.clone();
        day.set_world_time(5000);
        day.tick(&mut world, &[player.feet]);
        life.tick(&mut world, &[player.feet]);
        assert!(!day.visible(player.feet)[0].villager_sleeping());
        assert_eq!(awake.hear(&day, &player, 1.), Some(Sound::Idle));
        assert_eq!(nearby.hear(&life, &player, 1.), None);
        assert!(life.visible(player.feet)[0].villager_sleeping());
        nearby.audio.reset_wildlife();
        assert_eq!(nearby.hear(&life, &player, 1.), None);

        // Sparse snapshots can report damage before the next wake update.
        sleeper.at = [0.; 3];
        let mut scene = Nearby::default();
        assert!(listen(&mut scene, &sleeper, 0).is_none());
        sleeper.health -= 1;
        assert_eq!(listen(&mut scene, &sleeper, 1).unwrap().sound, Sound::Hurt);
        sleeper.health = 0;
        assert_eq!(listen(&mut scene, &sleeper, 8).unwrap().sound, Sound::Lost);
        assert!(
            scene
                .sample(&[], 9, [0.; 3], 1., &VillageView::default())
                .is_none()
        );
        assert!(scene.residents.is_empty());
        sleeper.health = 20;
        assert!(listen(&mut scene, &sleeper, 10).is_none());
    }
}
