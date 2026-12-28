# Water and lava in a running world

[World generation](../.agents/guides/world.md) · [Server rules](server.md) · [Behavior checks](validation.md)

## One state per cell

The terrain owns the block and its liquid. [`Block::fluid`](../voxel/src/fluid.rs) retains the host block, including the orientation of a waterlogged fitting. Use `World::loaded_block` first when a missing column should defer a decision. A known dry cell and a missing neighbor need different handling.

| State | Distance stored in terrain | Amount | Can supply a bucket |
| --- | --- | --- | --- |
| Free source | 0 | 8 | Yes |
| Horizontal flow | 1–7 | 7–1 | No |
| Fall | 8 | 8 | No |
| Water-bearing fitting | 0 | 8 | Only if the host allows extraction |
| Legacy lava flow with no surviving level | original ID 15 | 1, conservatively | No |

Cauldrons have their own container rules. A stream crossing a bucket ray can reveal a reachable source, but the host still checks the ray and the addressed edit. Solid shapes stop the ray. The [dispenser](../survival/src/life/farming.rs) acts on one cell.

The old lava distance table could change the amount at a flowing cell without changing its state ID. Neither a dirty bit nor resending that ID could tell a guest which surface to draw. A replicated side table would need its own revision history, baseline, removal, eviction and mesh invalidation paths. Eight appended lava states reuse all five. They share flow material 10 and have no new item identities.

* X1 holds two streams open at y=110. Removing the left feeds changes x=−1 and x=6 from amount 6 to 2. Two removed sources and two shallower cells cross the wire as four edits. An initial view and a restart retain the shallower state. Removing the remaining feeds sends explicit air cells to visitors with those columns in memory. A separate signed-height mesh check covers both sides of x=−1/0.
* X6 pairs each world with its own simulation before opening a slot or creating a host revision. [Migration](../survival/src/environment/fluids/legacy.rs) lets the older water converter read the table first. It then consumes valid distances for matching lava. A generated spring could change depth while keeping the old ID, leaving no edit. In that case migration checks the resident column or reconstructs one temporary column at a time from the saved seed and generator. Only a different flowing depth creates an override. No distant column becomes resident. Stale records cannot resurrect removed blocks. A distance outside 1–8 fails decoding. The legacy block without a matching distance retains its ID until normal simulation resolves it.
* The [player checkpoint](../voxel/src/player/checkpoint.rs) defaults a missing swim flag to upright. The [owner packets](../multiplayer/src/wire.rs) explicitly carry that pose. Keep the older binary player layout when reading snapshots.
* The terrain formats and alternating checkpoint files stay unchanged. The index publishes last. The [interruption test](../multiplayer/src/realm/fluid_tests.rs) blocks a dimension write, reopens the previous generation, retries and checks the next load. Preserve a backup before opening a world with a newer palette. Older builds cannot read newly appended states.

When integrating another palette change, keep every published ID stable. Append the lava family in order after the target's last assigned state. Keep the [registry test](../voxel/tests/registry.rs) for historical indices and check the [wire revision](../multiplayer/src/wire.rs) against all four handshakes. Palette length alone cannot distinguish different assignments of the same size.

## Scheduled work

One simulation tick is 50 ms. Time starts when the host accepts the edit. Water advances every five ticks. Lava advances every ten ticks in the Nether and thirty elsewhere. Horizontal cost is one, except for lava outside the Nether where it is two. A fall resets the cost at its foot.

[Outlets](../survival/src/environment/fluids.rs) keep separate water and lava deadlines. Eligible exits share the shortest downhill path, including ties. Water wins a simultaneous claim on the same dry receiver. A rejected water path leaves the lava candidate eligible. Two accessible same-kind sources can renew a supported gap before the overhead feed is considered. Water renewal starts enabled and lava renewal starts disabled.

One wave reads a common terrain view and rechecks the old block before commit. The scheduler visits at most 96 entries of each liquid per tick. After 48 unavailable visits, it [reserves some of the remaining turns](../survival/src/environment/fluids/backlog.rs) for work due now near each player. It bounds the search by the remaining budget. Older work keeps at least half the visits under sustained load.

Removing a source cancels its abandoned dry outlets. A same-kind repour at that position can reuse its own unexpired turn. Moving the pour or changing liquid starts a new delay.

Opening a hole under a settled stream preserves the downstream levels. A fresh stream reaching the same hole pours down first. Only dry receivers require a live path to the supply. When the supply is cut, existing cells can borrow from their neighbors while losing depth each wave. A depth change directly schedules adjacent streams on the liquid clock. This keeps receding fronts independent of the work queue for structural changes.

[Admission](../survival/src/environment/fluids/install.rs) rotates the first player and shares four fresh columns per tick across all players. After the nearest column, the next two claims favor water and lava edges respectively. Each looks at up to 16 upcoming appointments and falls back to the nearest column. This lets a returning bank affect a drain before a competing pour without increasing the admission budget.

Each admitted column scans liquid sections once and checks both faces of newly available borders. When a formerly missing supply returns, a downstream search follows strictly increasing distances, at most seven steps. Passive neighbor checks never generate a column. A due host edit can restore terrain within the active simulation area.

[Cooling](../survival/src/environment/fluids/reactions.rs) by side or upper water changes the hot cell on contact. Lava entering water from above changes the lower cell to stone on the lava turn. The accepted transition supplies one bounded effect. A new connection takes its first view as the audiovisual baseline. Old impacts do not persist in a save.

## Contact and presentation

* Free liquids reach amount divided by nine, including an exposed fall. Matching fluid above makes the lower cell full, even beneath a wet bottom slab. Direct contact can burn or quench before the body reaches the 0.001 immersion needed to sustain a stroke. Pickup destruction checks occupied volume before collection and after movement. Protected stacks retain normal inventory ownership. [Drifting stacks](../survival/src/life/pickups.rs) use the deepest free water touching the item footprint and can coast over a dry sign. Experience uses a separate reward path.
* Surface rays and camera immersion follow the two rendered triangles. Breathing and dive entry use the liquid height in the player's eye cell, including the upper boundary. At the tip of a stream the visual surface can slope above or below that level. A third-person camera can surface without restoring the player's air.
* Sprint forward with feet and eyes submerged to enter the [swimming pose](../voxel/src/player/swimming.rs). Steer with the camera. Releasing sprint returns the player to full height as soon as there is room. The low body is 0.6 blocks tall with its eyes at 0.4. A low passage can keep that pose after the water recedes. The host sends it to the owner and observers. The [avatar](../native/src/avatars/swimming.rs) uses the same pose even if a ceiling keeps a stationary player low.
* Water, lava and ordinary ice each cost one skylight level. Packed ice blocks the light. Only full sunlight can traverse clear air or glass without fading. Lava also emits level 15 on the separate block light channel. [Camera adaptation](../native/src/renderer.rs) reaches 60% after 100 world ticks and 100% at 600. It clears the effect on surfacing and loses ten ticks of progress for every tick in air. This changes neither the blend from air nor the gameplay light field.
* The terrain renderer uses the same four corner heights to animate both triangles downhill. Incoming patches invalidate the light apron. A visible edited seam can stage up to four related uploads together, including when a batch exceeds 16 cells. Other lighting neighbors keep the regular upload budget.
* In water or lava, long opaque rectangles on the block grid [overlap slightly](../native/src/voxel.wgsl) to close subpixel gaps where different edge lengths meet. The overlap is at most 1/256 of a block per axis. The liquid surface and the view from air keep their original projections.

## Regression map

The case identifiers below group repeatable checks. Desktop measurements, videos, old save copies and generated reports belong outside source control.

| Cases | Start with |
| --- | --- |
| A01–A08, F01–F14 | [Generated shafts and springs](../survival/src/life/validation/liquids.rs), [whole footprints](../survival/tests/fluid_waves.rs), [routing](../survival/tests/fluid_waves/paths.rs) and [zombie tracks](../survival/src/life/wildlife/tests/validation/water.rs) |
| S01–S12, X2, X4, X5 | [Bucket rays](../multiplayer/src/realm/vessel_tests/springs.rs), [container checks](../survival/src/validation/vessels.rs), [renewal](../survival/tests/fluid_waves/renewal.rs), [edit timing](../survival/tests/fluid_waves/timing.rs) |
| M01–M09, B01–B16 | [Contact and generators](../survival/tests/fluid_waves/mixing.rs), [fittings and farming](../survival/tests/irrigation.rs), [dripstone](../survival/src/environment/dripstone/tests.rs), [ice](../survival/src/environment/melt_tests.rs), [ignition controls](../survival/tests/fluid_waves/renewal.rs) |
| P01–P18, X3 | [Player](../survival/src/life/player.rs), [movement](../survival/src/life/player/liquids.rs), [contact](../voxel/src/player/contact.rs), [heat and drops](../survival/src/life/wildlife/tests/liquids.rs), [boat peers](../multiplayer/src/realm/shore_tests.rs) and [swim poses](../native/src/renderer/studio/tests/swimming.rs) |
| V01–V10 | [Light propagation](../survival/tests/fluid_light.rs), [camera](../native/src/renderer/camera.rs), [audio](../native/src/audio/water/tests.rs), [visibility captures](../native/src/renderer/studio/tests/visibility.rs), [motion captures](../native/src/renderer/studio/tests/liquid_motion.rs) |
| R01–R10, X1, X6 | [Resident and missing columns](../survival/tests/fluid_waves/residency.rs), [handoff and reload](../multiplayer/src/realm/fluid_tests.rs), [mesh edges](../native/src/terrain/liquids.rs), [slot records](../native/src/slots/transfer.rs), [competing scoops](../multiplayer/src/realm/vessel_tests/scoops.rs), [delayed replies](../multiplayer/src/host/session/recovery.rs) |
| T01–T04 | [Idle and loaded basins](../survival/tests/fluid_waves/load.rs), [streaming](../native/src/streaming.rs) and [matched measurement procedure](../.agents/guides/performance.md) |

For a focused start, run these from the checkout root. The [testing guide](../.agents/guides/testing.md) covers the graphics queue, browser prerequisites and combined integration suite.

```sh
cargo test --locked --profile desktop -p rustcraft-survival --test fluid_waves --test fluid_light --test irrigation
cargo test --locked --profile desktop -p rustcraft-voxel --test registry
cargo test --locked --profile desktop -p rustcraft-net --lib -- realm::fluid_tests realm::vessel_tests host::session::recovery
cargo test --locked --profile desktop -p rustcraft-native --bin rustcraft-native -- slots::transfer terrain::liquids streaming::edits
```
