//! Verify the previous wire shape by consuming the exact payload. A newer
//! decoder accepting a prefix would mask an accidental protocol change.
use super::*;
use crate::{
    APIARY_PROTOCOL, COPPER_PROTOCOL, CORAL_PROTOCOL, ELIXIR_PROTOCOL, FISH_PROTOCOL,
    GARDEN_PROTOCOL, GLOW_SQUID_PROTOCOL, HOPPER_PROTOCOL, INSCRIPTION_PROTOCOL, JOINERY_PROTOCOL,
    QUARRY_PROTOCOL, Request, STAND_PROTOCOL, SWITCH_PROTOCOL, TIMBER_PROTOCOL, WALL_PROTOCOL,
    client::{Client, Target},
    host::{Config, RunningHost},
};
use futures_util::{SinkExt, StreamExt};
use rustcraft_survival::{
    ItemSet, Stack,
    alchemy::{Dose, Effect},
    fish::{Fish, Pattern, Tropical},
    life::Body,
};
use rustcraft_voxel::Block;
use tokio_tungstenite::tungstenite::Message;

const FEET: [f32; 3] = [0.5, 116., 2.5];

async fn sample(web: &mut browser::Browser, fish: bool) -> Result<Frame> {
    web.send(Message::Binary(
        postcard::to_allocvec(&Request {
            input: Input::default(),
            chat: None,
        })?
        .into(),
    ))
    .await?;
    let bytes = web
        .next()
        .await
        .context("missing aquatic frame")??
        .into_data();
    if fish {
        let (tuple, tail) = postcard::take_from_bytes(&bytes)?;
        assert!(tail.is_empty());
        Frame::with_fish(tuple).context("invalid aquatic frame")
    } else {
        let (tuple, tail) = postcard::take_from_bytes(&bytes)?;
        assert!(tail.is_empty());
        Frame::with_horses(tuple).context("invalid prior frame")
    }
}

fn observe(frame: &Frame, fish: Fish) -> u64 {
    let matches = frame
        .entities
        .iter()
        .filter(|e| frame.fish.animal(e) == Some(fish))
        .collect::<Vec<_>>();
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].health, 2);
    matches[0].id
}

#[test]
fn aquatic_handshake_preserves_all_wall_variants_and_prior_item_tiers() {
    use crate::{CUTTER_PROTOCOL, EQUESTRIAN_PROTOCOL, SHAPE_PROTOCOL, wire::item_set};
    assert_eq!(FISH_PROTOCOL, WALL_PROTOCOL | (1 << 21));
    for (wire, set) in [
        (APIARY_PROTOCOL, ItemSet::Chest),
        (COPPER_PROTOCOL, ItemSet::Copper),
        (CORAL_PROTOCOL, ItemSet::Coral),
        (GLOW_SQUID_PROTOCOL, ItemSet::GlowSquid),
        (INSCRIPTION_PROTOCOL, ItemSet::Inscriptions),
        (HOPPER_PROTOCOL, ItemSet::Hoppers),
        (GARDEN_PROTOCOL, ItemSet::Garden),
        (SWITCH_PROTOCOL, ItemSet::Switches),
        (STAND_PROTOCOL, ItemSet::Stillroom),
        (JOINERY_PROTOCOL, ItemSet::Joinery),
        (ELIXIR_PROTOCOL, ItemSet::Elixirs),
        (QUARRY_PROTOCOL, ItemSet::Quarry),
        (TIMBER_PROTOCOL, ItemSet::Timber),
        (FISH_PROTOCOL, ItemSet::Fish),
        (WALL_PROTOCOL, ItemSet::Walls),
        (CUTTER_PROTOCOL, ItemSet::Cutters),
        (EQUESTRIAN_PROTOCOL, ItemSet::Horses),
        (SHAPE_PROTOCOL, ItemSet::Shapes),
    ] {
        assert_eq!(item_set(wire), set);
        assert_eq!(
            set.supports_inscriptions(),
            matches!(
                wire,
                INSCRIPTION_PROTOCOL
                    | GLOW_SQUID_PROTOCOL
                    | CORAL_PROTOCOL
                    | COPPER_PROTOCOL
                    | APIARY_PROTOCOL
            )
        );
        assert_eq!(
            set.supports_inscriptions(),
            crate::supports_inscriptions(wire)
        );
        assert_eq!(crate::supports_horses(wire), set.supports_horses());
        assert!(crate::supports_emeralds(wire));
        assert_eq!(
            crate::supports_elixirs(wire),
            matches!(
                wire,
                ELIXIR_PROTOCOL
                    | JOINERY_PROTOCOL
                    | STAND_PROTOCOL
                    | SWITCH_PROTOCOL
                    | GARDEN_PROTOCOL
                    | HOPPER_PROTOCOL
                    | INSCRIPTION_PROTOCOL
                    | GLOW_SQUID_PROTOCOL
                    | CORAL_PROTOCOL
                    | COPPER_PROTOCOL
                    | APIARY_PROTOCOL
            )
        );
        assert_eq!(set.supports_elixirs(), crate::supports_elixirs(wire));
        assert_eq!(
            set.supports_joinery(),
            matches!(
                wire,
                JOINERY_PROTOCOL
                    | STAND_PROTOCOL
                    | SWITCH_PROTOCOL
                    | GARDEN_PROTOCOL
                    | HOPPER_PROTOCOL
                    | INSCRIPTION_PROTOCOL
                    | GLOW_SQUID_PROTOCOL
                    | CORAL_PROTOCOL
                    | COPPER_PROTOCOL
                    | APIARY_PROTOCOL
            )
        );
        assert_eq!(
            set.supports_stands(),
            matches!(
                wire,
                STAND_PROTOCOL
                    | SWITCH_PROTOCOL
                    | GARDEN_PROTOCOL
                    | HOPPER_PROTOCOL
                    | INSCRIPTION_PROTOCOL
                    | GLOW_SQUID_PROTOCOL
                    | CORAL_PROTOCOL
                    | COPPER_PROTOCOL
                    | APIARY_PROTOCOL
            )
        );
        assert_eq!(set.supports_stands(), crate::supports_stands(wire));
        assert_eq!(
            set.supports_switches(),
            matches!(
                wire,
                SWITCH_PROTOCOL
                    | GARDEN_PROTOCOL
                    | HOPPER_PROTOCOL
                    | INSCRIPTION_PROTOCOL
                    | GLOW_SQUID_PROTOCOL
                    | CORAL_PROTOCOL
                    | COPPER_PROTOCOL
                    | APIARY_PROTOCOL
            )
        );
        assert_eq!(
            set.supports_gardens(),
            matches!(
                wire,
                GARDEN_PROTOCOL
                    | HOPPER_PROTOCOL
                    | INSCRIPTION_PROTOCOL
                    | GLOW_SQUID_PROTOCOL
                    | CORAL_PROTOCOL
                    | COPPER_PROTOCOL
                    | APIARY_PROTOCOL
            )
        );
        assert_eq!(
            set.supports_hoppers(),
            matches!(
                wire,
                HOPPER_PROTOCOL
                    | INSCRIPTION_PROTOCOL
                    | GLOW_SQUID_PROTOCOL
                    | CORAL_PROTOCOL
                    | COPPER_PROTOCOL
                    | APIARY_PROTOCOL
            )
        );
        assert_eq!(
            set.supports_glow_squid(),
            matches!(
                wire,
                GLOW_SQUID_PROTOCOL | CORAL_PROTOCOL | COPPER_PROTOCOL | APIARY_PROTOCOL
            )
        );
        assert_eq!(
            set.supports_corals(),
            matches!(wire, CORAL_PROTOCOL | COPPER_PROTOCOL | APIARY_PROTOCOL)
        );
        assert_eq!(
            set.supports_copper(),
            matches!(wire, COPPER_PROTOCOL | APIARY_PROTOCOL)
        );
        assert_eq!(set.supports_apiary(), wire == APIARY_PROTOCOL);
        assert_eq!(
            crate::supports_quarry(wire),
            matches!(
                wire,
                QUARRY_PROTOCOL
                    | ELIXIR_PROTOCOL
                    | JOINERY_PROTOCOL
                    | STAND_PROTOCOL
                    | SWITCH_PROTOCOL
                    | GARDEN_PROTOCOL
                    | HOPPER_PROTOCOL
                    | INSCRIPTION_PROTOCOL
                    | GLOW_SQUID_PROTOCOL
                    | CORAL_PROTOCOL
                    | COPPER_PROTOCOL
                    | APIARY_PROTOCOL
            )
        );
        assert_eq!(
            set.supports_timber(),
            matches!(
                wire,
                TIMBER_PROTOCOL
                    | QUARRY_PROTOCOL
                    | ELIXIR_PROTOCOL
                    | JOINERY_PROTOCOL
                    | STAND_PROTOCOL
                    | SWITCH_PROTOCOL
                    | GARDEN_PROTOCOL
                    | HOPPER_PROTOCOL
                    | INSCRIPTION_PROTOCOL
                    | GLOW_SQUID_PROTOCOL
                    | CORAL_PROTOCOL
                    | COPPER_PROTOCOL
                    | APIARY_PROTOCOL
            )
        );
        for stack in rustcraft_survival::creative::search("")
            .map(|(_, s, _)| s)
            .filter(|s| {
                s.apiary_item()
                    || s.is_coral()
                    || s.copper_item()
                    || s.glow_squid_item()
                    || s.is_inscription_addition()
                    || s.is_switch_addition()
                    || s.is_garden()
                    || s.is_hopper_item()
                    || s.is_joinery()
                    || s.elixir_item()
                    || s.is_quarry()
                    || s.timber_item()
            })
        {
            assert_eq!(
                set.allows(stack),
                if stack.apiary_item() {
                    set.supports_apiary()
                } else if stack.is_coral() {
                    set.supports_corals()
                } else if stack.copper_item() {
                    set.supports_copper()
                } else if stack.glow_squid_item() {
                    set.supports_glow_squid()
                } else if stack.is_inscription_addition() {
                    set.supports_inscriptions()
                } else if stack.is_hopper_item() {
                    set.supports_hoppers()
                } else if stack.is_garden() {
                    set.supports_gardens()
                } else if stack.is_switch_addition() {
                    set.supports_switches()
                } else if stack.is_joinery() {
                    set.supports_joinery()
                } else if stack.elixir_item() {
                    set.supports_elixirs()
                } else if stack.is_quarry() {
                    crate::supports_quarry(wire)
                } else {
                    set.supports_timber()
                },
                "{stack:?}"
            );
        }
        assert_eq!(
            set.supports_fish(),
            matches!(
                wire,
                FISH_PROTOCOL
                    | TIMBER_PROTOCOL
                    | QUARRY_PROTOCOL
                    | ELIXIR_PROTOCOL
                    | JOINERY_PROTOCOL
                    | STAND_PROTOCOL
                    | SWITCH_PROTOCOL
                    | GARDEN_PROTOCOL
                    | HOPPER_PROTOCOL
                    | INSCRIPTION_PROTOCOL
                    | GLOW_SQUID_PROTOCOL
                    | CORAL_PROTOCOL
                    | COPPER_PROTOCOL
                    | APIARY_PROTOCOL
            )
        );
        for meta in 0..=8 {
            let wall = Stack {
                id: 150,
                meta,
                count: 1,
            };
            assert!(wall.valid());
            assert_eq!(
                set.allows(wall),
                matches!(
                    set,
                    ItemSet::Walls
                        | ItemSet::Fish
                        | ItemSet::Timber
                        | ItemSet::Quarry
                        | ItemSet::Elixirs
                        | ItemSet::Joinery
                        | ItemSet::Stillroom
                        | ItemSet::Switches
                        | ItemSet::Garden
                        | ItemSet::Hoppers
                        | ItemSet::Inscriptions
                        | ItemSet::GlowSquid
                        | ItemSet::Coral
                        | ItemSet::Copper
                        | ItemSet::Chest
                        | ItemSet::Current
                )
            );
        }
        assert_eq!(
            set.allows(Stack::one(149)),
            matches!(
                set,
                ItemSet::Cutters
                    | ItemSet::Walls
                    | ItemSet::Fish
                    | ItemSet::Timber
                    | ItemSet::Quarry
                    | ItemSet::Elixirs
                    | ItemSet::Joinery
                    | ItemSet::Stillroom
                    | ItemSet::Switches
                    | ItemSet::Garden
                    | ItemSet::Hoppers
                    | ItemSet::Inscriptions
                    | ItemSet::GlowSquid
                    | ItemSet::Coral
                    | ItemSet::Copper
                    | ItemSet::Chest
                    | ItemSet::Current
            )
        );
        for stack in rustcraft_survival::creative::search("")
            .map(|(_, s, _)| s)
            .filter(|s| s.fish_item())
        {
            assert_eq!(
                set.allows(stack),
                matches!(
                    wire,
                    FISH_PROTOCOL
                        | TIMBER_PROTOCOL
                        | QUARRY_PROTOCOL
                        | ELIXIR_PROTOCOL
                        | JOINERY_PROTOCOL
                        | STAND_PROTOCOL
                        | SWITCH_PROTOCOL
                        | GARDEN_PROTOCOL
                        | HOPPER_PROTOCOL
                        | INSCRIPTION_PROTOCOL
                        | GLOW_SQUID_PROTOCOL
                        | CORAL_PROTOCOL
                        | COPPER_PROTOCOL
                        | APIARY_PROTOCOL
                ),
                "{stack:?}"
            );
        }
    }
}

#[tokio::test]
async fn aquatic_quic_and_web_players_share_a_bucket_without_leaking_appended_enums() -> Result<()>
{
    assert_eq!(crate::previous_protocol(FISH_PROTOCOL), Some(WALL_PROTOCOL));
    let root = tempfile::tempdir()?;
    let map = root.path().join("fishing.rcworld");
    World::with_generator(79, rustcraft_voxel::Generator::MasonVillages).save(&map)?;
    let config = Config {
        bind: "127.0.0.1:0".parse()?,
        advertised: None,
        directory: None,
        seed: "79".into(),
        folder: root.path().join("shoal"),
        import: Some(map),
        capacity: 4,
        code: String::new(),
        name: "Shoal".into(),
        lan: false,
    };
    let start = |config| {
        RunningHost::start_with_web(
            config,
            Default::default(),
            true,
            Default::default(),
            Some("127.0.0.1:0".parse().unwrap()),
        )
    };
    let host = start(config.clone()).await?;
    let (mut angler, _) = Client::connect(
        Target::direct(host.address, String::new()),
        "Angler",
        root.path(),
    )
    .await?;
    let mut guest = horse_tests::join(&host, 43, "Diver", FISH_PROTOCOL).await?;
    let mut old = horse_tests::join(&host, 44, "Old", WALL_PROTOCOL).await?;
    let fish = Fish::Tropical(Tropical::new(Pattern::Betty, 15, 12).unwrap());
    let bucket = fish.bucket(2).unwrap();
    host.with_realm(|r| {
        let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
        let (w, l) = (&mut layer.world, &mut layer.life);
        l.rules.spawn_monsters = false;
        l.rules.spawn_animals = false;
        for x in -5..=5 {
            for z in -5..=5 {
                w.set(x, 115, z, Block::Stone);
                for y in 116..=120 {
                    w.set(x, y, z, Block::Air);
                }
            }
        }
        // Both connected generations understand a wet or dry wall. Earlier
        // cutter peers must still be refused when the world contains one.
        w.set(4, 116, 4, Block::BrickWall);
        for (id, p) in &mut r.online {
            p.relocate(if p.name == "Angler" {
                FEET
            } else {
                [3.5, 116., 2.5]
            });
            let actor = r.explorers.get_mut(id).unwrap();
            actor.reset_fall();
            if p.name == "Angler" {
                actor.pack.items.belt[0] = Some(bucket);
                actor.pack.items.belt[1] = Some(Stack::one(326));
            } else if p.name == "Old" {
                for effect in [Effect::Nausea, Effect::WaterBreathing] {
                    actor.gear.effects.push(Dose {
                        effect,
                        ticks: 1200,
                        amplifier: 0,
                        splash: false,
                    });
                }
            }
        }
        let old_key = r.online.iter().find(|(_, p)| p.name == "Old").unwrap().0;
        assert!(r.check_legacy(old_key, ItemSet::Walls).is_ok());
        assert!(r.check_legacy(old_key, ItemSet::Cutters).is_err());
        let key = r.online.iter().find(|(_, p)| p.name == "Angler").unwrap().0;
        assert!(r.check_legacy(key, ItemSet::Walls).is_err());
        assert!(r.check_legacy(key, ItemSet::Current).is_ok());
    })
    .await;
    let pour = |slot| Input {
        command: Some(Command::Use),
        slot,
        pitch: -0.64,
        ..Default::default()
    };
    let frame = angler.exchange(pour(0)).await?;
    assert_eq!(frame.explorer.pack.items.belt[0], Some(Stack::one(325)));
    let original = observe(&frame, fish);
    let seen = sample(&mut guest, true).await?;
    let seen = seen.with_protocol(FISH_PROTOCOL);
    assert_eq!(seen.explorer.item_set, ItemSet::Fish);
    assert_eq!(observe(&seen, fish), original);
    let legacy = sample(&mut old, false).await?.with_protocol(WALL_PROTOCOL);
    assert_eq!(legacy.explorer.item_set, ItemSet::Walls);
    assert!(legacy.explorer.gear.effects.is_empty());
    assert!(
        !legacy
            .entities
            .iter()
            .any(|e| matches!(e.body,Body::Creature(k) if k.fish()))
    );
    assert!(host.console("give Old 518 1").await.is_err());
    // Align the active fish with the player's crosshair after the two
    // client exchanges above. The school can move between samples.
    host.with_realm(|r| {
        let l = &mut r.layers.get_mut(&Dimension::Overworld).unwrap().life;
        l.entities.iter_mut().find(|e| e.id == original).unwrap().at = [0.5, 116., 0.5];
    })
    .await;
    let captured = angler.exchange(pour(1)).await?;
    assert_eq!(captured.explorer.pack.items.belt[1], Some(bucket));
    assert!(sample(&mut guest, true).await?.fish.patterns.is_empty());
    let released = angler.exchange(pour(1)).await?;
    let next = observe(&released, fish);
    assert_ne!(original, next);
    drop((guest, old, angler));
    host.shutdown().await?;
    let host = start(config).await?;
    let (mut angler, _) = Client::connect(
        Target::direct(host.address, String::new()),
        "Angler",
        root.path(),
    )
    .await?;
    let loaded = angler.exchange(Input::default()).await?;
    assert_eq!(observe(&loaded, fish), next);
    drop(angler);
    host.shutdown().await
}
