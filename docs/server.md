# Host a private RustCraft world

Use the game and server from the same release. A private world needs one UDP port and a shared invite. Friends can connect directly without a directory, account or browser session.

## Start with Docker

Use current Docker Desktop or Docker Engine 28+ with the Compose plugin and Linux containers. Older engines have a [loopback publishing caveat](https://docs.docker.com/engine/network/port-publishing/). Choose one route.

**From source.** In the repository root, run the command below. Compose builds the server locally from the locked Rust workspace. No GitHub package access or local Rust installation is required.

```sh
docker compose up -d --build --wait
```

**From a release.** Save the release’s `compose.yaml` in its own folder and open a terminal there. It pins the server image for that release. If the image is private, first run `docker login ghcr.io -u YOUR_GITHUB_USERNAME` and enter a classic personal access token with `read:packages` at the password prompt. Your account needs access to the package. [GitHub Container Registry instructions](https://docs.github.com/en/packages/working-with-a-github-packages-registry/working-with-the-container-registry)

```sh
docker compose up -d --wait
```

Once the server is healthy, read the invite in a private terminal.

```sh
docker compose exec server cat /data/join-code
```

1. Open **Join game** and enter your player name.
2. Paste the invite into **Private join code** and enter `127.0.0.1:45210` in **Direct IP and UDP port**.
3. Choose **Direct connect**. The separate **Join by code** button is for directory-hosted games.

The first launch generates a random 32-character code and a host key. The health check verifies the actual QUIC listener against this world’s certificate without joining as a player. The server runs as an unprivileged user with a read-only root filesystem, writes to the `world` volume at `/data` and publishes only the game port. LAN announcements, directory registration, status queries and remote administration are off.

## Invite another computer

The default address works on the Docker host only. To play together, create a file named `.env` next to `compose.yaml`. Replace the sample address with the host’s own private LAN or VPN IPv4 address.

```dotenv
RUSTCRAFT_BIND_IP=192.168.1.25
RUSTCRAFT_PORT=45210
```

Run `docker compose up -d --wait` again. Allow UDP on that port only from the intended network. Check `docker compose port --protocol udp server 45210` and give friends the displayed address and invite privately. On the host, use the same new address. For friends elsewhere, a private VPN avoids exposing the service to the internet. Anyone with the invite and network access can join unless you also enable the allowlist.

Direct connections encrypt gameplay and remember the host certificate by IP and port on first contact. For a verified first connection, ask the host for the 64 hex characters after `certificate` in `docker compose logs server` through a trusted channel. Paste them under **Verify host** before choosing **Direct connect**. RustCraft checks the fingerprint before sending the invite. Without a supplied fingerprint, make that first connection on a trusted network.

If a certificate changes, RustCraft blocks reconnection until you confirm the replacement with the host and enter its fingerprint under **Verify host**. Keep the server’s `host.key` and each player’s `player.key` secret. Players using the same computer need separate `RUSTCRAFT_DATA_DIR` profiles.

## Keep and manage your world

- **Status** — `docker compose ps` and `docker compose logs --tail 30 server` show health, the certificate fingerprint and startup errors. The generated invite stays out of logs.
- **Stop** — `docker compose down` requests a final checkpoint. Run `docker compose up -d --wait` in the same folder to return. The [named volume survives normal shutdown](https://docs.docker.com/reference/cli/docker/compose/down/). **Adding `--volumes` or `-v` deletes this world.** Changing the Compose project name can select a different volume.
- **Back up** — Run `docker compose stop server`, then `docker compose cp server:/data ./rustcraft-backup` with a new backup path. Protect this folder as a secret. Start again with `docker compose up -d --wait`. Back up before upgrading both client and server together.
- **Rotate a leaked invite** — Run `docker compose exec server rm /data/join-code`, then `docker compose up -d --force-recreate --wait`. Recreating the container ends old sessions and generates a fresh code while retaining the world and certificate. Read the new invite using the command above.
- **Administer** — Run `docker compose attach server` and type `list`, `save-all` or `help`. To restrict future joins, use `whitelist add PLAYER_KEY` for each trusted player before `whitelist on`. Confirm public identity keys from `list` with their owners. Display names can be reused. Grant `op PLAYER_KEY` only to people you trust to administer the world. Type `stop` to save and exit.
- **Customize** — Under `services.server` in the Compose file, add a line such as `command: ["--seed", "Highlands", "--capacity", "6", "--pvp", "false"]`. Run `docker compose up -d --wait` to apply it. Seed, `--creative` and `--no-structures` apply to new worlds. The default capacity is eight, with a maximum of 32.

## Run the packaged server directly

In the extracted game folder, run the server below. On Windows use `.\rustcraft-server.exe` as the executable.

```sh
./rustcraft-server --world shared-world --private --seed Highlands
```

Read `shared-world/join-code` and use the same join steps. The default bind is `127.0.0.1:45210`. Add `--bind 192.168.1.25:45210` with your own LAN or VPN address to invite friends. For a supplied code, set `RUSTCRAFT_JOIN_CODE` instead of `--private` using 8–64 visible ASCII characters without spaces. Keep secrets out of shell history. A remote bind without a code requires explicit `--public`.

Use `--help` for additional settings. Type `stop` in the server console to save. The optional `--rcon` TCP console only accepts loopback bindings and requires a 12–1024 byte `RUSTCRAFT_RCON_PASSWORD`. Its protocol sends credentials in plaintext, so keep it off unless needed and use an SSH tunnel for remote access.

## Troubleshooting

| Symptom | What to check |
| --- | --- |
| Image pull denied | Check package access or build from source. A downloaded release Compose file belongs in a separate folder from the source override. |
| Port already in use | Change `RUSTCRAFT_PORT` in `.env` and restart with `docker compose up -d --wait`. |
| Join times out | Verify `docker compose ps` reports healthy. Check the published host IP, UDP port and firewall. Other machines cannot reach your loopback address. |
| Invite rejected | Copy the current invite exactly and use **Direct connect**. After six failed attempts from one IP, wait one minute. |
| Already connected or incompatible | Give each player a unique profile and use the matching client release. |
| World appears empty | Check the project folder and `docker volume ls` before creating or deleting anything. |

Developers can run `./scripts/check-server-container.sh` from a source checkout with Rust and Docker to exercise a disposable, isolated world. The check uses two real game clients, tests authorization and shared chat, then recreates the container and verifies the saved player state, identity and invite.
