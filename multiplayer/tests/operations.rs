use anyhow::Result;
use rustcraft_net::{
    Input,
    client::{Client, Target},
    host::{Config, RunningHost},
};
use tempfile::tempdir;

fn journal_world(root: &tempfile::TempDir) -> Result<Config> {
    Ok(Config {
        bind: "127.0.0.1:0".parse()?,
        name: "Journal".into(),
        seed: "Milestones".into(),
        folder: root.path().join("world"),
        import: None,
        capacity: 2,
        code: String::new(),
        lan: false,
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn muting_achievement_chat_keeps_the_reward_and_never_replays_it() -> Result<()> {
    use rustcraft_survival::{life::Explorer, progress::Goal};

    let root = tempdir()?;
    let cfg = journal_world(&root)?;
    let rule = "gamerule show_advancement_messages";
    let host = RunningHost::start(cfg.clone()).await?;
    assert_eq!(
        host.console(rule).await?,
        "show_advancement_messages = true"
    );
    host.console("cheats off").await?;
    assert!(host.console(&format!("{rule} false")).await.is_err());
    host.console("cheats on").await?;
    host.console(&format!("{rule} false")).await?;
    host.shutdown().await?;

    let host = RunningHost::start(cfg).await?;
    assert!(!host.settings.rules.show_advancement_messages);
    let target = || Target::direct(host.address, String::new());
    let (mut a, _) = Client::connect(target(), "Miner", &root.path().join("miner")).await?;
    let (mut b, _) = Client::connect(target(), "Scout", &root.path().join("scout")).await?;
    let input = Input::default();
    let enable = format!("/{rule} true");
    let denied = a.exchange_chat(input, Some(enable.clone())).await?;
    assert!(
        denied
            .chat
            .iter()
            .any(|m| m.contains("permission required"))
    );
    host.console("give Scout 667").await?;
    let earned = b.exchange(input).await?;
    let mut expected = Explorer::default();
    expected.gear.gain(100);
    let gear = earned.explorer.gear;
    assert_eq!(
        (gear.levels, gear.progress),
        (expected.gear.levels, expected.gear.progress)
    );
    assert!(earned.explorer.journal.has(Goal::NetheriteHoe));
    host.console("op Miner").await?;
    let enabled = a.exchange_chat(input, Some(enable)).await?;
    assert!(
        enabled
            .chat
            .iter()
            .any(|s| s == "show_advancement_messages = true")
    );
    assert!(!enabled.explorer.journal.has(Goal::NetheriteHoe));
    host.console("give Scout 264").await?;
    let message = format!("Achievement unlocked · Scout · {}", Goal::Diamonds.title());
    let miner = a.exchange(input).await?;
    let scout = b.exchange(input).await?;
    for chat in [&earned.chat, &enabled.chat, &miner.chat, &scout.chat] {
        assert!(!chat.iter().any(|s| s.contains(Goal::NetheriteHoe.title())));
    }
    for chat in [miner.chat, scout.chat] {
        assert_eq!(chat.iter().filter(|s| **s == message).count(), 1);
    }
    drop((a, b));
    host.shutdown().await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn crafted_diamonds_reach_both_chats_only_on_the_first_accepted_deposit() -> Result<()> {
    use rustcraft_survival::{Slot, Stack, life::Command, progress::Goal};

    let root = tempdir()?;
    let cfg = journal_world(&root)?;
    let host = RunningHost::start(cfg.clone()).await?;
    let target = || Target::direct(host.address, String::new());
    let scout = root.path().join("scout");
    let (mut player, arrival) = Client::connect(target(), "Scout", &scout).await?;
    let (mut witness, _) = Client::connect(target(), "Miner", &root.path().join("miner")).await?;
    let input = |cmd| Input {
        command: Some(cmd),
        ..Default::default()
    };
    let goal = Goal::Diamonds;
    assert!(!arrival.completed.has(goal));
    let message = format!("Achievement unlocked · Scout · {}", goal.title());
    let notices =
        |frame: &rustcraft_net::Frame| frame.chat.iter().filter(|s| **s == message).count();
    let idle = Input::default();
    host.console("cheats on").await?;
    host.console("give Scout 57").await?;
    let open = player.exchange(input(Command::Inventory)).await?;
    assert_eq!(open.explorer.pack.items.belt[0], Some(Stack::one(57)));
    let destination = Slot::Belt(1);
    let stale = open.explorer.pack.guarded_click(destination, true).unwrap();
    // A click sent before the cursor changed must neither move an item
    // nor turn the output statistic into an inventory receipt.
    for command in [
        Command::Click(Slot::Belt(0), false),
        Command::Click(Slot::Grid(0), false),
        Command::TakeOutput(Slot::CraftResult),
        stale,
    ] {
        let frame = player.exchange(input(command)).await?;
        assert!(!frame.explorer.journal.has(goal));
        assert_eq!(notices(&frame), 0);
    }
    let carried = player.exchange(idle).await?;
    let diamonds = |count| {
        Some(Stack {
            count,
            ..Stack::one(264)
        })
    };
    assert_eq!(carried.explorer.pack.cursor, diamonds(9));
    assert_eq!(carried.explorer.journal.made[&264], 9);
    assert!(!carried.explorer.journal.has(goal));
    assert_eq!(notices(&carried), 0);
    assert_eq!(notices(&witness.exchange(idle).await?), 0);

    let deposit = carried
        .explorer
        .pack
        .guarded_click(destination, true)
        .unwrap();
    let first = player.exchange(input(deposit)).await?;
    assert_eq!(first.explorer.pack.items.belt[1], diamonds(1));
    assert_eq!(first.explorer.pack.cursor, diamonds(8));
    assert!(first.explorer.journal.has(goal));
    let seen = witness.exchange(idle).await?;
    assert!(!seen.explorer.journal.has(goal));
    assert_eq!((notices(&first), notices(&seen)), (1, 1));
    let retry = player.exchange(input(deposit)).await?;
    assert_eq!(retry.explorer.pack.cursor, diamonds(8));
    assert_eq!(notices(&retry), 0);
    let closed = player.exchange(input(Command::Close)).await?;
    assert_eq!(closed.explorer.pack.items.belt[1], diamonds(9));
    assert_eq!(notices(&closed), 0);
    assert_eq!(notices(&witness.exchange(idle).await?), 0);
    drop((witness, player));
    host.shutdown().await?;

    let host = RunningHost::start(cfg).await?;
    let target = Target::direct(host.address, String::new());
    let (mut player, arrival) = Client::connect(target, "Scout", &scout).await?;
    assert!(arrival.completed.has(goal));
    let restored = player.exchange(idle).await?;
    assert!(restored.explorer.journal.has(goal));
    assert_eq!(restored.explorer.pack.items.belt[1], diamonds(9));
    assert_eq!(restored.explorer.journal.made[&264], 9);
    assert_eq!(notices(&restored), 0);
    drop(player);
    host.shutdown().await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn advancement_edits_use_live_permissions_and_survive_reconnect() -> Result<()> {
    use rustcraft_survival::progress::{GOALS, Goal};
    let root = tempdir()?;
    let cfg = journal_world(&root)?;
    let host = RunningHost::start(cfg.clone()).await?;
    let scout = root.path().join("scout");
    let target = || Target::direct(host.address, String::new());
    let (mut a, _) = Client::connect(target(), "Miner", &root.path().join("miner")).await?;
    let (mut b, _) = Client::connect(target(), "Scout", &scout).await?;
    let input = Input::default();
    let command = "/advancement grant Scout only diamonds";
    let denied = a.exchange_chat(input, Some(command.into())).await?;
    assert!(
        denied
            .chat
            .iter()
            .any(|m| m.contains("permission required"))
    );
    host.console("op Miner").await?;
    host.console("cheats off").await?;
    assert!(
        host.console("advancement grant @a everything")
            .await
            .is_err()
    );
    let denied = a.exchange_chat(input, Some(command.into())).await?;
    assert!(
        denied
            .chat
            .iter()
            .any(|m| m.contains("Cheats are disabled"))
    );
    assert!(
        !b.exchange(input)
            .await?
            .explorer
            .journal
            .has(Goal::Diamonds)
    );
    host.console("cheats on").await?;
    let message = format!("Achievement unlocked · Scout · {}", Goal::Diamonds.title());
    let miner = a.exchange_chat(input, Some(command.into())).await?;
    assert!(miner.chat.contains(&message));
    assert!(!miner.explorer.journal.has(Goal::Diamonds));
    let earned = b.exchange(input).await?;
    assert!(earned.explorer.journal.has(Goal::Diamonds));
    assert!(earned.chat.contains(&message));
    assert!(host.console(command).await.is_err());
    assert!(
        host.console("advancement grant Missing only diamonds")
            .await
            .is_err()
    );
    host.console("advancement revoke Scout only diamonds")
        .await?;
    assert!(
        !b.exchange(input)
            .await?
            .explorer
            .journal
            .has(Goal::Diamonds)
    );
    host.console("give Scout 264").await?;
    let again = b.exchange(input).await?;
    assert_eq!(again.chat.iter().filter(|s| **s == message).count(), 1);
    host.console("advancement grant @a everything").await?;
    let all = b.exchange(input).await?;
    assert!(GOALS.iter().all(|&g| all.explorer.journal.has(g)));
    assert!(!all.chat.iter().any(|m| m.contains("Challenge complete")));
    host.console("advancement revoke Scout only balancedDiet 4")
        .await?;
    let partial = b.exchange(input).await?;
    assert_eq!(partial.explorer.journal.count(Goal::Diet), 39);
    assert!(a.exchange(input).await?.explorer.journal.has(Goal::Diet));
    drop((a, b));
    host.shutdown().await?;
    let host = RunningHost::start(cfg).await?;
    let (mut b, _) =
        Client::connect(Target::direct(host.address, String::new()), "Scout", &scout).await?;
    let restored = b.exchange(input).await?;
    assert_eq!(restored.explorer.journal.count(Goal::Diet), 39);
    assert!(restored.explorer.journal.has(Goal::Diamonds));
    assert!(!restored.chat.contains(&message));
    drop(b);
    host.shutdown().await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn chat_grants_disconnect_and_permissions_survive_restart() -> Result<()> {
    let root = tempdir()?;
    let cfg = Config {
        bind: "127.0.0.1:0".parse()?,
        name: "Operators".into(),
        seed: "Public square".into(),
        folder: root.path().join("world"),
        import: None,
        capacity: 4,
        code: String::new(),
        lan: false,
    };
    let host = RunningHost::start(cfg.clone()).await?;
    let scout = root.path().join("scout");
    let miner = root.path().join("miner");
    let target = || Target::direct(host.address, String::new());
    let (mut a, _) = Client::connect(target(), "Miner", &miner).await?;
    let (mut b, _) = Client::connect(target(), "Scout", &scout).await?;
    let move_input = Input::default();
    let sent = a
        .exchange_chat(move_input, Some("Found a cave".into()))
        .await?;
    assert_eq!(
        sent.chat
            .iter()
            .filter(|s| *s == "<Miner> Found a cave")
            .count(),
        1
    );
    assert!(a.exchange(move_input).await?.chat.is_empty());
    let frame = b.exchange(move_input).await?;
    assert!(frame.chat.iter().any(|s| s == "<Miner> Found a cave"));
    let denied = b
        .exchange_chat(move_input, Some("/give Scout 264 3".into()))
        .await?;
    assert!(
        denied
            .chat
            .iter()
            .any(|s| s.contains("permission required"))
    );
    assert!(
        !denied
            .explorer
            .pack
            .items
            .belt
            .iter()
            .flatten()
            .any(|item| item.id == 264)
    );
    // Compare the daylight offset so elapsed simulation ticks cannot
    // conceal a change by a guest or a replay on the following exchange.
    let rejected = b
        .exchange_chat(move_input, Some("/time set night".into()))
        .await?;
    assert!(
        rejected
            .chat
            .iter()
            .any(|line| line.contains("permission required"))
    );
    assert_eq!(
        rejected.clock.wrapping_sub(rejected.simulation_clock),
        denied.clock.wrapping_sub(denied.simulation_clock)
    );
    let help = a.exchange_chat(move_input, Some("/help".into())).await?;
    assert!(!help.chat.iter().any(|s| s.contains("/give")));
    host.console("op Miner").await?;
    let usage = a
        .exchange_chat(move_input, Some("/help give".into()))
        .await?;
    assert!(usage.chat.iter().any(|s| s.contains("/give <player>")));
    assert!(
        usage
            .chat
            .iter()
            .any(|s| s == rustcraft_net::commands::GRANTED)
    );
    let night = a
        .exchange_chat(move_input, Some("/time set night".into()))
        .await?;
    assert_eq!(
        night
            .chat
            .iter()
            .filter(|line| line.contains("Set world time to 13000"))
            .count(),
        1
    );
    assert!((13_000..14_000).contains(&night.clock));
    let offset = night.clock.wrapping_sub(night.simulation_clock);
    let follow = a.exchange(move_input).await?;
    assert!(
        !follow
            .chat
            .iter()
            .any(|line| line.contains("Set world time"))
    );
    assert_eq!(offset, follow.clock.wrapping_sub(follow.simulation_clock));
    let observer = b.exchange(move_input).await?;
    assert_eq!(
        offset,
        observer.clock.wrapping_sub(observer.simulation_clock)
    );
    let grant = a
        .exchange_chat(move_input, Some("/give Scout 264 3".into()))
        .await?;
    let delivered = b.exchange(move_input).await?;
    let goal = rustcraft_survival::progress::Goal::Diamonds;
    let message = format!("Achievement unlocked · Scout · {}", goal.title());
    for frame in [&grant, &delivered] {
        assert_eq!(frame.chat.iter().filter(|s| **s == message).count(), 1);
    }
    assert!(!grant.explorer.journal.has(goal));
    assert!(delivered.explorer.journal.has(goal));
    let pack = delivered.explorer.pack.items;
    assert!(
        pack.belt
            .iter()
            .flatten()
            .any(|s| s.id == 264 && s.count == 3)
    );
    let (mut namesake, _) =
        Client::connect(target(), "Miner", &root.path().join("namesake")).await?;
    assert!(host.console("op Miner").await.is_err());
    assert!(
        namesake
            .exchange_chat(move_input, Some("/stop".into()))
            .await?
            .chat
            .iter()
            .any(|line| line.contains("permission required"))
    );
    let ambiguous = b
        .exchange_chat(move_input, Some("/w Miner private".into()))
        .await?;
    assert!(
        ambiguous
            .chat
            .iter()
            .any(|s| s.contains("Multiple players"))
    );
    for player in [&mut a, &mut namesake] {
        assert!(
            !player
                .exchange(move_input)
                .await?
                .chat
                .iter()
                .any(|s| s.contains("private"))
        );
    }
    host.console("kick Scout").await?;
    let (replacement, _) = Client::connect(target(), "Scout", &scout).await?;
    drop(b);
    b = replacement;
    let returned = b.exchange(move_input).await?;
    assert!(returned.explorer.journal.has(goal));
    assert!(!returned.chat.contains(&message));
    host.console("ban Scout").await?;
    assert!(b.exchange(move_input).await.is_err());
    drop(b);
    drop(a);
    host.shutdown().await?;
    let host = RunningHost::start(cfg).await?;
    let t = Target::direct(host.address, String::new());
    assert!(Client::connect(t, "Changed name", &scout).await.is_err());
    let key = rustcraft_net::identity::player_key(&scout)?.verifying_key();
    host.console(&format!("pardon {}", hex::encode(key.to_bytes())))
        .await?;
    let (mut b, _) =
        Client::connect(Target::direct(host.address, String::new()), "Scout", &scout).await?;
    let restored = b.exchange(move_input).await?;
    assert_eq!(
        offset,
        restored.clock.wrapping_sub(restored.simulation_clock)
    );
    assert!(
        restored
            .explorer
            .pack
            .items
            .belt
            .iter()
            .flatten()
            .any(|s| s.id == 264 && s.count == 3)
    );
    drop(b);
    host.shutdown().await
}
