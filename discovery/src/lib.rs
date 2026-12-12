//! Host leases and short-lived admissions. Gameplay travels directly to the host.
mod registry;
mod ticket;
pub use registry::Registry;
pub use ticket::{Tickets, host_id, registration_secret};

pub mod pb {
    tonic::include_proto!("rustcraft.discovery.v1");
}

use std::time::Duration;
use tonic::transport::{Channel, ClientTlsConfig, Endpoint};

pub type Error = Box<dyn std::error::Error + Send + Sync>;

async fn channel(url: &str) -> Result<Channel, Error> {
    let mut endpoint = Endpoint::from_shared(url.to_owned())?
        .connect_timeout(Duration::from_secs(3))
        .timeout(Duration::from_secs(4));
    match endpoint.uri().scheme_str() {
        Some("https") => {
            endpoint = endpoint.tls_config(ClientTlsConfig::new().with_native_roots())?
        }
        Some("http")
            if matches!(
                endpoint.uri().host(),
                Some("localhost" | "127.0.0.1" | "[::1]" | "::1")
            ) => {}
        _ => return Err("Set an https:// directory address or use http:// on loopback.".into()),
    }
    Ok(endpoint.connect().await?)
}

/// Use platform trust for HTTPS. Cleartext is reserved for loopback development.
pub async fn connect(url: &str) -> Result<pb::directory_client::DirectoryClient<Channel>, Error> {
    Ok(pb::directory_client::DirectoryClient::new(
        channel(url).await?,
    ))
}

pub async fn check_health(url: &str) -> Result<(), Error> {
    use tonic::server::NamedService;
    use tonic_health::pb::{
        HealthCheckRequest, health_check_response::ServingStatus, health_client::HealthClient,
    };
    let result = HealthClient::new(channel(url).await?)
        .check(HealthCheckRequest {
            service: pb::directory_server::DirectoryServer::<Registry>::NAME.to_owned(),
        })
        .await?
        .into_inner();
    if result.status() != ServingStatus::Serving {
        return Err("Directory is not serving requests".into());
    }
    Ok(())
}
