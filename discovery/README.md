# Multiplayer directory

The directory registers hosts, lists public worlds, and issues short-lived admission tickets. The client takes the advertised UDP endpoint and certificate from the handshake and opens a separate QUIC connection to the game host. An established session can continue through a directory outage. Hosts renew their listings periodically. A restart rebuilds the directory from these renewals.

## Run locally

From the workspace, start the directory in its own terminal.

```sh
cargo run --locked --profile desktop -p faultglass-discovery --bin faultglass-directory -- --bind 127.0.0.1:50051
```

Use `http://127.0.0.1:50051` in the native host and join screens on this computer. The server also implements the standard gRPC health protocol. Run the bundled probe with `faultglass-directory --check http://127.0.0.1:50051`. With grpc-health-probe installed, run `grpc-health-probe -addr=127.0.0.1:50051`. The service-specific check takes `-service=faultglass.discovery.v1.Directory`.

## Host the directory

Run the binary on a VM or build the container from the repository root.

```sh
docker build -f discovery/Dockerfile -t faultglass-directory .
docker run --rm -p 127.0.0.1:50051:50051 faultglass-directory
```

For internet clients, use an HTTPS endpoint with a certificate trusted by players' operating systems. Put an HTTP/2 reverse proxy with gRPC support in front of a private directory listener, or let the process terminate TLS. For native TLS, set `RUSTCRAFT_TLS_CERT` and `RUSTCRAFT_TLS_KEY` to readable PEM certificate-chain and private-key files. Set `RUSTCRAFT_DIRECTORY_BIND` to the listening IP and TCP port, or use `--bind`. Expose that port for gRPC. The default native bind address is loopback. The client accepts plaintext HTTP on loopback for local playtesting.

Each internet game host separately needs a reachable UDP address and port. When hosting behind a home router, forward the game's UDP port to the host and enter the external address in the host settings. LAN or direct connections can operate independently of this service.

## Admission

The host authenticates renewals with its own random 32-byte credential. Its public listing identifier derives from that credential. A lease lasts 35 seconds. The public list contains compatible games, occupancy, and capacity. Joining a private game requires its code. Join-code attempts are limited per source IP. The directory state lives in memory and multiple independent replicas maintain separate lists. Run one instance per directory address.

A successful join returns the host certificate, its SHA-256 fingerprint, the endpoint, and a 20-second HMAC-authenticated ticket bound to the host and player identity. The game host checks admission, proof of player identity, and available capacity on connection. Only the game host handles live gameplay, player profiles, and world saves.
