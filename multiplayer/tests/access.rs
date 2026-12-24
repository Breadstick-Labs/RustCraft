use anyhow::Result;
use rustcraft_net::{
    Input,
    client::{Client, Target, check_local},
    host::{Config, RunningHost},
    identity::{player_key, private_join_code},
};
use std::{fs, process::Command};

fn server() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rustcraft-server"));
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("RUSTCRAFT_") {
            command.env_remove(name);
        }
    }
    command
}

#[test]
fn invalid_environment_never_opens_a_listener_or_exposes_secrets() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let secret = "sample-env-credential";
    for (key, value, expected) in [
        ("RUSTCRAFT_WEB_TLS_CERT", "missing.pem", "--web-tls-key"),
        ("RUSTCRAFT_WEB_TLS_KEY", "missing.key", "--web-tls-cert"),
        (
            "RUSTCRAFT_WEB_ORIGINS",
            "https://play.example.org",
            "Set RUSTCRAFT_WEB",
        ),
        (
            "RUSTCRAFT_ACCESS",
            "public",
            "cannot also require a join code",
        ),
        ("RUSTCRAFT_JOIN_CODE_FILE", "secret", "cannot be used with"),
        ("RUSTCRAFT_WEB", "yes", "IP:PORT or off"),
        ("RUSTCRAFT_OPERATOR_KEYS", "Visitor", "full 64-character"),
        ("RUSTCRAFT_ALLOWED_KEYS", "", "full 64-character"),
        ("RUSTCRAFT_BANNED_KEYS", "abcd", "full 64-character"),
    ] {
        let result = server()
            .env("RUSTCRAFT_WORLD", dir.path())
            .env("RUSTCRAFT_CAPACITY", "0") // Protect the test from starting a server on regressions.
            .env("RUSTCRAFT_JOIN_CODE", secret)
            .env(key, value)
            .output()?;
        assert!(!result.status.success());
        let stderr = String::from_utf8(result.stderr)?;
        assert!(!stderr.contains(secret));
        assert!(stderr.contains(expected), "{key} produced {stderr}");
        assert!(result.stdout.is_empty());
    }
    assert!(!dir.path().join("host.key").exists());
    Ok(())
}

#[test]
fn remote_access_and_plaintext_console_fail_closed() -> Result<()> {
    // Invalid capacity also prevents a regression from starting a live server.
    for (args, expected) in [
        (vec!["--bind", "0.0.0.0:0"], "Choose --private"),
        (vec!["--bind", "[::]:0", "--code", ""], "Choose --private"),
        (vec!["--bind", "0.0.0.0:0", "--public"], "Capacity"),
        (vec!["--rcon", "0.0.0.0:0"], "Bind to loopback"),
        (vec!["--rcon", "127.0.0.1:0"], "12 to 1024"),
        (vec!["--private", "--public"], "cannot be used with"),
    ] {
        let output = server()
            .args(["--capacity", "0"])
            .args(&args)
            .env("RUSTCRAFT_RCON_PASSWORD", "short")
            .output()?;
        let message = String::from_utf8(output.stderr)?;
        assert!(
            !output.status.success() && message.contains(expected),
            "{args:?}: {message}"
        );
    }
    let invite = "sample-only-123456";
    let help = server()
        .env("RUSTCRAFT_JOIN_CODE", invite)
        .arg("--help")
        .output()?;
    assert!(help.status.success());
    assert!(!String::from_utf8(help.stdout)?.contains(invite));
    assert!(!String::from_utf8(help.stderr)?.contains(invite));
    Ok(())
}

#[test]
fn private_invites_are_persistent_restricted_and_never_silently_reset() -> Result<()> {
    let world = tempfile::tempdir()?;
    let path = world.path().join("join-code");
    let code = private_join_code(world.path())?;
    assert_eq!(code.len(), 32);
    assert_eq!(private_join_code(world.path())?, code);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(fs::metadata(&path)?.permissions().mode() & 0o077, 0);
    }
    fs::write(&path, "")?;
    assert!(private_join_code(world.path()).is_err());
    assert!(fs::read(&path)?.is_empty());
    Ok(())
}

#[tokio::test]
async fn readiness_and_admission_respect_host_and_player_identity() -> Result<()> {
    let root = tempfile::tempdir()?;
    let world = root.path().join("world");
    let player = root.path().join("player");
    fs::create_dir(&player)?;
    // Existing profiles contain a raw 32-byte Ed25519 seed.
    fs::write(player.join("player.key"), [42; 32])?;
    assert_eq!(player_key(&player)?.to_bytes(), [42; 32]);
    let code = private_join_code(&world)?;
    let host = RunningHost::start(Config {
        bind: "127.0.0.1:0".parse()?,
        advertised: None,
        directory: None,
        name: "Private".into(),
        seed: "Cove".into(),
        folder: world.clone(),
        import: None,
        capacity: 1,
        code: code.clone(),
        lan: false,
    })
    .await?;
    let contact = || Target::direct(host.address, code.clone());
    let other = root.path().join("missing");
    assert!(check_local(host.address, &other).await.is_err());
    assert!(!other.exists(), "Health probe must not create a world");
    check_local(host.address, &world).await?;
    assert!(host.player_names().await.is_empty());

    let mut untrusted = contact();
    untrusted.fingerprint = Some([0; 32]);
    assert!(Client::connect(untrusted, "Miner", &player).await.is_err());
    let mut directory = contact();
    directory.ticket = vec![1];
    let denied = Client::connect(directory, "Miner", &player)
        .await
        .err()
        .unwrap();
    assert!(
        denied
            .to_string()
            .contains("Directory admission is disabled")
    );

    let pins = player.join("trusted-hosts");
    let saved = pins.join(hex::encode(host.address.to_string()));
    fs::write(&saved, [0; 32])?;
    let changed = Client::connect(contact(), "Miner", &player)
        .await
        .err()
        .unwrap();
    let prompt = changed
        .downcast_ref::<rustcraft_net::identity::HostChanged>()
        .unwrap();
    assert_eq!(prompt.address, host.address);
    assert_eq!(prompt.fingerprint, host.fingerprint);
    assert_eq!(fs::read(&saved)?, [0; 32]);
    assert!(host.player_names().await.is_empty());
    for wrong in ["malformed".to_owned(), hex::encode([3; 32])] {
        let result = Client::connect_checked(contact(), "Miner", &player, vec![], &wrong).await;
        assert!(result.is_err());
        assert_eq!(fs::read(&saved)?, [0; 32]);
    }
    let (mut client, _) = Client::connect_checked(
        contact(),
        "Miner",
        &player,
        vec![],
        &hex::encode(host.fingerprint),
    )
    .await?;
    assert_eq!(fs::read(&saved)?, host.fingerprint);
    check_local(host.address, &world).await?;
    assert_eq!(host.player_names().await, ["Miner"]);
    assert!(client.exchange(Input::default()).await?.peers.is_empty());
    let invalid = Input {
        movement: [0, 2],
        ..Default::default()
    };
    assert!(client.exchange(invalid).await.is_err());
    host.shutdown().await
}
