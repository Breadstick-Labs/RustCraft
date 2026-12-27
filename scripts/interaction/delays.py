"""Opt-in fault timing in the separate trace build only."""

from pathlib import Path


def instrument(stage: Path):
    def insert(file, needle, replacement):
        path = stage / file
        text = path.read_text()
        if text.count(needle) != 1:
            raise ValueError(f"Inspect the updated {file} before staging delays")
        path.write_text(text.replace(needle, replacement))

    # The simulation lock spans admission, so the next tick necessarily sees
    # this flag. Mark each inventory opening, never a packet body or identity.
    host = "multiplayer/src/host.rs"
    insert(
        host,
        "mod session;",
        """mod session;
static DELAY_PROBE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn delay_probe(kind: &str, ms: u64) {
    if std::env::var("RUSTCRAFT_TRACE_HOLD").as_deref() == Ok(kind) {
        let started = std::time::Instant::now();
        std::thread::sleep(std::time::Duration::from_millis(ms));
        eprintln!("RCT,hold,{kind},{}", started.elapsed().as_micros());
    }
}""",
    )
    insert(
        "multiplayer/src/host/session.rs",
        "let (_, edge) = simulation.submit(id, packet.request.input)?;",
        """let (_, edge) = simulation.submit(id, packet.request.input)?;
        if matches!(packet.request.input.command, Some(rustcraft_survival::life::Command::Inventory)) {
            super::DELAY_PROBE.store(true, std::sync::atomic::Ordering::Relaxed);
        }""",
    )
    # A regular autosave can still be running on the requested tick.
    # Attach the delay to the actual write, even if it starts a tick later.
    insert(
        host,
        "let mut saving: Option<JoinHandle<Result<()>>> = None;",
        """let mut saving: Option<JoinHandle<Result<()>>> = None;
            let mut pending_delay = false;""",
    )
    insert(
        host,
        "                        state.step();",
        """                        let probe = DELAY_PROBE.swap(false, std::sync::atomic::Ordering::Relaxed);
                        if probe {
                            delay_probe("tick", 150);
                            if std::env::var("RUSTCRAFT_TRACE_HOLD").as_deref() == Ok("checkpoint") {
                                pending_delay = true;
                                state.save_requested = true;
                            }
                        }
                        state.step();""",
    )
    insert(
        host,
        "saving = Some(tokio::task::spawn_blocking(move || checkpoint.write()));",
        """let slow = std::mem::take(&mut pending_delay);
                            saving = Some(tokio::task::spawn_blocking(move || {
                                if slow { delay_probe("checkpoint", 500); }
                                checkpoint.write()
                            }));""",
    )
    # Delay just the central fixture column on the real desktop mesh pool.
    # Never block the browser main thread or the terrain consumer.
    insert(
        "native/src/streaming.rs",
        "            let [column, sides @ ..] = columns.as_ref();",
        """            #[cfg(all(feature = "interaction-trace", not(target_arch = "wasm32")))]
            if pos.x == 0 && pos.z == 0
                && std::env::var("RUSTCRAFT_TRACE_HOLD").as_deref() == Ok("terrain")
            {
                crate::interaction::mark("terrain_wait", 0, 0);
                std::thread::sleep(std::time::Duration::from_millis(150));
                crate::interaction::mark("terrain_ready", 0, 0);
            }
            let [column, sides @ ..] = columns.as_ref();""",
    )
