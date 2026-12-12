# Multiplayer directory

For a private game, use **Direct connect** with the host’s address and invite. Skip this service unless you need public listings or the separate **Join by code** lookup. A directory receives each registered host’s invite and can sign admissions. Use only a directory you trust.

The directory registers hosts, lists public worlds, and issues short-lived admission tickets. The client takes the advertised UDP endpoint and certificate from the handshake and opens a separate QUIC connection to the game host. An established session can continue through a directory outage. Hosts renew their listings periodically. A restart rebuilds the directory from these renewals.

## Run locally

From the workspace, start the directory in its own terminal.

```sh
cargo run --locked --profile desktop -p rustcraft-discovery --bin rustcraft-directory -- --bind 127.0.0.1:50051
```

Use `http://127.0.0.1:50051` in the native host and join screens on this computer. The server also implements the standard gRPC health protocol. Run the bundled probe with `rustcraft-directory --check http://127.0.0.1:50051`. With grpc-health-probe installed, run `grpc-health-probe -addr=127.0.0.1:50051`. The service-specific check takes `-service=rustcraft.discovery.v1.Directory`.

## Host the directory

For remote access, use an HTTPS endpoint with a certificate trusted by players’ operating systems. The process requires TLS on every non-loopback bind. Set `RUSTCRAFT_TLS_CERT` and `RUSTCRAFT_TLS_KEY` to PEM certificate-chain and private-key paths. Use `RUSTCRAFT_DIRECTORY_BIND` or `--bind` to set the TCP address. An HTTP/2 reverse proxy with gRPC support can also terminate TLS on the same host as a loopback directory.

To use Docker, build from the repository root and mount your certificate files from outside the checkout. Grant container UID 65532 read access to both files. Keep the private key restricted.

```sh
docker build -f discovery/Dockerfile -t rustcraft-directory .
docker run --rm --read-only --cap-drop ALL --security-opt no-new-privileges \
  -p 50051:50051/tcp \
  --mount type=bind,src=/srv/rustcraft/tls,dst=/tls,readonly \
  -e RUSTCRAFT_TLS_CERT=/tls/fullchain.pem -e RUSTCRAFT_TLS_KEY=/tls/key.pem \
  rustcraft-directory
```

Check the service with `rustcraft-directory --check https://directory.example.org:50051`, replacing the example hostname with the one covered by your certificate.

Each registered host also needs a UDP address reachable by its players. For example, on a shared VPN, pass `--bind 10.0.0.5:45210 --advertise 10.0.0.5:45210 --private --directory https://directory.example.org:50051` to the game server with your actual addresses. Use `--public` instead of `--private` only if you want to publish an open listing.

## Admission

The host derives a 32-byte registration credential from the world’s secret, directory URL and invite. Changing the directory or invite revokes tickets from the previous registration. A lease lasts 35 seconds. The public list contains compatible games, occupancy and capacity. Joining a private game requires its code. Join-code attempts are limited per source IP. The directory keeps registrations in memory. Run one instance per directory address.

A successful join returns the host certificate, its SHA-256 fingerprint, the endpoint, and a 20-second HMAC-authenticated ticket bound to the host and player identity. The game host checks admission, proof of player identity, and available capacity on connection. Only the game host handles live gameplay, player profiles, and world saves.
