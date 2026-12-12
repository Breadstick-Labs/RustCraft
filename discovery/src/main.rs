use rustcraft_discovery::{Error, Registry, pb::directory_server::DirectoryServer};
use std::{env, fs, net::SocketAddr};
use tonic::transport::{Identity, Server, ServerTlsConfig};

async fn shutdown() {
    #[cfg(unix)]
    {
        let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("register SIGTERM");
        tokio::select! { _=term.recv()=>(), _=tokio::signal::ctrl_c()=>() }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}

#[tokio::main]
async fn main() -> Result<(), Error> {
    let mut args = env::args().skip(1);
    let mut address =
        env::var("RUSTCRAFT_DIRECTORY_BIND").unwrap_or_else(|_| "127.0.0.1:50051".into());
    match args.next().as_deref() {
        Some("--version" | "-V") => {
            println!("rustcraft-directory {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        Some("--check") => {
            let url = args
                .next()
                .ok_or("Expected a directory URL after --check")?;
            if args.next().is_some() {
                return Err("Unexpected extra arguments".into());
            }
            rustcraft_discovery::check_health(&url).await?;
            println!("Directory is serving");
            return Ok(());
        }
        Some("--bind") => address = args.next().ok_or("Expected IP:port after --bind")?,
        Some("--help" | "-h") => {
            println!(
                "Usage: rustcraft-directory [--bind IP:PORT | --check URL]\nFor non-loopback addresses, set RUSTCRAFT_TLS_CERT and RUSTCRAFT_TLS_KEY to PEM file paths."
            );
            return Ok(());
        }
        Some(_) => return Err("Unknown option. Use --help.".into()),
        None => (),
    }
    if args.next().is_some() {
        return Err("Unexpected extra arguments".into());
    }
    let addr: SocketAddr = address.parse()?;
    let mut builder = Server::builder();
    match (
        env::var_os("RUSTCRAFT_TLS_CERT"),
        env::var_os("RUSTCRAFT_TLS_KEY"),
    ) {
        (Some(cert), Some(key)) => {
            builder = builder.tls_config(
                ServerTlsConfig::new()
                    .identity(Identity::from_pem(fs::read(cert)?, fs::read(key)?)),
            )?
        }
        (None, None) if addr.ip().is_loopback() => (),
        (None, None) => return Err("Remote directories require TLS. Set RUSTCRAFT_TLS_CERT and RUSTCRAFT_TLS_KEY or bind to loopback.".into()),
        _ => return Err("Set both RUSTCRAFT_TLS_CERT and RUSTCRAFT_TLS_KEY.".into()),
    }
    let (reporter, health) = tonic_health::server::health_reporter();
    reporter.set_serving::<DirectoryServer<Registry>>().await;
    let service = DirectoryServer::new(Registry::default()).max_decoding_message_size(16 * 1024);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    println!("Directory listening on {}", listener.local_addr()?);
    builder
        .concurrency_limit_per_connection(64)
        .add_service(health)
        .add_service(service)
        .serve_with_incoming_shutdown(
            tokio_stream::wrappers::TcpListenerStream::new(listener),
            shutdown(),
        )
        .await?;
    Ok(())
}
