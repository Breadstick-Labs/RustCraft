# Host a private RustCraft world

Use the same build for the game, server and any agents. Desktop and browser players share one world and one private invite. The desktop updater replaces only the game client. Update the host and agents separately.

If you see **RustCraft version mismatch**, check the build on both ends. Two previews can show the same release label while using different wire revisions or registry mappings. A content mismatch can change what an ID means even when the number of entries stays the same. The server rejects an incompatible join before adding the player. Update the older installation and reload any open browser game before trying again.

For 1.6.0, update the server, desktop game, browser files and text agents together. Wire revision 36 requires matching game definitions. The game includes Classic. Desktop players can use local terrain and mob artwork without changing what other players see.

[Back up the world](#keep-and-manage-your-world) before switching builds. See [world upgrades and rollback](world-upgrades.md#stopped-server) for offline inspection, dry runs and the automatic recovery folder. To roll back, keep the upgraded world separate and [restore a pre-upgrade backup](#verify-and-restore-a-private-backup) with the matching server, game and agents. The restored copy loses any play since that backup. Preview saves may be incompatible or lack new features. Start a fresh world for the latest terrain and structures.

Operators can use `/give Pat 383:100` for a [horse](horse-care.md) spawn egg or `/give Pat 514` for netherite horse armor. Replace `Pat` with the player’s name. Try `/give Pat 149` for a stonecutter, `/give Pat 150:1` for a cobblestone wall, `/give Pat 167` for deepslate or `/give Pat 560` for Nether Quartz. When players share a stonecutter, each keeps a separate input. Unused blocks return on closing the menu or disconnecting.

During loading the game rejects dispensers with more than nine stacks and chest carts with more than 27. It leaves excess cargo intact.

[Run Docker directly](#pull-and-run-directly) · [Use Compose](#start-with-docker) · [Change settings](#server-settings) · [Join from a browser](#join-from-the-browser) · [Back up a world](#keep-and-manage-your-world)

## Join a desktop LAN game

Open **Invite to LAN** on the host. On the other computer choose **Join game → Find LAN games** or enter the host IP, such as `192.168.1.25`. Desktop games use UDP 45210 by default. If the host changes it in **Advanced network settings**, use the copied address including the custom port, such as `192.168.1.25:50000`.

If the host does not answer, confirm both computers are on the same trusted network and the game is still shared. Guest Wi-Fi can isolate devices. Check that the address belongs to the host's active network adapter.

On Windows, a declined firewall prompt may not return. On the host, open **Friends can’t connect? → Open Windows Firewall**. Choose **Allow an app or feature through Windows Defender Firewall → Change settings**. Enable the current RustCraft executable for **Private** networks only. If missing, choose **Allow another app** and use **Copy game path** to find it. Check that the trusted home network uses the Private profile. Keep the firewall enabled. Retry from the other computer.

## Start with Docker

Use current Docker Desktop or Docker Engine 28+ with the Compose plugin and Linux containers. Older engines have a [loopback publishing caveat](https://docs.docker.com/engine/network/port-publishing/). Choose one route. Compose and direct Docker commands use separate named volumes by default.

**From source.** In the repository root, run the command below. Compose builds the server locally from the locked Rust workspace. No GitHub package access or local Rust installation is required.

```sh
docker compose up -d --build --wait
```

**From a release.** Save [compose.yaml](https://github.com/Breadstick-Labs/RustCraft/releases/latest/download/compose.yaml) from the same release as your player in an empty folder and open a terminal there. It pins the public multi-platform image by digest. No registry login is required.

```sh
docker compose up -d --wait
```

Once the server is healthy, read the invite in a private terminal.

```sh
docker compose exec server cat /data/join-code
```

1. Open **Join game** and enter your player name.
2. On the host computer, enter `127.0.0.1` in **Game address**.
3. Expand **Private game code**, paste the invite and choose **Direct connect**.

The first launch generates a random 32-character code and a host key. The health check verifies the actual QUIC listener against this world’s certificate without joining as a player. The server runs as an unprivileged user with a read-only root filesystem, writes to the `world` volume at `/data` and maps both game ports to loopback by default. LAN announcements, status queries and remote administration are off.

## Pull and run directly

Open a terminal and run each command on its own line. Docker selects Linux AMD64 or ARM64 automatically. The [website](https://rustcraft.breadsticklabs.com/#server) shows the same commands pinned to the current game version. Use its version tag in place of `latest` to stay on that release.

```sh
docker pull ghcr.io/breadstick-labs/rustcraft-server:latest
docker run -dit --name rustcraft --stop-timeout 45 -v rustcraft-world:/data -p 127.0.0.1:45210:45210/udp -p 127.0.0.1:45211:45211/tcp ghcr.io/breadstick-labs/rustcraft-server:latest
docker ps
```

When the container shows **healthy**, read your private invite.

```sh
docker exec rustcraft cat /data/join-code
```

Use `docker stop rustcraft` and `docker start rustcraft` to stop and resume. The named volume `rustcraft-world` keeps the world and host identity. Back it up before upgrading. Use `docker attach rustcraft` for the server console.

## Server settings

Download the [settings template](https://rustcraft.breadsticklabs.com/server.env.example) or copy `server.env.example` from this checkout. Uncomment the settings you want to change. For example, this file starts a six-player Creative world with a fixed seed and disables player combat.

```dotenv
RUSTCRAFT_NAME=Highlands
RUSTCRAFT_CAPACITY=6
RUSTCRAFT_CREATIVE=true
RUSTCRAFT_SEED=64
RUSTCRAFT_PVP=false
```

- **Compose** reads [environment variables](https://docs.docker.com/compose/how-tos/environment-variables/set-environment-variables/) from the shell or `.env` beside `compose.yaml`. Run `docker compose up -d --wait` after editing. The shell takes precedence.
- **Docker run** accepts `--env-file server.env` or individual options such as `-e RUSTCRAFT_CAPACITY=6` **before** the image name. To change settings later, stop the container, confirm the world is in the named volume, back it up, remove the stopped container with `docker rm rustcraft` and repeat the run command with the same volume. Restarting an existing container keeps its old environment.
- **Packaged server** reads the process environment. Use `rustcraft-server --help` to see corresponding command-line flags. Explicit flags take precedence. The packaged binary defaults to `world`, a loopback UDP socket and no browser listener. The table gives Docker defaults.

| Variable | Setting |
| --- | --- |
| `RUSTCRAFT_NAME`, `RUSTCRAFT_CAPACITY` | Display name (1–64 bytes, default `My world`) and player limit (1–1,024, default `8`). |
| `RUSTCRAFT_WORLD` | World folder. Use `/data` or a subfolder such as `/data/coast` for persistence. Adjust the invite and backup paths to match. |
| `RUSTCRAFT_SEED`, `RUSTCRAFT_CREATIVE`, `RUSTCRAFT_NO_STRUCTURES` | New worlds only. Defaults are `Expedition`, `false` and `false`. Existing worlds keep their seed, mode and generator. |
| `RUSTCRAFT_IMPORT` | Path to an existing terrain file inside the container. On first creation it supplies the seed and generator. |
| `RUSTCRAFT_DIFFICULTY` | `peaceful`, `easy`, `normal` or `hard`. Defaults to the saved rule, or normal on a new world. |
| `RUSTCRAFT_SLEEP_PERCENTAGE` | Defaults to `100`. Set `--sleep-percentage 50` for at least half the living players in the Overworld, rounded up. Zero still needs one sleeper. Values above 100 disable the skip. Sleep takes 101 ticks per qualifying player. Each bed holds one person. |
| `RUSTCRAFT_NATURAL_REGENERATION` | New worlds start with `true`. Leave this setting unset to keep the saved rule. Use `--natural-regeneration false` to disable food-based healing and Peaceful recovery of health, food and saturation. Meals, status effects, exhaustion and starvation still apply. |
| `RUSTCRAFT_ADVANCE_TIME` | `true` by default. Start with `--advance-time false` or set this to `false` to fix the sun at the saved hour. Rest still sets a return point. Animals, furnaces, effects and other simulation timers keep running. Omit the setting to keep the saved rule. |
| `RUSTCRAFT_SHOW_ADVANCEMENT_MESSAGES` | Defaults to `true`. Set this to `false` or use `--show-advancement-messages false` to silence public achievement announcements. Omit the setting to keep the saved rule. |
| `RUSTCRAFT_SPAWN_ANIMALS`, `RUSTCRAFT_SPAWN_MONSTERS`, `RUSTCRAFT_PVP` | `true` or `false`. Omitted values keep the saved rules. All three start enabled on new worlds. |
| `RUSTCRAFT_WATER_SOURCE_CONVERSION`, `RUSTCRAFT_LAVA_SOURCE_CONVERSION` | Set either to `true` to let two nearby sources refill a supported cell, or `false` to disable it. New worlds enable this for water and disable it for lava. Omit a setting to keep its saved value. |
| `RUSTCRAFT_ACCESS` | `private` generates or reuses the invite unless you supply one. `public` allows anyone with network access to join without an invite. |
| `RUSTCRAFT_JOIN_CODE_FILE` or `RUSTCRAFT_JOIN_CODE` | Optional supplied invite, 8–64 visible ASCII characters without spaces. Choose one source. Read it from there instead of the generated `join-code` file. Public access rejects supplied invites. |
| `RUSTCRAFT_WHITELIST` | Override the saved whitelist mode for this run. Set `true` to admit only allowed players and operators, or `false` to turn off that restriction. |
| `RUSTCRAFT_ALLOWED_KEYS`, `RUSTCRAFT_OPERATOR_KEYS`, `RUSTCRAFT_BANNED_KEYS` | Extra allowed players, server operators and banned players. Use comma-separated public identity keys. Bans always take precedence. |
| `RUSTCRAFT_NO_LAN` | Docker defaults to `true`. LAN announcements require an open server and a network that carries local broadcasts. |
| `RUSTCRAFT_BIND` | UDP listener inside the container, default `0.0.0.0:45210`. |
| `RUSTCRAFT_WEB` | Browser listener inside the container, default `0.0.0.0:45211`. Set `off` to disable browser joins. |
| `RUSTCRAFT_WEB_TLS_CERT`, `RUSTCRAFT_WEB_TLS_KEY` | Supply both PEM paths for [direct WSS](#join-from-the-browser). Omit both for local WS or a reverse proxy. |
| `RUSTCRAFT_WEB_ORIGINS` | Additional trusted HTTPS origins serving the game page, separated by commas. Include a nonstandard port if needed. Paths, credentials and wildcards are rejected. |
| `RUSTCRAFT_QUERY` | UDP status listener, default `off`. To publish it with Compose, set `0.0.0.0:25565` and choose `RUSTCRAFT_QUERY_PORT`. Full status includes player names. |
| `RUSTCRAFT_RCON` | TCP console, default `off`. Accepts loopback only, e.g. `127.0.0.1:25575`. In Docker this is inside the container. Use the attached console for host administration. |
| `RUSTCRAFT_RCON_PASSWORD_FILE` or `RUSTCRAFT_RCON_PASSWORD` | Required for RCON, 12–1024 bytes. Choose one source. |

### Manage players by identity

Start privately, let a trusted player join, then type `list` in the server console. Confirm the 64-character public identity key with its owner. Display names can be reused. Enter the verified key in `RUSTCRAFT_ALLOWED_KEYS` before setting `RUSTCRAFT_WHITELIST=true`. Reserve `RUSTCRAFT_OPERATOR_KEYS` for trusted administrators. Operators can grant permissions, change the world and stop the server.

The three key lists add roles for this run only. They leave the saved permissions intact. A saved ban still blocks a startup operator, and a startup ban still blocks a saved operator. To remove a role supplied by the environment, remove its key there and recreate the container. Console commands can manage other identities. If the player also has a saved role, remove it separately in the console. Everyone still needs the invite on a private server.

### Chat and commands

In game start with **/**. In the server terminal omit the slash. Run `help` to check your current role and `help give` for syntax and an example. The authority checks permissions again when the command arrives. A rejection goes back to the sender. A busy server limits each player to six submissions per 40 ticks, including commands.

**Allow Cheats** unlocks restricted slash commands. For desktop or browser singleplayer, set it during world creation or under **Pause → Settings**. This setting follows each save. New and legacy Creative worlds default to on. Survival and Hardcore default to off. Try `/time set night` while offline. Turning cheats off keeps earlier changes.

On a dedicated server or in Host Game, an operator can use `/cheats off` or `/cheats on`. The console accepts the same commands without a slash. The switch applies immediately to everyone, including the console. It is stored in `cheats.rcnet` in the server world folder and defaults to on for compatibility. Disabling cheats blocks `/advancement`, `/gamerule`, `/time`, `/tp`, `/give`, `/logic` and `/test`. Administration and chat remain available. Enabling cheats never promotes a guest.

| Role | Commands |
| --- | --- |
| Everyone, including offline players | `/help [command]` or `/?`, `/list`, `/me <action>` |
| Multiplayer guests, shared owners and agents | Also `/tell <player> <message>`, `/msg` and `/w` |
| Private owner with cheats | Also `/advancement` for yourself, `/gamerule show_advancement_messages [true\|false]` and `/time [set] day\|night\|<ticks>` |
| Private Creative owner with cheats | Also `/give @s <operator-item-id>`, `/logic`, `/test` |
| Dedicated operators, Host Game's operator and server console | Multiplayer commands plus `/advancement`, `/gamerule show_advancement_messages [true\|false]`, `/cheats on\|off`, `/say <message>`, `/time [set] day\|night\|<ticks>`, `/tp <player> <destination-player>`, `/give <player> <item-id> [count]`, `/logic`, `/test`, `/op`, `/deop`, `/kick`, `/ban`, `/pardon`, `/whitelist` or `/allowlist`, `/save-all` and `/stop` |

Use a unique single-word name or a full identity key from `/list`. Use the key for names containing spaces or matching multiple people. For example, `/time set night` sets the clock to 13000 and `/give Pat 272 1` grants a stone sword. An operator can grant a specific enchanted book by its catalog key. For example, `/give Pat enchanted_book_unbreaking_3` gives Pat one Unbreaking III book. Logic blocks require an operator recipient. To manage admission use `whitelist on`, `off`, `list`, `add <player>` or `remove <player>` after the command name. Use a full key to manage an offline player. The server checkpoints on `stop`.

RustCraft uses numeric IDs and its own aimed block editor and test actions. Try `/logic help items` or `/test help`. The console can show help for these actions. Editing requires a player facing the block. Sharing an existing solo world grants no server operator powers. Agent sessions stay restricted.

**Control achievement announcements.** Use `/gamerule show_advancement_messages` to check the world’s setting. Add `false` to mute achievement messages in chat or `true` to announce future awards. Players still get personal notices, journal progress and XP. Turning announcements back on keeps earlier awards quiet. The rule also controls the private owner’s chat log and follows the world into shared play.

**Correct achievement progress.** With cheats enabled, use `/advancement grant @s only diamonds` to restore a missed diamond award. In a private game, `@s` means you. On a server, an operator can also target a player by name, full identity key or `@a` for everyone online. The server console needs a named player, key or `@a`. Use the journal keys shown in command completion.

| Example | Effect |
| --- | --- |
| `/advancement grant Pat only balancedDiet 4` | Credit the fourth food on Pat’s checklist. You can also select a step by name. |
| `/advancement revoke Pat only diamonds` | Remove one award. Pat keeps the diamond and can earn the award again by picking up another or moving it into a different inventory slot. |
| `/advancement grant Pat until diamonds` | Include the workbench, stone, stone pick, iron and iron pick on the path to diamonds. |
| `/advancement grant Pat from diamonds` | Include the diamond armor and enchanting branches. The separate path to obsidian and the Nether stays unchanged. |
| `/advancement grant Pat through diamonds` | Include the path to diamonds and every goal that follows it. |
| `/advancement grant Pat everything` | Complete the journal without sending a burst of notices. |

Both `grant` and `revoke` accept these scopes. A group grant requires every selected player to be alive. Earning a challenge pays its XP once per completion. Revoking it keeps the XP, statistics and recipes. Completing it again pays the reward again. Normal gameplay never requires you to complete earlier goals first.

Reloading leaves a correction in place. Changing a slot checks the item in that slot and any complete sets you carry. For example, moving a stone can recheck a full set of netherite armor while a diamond in an untouched slot stays revoked. Opening a chest also checks the items in your belt and bag. If your armor or offhand changes while the chest is open, the game checks those slots when you close it.

In Creative with the appropriate operator permissions, try the following in a spare world.

| Command | What to try |
| --- | --- |
| `/give @s 837` | With the debug stick, press Mine to choose a supported property and Use to change it. Sneak to reverse the direction. |
| `/give @s 836` | Place the command minecart on a rail. Aim at it and run `/logic cart day`. Send it across a powered activator rail. Use `/logic cart clear` to remove the command. |
| `/logic summon giant` or `/logic summon illusioner` | Aim at clear ground. Allow room above the target for the whole creature. Both need a difficulty that permits monsters. |
| `/logic summon mannequin waving` | Aim at a clear floor to pose a mannequin for a display. |
| `/logic summon spawner_minecart pig` | Aim at a rail to put a pig spawner on a moving cart. |
| `/give @s 846:SPYGLASS+C043` | Use the knowledge book to learn the spyglass and golden apple recipes. Open **Learned recipes** in the guide to see them. |

A Creative owner with cheats or a Creative operator can aim at the top of a clear, flat block and run `/logic summon rabbit killer`. Animal spawning must be enabled. The Killer Bunny hunts wolves and attacks Survival players outside Peaceful. The hostile coat can pass to offspring. Naming a rabbit `Toast` changes only its appearance.

The [Java 26.4.1 command inventory](https://github.com/Breadstick-Labs/RustCraft/issues/2786#issuecomment-8012129557) covers 98 registered commands and five aliases. Later work covers [selectors and coordinates](https://github.com/Breadstick-Labs/RustCraft/issues/2789), [item and block arguments](https://github.com/Breadstick-Labs/RustCraft/issues/2790), [world and player commands](https://github.com/Breadstick-Labs/RustCraft/issues/2791), [execution contexts](https://github.com/Breadstick-Labs/RustCraft/issues/2792), [data and scores](https://github.com/Breadstick-Labs/RustCraft/issues/2793), [presentation](https://github.com/Breadstick-Labs/RustCraft/issues/2794) and [administration](https://github.com/Breadstick-Labs/RustCraft/issues/2795).

### Compose ports and files

Use the following host settings with Compose. Keep the internal port numbers above for Compose. With `docker run`, change the corresponding `-p` or `-v` arguments instead.

| Host settings | Default |
| --- | --- |
| `RUSTCRAFT_BIND_IP`, `RUSTCRAFT_PORT` | `127.0.0.1:45210` for desktop UDP. |
| `RUSTCRAFT_WEB_BIND_IP`, `RUSTCRAFT_WEB_PORT` | `127.0.0.1:45211` for browsers over TCP. Keep loopback unless you set up WSS or a [trusted LAN](#join-a-trusted-lan-without-a-certificate). |
| `RUSTCRAFT_QUERY_BIND_IP`, `RUSTCRAFT_QUERY_PORT` | Loopback and a random host port. The server only answers after you enable `RUSTCRAFT_QUERY`. |
| `RUSTCRAFT_CONFIG_DIR` | Optional dedicated host folder mounted read-only at `/config`, for example `./server-config`. Defaults to an empty Docker volume. |

Prefer mounted secret files. People with Docker access can inspect environment values. Make files readable by container user 10001 and keep the folder out of source control. For a direct run, add `-v /absolute/path/to/server-config:/config:ro` before the image name. Supply only the files this server needs.

## Join from the browser

Launch [RustCraft for the web](https://rustcraft.breadsticklabs.com/play/), select **Join game**, and enter a name, server URL and private invite. Choose **Connect**. A browser can play solo or join multiplayer. Use a desktop or dedicated server to host.

**On the server computer**, use `ws://127.0.0.1:45211` and grant local network access if prompted. Docker enables this endpoint automatically. The standalone server enables it with `--web 127.0.0.1:45211`. In the desktop game choose **Host game → Browser players → This computer**. This keeps the browser listener on loopback. Browser players default to **Off** each time you open Host game. The desktop game port and browser port are separate.

**Upgrading a server from 1.2.1 or earlier?** Version 1.3.0 trusts `https://rustcraft.breadsticklabs.com` by default. If an older server returns 403 “Unknown game origin”, set `RUSTCRAFT_WEB_ORIGINS=https://rustcraft.breadsticklabs.com` and restart the server. If you already trust other origins, append the new origin to the comma-separated list. With Compose, update `.env` and run `docker compose up -d --wait` to apply the change. This workaround only fixes the origin check for a matching client. A 1.3 host uses protocol 22 and needs an upgrade before it can accept a 1.4 client.

**On another device**, `127.0.0.1` refers to that device. For the published site, phones and tablets, use a [secure WebSocket](https://developer.mozilla.org/en-US/docs/Web/API/WebSockets_API/Writing_WebSocket_client_applications) URL and share the invite privately. On a trusted LAN, a computer can also use the local browser launcher below.

The published HTTPS game's [connection policy](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Content-Security-Policy/connect-src) permits WSS and limits plain WS to `127.0.0.1` and `localhost`. Granting [local network access](https://developer.chrome.com/docs/modern-web-guidance/guides/security/local-network-access) cannot add a private address to that list. Browsers also have their own rules for mixed content and local connections. RustCraft never retries a failed WSS connection over plain WS.

### Join a trusted LAN without a certificate

The browser game runs on the player's computer and connects straight to the host over **unencrypted** WebSockets. Anyone able to observe or change this traffic could read the invite and game data. Use a private network you trust, restrict the TCP port to that LAN and keep port forwarding off. Use WSS on shared or public networks.

For a desktop host, choose **Host game → Browser players → Trusted LAN**. Check the automatically selected private IPv4 address. Choose **Refresh IP** after switching networks. Select **Copy address**, share it with guests and start hosting. Send any required invite separately. This selects one LAN address for the browser listener instead of loopback. Guests follow steps 2–4 below using the copied address. This option applies only to **Host game**.

1. **On a dedicated host**, replace the example IP with the server's private IPv4 address. Run `./rustcraft-server --world shared-world --private --no-lan --web 192.168.1.25:45211`. With Compose, set `RUSTCRAFT_WEB_BIND_IP=192.168.1.25` in `.env`, leave both web TLS options unset and run `docker compose up -d --wait`. Give players the address and private invite separately. The UDP and administration listeners can stay on loopback.
2. **On the player's computer**, download the source ZIP and `RustCraft-web.tar.gz` from the [matching release](https://github.com/Breadstick-Labs/RustCraft/releases). Verify the engine against `SHA256SUMS.txt`. Extract the source ZIP and extract the engine into its own folder named `engine` inside the source root. The folder should contain `rustcraft.js`, `rustcraft_bg.wasm` and `snippets`. No Rust or npm build is needed.
3. From the source root, run `python3 scripts/lan-browser.py 192.168.1.25:45211 --engine engine` using Python 3.9 or newer. On Windows use `py -3`. A source build can omit `--engine engine` after running `./scripts/build-web.sh`.
4. Open the printed link, normally `http://127.0.0.1:8794/play/`, in a WebGPU browser **on that same computer**. Choose **Join game**, confirm the prefilled address, enter the invite if required and choose **Connect**. Leave the launcher running until you finish. Press Ctrl+C to stop it. To change servers, restart it with the new address.

Use a numeric address in the [private IPv4 ranges](https://www.rfc-editor.org/rfc/rfc1918#section-3) starting with 10, 172.16–172.31 or 192.168. The default server port is 45211. The launcher serves only the game files on loopback and pins plain LAN connections to that server. Keep the same browser profile, local page port and server address to retain your player identity. The invite goes in the game, never in a URL.

[WebGPU](https://developer.mozilla.org/en-US/docs/Web/API/WebGPU_API) requires a [secure context](https://www.w3.org/TR/secure-contexts/#is-origin-trustworthy). HTTP on loopback qualifies. A plain HTTP game page at the server's LAN IP does not. If your device cannot run the launcher or your browser blocks the connection, use WSS. Keep browser security settings enabled. This route was tested with Chromium on macOS.

### Use a reverse proxy

Keep the default local browser port. Route a hostname you control through a TLS reverse proxy on the server computer. Preserve the browser’s `Origin` and allow WebSocket upgrades. For instance, [Caddy](https://caddyserver.com/docs/caddyfile/directives/reverse_proxy) can use this site block once DNS and network access are configured.

```caddyfile
game.example.org {
    reverse_proxy 127.0.0.1:45211
}
```

Players enter `wss://game.example.org`. Only the proxy terminates TLS in this setup.

### Serve WSS directly

Place the certificate chain (server certificate first) and matching unencrypted PEM private key in the dedicated config folder. Use a certificate trusted by the players' browsers for the hostname they enter. Set the following in `.env`, replacing the sample IP with a reachable address on your server.

```dotenv
RUSTCRAFT_CONFIG_DIR=./server-config
RUSTCRAFT_WEB_TLS_CERT=/config/fullchain.pem
RUSTCRAFT_WEB_TLS_KEY=/config/privkey.pem
RUSTCRAFT_WEB_BIND_IP=192.168.1.25
RUSTCRAFT_WEB_PORT=45211
```

Run `docker compose up -d --wait` and look for **Browser WSS listening** in `docker compose logs server`. Players enter `wss://game.example.org:45211` if that hostname resolves to the published IP. The browser port now requires TLS for all connections. Restart the server after replacing certificates. The desktop QUIC certificate remains separate.

**Identity and access** use the same server permissions, bans and invite checks as desktop. Browser player keys are specific to the site, browser profile and WebSocket origin. Clearing site data or changing that origin creates a different identity. The published RustCraft site and local development origins work by default. If you host the web game yourself, set `RUSTCRAFT_WEB_ORIGINS=https://play.example.org` using the origin of the page the players open.

## Invite another computer

The default address works on the Docker host only. To play together, create a file named `.env` next to `compose.yaml`. Replace the sample address with the host’s own private LAN or VPN IPv4 address.

```dotenv
RUSTCRAFT_BIND_IP=192.168.1.25
RUSTCRAFT_PORT=45210
```

Run `docker compose up -d --wait` again. Allow UDP on that port only from the intended network. Check `docker compose port --protocol udp server 45210` and give friends the displayed address and invite privately. On the host, use the same new address. For friends elsewhere, a private VPN avoids exposing the service to the internet. Anyone with the invite and network access can join unless you also enable the allowlist.

Direct connections encrypt gameplay and remember the host certificate by IP and port on first contact. For a verified first connection, ask the host for the 64 hex characters after `certificate` in `docker compose logs server` through a trusted channel. Paste them under **Verify host** before choosing **Direct connect**. RustCraft checks the fingerprint before sending the invite. Without a supplied fingerprint, make that first connection on a trusted network.

If a remembered LAN host changes, compare **Host check** with the owner’s pause menu. Only choose **Checks match · Join** if both match. RustCraft verifies the full new fingerprint on retry. For other servers, confirm the replacement privately and enter the full fingerprint under **Verify host**. Keep the server’s `host.key` and each player’s `player.key` secret. Players using the same computer need separate `RUSTCRAFT_DATA_DIR` profiles.

## Keep and manage your world

- **Status** — `docker compose ps` and `docker compose logs --tail 30 server` show health, the certificate fingerprint and startup errors. The generated invite stays out of logs.
- **Stop** — `docker compose down` requests a final checkpoint. Run `docker compose up -d --wait` in the same folder to return. The [named volume survives normal shutdown](https://docs.docker.com/reference/cli/docker/compose/down/). **Adding `--volumes` or `-v` deletes this world.** Changing the Compose project name can select a different volume.
- **Back up** — Run `docker compose stop server`, then `docker compose cp server:/data ./rustcraft-backup` with a new backup path. Protect this folder as a secret. Start again with `docker compose up -d --wait`. Back up before upgrading both client and server together.
- **Rotate a leaked invite** — Run `docker compose exec server rm /data/join-code`, then `docker compose up -d --force-recreate --wait`. Recreating the container ends old sessions and generates a fresh code while retaining the world and certificate. Read the new invite using the command above.
- **Administer** — Run `docker compose attach server` and type `list`, `save-all` or `help`. To restrict future joins, use `whitelist add PLAYER_KEY` for each trusted player before `whitelist on`. Confirm public identity keys from `list` with their owners. Display names can be reused. Grant `op PLAYER_KEY` only to people you trust to administer the world. Type `stop` to save and exit.
- **Customize** — Change the [server settings](#server-settings) in `.env` and run `docker compose up -d --wait`.

### Verify and restore a private backup

Stop the server first. A backup contains the active terrain generation, all three dimensions in use, rules, inventories, host key, saved permissions and the generated invite if present. Keep the folder private. Back up your deployment configuration, TLS keys, externally supplied invite and each player's local profile separately. Run the following from the packaged server directory, using a fresh name for each output.

```sh
./rustcraft-server --world shared-world --backup-to coast-backup
./rustcraft-server --restore-from coast-backup --world coast-recovered
./rustcraft-server --world coast-recovered --private --no-lan
```

With Compose and the default world folder, the following commands keep the original in place. Copy the backup off the volume before relying on it. To import an off-volume copy, put the complete folder, including `rustcraft-backup.json`, under `/data` with read access for user 10001.

```sh
docker compose stop server
docker compose run --rm --no-deps server --backup-to /data/coast-backup
docker compose cp server:/data/coast-backup ./coast-backup
docker compose run --rm --no-deps server --restore-from /data/coast-backup --world /data/coast-recovered
```

Set `RUSTCRAFT_WORLD=/data/coast-recovered` in `.env` and run `docker compose up -d --wait`. Use the original profiles to compare inventories, edits and permissions. To go back, stop the server and restore the previous world setting. For an older plain folder copy, use it as the stopped `--world` source of `--backup-to` first.

Restore checks the SHA-256 manifest, loads the staged copy offline and refuses an existing destination. A missing file, unsupported format or interrupted copy leaves the original world available. Use backups from a trusted source. The checksums detect damage and cannot authenticate a sender.

At startup the **World** and **Rules** lines show effective gameplay values. `saved` means the checkpoint supplied the value, `import` means the imported terrain supplied it, `override` means a command-line or environment setting applied, and `default` means the server filled it in. Seed, generator and mode stay with the world. Rule overrides persist at the next checkpoint. Capacity applies to the current process.

## Run the packaged server directly

Download the [standalone tools](https://rustcraft.breadsticklabs.com/#tools) for your platform and game version. In the extracted tools folder, run the server below. On Windows use `.\rustcraft-server.exe` as the executable.

```sh
./rustcraft-server --world shared-world --private --seed Highlands
```

Read `shared-world/join-code` and use the same join steps. The default bind is `127.0.0.1:45210`. Add `--bind 192.168.1.25:45210` with your own LAN or VPN address to invite friends. For a supplied code, set `RUSTCRAFT_JOIN_CODE` instead of `--private` using 8–64 visible ASCII characters without spaces. Keep secrets out of shell history. A remote bind without a code requires explicit `--public`.

Use `--help` for additional settings. Type `stop` in the server console to save. The optional `--rcon` TCP console only accepts loopback bindings and requires a 12–1024 byte `RUSTCRAFT_RCON_PASSWORD`. Its protocol sends credentials in plaintext, so keep it off unless needed and use an SSH tunnel for remote access.

## Troubleshooting

| Symptom | What to check |
| --- | --- |
| Image pull denied | Try `docker pull ghcr.io/breadstick-labs/rustcraft-server:latest` and check registry connectivity. A downloaded release Compose file belongs in a separate folder from the source override. |
| Port already in use | Change `RUSTCRAFT_PORT` (UDP) or `RUSTCRAFT_WEB_PORT` (TCP) in `.env` and restart with `docker compose up -d --wait`. |
| Browser asks for local network access | Grant it only for a site and server you trust. If you denied it, review that site's permissions and retry. For another computer use WSS or the [local launcher](#join-a-trusted-lan-without-a-certificate). |
| Browser cannot reach the server | Check the server log for the **Browser** listener and use its TCP port. The desktop UDP port cannot serve WebSockets. [Browser errors can hide the exact cause](https://websockets.spec.whatwg.org/#feedback-from-the-protocol). Check the console for policy or certificate errors. |
| LAN browser join fails | Open the launcher's local link. Check the host's private IP, TCP web port and LAN firewall rule. Use the current invite. If the local page port is busy, restart the launcher with `--port 8795`. Changing the port creates a new browser identity. |
| WSS fails | Check the browser hostname, trusted certificate chain and published TCP port. A log line saying **Browser WebSocket listening** means plain WS. Put a TLS proxy in front of it or configure both PEM files. A 403 during upgrade can mean that the game page’s origin is missing or untrusted. |
| Desktop join times out | Verify `docker compose ps` reports healthy. Check the published host IP, UDP port and firewall. Other machines cannot reach your loopback address. |
| Invite rejected | Copy the current invite exactly and use **Direct connect**. After six failed attempts from one IP, wait one minute. |
| Already connected or incompatible | Give each player a unique profile and use the matching client release. |
| World appears empty | Check the project folder and `docker volume ls` before creating or deleting anything. |

Developers can run `./scripts/check-server-container.sh` from a source checkout with Rust and Docker to exercise a disposable, isolated world. The check uses two real game clients, tests authorization and shared chat, then recreates the container and verifies the saved player state, identity and invite.

The desktop QUIC listener shares one UDP receive queue across players. To absorb bursts of input, RustCraft requests 8 KiB per configured player, up to 8 MiB at 1,024 players. It keeps larger defaults. If the operating system limits the request, hosting still works. When tuning succeeds, the server logs the requested and effective sizes in bytes. These can differ because of operating system limits and accounting.

On a busy Linux host, check the listener during a burst of joins or movement. Run these commands in the server's network namespace, substituting the configured game port if needed.

```sh
ss -ulnm 'sport = :45210'
sysctl net.core.rmem_max
```

In [the socket memory counters](https://man7.org/linux/man-pages/man8/ss.8.html), `rb` is the receive buffer size and `d` counts drops. Compare `d` on the same socket before and after the burst. [Linux doubles the accepted buffer request](https://man7.org/linux/man-pages/man7/socket.7.html) for accounting. For example, a 512-player listener requests 4,194,304 bytes. A host ceiling of 212,992 can leave it with just 425,984 reported bytes.

If drops increase and the request was capped, an administrator can test a higher `net.core.rmem_max` on the host. Record the existing value, allow at least the requested size if the memory budget permits, then reopen the listener and repeat the same load. Check both drops and reply times. Restore the previous ceiling after the trial. This is a host-wide setting. RustCraft only changes its own socket.

For repeatable TNT, redstone, farm and full-capacity multiplayer tests, see the [simulation stress guide](v1/simulation-stress.md). The suite uses temporary worlds and includes a dedicated server restart during a TNT chain reaction.
