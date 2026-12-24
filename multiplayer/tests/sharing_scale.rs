//! Load the desktop invitation adapter without a window or public listener.
use anyhow::{Context, Result, ensure};
use rustcraft_net::{
    Guests, Input, MAX_PEERS, MAX_PLAYERS, SlotState, TICK_DURATION,
    client::{Client, Target},
};
use rustcraft_survival::life::{Explorer, Life};
use rustcraft_voxel::{World, player::Player};
use std::{
    collections::BTreeMap,
    sync::{Arc, OnceLock},
    time::{Duration, Instant},
};
use tokio::{task::JoinSet, time};

const TICKS: u64 = 200;

#[tokio::test(flavor = "multi_thread")]
#[ignore = "opens one loopback QUIC connection per guest"]
async fn sharing_above_one_visible_roster() -> Result<()> {
    let players = std::env::var("RUSTCRAFT_STRESS_PLAYERS").map_or(Ok(128u32), |s| s.parse())?;
    ensure!((MAX_PEERS as u32 + 2..=MAX_PLAYERS).contains(&players));
    time::timeout(Duration::from_secs(90), run(players)).await?
}

async fn run(players: u32) -> Result<()> {
    let root = tempfile::tempdir()?;
    // Client profiles normally live on other machines. Keep synchronous
    // key creation and fsync out of the shared network executor.
    for i in 0..players - 1 {
        rustcraft_net::identity::player_key(&root.path().join(format!("guest{i}")))?;
    }
    let mut world = World::new(91);
    let mut slot = SlotState {
        player: &mut Player::at_spawn(&mut world),
        world: &mut world,
        life: &mut Life::default(),
        explorer: &mut Explorer::default(),
        parked: &mut BTreeMap::new(),
        other_life: &mut BTreeMap::new(),
    };
    slot.explorer.owner = 716;
    let mut driver = slot.open()?;
    slot.advance(&mut driver);
    driver.start_sharing(
        &root.path().join("host"),
        "127.0.0.1:0".parse()?,
        players,
        vec![],
    )?;
    let invite = driver.sharing().unwrap().invitation();
    let mut target = Target::direct(invite.address, invite.code.clone());
    target.fingerprint = Some(invite.fingerprint);
    let start = Arc::new(OnceLock::<u64>::new());
    let mut tasks: JoinSet<Result<(Client, Vec<Duration>)>> = JoinSet::new();
    let mut live = Vec::new();
    let mut exchanges = Vec::<Duration>::new();
    let mut fewest = usize::MAX;
    let mut durations = Vec::new();
    let mut clock = time::interval(TICK_DURATION);
    let count = players as usize - 1;
    let mut launched = 0;
    let mut began = Instant::now();
    let mut elapsed = Duration::ZERO;
    while live.len() < count {
        tokio::select! {
            Some(done) = tasks.join_next() => {
                let (client, samples) = done?.with_context(|| format!(
                    "launched {launched}, admitted {}, tick {}",
                    driver.sharing().unwrap().guests().count(), driver.tick()
                ))?;
                ensure!(!samples.is_empty(), "guest missed all measured ticks");
                fewest = fewest.min(samples.len());
                exchanges.extend(samples);
                // Keep the session connected until the owner stops sharing.
                live.push(client);
            }
            _ = clock.tick() => {
                // Ramp admissions without interrupting play for existing guests.
                let end = (launched + 32).min(count);
                for i in launched..end {
                    let folder = root.path().join(format!("guest{i}"));
                    let target = target.clone();
                    let start = start.clone();
                    tasks.spawn(play(target, i, folder, start));
                }
                launched = end;
                let before = Instant::now();
                slot.advance(&mut driver);
                let took = before.elapsed();
                if start.get().is_some() {
                    if durations.len() < TICKS as usize {
                        durations.push(took);
                        elapsed = began.elapsed();
                    }
                } else if driver.sharing().unwrap().guests().count() == count {
                    assert_eq!(driver.take_peers().len(), MAX_PEERS);
                    began = Instant::now();
                    start.set(driver.tick()).unwrap();
                }
            }
        }
    }
    assert_eq!(durations.len(), TICKS as usize);
    assert_eq!(driver.sharing().unwrap().guests().count(), count);
    let mut saved = Guests::default();
    let snapshot = Instant::now();
    driver.checkpoint_guests(&mut saved);
    let checkpoint = snapshot.elapsed();
    saved.validate(slot.explorer)?;
    assert_eq!(saved.records.len(), count);
    slot.stop_sharing(&mut driver);
    assert!(driver.sharing().is_none());
    assert_eq!(slot.explorer.owner, 716);
    let mut settled = Guests::default();
    driver.checkpoint_guests(&mut settled);
    settled.validate(slot.explorer)?;
    assert_eq!(settled.records.len(), count);
    let identities = |guests: &Guests| {
        guests
            .records
            .iter()
            .map(|g| (g.key, g.explorer.owner))
            .collect::<BTreeMap<_, _>>()
    };
    assert_eq!(identities(&saved), identities(&settled));
    let tick = driver.tick();
    drop(driver);
    let file = root.path().join("guests.json");
    std::fs::write(&file, serde_json::to_vec(&settled)?)?;
    let restored: Guests = serde_json::from_slice(&std::fs::read(&file)?)?;
    let mut reopened = slot.open()?;
    reopened.restore_guests(slot.explorer, &restored)?;
    let mut round_trip = Guests::default();
    reopened.checkpoint_guests(&mut round_trip);
    assert_eq!(round_trip.records.len(), count);
    assert_eq!(identities(&settled), identities(&round_trip));
    assert_eq!(reopened.tick(), tick);
    assert!(reopened.sharing().is_none());
    durations.sort_unstable();
    exchanges.sort_unstable();
    println!(
        "players={players} ticks={TICKS} tps={:.2} over_budget={} tick_p99={:?} samples={} fewest={fewest} exchange_p99={:?} max={:?} guest_snapshot={checkpoint:?}",
        TICKS as f64 / elapsed.as_secs_f64(),
        durations.iter().filter(|&&t| t > TICK_DURATION).count(),
        durations[(durations.len() * 99).div_ceil(100) - 1],
        exchanges.len(),
        exchanges[(exchanges.len() * 99).div_ceil(100) - 1],
        exchanges.last().unwrap()
    );
    Ok(())
}

async fn play(
    target: Target,
    i: usize,
    folder: std::path::PathBuf,
    start: Arc<OnceLock<u64>>,
) -> Result<(Client, Vec<Duration>)> {
    let (mut client, arrival) = Client::connect(target, &format!("Guest{i}"), &folder)
        .await
        .with_context(|| format!("guest {i} joining"))?;
    let mut last = arrival.tick;
    let mut samples = Vec::new();
    loop {
        let sent = Instant::now();
        let frame = client
            .exchange(Input::default())
            .await
            .with_context(|| format!("guest {i} after tick {last}"))?;
        ensure!(frame.tick > last, "guest {i} tick did not advance");
        last = frame.tick;
        if let Some(first) = start.get().copied()
            && last > first
        {
            ensure!(frame.peers.len() == MAX_PEERS);
            if last <= first + TICKS {
                samples.push(sent.elapsed());
            }
            if last >= first + TICKS {
                return Ok((client, samples));
            }
        }
    }
}
