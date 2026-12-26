# Security

Use the [private reporting process](../../SECURITY.md) for suspected vulnerabilities.
Keep details out of public issues and pull requests. Give the affected version,
platform, impact and steps in a test environment you control. Remove credentials,
player data and private addresses from examples and evidence.

## Trace a rejected join

1. For native QUIC, [the client](../../multiplayer/src/client.rs) checks an
   advertised or supplied fingerprint during the handshake. On a first direct
   join it records the fingerprint by address before sending credentials.
   For `HostChanged`, confirm the new fingerprint with the host. Preserve
   [`remember`](../../multiplayer/src/identity.rs) and its check before `Hello`.
2. For WebSockets, a 403 “Unknown game origin” happens before login.
   [`Link::browser`](../../multiplayer/src/host/link.rs) requires one approved
   Origin. Compare the game **page** origin with the built-in list and
   `RUSTCRAFT_WEB_ORIGINS`. For a page at `https://play.example.org/game/`
   and a server at `wss://world.example.org` the extra origin is
   `https://play.example.org`. See [browser setup](../../docs/server.md#join-from-the-browser).
3. [`play`](../../multiplayer/src/host/session.rs) verifies the protocol,
   profile and signed identity proof. Native proof binds to the QUIC connection.
   Browser proof uses the server's fresh challenge. Keep the private invite
   check, failed-join limits and permission checks ahead of world admission.
4. Check the [public player key](../../docs/server.md#manage-players-by-identity).
   Names can repeat. The [browser client](../../native/src/web/online.rs)
   stores a key per WebSocket origin in the page's local storage. Changing
   the browser profile, site or endpoint origin can change the identity.
   [Startup roles](../../multiplayer/src/operators.rs) last one run. Saved
   and startup bans both take precedence over operator grants.
   Keep the restricted command role for text agents after admission.

## Protect local data

Use temporary profiles and worlds in tests. [Identity storage](../../multiplayer/src/identity.rs)
creates `player.key`, `host.key` and generated `join-code` files without
overwriting existing ones. Preserve errors on damaged data. Keep these files,
TLS keys, invites, console passwords and [server backups](../../docs/server.md#verify-and-restore-a-private-backup)
private. Stop the server and use a fresh destination for a backup or restore.
For a new [server option](../../multiplayer/src/bin/server.rs),
exercise an invalid value with a fake secret and assert the process fails
without exposing the secret or creating host state.

## Check client and site changes

- [Desktop updates](../../native/src/updates/release.rs) select one uploaded
  player archive for the platform from a newer stable release. Preserve size
  and SHA-256 checks before [unpacking](../../native/src/updates/package.rs).
  Keep output paths fixed and extend the archive fixtures for layout changes.
- If the published page cannot open a socket, inspect the [page policy](../../site/public/_headers)
  before debugging server admission. Its `connect-src` allows WSS and limits
  plain WS to loopback. [Deployment checks](../../site/scripts/verify-deployment.mjs)
  require WSS, frame restrictions and `nosniff`.

## Select a local check

Run from the repository root with [project prerequisites](../../README.md#development).
[Access](../../multiplayer/tests/access.rs) checks startup failures and invite
persistence. The [WSS test](../../multiplayer/tests/browser.rs) drives a local
socket with a test certificate. Both need loopback and run without a GPU.

```sh
cargo test --locked --profile desktop -p rustcraft-net --test access
cargo test --locked --profile desktop -p rustcraft-net --test browser dedicated_wss
cargo test --locked --profile desktop -p rustcraft-net --lib operators::tests::
cargo test --locked --profile desktop -p rustcraft-native --bin rustcraft-native updates::release::tests::
(cd site && node --test tests/deployment.test.mjs tests/release.test.mjs)
```

For live browser gameplay, follow the [shared GPU queue](../../CONTRIBUTING.md#check-game-changes).
Keep expensive integration runs local and preserve required validation.
