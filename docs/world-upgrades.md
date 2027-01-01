# Open an older world in RustCraft 1.6

Use **Open world** on desktop or **Load world** in the browser. Select **World tools** to check the world before playing. **Inspect** shows its size and whether it needs conversion. **Dry run** also builds and reopens the proposed checkpoint in memory. **Verify** checks the saved world without upgrading it. You can go back and continue using the old build.

Choose **Upgrade** or open the world to play. Close other tabs, stop any other copy of the game using this world and allow the save to finish. On desktop you can follow the copy, verification and publication steps in **World storage**. In a browser keep the tab open until storage confirms the save. A failed upgrade returns to the world list without starting play. The first upgrade keeps a separate recovery copy. Subsequent opens skip conversion. A world keeps its saved terrain generator even if the latest release makes different terrain from the same seed.

Allow room for a second copy of the committed world, a new index and some free space for subsequent saves. A browser needs room for both full records. A dry run cannot guarantee free space or permissions at commit time. If storage is full, free space outside the world folder and retry. If a layer is missing or a version is unrecognized, keep all files together. Use a matching build or restore a complete backup. Do not delete an index to force a new world.

## Recover an earlier checkpoint

**Restoring a backup excludes all play since the backup.** Restore to a fresh destination and keep the newer world until you have checked the copy. A recovery restores original bytes. Playing that copy in 1.6 offers the upgrade again. To resume with a previous desktop or server release, use that release on the restored copy.

- **Desktop and Invite to LAN** keep the original in **RustCraft Recovery** beside the world folders. Choose **World tools → Restore copy**. Shared saves retain the host ID, guests and bans. Keep your private application profile and its `world-identities` folder when moving a shared world to a new computer. A recovery references that same identity. **Save As** creates a different host identity.
- **Browser** keeps recovery copies in this site's IndexedDB. Choose **World tools → Restore copy** in the same browser profile. A fresh record keeps the original Hardcore status. Use **Download original** to keep an independent archive in the earlier format. A fallen Hardcore archive carries zero health because the separate browser marker stays on the device. Clearing site storage removes the world and its recovery copies. After visiting the new browser build, use the new build to access storage. Older tabs cannot write the updated database.
- **Host Game and dedicated servers** keep a private `before-upgrade-…` folder inside the server world. Preserve the host key, join code and permissions with that folder. Never distribute it as a playable map. For a stopped server use the commands below. Use a volume that persists across container replacement.

### Stopped server

Replace the sample folder names. Use a new destination for every export and restore. The offline commands do not start the network listener or advance a tick. A failed command exits nonzero.

```sh
rustcraft-server --world coast --world-action inspect
rustcraft-server --world coast --world-action dry-run
rustcraft-server --world coast --backup-to coast-original
rustcraft-server --world coast-original --world-action verify
rustcraft-server --world coast --world-action upgrade
rustcraft-server --world coast --world-action verify
rustcraft-server --restore-from coast-original --world coast-recovered
```

You can substitute the automatic recovery folder for `coast-original`. Starting the server normally also converts an older world before players join. On failure, check the reported path, ownership and free space. After an interrupted upgrade, verify the world again. The intact older root can be retried. A current root needs no further conversion.

Use **1.6** to run `--restore-from` on a backup made by 1.6, even if you plan to go back to 1.5.5. The 1.5.5 restore command can reject a complete backup that includes `cheats.rcnet`. Keep that file in the backup. After the restore succeeds, start the previous server on the fresh `coast-recovered` folder. This resumes the world at the time of the backup. Keep the upgraded folder separate to retain later play.

A player who last visited before inventories existed keeps their position and starts with an empty inventory. The upgrade records that empty profile once. A newer checkpoint must contain both records for each player. If the server reports an unmatched position, an unmatched inventory or a shared owner, keep the folder intact and restore a complete verified backup. Renaming a player cannot repair the association.

If the server reports a missing or damaged host identity, recover `host.key` from the same world's verified backup. Without the original key, stop and keep the folder intact. A new key would change the identity trusted by returning players. Keep `join-code`, `operators.rcnet` and `cheats.rcnet` private and with the matching checkpoint when present.

### If the check finds a damaged item

RustCraft checks the count and components of saved stacks, including gear carried in vehicles. For example, a pickaxe can carry Efficiency, while a turtle helmet can carry Respiration. Gear with an impossible combination or a rank above the maximum stops the upgrade. The error identifies the item when available. Keep the original and check another backup with **Dry run**. Avoid editing the item or moving files between checkpoints.

### Desktop commands

Use the actual slot directory containing `player.json`, even when the displayed world name differs. The folder for an import must already exist.

```sh
rustcraft-native --slot inspect worlds/coast
rustcraft-native --slot dry-run worlds/coast
rustcraft-native --slot upgrade worlds/coast
rustcraft-native --slot verify worlds/coast
rustcraft-native --slot restore "worlds/RustCraft Recovery/before-upgrade-…" worlds/recovered
rustcraft-native --slot export worlds/coast coast.rcworld
rustcraft-native --slot import coast.rcworld worlds
```

Both clients open original version 1 `.rcworld` archives. New exports use version 2 so an older importer cannot drop new state. Transfers are private singleplayer copies up to 64 MiB. The source archive stays untouched. A terrain-only server import reads the saved generator and edits and starts a separate player history.

## Add a save change

Logical data versions live in [the shared migration module](../survival/src/migration.rs). Container markers, IndexedDB version, storage revision, terrain generator, game release and packet protocol have independent jobs. Legacy server positions, actors, items and nested tuples are decoded by the positional adapters. A current saved state looks up its disk ID in [the append-only state table](../voxel/registry/states-v1.txt). Preserve each historical row, even when reorganizing the live enum.

For example, the step from data version 1 to 2 binds a world to the exact checksums of its visited dimensions. The source reader first validates each terrain file, including its generator. The step rejects a pre-existing binding, copies the verified map, and advances one version. A normal save computes those checksums while writing the inactive generation. The next load checks the map without running the step.

Data version 3 adds the `bind-actors-and-cages` step. The migration pairs each active and parked simulation with its own checked terrain. It reads the older physical traits, separates a creeper's charge from its ignition and fuse, and [resolves cage contents](../survival/src/life/cages/upgrade.rs) before play starts. A cage can have a custom occupant even when the saved block looks empty. The step preserves the old countdown, the current trial wave and the living participants. The first ordinary game tick decides what spawns.

When diagnosing a rejected upgrade, keep every dimension and the player records from the same checkpoint together. A missing carrier, conflicting occupants or a duplicate [birth record](../survival/src/life/identity.rs) can identify a mixed or damaged save. Restore the complete backup to a fresh destination. Deleting an animal or replacing one terrain file can disconnect a rider from its mount.

A name, owner or health record can outlast a departed creature until the next cleanup. Its local ID must still have been issued in that dimension. A record with an unissued ID could otherwise attach to a future birth, so verification stops before play.

Some animals in worlds from 1.0 through 1.4 can have more health than their modern counterparts. Wild sheep, wolves and silverfish could spawn with 10 health. Bred chickens could have 8, even after growing up, and Nether magma cubes could have 20. An upgrade preserves that animal’s remaining health. Taking damage spends the surplus. Healing uses the current limits.

Some earlier worlds stored a Pigman leader’s current health after a portal trip but lost the original roll. An upgrade keeps that health within the possible range for the species. It leaves the ordinary healing limit in place when the roll is missing. New crossings keep the actual roll. An old save containing an egg introduced in a later version fails verification, including eggs held by offline players or inside containers.

To add another change, pin a fixture and its expected facts with the last compatible reader. Add one permanent step ID and consecutive versions to `STEPS`, advance `CURRENT` and teach the current writer to construct the new shape directly. Specify how old defaults, missing references and ambiguous inputs behave. Keep the transformation deterministic and independent of disk, browser APIs and simulation time. Update the container marker if an older build would accept and damage the new shape. Check a skipped version, dry run, interrupted publication, first playable tick, two subsequent saves and recovery.

Run the migration, registry, checkpoint, recovery and slot tests. Print negotiated meanings with `cargo run --locked -p rustcraft-survival --example registry`. Diff the output before changing the protocol expectation. A changed count alone cannot identify a remap. To exercise actual old readers use `node scripts/check-world-upgrade.mjs OLD_SERVER OLD_CHECK_SERVER NEW_SERVER NEW_CHECK_SERVER 1.5.5` with matching server and client binaries. The final argument also accepts 1.1 through 1.4 and exact patches from 1.5.0 onward through 1.5.5.
