//! Real QUIC clients for scripts/check-server-container.sh.
use anyhow::{Context, Result, ensure};
use rustcraft_net::{
    Input,
    client::{Client, Target},
};
use std::{env, fs, net::SocketAddr, path::PathBuf};

#[tokio::main(worker_threads = 2)]
async fn main() -> Result<()> {
    let mut args = env::args().skip(1);
    let address: SocketAddr = args.next().context("Missing local UDP address")?.parse()?;
    ensure!(address.ip().is_loopback(), "Expected a loopback address");
    let dir = PathBuf::from(args.next().context("Missing client directory")?);
    let phase = args.next().context("Missing test phase")?;
    let code = fs::read_to_string(dir.join("join-code"))?;
    let code = code.trim_end();
    ensure!(code.len() == 32 && code.bytes().all(|b| b.is_ascii_hexdigit()));
    let target = || Target::direct(address, code.to_owned());
    let miner = dir.join("miner");
    let scout = dir.join("scout");
    let state = dir.join("last-frame");
    let input = Input {
        slot: 7,
        ..Default::default()
    };
    match phase.as_str() {
        "play" => {
            let wrong = Target::direct(address, "wrong-code".into());
            let rejection = Client::connect(wrong, "Visitor", &dir.join("visitor"))
                .await
                .err()
                .context("A private server accepted the wrong code")?;
            ensure!(
                rejection.to_string().contains("valid join code"),
                "{rejection}"
            );
            let (mut a, arrival) = Client::connect(target(), "Miner", &miner).await?;
            let (mut b, _) = Client::connect(target(), "Scout", &scout).await?;
            let denied = a.exchange_chat(input, Some("/stop".into())).await?;
            ensure!(
                denied
                    .chat
                    .iter()
                    .any(|m| m.contains("permission required"))
            );
            ensure!(denied.peers.len() == 1 && denied.peers[0].name == "Scout");
            b.exchange_chat(Input::default(), Some("By the lake".into()))
                .await?;
            let frame = a.exchange(input).await?;
            ensure!(frame.chat.iter().any(|m| m == "<Scout> By the lake"));
            ensure!(frame.player.slot == 7 && frame.tick > arrival.tick);
            fs::write(state, serde_json::to_vec(&(arrival.seed, frame.tick))?)?;
        }
        "restore" => {
            let (seed, tick): (u64, u64) = serde_json::from_slice(&fs::read(state)?)?;
            // The same client profile enforces its stored certificate pin.
            let (mut a, arrival) = Client::connect(target(), "Miner", &miner).await?;
            ensure!(arrival.seed == seed && arrival.tick >= tick);
            ensure!(arrival.player.slot == 7, "Lost player state on shutdown");
            let (_b, _) = Client::connect(target(), "Scout", &scout).await?;
            ensure!(a.exchange(input).await?.peers.len() == 1);
        }
        "configured" => {
            let (mut player, arrival) =
                Client::connect(target(), "Builder", &dir.join("builder")).await?;
            ensure!(arrival.seed == 64);
            ensure!(arrival.generator == rustcraft_voxel::Generator::LaunchWilderness);
            let frame = player.exchange(Input::default()).await?;
            ensure!(frame.explorer.mode == rustcraft_survival::progress::Mode::Creative);
            let rejection = Client::connect(target(), "Extra", &dir.join("extra"))
                .await
                .err()
                .context("Configured player limit was ignored")?;
            ensure!(rejection.to_string().contains("full"), "{rejection}");
        }
        _ => anyhow::bail!("Expected play, restore or configured"),
    }
    Ok(())
}
