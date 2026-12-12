//! Exercise the same service executable and generated RPC client available to operators.
use rustcraft_discovery::{Tickets, connect, pb};
use std::{
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
    time::Duration,
};

struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn a_remote_directory_requires_tls_before_binding() {
    let result = Command::new(env!("CARGO_BIN_EXE_rustcraft-directory"))
        .args(["--bind", "192.0.2.1:0"])
        .env_remove("RUSTCRAFT_TLS_CERT")
        .env_remove("RUSTCRAFT_TLS_KEY")
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("require TLS"));
}

#[tokio::test]
async fn published_directory_serves_health_listing_and_a_host_verifiable_handshake() {
    let binary = env!("CARGO_BIN_EXE_rustcraft-directory");
    let child = Command::new(binary)
        .args(["--bind", "127.0.0.1:0"])
        .env_remove("RUSTCRAFT_TLS_CERT")
        .env_remove("RUSTCRAFT_TLS_KEY")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut server = Process(child);
    let output = server.0.stdout.take().unwrap();
    let (send, recv) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = send.send(BufReader::new(output).lines().next());
    });
    let line = recv
        .recv_timeout(Duration::from_secs(15))
        .unwrap()
        .unwrap()
        .unwrap();
    let url = format!(
        "http://{}",
        line.strip_prefix("Directory listening on ").unwrap()
    );
    assert!(
        Command::new(binary)
            .args(["--check", &url])
            .status()
            .unwrap()
            .success()
    );
    let mut client = connect(&url).await.unwrap();
    let secret = vec![92; 32];
    let lease = client
        .register(pb::Registration {
            name: "Strata test".into(),
            secret: secret.clone(),
            endpoint: "127.0.0.1:4040".into(),
            certificate: vec![4; 48],
            players: 0,
            capacity: 2,
            protocol: 7,
            join_code: String::new(),
        })
        .await
        .unwrap()
        .into_inner();
    assert_eq!(lease.lifetime_seconds, 35);
    let listing = client
        .list(pb::ListRequest { protocol: 7 })
        .await
        .unwrap()
        .into_inner()
        .hosts;
    assert_eq!(listing[0].id, lease.host_id);
    let identity = vec![12; 32];
    let admission = client
        .join(pb::JoinRequest {
            host_id: lease.host_id,
            join_code: String::new(),
            identity: identity.clone(),
            protocol: 7,
        })
        .await
        .unwrap()
        .into_inner();
    Tickets::default()
        .consume(&secret, &identity, &admission.ticket)
        .unwrap();
}
