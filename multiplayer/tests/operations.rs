use anyhow::Result;
use rustcraft_net::{
    Input,
    client::{Client, Target},
    host::{Config, RunningHost},
};
use tempfile::tempdir;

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
