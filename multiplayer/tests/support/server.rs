//! Exercise a real dedicated server without inheriting a developer's world or settings.
use anyhow::{Context, Result};
use std::{
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
    sync::mpsc,
    time::{Duration, Instant},
};

pub(crate) struct Server(pub Child);

impl Server {
    pub fn command() -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_rustcraft-server"));
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("RUSTCRAFT_") {
                cmd.env_remove(name);
            }
        }
        cmd
    }

    pub fn spawn(command: &mut Command) -> Result<(Self, mpsc::Receiver<String>)> {
        let mut child = Self(
            command
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()?,
        );
        let output = child.0.stdout.take().context("server output")?;
        let (send, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if send.send(line).is_err() {
                    break;
                }
            }
        });
        Ok((child, lines))
    }

    pub fn wait_until_stopped(&mut self) -> Result<()> {
        let end = Instant::now() + Duration::from_secs(12);
        loop {
            if let Some(status) = self.0.try_wait()? {
                anyhow::ensure!(status.success(), "server exited with {status}");
                return Ok(());
            }
            anyhow::ensure!(Instant::now() < end, "server shutdown timed out");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
