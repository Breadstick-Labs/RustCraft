use super::*;
use crate::realm::{Dimension, Layer};
use rustcraft_survival::{
    Stack,
    life::{Body, Creature},
};
use rustcraft_voxel::{Block, World, player::Player};

fn scene() -> (Layer, Player) {
    let world = World::new(64);
    let mut player = Player::new(64);
    player.feet = [0.5, 116., 0.5];
    player.yaw = 0.;
    player.pitch = 0.;
    (Layer::new(world, Life::default()), player)
}

#[test]
fn behind_a_wall_behind_the_camera_and_out_of_range_are_indistinguishable_from_absent() {
    let (mut layer, player) = scene();
    for x in -3..=3 {
        for y in 114..=120 {
            layer.world.set(x, y, -2, Block::Stone);
        }
    }
    let expected = sight::view(&mut layer, &player, std::iter::empty(), None);
    assert_eq!(expected["crosshair"]["name"], "Stone");
    layer.world.set(0, 117, -2, Block::InfestedStone);
    layer.world.set(0, 117, -3, Block::DiamondOre);
    layer.world.set(1, 117, -3, Block::StandingSign);
    layer.life.furnishings.signs.insert(
        [1, 117, -3],
        ["secret".into(), String::new(), String::new(), String::new()],
    );
    layer
        .life
        .entity([0.5, 116., -3.5], Body::Creature(Creature::Creeper), 20);
    layer.life.drop_stack([0.5, 116., 3.], Stack::one(264));
    let mut peer = player;
    for feet in [[0.5, 116., -4.], [0.5, 116., 2.], [10., 116., -1.]] {
        peer.feet = feet;
        assert_eq!(
            sight::view(&mut layer, &player, [&peer].into_iter(), None),
            expected
        );
    }
    let (mut empty, player) = scene();
    let base = sight::view(&mut empty, &player, std::iter::empty(), None);
    peer.feet = [0.5, 116., -19.];
    empty.world.set(0, 117, -20, Block::DiamondOre);
    assert_eq!(
        sight::view(&mut empty, &player, [&peer].into_iter(), None),
        base
    );
}

#[test]
fn visible_entities_are_relative_and_reveal_no_identity_or_health() {
    let (mut layer, player) = scene();
    let mut peer = player;
    peer.feet = [2.5, 116., -3.5];
    layer
        .life
        .entity([-1.5, 116., -3.5], Body::Creature(Creature::Sheep), 7);
    let view = sight::view(&mut layer, &player, [&peer].into_iter(), None);
    let figures = view["sightings"].as_array().unwrap();
    assert_eq!(figures.len(), 2);
    let peer = figures.iter().find(|v| v["name"] == "Player").unwrap();
    assert!(peer["turn"].as_i64().unwrap() > 0);
    let sheep = figures.iter().find(|v| v["name"] == "Sheep").unwrap();
    assert!(sheep["turn"].as_i64().unwrap() < 0);
    for figure in figures {
        assert!(
            figure
                .as_object()
                .unwrap()
                .keys()
                .all(|k| matches!(k.as_str(), "name" | "turn" | "tilt" | "range"))
        );
    }
}

#[test]
fn sight_follows_partial_shapes_but_never_picks_through_an_occluder() {
    let (mut layer, mut player) = scene();
    layer.world.set(0, 117, -2, Block::Slab);
    layer.world.set(0, 117, -4, Block::Log);
    let see = |layer: &mut Layer, p: &Player| {
        sight::view(layer, p, std::iter::empty(), None)["crosshair"].clone()
    };
    assert_eq!(see(&mut layer, &player)["name"], "Log");
    player.feet[1] -= 0.25;
    assert_eq!(see(&mut layer, &player)["name"], "Slab");
    layer.world.set(0, 117, -2, Block::Water);
    assert_eq!(see(&mut layer, &player)["name"], "Water");
    assert_eq!(see(&mut layer, &player)["reachable"], false);
    let bucket = sight::view(
        &mut layer,
        &player,
        std::iter::empty(),
        Some(Stack::one(325)),
    );
    assert_eq!(bucket["crosshair"]["reachable"], true);
    layer.world.set(0, 117, 0, Block::Stone);
    assert_eq!(see(&mut layer, &player)["name"], "Stone");
}

#[test]
fn agent_repeats_and_release_follow_the_press_even_after_a_pickup() -> Result<()> {
    let root = tempfile::tempdir()?;
    let mut realm = Realm::open(root.path(), "64", None)?;
    let id = [5; 32];
    realm.join(id, "Oak".into(), 1)?;
    let action = Action {
        action: Verb::Use,
        ticks: Some(8),
        ..Default::default()
    };
    for (item, tick) in [(679, 1), (4, 4), (combat::SHIELD, 8)] {
        let actor = realm.explorers.get_mut(&id).unwrap();
        actor.interaction.hand = rustcraft_survival::life::Hand::Off;
        actor.gear.offhand = Some(Stack::one(item));
        actor.pack.items.belt[0] = Some(Stack::one(278));
        assert!(realm.agent_input(&id, &action, tick)?);
        let pending = &mut realm
            .online
            .get_mut(&id)
            .unwrap()
            .inbox
            .get_mut()
            .unwrap()
            .pending;
        let sample = pending.sample();
        if tick == action.ticks() {
            assert!(matches!(sample.command, Some(Command::ReleaseWeapon)));
        } else {
            assert!(matches!(sample.command, Some(Command::RepeatUse)));
        }
    }
    Ok(())
}

#[test]
fn agent_mines_the_same_light_or_wall_as_the_host() -> Result<()> {
    let root = tempfile::tempdir()?;
    let mut realm = Realm::open(root.path(), "64", None)?;
    let id = [6; 32];
    realm.join(id, "Pine".into(), 1)?;
    let (mut layer, player) = scene();
    layer.world.set(0, 117, -2, Block::light(9, false));
    layer.world.set(0, 117, -3, Block::Stone);
    realm.layers.insert(Dimension::Overworld, layer);
    realm.online.get_mut(&id).unwrap().player = player;
    let action = Action {
        action: Verb::Mine,
        ..Default::default()
    };
    for (main, expected) in [(278, -2), (4, -3)] {
        let actor = realm.explorers.get_mut(&id).unwrap();
        actor.gear.offhand = Some(Stack::one(4390));
        actor.pack.items.belt[player.slot] = Some(Stack::one(main));
        assert!(realm.agent_input(&id, &action, 0)?);
        let pending = &mut realm
            .online
            .get_mut(&id)
            .unwrap()
            .inbox
            .get_mut()
            .unwrap()
            .pending;
        assert!(matches!(pending.sample().edit, Some(Edit::Mine([0, 117, z])) if z == expected));
    }
    Ok(())
}

#[test]
fn signed_book_result_tracks_live_blanks_without_exposing_the_manuscript() {
    use rustcraft_survival::life::Aim;

    let (mut layer, player) = scene();
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = Some(Stack::one(386));
    actor.set_book_author("Private Author");
    let aim = Aim {
        feet: player.feet,
        direction: player.forward().to_array(),
        slot: 0,
        hit: None,
        can_place: false,
    };
    layer.life.act(
        &mut layer.world,
        &mut actor,
        aim,
        false,
        Some(Command::SignBook {
            slot: 0,
            expected: 0,
            revision: 0,
            title: ['B'; 15],
        }),
    );
    actor.pack.grid.slots[0] = actor.pack.items.belt[0].take();
    actor.pack.grid.slots[1] = Some(Stack::one(386));
    actor.pack.grid.slots[3] = Some(Stack::one(386));
    for station in [Station::Pack, Station::Table([0, 117, -2])] {
        actor.station = station;
        let panel = menu::panel(&actor, &layer.life, &layer.world, &Action::default());
        let preview = Stack::checked(845, 0, 2).unwrap();
        assert_eq!(panel["slots"]["result"], json!(menu::label(Some(preview))));
        assert!(!panel.to_string().contains("Private Author"));
        assert!(!panel.to_string().contains("BBBB"));
    }
    actor.pack.grid.slots[1] = None;
    actor.pack.grid.slots[3] = None;
    let panel = menu::panel(&actor, &layer.life, &layer.world, &Action::default());
    assert!(panel["slots"]["result"].is_null());
}

#[test]
fn held_instruments_only_show_their_own_dial_or_survey_colors() -> Result<()> {
    let root = tempfile::tempdir()?;
    let mut realm = Realm::open(root.path(), "64", None)?;
    let id = [2; 32];
    realm.join(id, "Lin".into(), 1)?;
    let actor = realm.explorers.get_mut(&id).unwrap();
    actor.chart = vec![0, 17, 18, 1, 4, 8, 9];
    for (i, item) in [345, 347, 358].into_iter().enumerate() {
        actor.pack.items.belt[i + 1] = Some(Stack::one(item));
    }
    for slot in 0..4 {
        realm.online.get_mut(&id).unwrap().player.slot = slot;
        let view = realm.agent_view(&id, &Action::default())?;
        assert_eq!(view.get("compass_turn").is_some(), slot == 1);
        assert_eq!(view.get("clock_hour").is_some(), slot == 2);
        assert_eq!(view.get("map").is_some(), slot == 3);
        if slot == 3 {
            assert_eq!(view["map"]["north_up"][0], ".AABBCC");
        }
    }
    Ok(())
}

#[test]
fn creative_agent_can_swap_a_compass_into_the_offhand_and_back() -> Result<()> {
    let root = tempfile::tempdir()?;
    let mut realm = Realm::open_with_rules(root.path(), "64", None, Mode::Creative, true)?;
    let id = [8; 32];
    realm.join(id, "Lin".into(), 1)?;
    let mut send = |request: Value| -> Result<Value> {
        let action: Action = serde_json::from_value(request)?;
        action.validate()?;
        assert!(realm.agent_input(&id, &action, 0)?);
        realm.step();
        realm.agent_view(&id, &action)
    };
    send(json!({"action":"inventory"}))?;
    let choices = send(json!({"action":"search","text":"345"}))?;
    let compass = &choices["choices"][0]["index"];
    let equipped = send(json!({"action":"choose","index":compass,"slot":5}))?;
    let label = &equipped["belt"][4];
    assert!(label.as_str().unwrap().contains("Compass"));
    assert!(send(json!({"action":"swap_hands"})).is_err());
    send(json!({"action":"close"}))?;
    let view = send(json!({"action":"swap_hands","slot":5}))?;
    assert_eq!(&view["offhand"], label);
    assert!(view["belt"][4].is_null());
    assert!(view.get("compass_turn").is_some());
    let palette = send(json!({"action":"inventory"}))?;
    assert_eq!(&palette["offhand"], label);
    send(json!({"action":"close"}))?;
    let view = send(json!({"action":"swap_hands"}))?;
    assert!(view["offhand"].is_null());
    assert_eq!(&view["belt"][4], label);
    Ok(())
}

#[test]
fn only_the_owner_sees_the_offhand_map_or_centered_lodestone_bearing() -> Result<()> {
    use rustcraft_survival::life::Aim;
    let root = tempfile::tempdir()?;
    let mut realm = Realm::open(root.path(), "64", None)?;
    let owner = [7; 32];
    let peer = [8; 32];
    realm.join(owner, "Lark".into(), 2)?;
    realm.join(peer, "Wren".into(), 2)?;
    let feet = [0.5, 116., 0.5];
    let player = &mut realm.online.get_mut(&owner).unwrap().player;
    player.relocate(feet);
    player.yaw = 0.;
    realm
        .online
        .get_mut(&peer)
        .unwrap()
        .player
        .relocate([1.5, 116., 1.5]);
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.world.set(3, 117, 0, Block::Lodestone);
    let actor = realm.explorers.get_mut(&owner).unwrap();
    actor.gear.offhand = Some(Stack::one(345));
    layer.life.act(
        &mut layer.world,
        actor,
        Aim {
            feet,
            direction: [1., 0., 0.],
            slot: 0,
            hit: Some(([3, 117, 0], [2, 117, 0])),
            can_place: true,
        },
        false,
        Some(Command::Use),
    );
    actor.pack.items.belt[0] = Some(Stack::one(278));
    let bound = actor.gear.offhand.unwrap();
    assert_eq!(bound.lodestone_target(&layer.world), Some([3, 117, 0]));
    let action = Action::default();
    let view = realm.agent_view(&owner, &action)?;
    assert_eq!(view["compass_turn"], 90);
    assert!(!view.to_string().contains(&bound.meta.to_string()));
    let observer = realm.frame(&peer, &mut Default::default())?;
    assert_eq!(observer.peers[0].offhand.unwrap().stack, Stack::one(692));
    assert!(
        realm
            .agent_view(&peer, &action)?
            .get("compass_turn")
            .is_none()
    );
    realm
        .layers
        .get_mut(&Dimension::Overworld)
        .unwrap()
        .world
        .set(3, 117, 0, Block::Air);
    assert_eq!(realm.agent_view(&owner, &action)?["compass_spinning"], true);
    let actor = realm.explorers.get_mut(&owner).unwrap();
    actor.gear.offhand = Some(Stack::one(358));
    actor.chart = vec![0, 17, 18, 254]; // Red banner on the visible grid.
    let owner_view = realm.agent_view(&owner, &action)?;
    assert_eq!(owner_view["map"]["north_up"][0], ".AAB");
    assert_eq!(
        owner_view["map"]["banners"],
        json!([{"row":1,"column":4,"color":14}])
    );
    assert!(realm.agent_view(&peer, &action)?.get("map").is_none());
    realm.explorers.get_mut(&owner).unwrap().pack.items.belt[0] = Some(Stack::one(347));
    let view = realm.agent_view(&owner, &action)?;
    assert!(view.get("clock_hour").is_some() && view.get("map").is_none());
    Ok(())
}

#[test]
fn route_marker_uses_the_visible_survey_grid_without_exporting_the_destination() {
    use rustcraft_survival::life::Aim;
    use rustcraft_voxel::Generator;
    let mut layer = Layer::new(
        World::with_generator(371, Generator::Fields),
        Life::default(),
    );
    let mut actor = Explorer::default();
    let mut player = Player::new(371);
    player.feet = [0.5, 100., -0.25];
    actor.pack.items.belt[0] = Some(Stack::one(822));
    let mut view = json!({});
    menu::instrument(&mut view, &layer, &player, &actor, Stack::one(822));
    assert!(view.get("map").is_none());
    layer.life.act(
        &mut layer.world,
        &mut actor,
        Aim {
            feet: player.feet,
            direction: [0., 0., -1.],
            slot: 0,
            hit: None,
            can_place: false,
        },
        false,
        Some(Command::Use),
    );
    let route = actor.navigation_stack(0).unwrap();
    let [x, z] = route.explorer_target().unwrap();
    // The marker is six survey cells east and eight north.
    player.feet = [x as f32 + 0.5 - 48., 100., z as f32 + 0.5 + 64.];
    view = json!({});
    menu::instrument(&mut view, &layer, &player, &actor, route);
    assert_eq!(
        view["map"]["marker"],
        json!({"column":22, "row":8, "range":80})
    );
    assert!(!view.to_string().contains(&route.meta.to_string()));
}

#[test]
fn dim_light_shortens_recognition_and_sign_text_requires_aim_and_reach() {
    let (mut layer, player) = scene();
    let observe = |layer: &mut Layer| sight::view(layer, &player, std::iter::empty(), None);
    layer.world.set(0, 117, -12, Block::StandingSign);
    let text = [
        "Hello".to_string(),
        String::new(),
        String::new(),
        String::new(),
    ];
    layer
        .life
        .furnishings
        .signs
        .insert([0, 117, -12], text.clone());
    let far = observe(&mut layer);
    assert_eq!(far["crosshair"]["name"], "StandingSign");
    assert!(!far.to_string().contains("Hello"));
    layer.life.set_world_time(18000);
    let night = observe(&mut layer);
    assert_eq!(night["visibility"], 10);
    assert!(night["crosshair"].is_null());
    layer.world.set(0, 117, -3, Block::StandingSign);
    layer.life.furnishings.signs.insert([0, 117, -3], text);
    assert_eq!(observe(&mut layer)["crosshair"]["sign"][0], "Hello");
}

#[test]
fn one_press_then_release_even_if_the_controller_disappears() -> Result<()> {
    let root = tempfile::tempdir()?;
    let mut realm = Realm::open(root.path(), "64", None)?;
    let id = [3; 32];
    realm.join(id, "Milo".into(), 1)?;
    let action: Action =
        serde_json::from_value(json!({"forward":1,"jump":true,"turn":45,"slot":4,"ticks":120}))?;
    assert!(realm.agent_input(&id, &action, 0)?);
    let pending = &mut realm
        .online
        .get_mut(&id)
        .unwrap()
        .inbox
        .get_mut()
        .unwrap()
        .pending;
    let press = pending.sample();
    assert!(press.jump);
    assert_eq!(press.movement, [0, 1]);
    let neutral = pending.sample();
    assert_eq!(neutral.movement, [0, 0]);
    assert!(!neutral.jump);
    assert_eq!(neutral.slot, 3);
    assert_eq!(neutral.yaw, press.yaw);
    Ok(())
}

#[test]
fn gravity_keeps_running_while_a_controller_thinks_after_a_jump() -> Result<()> {
    let root = tempfile::tempdir()?;
    let mut realm = Realm::open(root.path(), "64", None)?;
    let id = [4; 32];
    realm.join(id, "Hopper".into(), 1)?;
    let world = &mut realm.layers.get_mut(&Dimension::Overworld).unwrap().world;
    world.set(0, 115, 0, Block::Stone);
    for y in 116..=121 {
        world.set(0, y, 0, Block::Air);
    }
    realm
        .online
        .get_mut(&id)
        .unwrap()
        .player
        .relocate([0.5, 116., 0.5]);
    realm.step();
    let jump = Action {
        jump: true,
        ..Default::default()
    };
    assert!(realm.agent_input(&id, &jump, 0)?);
    realm.step();
    assert!(realm.online[&id].player.feet[1] > 116.);
    for _ in 0..24 {
        realm.step();
    }
    let player = &realm.online[&id].player;
    assert!(player.grounded(), "stuck in the air at {:?}", player.feet);
    assert_eq!(realm.explorers[&id].journal.jumps, 1);
    Ok(())
}

#[test]
fn waiting_in_an_open_menu_honors_ticks_without_repeating_inputs() -> Result<()> {
    let root = tempfile::tempdir()?;
    let mut realm = Realm::open(root.path(), "64", None)?;
    let id = [5; 32];
    realm.join(id, "Ada".into(), 1)?;
    realm.explorers.get_mut(&id).unwrap().station = Station::Pack;
    let wait = Action {
        ticks: Some(20),
        ..Default::default()
    };
    for n in 0..20 {
        assert!(realm.agent_input(&id, &wait, n)?, "wait ended on tick {n}");
        realm.step();
    }
    assert!(!realm.agent_input(&id, &wait, 20)?);
    assert_eq!(realm.agent_view(&id, &wait)?["screen"], "inventory");
    let move_forward = Action { forward: 1, ..wait };
    assert!(realm.agent_input(&id, &move_forward, 0).is_err());
    Ok(())
}

#[test]
fn the_brewing_progress_bar_appears_only_while_work_is_in_progress() {
    let mut actor = Explorer::default();
    actor.station = Station::Brew([0; 3]);
    actor.gear.stand = Some(Default::default());
    let life = Life::default();
    let action = Action::default();
    let world = rustcraft_voxel::World::new(0);
    let view = menu::panel(&actor, &life, &world, &action);
    assert!(view.get("brewing_percent").is_none());
    assert_eq!(view["fuel_charges"], 0);
    assert_eq!(view["bottle_mask"], 0);
    assert_eq!(view["comparator_signal"], 0);
    assert_eq!(
        menu::click(&actor, &life, "fuel").unwrap(),
        rustcraft_survival::Slot::Brew(4)
    );
    let stand = actor.gear.stand.as_mut().unwrap();
    stand.fuel.charges = 13;
    stand.bottles[1] = Some(Stack::one(373));
    for (remaining, percent) in [(400, 0), (200, 50), (1, 99)] {
        actor.gear.stand.as_mut().unwrap().remaining = remaining;
        let view = menu::panel(&actor, &life, &world, &action);
        assert_eq!(view["brewing_percent"], percent);
        assert_eq!(view["brew_ticks"], remaining);
        assert_eq!(view["fuel_charges"], 13);
        assert_eq!(view["bottle_mask"], 2);
        assert_eq!(view["comparator_signal"], 3);
    }
}

#[test]
fn recovered_gear_and_old_crafts_are_history_before_the_first_live_tick() -> Result<()> {
    use crate::operators::Operators;
    use rustcraft_survival::progress::Goal;

    let root = tempfile::tempdir()?;
    let mut realm = Realm::open(root.path(), "64", None)?;
    let host = [1; 32];
    let guest = [2; 32];
    let mut chat = Operators::private(host);
    realm.join(host, "Owner".into(), 2)?;
    realm.announce_achievements(&mut chat);
    realm.join(guest, "Scout".into(), 2)?;
    realm.leave(&guest);
    let mut saved = Explorer::default();
    saved.owner = 2;
    saved.pack.items.belt[0] = Some(Stack::one(264));
    saved.journal.made.insert(257, 1);
    let mut old = serde_json::to_value(&saved.journal)?;
    old.as_object_mut().unwrap().remove("legacy_crafts");
    saved.journal = serde_json::from_value(old)?;
    realm.explorers.insert(guest, saved);

    let (welcome, _) = realm.join(guest, "Scout".into(), 2)?;
    assert!(welcome.completed.has(Goal::IronPick));
    assert!(welcome.completed.has(Goal::Diamonds));
    assert!(!welcome.completed.has(Goal::Iron));
    chat.joined(guest, "Scout".into());
    chat.observe_achievements(&guest, welcome.completed, false);
    chat.drained(&host);
    realm.step();
    realm.announce_achievements(&mut chat);
    assert!(chat.drained(&host).is_empty());
    realm.give(guest, Stack::one(265))?;
    realm.announce_achievements(&mut chat);
    assert_eq!(
        chat.drained(&host),
        [format!(
            "Achievement unlocked · Scout · {}",
            Goal::Iron.title()
        )]
    );
    Ok(())
}

#[test]
fn journal_replicates_only_the_earners_goals_and_partial_lists_across_rejoin() -> Result<()> {
    use crate::wire::Frame;
    use rustcraft_survival::progress::{GOALS, Goal};

    let root = tempfile::tempdir()?;
    let ada = [1; 32];
    let ben = [2; 32];
    let read = Action {
        action: Verb::Journal,
        ..Default::default()
    };
    let mut reward = Explorer::default();
    reward.gear.gain(100);
    for rejoining in [false, true] {
        let mut realm = Realm::open(root.path(), "64", None)?;
        let (ben_join, ben_base) = realm.join(ben, "Ben".into(), 2)?;
        let (ada_join, ada_base) = realm.join(ada, "Ada".into(), 2)?;
        assert!(!ben_join.completed.has(Goal::NetheriteHoe));
        assert_eq!(ada_join.completed.has(Goal::NetheriteHoe), rejoining);
        let mut clients = [(ben, ben_base), (ada, ada_base)];
        // Repeating a receipt after a reconnect cannot pay for it again.
        realm.give(ada, Stack::one(667))?;
        realm.give(ada, Stack::one(264))?;
        if !rejoining {
            realm.give(ada, Stack::one(680))?;
            realm
                .explorers
                .get_mut(&ada)
                .unwrap()
                .journal
                .award(Goal::SafeLightning);
        }
        for (id, baseline) in &mut clients {
            let earned = *id == ada;
            let packet = postcard::to_allocvec(&realm.frame(id, baseline)?)?;
            let frame: Frame = postcard::from_bytes(&packet)?;
            let player = frame.explorer;
            for goal in [Goal::Diamonds, Goal::NetheriteHoe, Goal::SafeLightning] {
                assert_eq!(player.journal.has(goal), earned, "{goal:?}");
            }
            assert!(!player.journal.has(Goal::Pack));
            assert!(!player.journal.has(Goal::Sow));
            let gear = &player.gear;
            assert_eq!(
                (gear.levels, gear.progress),
                if earned {
                    (reward.gear.levels, reward.gear.progress)
                } else {
                    (0, 0)
                }
            );
            let view = realm.agent_view(id, &read)?;
            let rows = view["goals"].as_array().unwrap();
            assert_eq!(rows.len(), GOALS.len());
            for (row, &goal) in rows.iter().zip(GOALS) {
                assert_eq!(row["key"], goal.key());
                assert_eq!(row["done"], player.journal.has(goal));
                assert_eq!(row["kind"], serde_json::to_value(goal.kind())?);
                assert_eq!(row["secret"], goal.secret());
                assert_eq!(row["count"], player.journal.count(goal));
                assert!(row["requires"].is_null());
            }
            let hoe = &rows[Goal::NetheriteHoe as usize];
            assert_eq!(hoe["parent"], Goal::Sow.key());
            assert_eq!(hoe["xp"], 100);
            let sherd = &rows[Goal::SalvageSherd as usize];
            assert_eq!(sherd["count"], u32::from(earned));
            assert_eq!(sherd["total"], 2);
            assert_eq!(
                sherd["missing"].as_array().unwrap().len(),
                if earned { 1 } else { 2 }
            );
            assert_eq!(sherd["done"], false);
        }
        realm.checkpoint().write()?;
    }
    Ok(())
}

#[test]
fn menus_hide_bag_and_world_except_on_the_correct_screen() -> Result<()> {
    let root = tempfile::tempdir()?;
    let mut realm = Realm::open(root.path(), "64", None)?;
    let id = [1; 32];
    realm.join(id, "Ada".into(), 1)?;
    let a = Action::default();
    let base = realm.agent_view(&id, &a)?;
    let actor = realm.explorers.get_mut(&id).unwrap();
    actor.pack.items.bag[0] = Some(Stack::one(264));
    actor.bed = Some([101, 102, 103]);
    actor.gear.nonce = 1293;
    actor.gear.offers = [1, 2, 3];
    actor.chart = vec![1, 2, 3];
    actor.vitals.saturation = 1.;
    assert_eq!(realm.agent_view(&id, &a)?, base);
    realm.explorers.get_mut(&id).unwrap().station = Station::Pack;
    let menu = realm.agent_view(&id, &a)?;
    assert_eq!(menu["slots"]["bag1"], "Diamond");
    assert!(menu.get("view").is_none());
    assert!(menu["slots"].get("grid5").is_none());
    let layer = &realm.layers[&Dimension::Overworld];
    let actor = &realm.explorers[&id];
    assert!(matches!(
        menu::click(actor, &layer.life, "grid3")?,
        rustcraft_survival::Slot::Grid(3)
    ));
    assert!(menu::click(actor, &layer.life, "chest1").is_err());
    assert!(menu::click(actor, &layer.life, "grid5").is_err());
    Ok(())
}

#[test]
fn only_reachable_gauges_and_cakes_report_a_reading() {
    let (mut layer, mut player) = scene();
    player.feet = [0.875, 115.65, 0.5];
    let see = |layer: &mut Layer, p: &Player| {
        sight::view(layer, p, std::iter::empty(), None)["crosshair"].clone()
    };
    for (b, field, value) in [
        (Block::Cake, "slices", 7),
        (Block::CakeSix, "slices", 6),
        (Block::cake(1), "slices", 1),
        (Block::tideglass(7), "signal", 7),
    ] {
        layer.world.set(0, 117, -3, Block::Air);
        layer.world.set(0, 117, -9, b);
        let far = see(&mut layer, &player);
        assert_eq!(far["reachable"], false);
        assert!(far.get(field).is_none());
        layer.world.set(0, 117, -3, b);
        assert_eq!(see(&mut layer, &player)[field], value);
        layer.world.set(0, 117, -2, Block::Stone);
        assert!(see(&mut layer, &player).get(field).is_none());
        layer.world.set(0, 117, -2, Block::Air);
    }
}

#[test]
fn a_reachable_board_shows_only_the_face_turned_toward_the_reader() -> Result<()> {
    use rustcraft_survival::life::Aim;
    let p = [0, 117, -3];
    let blank = [""; 4];
    let observe =
        |layer: &mut Layer, player: &Player| sight::view(layer, player, std::iter::empty(), None);
    for (block, width) in [(Block::StandingSign, 15), (Block::OakHangingSign, 10)] {
        let (mut layer, mut player) = scene();
        layer.world.set(0, 117, -3, block);
        let mut actor = Explorer::default();
        assert!(
            layer
                .life
                .furnishings
                .set_sign(&mut layer.world, p, 0, b"Village")
        );
        assert_eq!(
            observe(&mut layer, &player)["crosshair"]["sign"][0],
            "Village"
        );
        player.feet[2] = -5.5;
        player.yaw = std::f32::consts::PI;
        let back = observe(&mut layer, &player);
        assert_eq!(back["crosshair"]["sign"], json!(blank));
        assert!(!back.to_string().contains("Village"));
        let aim = Aim {
            feet: player.feet,
            direction: [0., 0., 1.],
            slot: 0,
            hit: Some((p, [0, 117, -4])),
            can_place: true,
        };
        layer
            .life
            .act(&mut layer.world, &mut actor, aim, false, Some(Command::Use));
        assert!(actor.editing_back());
        let panel = |layer: &Layer, actor: &Explorer| {
            menu::panel(actor, &layer.life, &layer.world, &Action::default())
        };
        assert_eq!(panel(&layer, &actor)["lines"], json!(blank));
        let write = |layer: &mut Layer, actor: &mut Explorer, row, text: &str| -> Result<()> {
            let request = Action {
                action: Verb::Write,
                index: Some(row),
                text: text.into(),
                ..Action::default()
            };
            let cmd = command(&request, actor, &layer.life, &layer.world)?;
            layer.life.act(&mut layer.world, actor, aim, false, cmd);
            Ok(())
        };
        for text in [
            "R".repeat(width + 1),
            "水".repeat(width + 1),
            "!".repeat(16),
        ] {
            assert!(write(&mut layer, &mut actor, 3, &text).is_err());
        }
        assert_eq!(panel(&layer, &actor)["lines"], json!(blank));
        let wide = "R".repeat(width);
        for row in 1..=4 {
            write(&mut layer, &mut actor, row, &wide)?;
            assert_eq!(panel(&layer, &actor)["lines"][usize::from(row) - 1], wide);
        }
        let back = observe(&mut layer, &player);
        assert_eq!(back["crosshair"]["sign"][2], wide);
        assert!(!back.to_string().contains("Village"));
        player.feet[2] = 0.5;
        player.yaw = 0.;
        let front = observe(&mut layer, &player);
        assert_eq!(front["crosshair"]["sign"][0], "Village");
        assert!(!front.to_string().contains(&wide));
        // Fifteen characters can fit a suspended board when enough of them are narrow.
        write(&mut layer, &mut actor, 1, "RRRRR!!!!!!!!!!")?;
        if width == 10 {
            let error = write(&mut layer, &mut actor, 1, "RRRRRR!!!!!!!!!").unwrap_err();
            assert!(error.to_string().contains("too wide"));
            assert_eq!(panel(&layer, &actor)["lines"][0], "RRRRR!!!!!!!!!!");
        }
        for row in 1..=4 {
            write(&mut layer, &mut actor, row, "")?;
        }
        assert_eq!(panel(&layer, &actor)["lines"], json!(blank));
        assert_eq!(layer.life.furnishings.signs[&p][0], "Village");
    }
    Ok(())
}
