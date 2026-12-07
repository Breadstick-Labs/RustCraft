use crate::{host_id, pb::*, ticket};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap},
    net::{IpAddr, SocketAddr},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tonic::{Request, Response, Status};

const LEASE: Duration = Duration::from_secs(35);
const WINDOW: Duration = Duration::from_secs(30);
const MAX_HOSTS: usize = 4096;

struct Host {
    data: Registration,
    until: Instant,
}

#[derive(Default)]
struct State {
    hosts: BTreeMap<String, Host>,
    private_attempts: HashMap<IpAddr, (Instant, u32)>,
}

impl State {
    fn expire(&mut self) {
        let now = Instant::now();
        self.hosts.retain(|_, host| host.until > now);
        self.private_attempts.retain(|_, (end, _)| *end > now);
    }

    fn check_attempt(&mut self, addr: IpAddr) -> Result<(), Status> {
        if self.private_attempts.len() >= 8192 && !self.private_attempts.contains_key(&addr) {
            return Err(Status::resource_exhausted("Directory busy"));
        }
        let (_, attempts) = self
            .private_attempts
            .entry(addr)
            .or_insert((Instant::now() + WINDOW, 0));
        if *attempts >= 12 {
            return Err(Status::resource_exhausted(
                "Too many join-code attempts. Try again in 30 seconds.",
            ));
        }
        *attempts += 1;
        Ok(())
    }
}

#[derive(Clone, Default)]
pub struct Registry(Arc<Mutex<State>>);

fn listing(id: &str, r: &Registration) -> Listing {
    Listing {
        id: id.to_owned(),
        name: r.name.clone(),
        players: r.players,
        capacity: r.capacity,
        protocol: r.protocol,
    }
}

#[tonic::async_trait]
impl directory_server::Directory for Registry {
    async fn register(&self, req: Request<Registration>) -> Result<Response<Lease>, Status> {
        let r = req.into_inner();
        let endpoint: SocketAddr = r.endpoint.parse().map_err(|_| {
            Status::invalid_argument("Provide a reachable IP address and UDP port.")
        })?;
        if endpoint.port() == 0
            || endpoint.ip().is_unspecified()
            || endpoint.ip().is_multicast()
            || r.secret.len() != 32
            || r.certificate.is_empty()
            || r.certificate.len() > 8192
            || r.name.trim().is_empty()
            || r.name.len() > 96
            || r.name.chars().any(char::is_control)
            || !(1..=1024).contains(&r.capacity)
            || r.players > r.capacity
            || r.protocol == 0
            || (!r.join_code.is_empty()
                && (!(8..=64).contains(&r.join_code.len())
                    || !r.join_code.bytes().all(|b| b.is_ascii_graphic())))
        {
            return Err(Status::invalid_argument("Invalid host registration"));
        }
        let id = host_id(&r.secret);
        let mut state = self.0.lock().expect("directory state");
        state.expire();
        if state.hosts.len() >= MAX_HOSTS && !state.hosts.contains_key(&id) {
            return Err(Status::resource_exhausted("Directory full"));
        }
        if !r.join_code.is_empty()
            && state
                .hosts
                .iter()
                .any(|(key, host)| key != &id && host.data.join_code == r.join_code)
        {
            return Err(Status::already_exists("Choose a different join code"));
        }
        state.hosts.insert(
            id.clone(),
            Host {
                data: r,
                until: Instant::now() + LEASE,
            },
        );
        Ok(Response::new(Lease {
            host_id: id,
            lifetime_seconds: LEASE.as_secs() as u32,
        }))
    }

    async fn list(&self, req: Request<ListRequest>) -> Result<Response<Listings>, Status> {
        let version = req.into_inner().protocol;
        let mut state = self.0.lock().expect("directory state");
        state.expire();
        let hosts = state
            .hosts
            .iter()
            .filter(|(_, h)| h.data.join_code.is_empty() && h.data.protocol == version)
            .map(|(id, h)| listing(id, &h.data))
            .collect();
        Ok(Response::new(Listings { hosts }))
    }

    async fn join(&self, req: Request<JoinRequest>) -> Result<Response<Admission>, Status> {
        let addr = req
            .remote_addr()
            .map(|s| s.ip())
            .unwrap_or([127, 0, 0, 1].into());
        let j = req.into_inner();
        if j.identity.len() != 32 || j.host_id.len() > 64 || j.join_code.len() > 64 {
            return Err(Status::invalid_argument("Invalid handshake"));
        }
        let mut state = self.0.lock().expect("directory state");
        state.expire();
        let host = if j.join_code.is_empty() {
            state
                .hosts
                .get(&j.host_id)
                .filter(|h| h.data.join_code.is_empty())
        } else {
            state.check_attempt(addr)?;
            state
                .hosts
                .iter()
                .find(|(id, h)| {
                    (j.host_id.is_empty() || **id == j.host_id) && h.data.join_code == j.join_code
                })
                .map(|(_, h)| h)
        }
        .ok_or_else(|| Status::not_found("Game unavailable"))?;
        let r = &host.data;
        if r.protocol != j.protocol {
            return Err(Status::failed_precondition("Incompatible game version"));
        }
        if r.players >= r.capacity {
            return Err(Status::resource_exhausted("Game full"));
        }
        Ok(Response::new(Admission {
            endpoint: r.endpoint.clone(),
            certificate: r.certificate.clone(),
            fingerprint: Sha256::digest(&r.certificate).to_vec(),
            ticket: ticket::issue(&r.secret, &j.identity),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use directory_server::Directory;

    fn host(secret: u8, code: &str) -> Registration {
        Registration {
            secret: vec![secret; 32],
            name: "Cinder".into(),
            endpoint: "127.0.0.1:4050".into(),
            certificate: vec![3; 32],
            players: 1,
            capacity: 4,
            protocol: 1,
            join_code: code.into(),
        }
    }

    #[tokio::test]
    async fn private_codes_public_lists_leases_and_renewals() {
        let registry = Registry::default();
        let public = host(2, "");
        let private = host(3, "private-78451");
        let list = || Request::new(ListRequest { protocol: 1 });
        for h in [&public, &private] {
            registry.register(Request::new(h.clone())).await.unwrap();
        }
        assert!(
            registry
                .register(Request::new(host(5, &private.join_code)))
                .await
                .is_err()
        );
        let listed = registry.list(list()).await.unwrap().into_inner().hosts;
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, host_id(&public.secret));
        let mut join = JoinRequest {
            identity: vec![8; 32],
            protocol: 1,
            host_id: host_id(&private.secret),
            join_code: String::new(),
        };
        assert_eq!(
            registry
                .join(Request::new(join.clone()))
                .await
                .unwrap_err()
                .code(),
            tonic::Code::NotFound
        );
        join.host_id.clear();
        join.join_code.clone_from(&private.join_code);
        let admission = registry
            .join(Request::new(join))
            .await
            .unwrap()
            .into_inner();
        assert_eq!(
            admission.fingerprint,
            Sha256::digest(&private.certificate).as_slice()
        );
        crate::Tickets::default()
            .consume(&private.secret, &[8; 32], &admission.ticket)
            .unwrap();
        let id = host_id(&public.secret);
        registry.0.lock().unwrap().hosts.get_mut(&id).unwrap().until = Instant::now();
        assert!(
            registry
                .list(list())
                .await
                .unwrap()
                .into_inner()
                .hosts
                .is_empty()
        );
        let mut full = public;
        full.players = 4;
        registry.register(Request::new(full)).await.unwrap();
        assert_eq!(
            registry.list(list()).await.unwrap().into_inner().hosts[0].players,
            4
        );
        let request = JoinRequest {
            identity: vec![8; 32],
            protocol: 1,
            host_id: id,
            join_code: String::new(),
        };
        assert_eq!(
            registry
                .join(Request::new(request))
                .await
                .unwrap_err()
                .code(),
            tonic::Code::ResourceExhausted
        );
    }

    #[tokio::test]
    async fn repeated_invalid_codes_are_rate_limited() {
        let registry = Registry::default();
        let req = JoinRequest {
            identity: vec![8; 32],
            protocol: 1,
            host_id: String::new(),
            join_code: "unknown-code".into(),
        };
        for _ in 0..12 {
            assert_eq!(
                registry
                    .join(Request::new(req.clone()))
                    .await
                    .unwrap_err()
                    .code(),
                tonic::Code::NotFound
            );
        }
        assert_eq!(
            registry.join(Request::new(req)).await.unwrap_err().code(),
            tonic::Code::ResourceExhausted
        );
    }
}
