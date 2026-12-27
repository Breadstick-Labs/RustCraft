# Multiplayer input and prediction

A press can change the next picture before a server tick finishes. The host
still runs gameplay exactly once per tick. The two latencies worth measuring
are the time to a visible result and the time to authoritative confirmation.
See the [trace recipe](../scripts/interaction/README.md) and
[session map](integrated-server.md). The investigation covers
[WSS](https://github.com/Breadstick-Labs/RustCraft/issues/2869),
[native](https://github.com/Breadstick-Labs/RustCraft/issues/2870) and
[measurement](https://github.com/Breadstick-Labs/RustCraft/issues/2871).

## Follow a request

1. Apply incoming world patches before sampling a draw. On the web, defer
   transmission until after the current play input. Native wakes its network
   task for a fresh edge. Both clients use [Controls and Pace](../native/src/connection.rs).
   A late clock resumes from the current sample without a catch-up burst.
2. [InputBuffer](../multiplayer/src/wire.rs) keeps recent continuous controls
   and preserves discrete actions with their sampled aim and slot. Movement
   taps and jump presses survive a down/up pair. A mining release or change of
   target separates swings. Separate ordinary attack or use clicks in one draw
   retain that draw's ray. The original destination stays attached even if a
   preview changes the next ray. The server may reject an occupied destination.
3. The [host reader](../multiplayer/src/host/link.rs) keeps decoding into a
   bounded channel while the session waits on a tick or writes a view.
   [Admission](../multiplayer/src/host/session.rs) folds redundant controls into
   one simulation step. A discrete action, control transition, chat message,
   batch limit or tick boundary ends the batch. A tick that wins the world
   lock leaves the next request for the next step. A shared LAN slot drains
   ready packets at its tick boundary. Neither path runs more movement strides
   or mining work when several packets arrive together.
4. Ordered transport makes an acknowledgement count sufficient. Every sent
   sample has a local sequence. The frame's `acknowledged` count retires a
   prefix of the send queue and advances the cumulative local sequence to
   the last covered sample. Counts outside the outstanding window fail the
   connection. Sequence values are local to one session. An agent uses its
   own request path. Earlier ticks and regressing watermarks cannot replace
   newer client state.
5. The [view bridge](../native/src/game_app/network.rs) replays pending
   presentation against the new authoritative state. Rejoining or switching
   generators resets the scene, previews, effects clock and pending actions.
   Protocol revision 36 changes graphical frames and verifies the game
   registry in discovery and login, including text agents. Upgrade the
   server, graphical clients and agents together. Solo play keeps the local
   simulation and its own tick schedule.

A stall used to leave old samples competing with a new sample every tick.
Continuous samples can now drain in the same batch. A real sequence of clicks
still needs the corresponding gameplay ticks. Congestion or a stopped
connection can still delay a new action.

## What a player sees

### Mining

[Mining](../native/src/game_app/network/mining.rs) identifies a swing by cell,
material, slot and tool. A reachable, loaded block with a supported gradual
break uses the same survival work increment as the server, including tool
modifiers, grounded state and fatigue. Progress starts locally and advances
using elapsed time in tick units. Chips and quiet taps follow the displayed
crack and reuse the simulation clock for cadence.

An older snapshot cannot cancel a newer swing. Matching server progress may
advance the crack. A denial stops feedback, and releasing or changing the
target cancels the old swing. Completion waits for replicated destruction.
This preserves the last solid collision surface, drops, wear and the delay
before breaking the next block. Instant breaks, special interactions and
uncertain targets can wait for the host. Seeing the last crack does not
indicate that a drop exists.

### Placement

[Placement](../native/src/game_app/network/placement.rs) checks both player
positions, known peers, the target surface, held stack and loaded air at the
destination. It previews an allowlist of simple cubes against plain surfaces.
The overlay participates in collision and picking. Temporary lit faces cover
the wait for the actual mesh. The client reserves a displayed belt count
without writing the replicated pack, column revisions, lighting or save.

An owner receipt must match the sequence, destination and material. A matching
block from another player cannot prove success. Rejection discards the
reservation and overlay. A conflict or unload takes priority. A confirmed
preview bridges the patch and mesh upload, with a bounded lifetime if the
mesh is delayed. The replicated chunk supplies final lighting and neighbor
geometry. The placement sound follows the host receipt. Falling blocks,
multi-cell or directional shapes and ambiguous uses wait for validation.

### Personal inventory

[Personal](../native/src/game_app/network/inventory.rs) gives the latest open
or close intent control of the window and pointer until its covering reply.
Death, a competing shared station or an invalid context can cancel that
intent. The selected hotbar slot already changes locally. Each ordered action
retains its selected slot.

Normal survival and hardcore bag and belt clicks describe the two values the
player saw. The host checks the live station, slot and carried stack before
applying the ordinary transfer. The HUD replays eligible outstanding clicks
on a copy. A stale click cannot supply items to the host. A rejected pickup
cancels dependent unguarded gestures. After a non-previewed transfer or close,
ordinary actions stay in order until the live cursor is known again. Crafting,
equipment, quick moves, creative catalog changes and shared inventories
remain server transactions.

## Other interactions

| Interaction | Local cue | Authoritative result and reason |
| --- | --- | --- |
| Attack | Hand swing and aim | Hit selection, reach, cooldown, damage, wear and knockback depend on the live actors. |
| Eat, drink, draw or charge | Selection and action hints | The held pose, progress, sounds, consumption and projectiles follow host activity. The same press can feed an animal, use a station or fail a cooldown. |
| Tools and brush | Use swing and brush strokes | The host checks material, durability, loot and the resulting edit before success sounds. |
| Doors, switches and buttons | Aim and ordinary use motion | Device state, neighbors and sounds follow server events. A second player can operate the same device. |
| Entities, fishing, trading and mounts | Names, targeting and contextual prompts | The host selects the target, validates the offer or ride and changes the entity. |
| Books | Read a replicated book locally | Changes use server-side page and revision checks. |
| Containers and crafting | Drag path, recipe or cutter selection | Opening a shared window, taking output, spending ingredients and lid effects require the live station. |
| Toss and pickup | Current selection or visible world item | Creation, removal, transfer and pickup cues follow confirmed events. |
| Held placement and right-click | Existing repeat cadence and eligible previews | Fresh presses stay distinct from repeats. One shot effects and drops cannot be created by a repeat. |

## Limits and follow-up

- The wire window covers up to eight sends. Placement previews have the same
  bound. The action buffer has a 64-edge safety stop. Overflow cancels queued
  controls. The UI bounds outstanding inventory and held-use gestures to 16
  with a final close or cancellation. Same-draw repeated clicks are bounded
  too. Sustained input beyond those limits is outside the lossless test cases.
- The sampler preserves the game's priority for simultaneous different
  commands and the final selected slot. Mixed hotbar changes in one draw,
  conflicting one-shot bindings, and unbounded input floods are separate
  cases from ordinary consecutive clicks.
- Future work can add explicit results for contextual uses and conditional
  block shapes. Test a denial and a concurrent edit before adding a new
  preview. The source of every transport stall is still unknown.

## Architectural references

The Minecraft mappings separate [client mining](https://mappings.dev/1.21.4/net/minecraft/client/multiplayer/MultiPlayerGameMode.html),
[block prediction](https://mappings.dev/1.21.4/net/minecraft/client/multiplayer/prediction/BlockStatePredictionHandler.html), [server mining](https://mappings.dev/1.21.4/net/minecraft/server/level/ServerPlayerGameMode.html)
and [movement and action handling](https://mappings.dev/1.21.4/net/minecraft/server/network/ServerGamePacketListenerImpl.html).
Microsoft also describes [parallel server validation of block breaking](https://learn.microsoft.com/en-us/minecraft/creator/documents/bedrockserver/server-properties).
RustCraft uses its own survival rules, tick loop and ordered views.
