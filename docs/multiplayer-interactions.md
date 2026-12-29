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
   Ordinary sends wait at a limit based on recent reply timing. A turn,
   jump or release can use any remaining space in the eight-request window.
   When the window is full, the next sample retains the latest new direction
   of a short tap, followed by the stop. Continuous input still coalesces.
   A late clock resumes from the current sample without a catch-up burst.
   A fresh walk or turn sets its own first repeat deadline. Otherwise
   a delayed frame could send the same brief tap twice.
2. [InputBuffer](../multiplayer/src/wire.rs) keeps recent continuous controls
   and preserves discrete actions with their sampled aim and slot. Movement
   taps and jump presses survive a down/up pair. A mining release or change of
   target separates swings. Separate ordinary attack or use clicks in one draw
   retain that draw's aim. A number key or wheel step between clicks changes
   the stack for the next click. Each Use also remembers whether Sneak was
   down. The client and host pick from the same eye height for that press,
   even if the player stands up before the tick.

   During a stall, sweeping across blocks with Mine held can produce a
   new target every draw. For consecutive unsent changes with the same
   tool, the sampler keeps the first target, a change away and the latest
   aim. Turning back still interrupts the old swing. Wheel movement between
   presses works the same way. Clicks, releases and completed approaches
   stay in order.

   A held direction follows the camera. A tap that ends before a tick
   keeps its own heading, Sneak and Sprint. For example, take a short step
   along a bank, stop, turn to face the gap and place a block. Even if
   the requests arrive together, the host walks along the bank and picks
   across the gap. If you sneak along the bank, stop and stand up before
   placing, the approach stays slow and the placement uses your standing
   eye height. The host and local preview use the same stride controls.

   When a stationary action waits for a send slot, the client keeps the
   earlier step and its jump with the first applicable action. One packet
   can carry both when the heading and stance agree. Otherwise the step
   goes first. This applies to attacks, mining and item use, including a
   Use without a placement hint. Holding Mine over the same target does
   not queue extra attacks. A later step or jump waits behind the press,
   even if the player jumped straight up just before clicking.

   The same order applies inside a single draw. For example, press Use
   at rest and then Forward. The local player and a guest both place
   before taking the step, even when the next tick is still pending.
   A jump between two clicks belongs with the second. A step already
   shown before the click keeps its original direction. The host still
   checks the actual ray, occupancy and stack on the placement tick.

   Opening a menu cancels unsent movement. The client checks every target
   before any preview changes the world. The server may reject an occupied
   destination.
3. The [host reader](../multiplayer/src/host/link.rs) keeps decoding into a
   bounded channel while the session waits on a tick or writes a view.
   [Admission](../multiplayer/src/host/session.rs) folds redundant controls into
   one simulation step. A discrete action, control transition, chat message,
   batch limit or tick boundary ends the batch. If a fresh start and
   an opposing tap reach one tick, the reader can keep the turn for
   the following tick in the existing one-request slot. This applies
   only to a plain reversal with no later message already queued.
   A backlog of older directions still coalesces. A tick that wins the
   world lock also leaves the next request for the following step. A
   shared LAN slot drains ready packets at its tick boundary. Several
   requests in a batch still advance movement and mining only once.
4. Every game frame carries two counts. Transport `acknowledged` retires
   a prefix of the bounded send queue. The host's `resolved.through` is
   cumulative and advances only when simulation samples the input.
   `resolved.sampled_at` identifies that step even when the reader sees a
   later world tick. The client checks both counts before applying the view.
   A gap outside the ordered window requires a fresh connection. A successful
   placement carries its own sequence, tick, destination and block state.
   Completed mining sends the actual removal cell and original material
   to its owner. The two results never share a sequence.
5. The [view bridge](../native/src/game_app/network.rs) matches the resolved
   prefix back to the local input sequence captured by the sender. The host
   numbers requests independently of the draw rate. A change of body, death,
   transfer or teleport advances the input epoch. The host consumes late
   controls from the old epoch as neutral input. The client clears queued
   actions and overlays. Rejoining or switching generators resets the scene.

A stall used to leave old samples competing with a new sample every tick.
Continuous samples can now drain in the same batch. A real sequence of clicks
still needs the corresponding gameplay ticks. Congestion or a stopped
connection can still delay a new action.

## What a player sees

### Private and shared owners

[Local draws](../native/src/game_app/embedded.rs) preserve the same sequence
of presses, releases and sampled rays. A private or LAN owner can see an
eligible cube before the next tick, and a later press can aim at it.
[SlotState](../multiplayer/src/realm/embedded.rs) removes the overlay before
admitting guests and running gameplay. After the step, the owner uses
the resulting world and belt to check any presses that are still pending.
Only the UI projects a pending personal window. Pausing or entering
chat drops uncommitted input while preserving temporary faces over a real
block that is still waiting for a mesh. [Session clocks](integrated-server.md)
describe how the world behaves while menus are open.

### Movement

The [camera path](../native/src/game_app/network/movement.rs) can show one
upcoming movement step before a send slot opens. Further draws follow the
same step. At send time, the client checks the actual aim and collision
from the last sent position. If the controls and endpoint still match,
the animation continues on its original clock. If an earlier selection or
click goes out first, its packet leaves the visible step pending. Recheck
support on every reply, including a denied placement. If the player turns away
from a wall or cancels a sprint mid-jump, the replacement starts from the
position already on screen. The camera adds the remaining height correction
once, even when the host combined several requests into one tick.

A reversal can begin even while a previous step is in flight. The camera
limits the turn to the distance that can survive one missed send interval.
It never adds an extra stride to the physical player. A late reply can
leave the view ahead of the next step. When that would put the player
inside a low ceiling, the camera eases from the last visible position
toward the collision limit.

Each reply includes vertical velocity, contact and impulse state. The client
compares the pose at the sampled step, folding redundant input and accounting
for ticks elapsed on the previous controls. It then replays only unresolved
movement on a copy of the confirmed player. Replaying cannot execute a click,
craft, attack or chat command. Corrections ease the camera. A new impulse,
an obstruction or stale history can reset it immediately. Picking uses the
physical prediction before smoothing. The host validates the actual ray.

Two samples can arrive together after a missed tick. The camera shares
its horizontal speed between a newly requested turn and the correction
back toward the physical step. The timing allowance covers up to two
strides. A stop within the first half of a repeated stride can share
that stride's host tick. The camera can stop at the preceding endpoint
or where it has already reached. A fresh tap still takes its step. A new
direction resumes immediately. The host can still confirm an extra step,
in which case the camera eases to the actual position.

A late step can arrive after the camera reaches its predicted endpoint
during a turn. The camera remembers the last stride and gives the new
direction one tick before easing an opposing correction. When the physical
endpoint is already half a stride ahead, the camera aims for it. If the
camera gets ahead of the physical step, it limits the turn to half the
remaining offset. An early stop can hold the current position until
the host confirms how many steps it took.
Once the host confirms a stop and no new movement is waiting, the camera
uses the normal walking speed to reach the confirmed position. A delayed
reversal can still leave a visible correction. The extra time reserved
for turning ends at confirmation. A new key press keeps that allowance,
even if the client has yet to send it.

### Mining

[Mining](../native/src/game_app/network/mining.rs) identifies a swing by cell,
material, slot and tool. A reachable, loaded block with a supported gradual
break uses the same survival work increment as the server, including tool
modifiers, grounded state and fatigue. Progress starts locally and advances
using elapsed time in tick units. Chips and quiet taps follow the displayed
crack and reuse the simulation clock for cadence.

Online play checks the latest visible actors, while the embedded owner
checks its local residents. A swing can reach beyond a name label up to
the selected block surface. Use has its own reach and can catch a small
animal’s raised head. Holding Use stops at that animal. A fresh click may
interact with it or place a block, so the client waits for the host before
reserving support in that case. Both actions still send the original hint.

An older snapshot cannot cancel a newer swing. Matching server progress may
advance the crack. A denial stops feedback, and releasing or changing the
target cancels the old swing. Completion waits for replicated destruction.
This preserves the last solid collision surface, drops, wear and the delay
before breaking the next block. Instant breaks, special interactions and
uncertain targets can wait for the host. Seeing the last crack does not
indicate that a drop exists.

[Removal](../survival/src/life/mining.rs) records the host's actual result.
This can be a door's lower half or a piston's base even when the ray hits
the other half. A patch alone never awards a local break cue. Other players
can still see fragments from a confirmed change under a peer's swing.
Breaking ice uses its existing field event once.

### Placement

[Placement](../native/src/game_app/network/placement.rs) checks both player
positions, known peers, the target surface, held stack and loaded air at the
destination. It previews an allowlist of simple cubes against plain surfaces.
The overlay participates in collision and picking. Temporary lit faces cover
the wait for the actual mesh. The client reserves a displayed belt count
without writing the replicated pack, column revisions, lighting or save.

An owner receipt must match the sequence, destination and material. A matching
block from another player cannot prove success. Rejection discards the
reservation and predicted support. As soon as a matching block arrives,
real terrain supplies collision, regardless of who placed it. Its temporary
faces remain visible until the mesh is ready. A different material, break
or unload cancels those faces on the next draw. Removing temporary faces
does not interrupt a stride. Movement uses the updated terrain even if
the mesh is late, so a missing floor can still start a fall. The client
rechecks pending supports and belt costs in press order before replaying
movement.

When dense columns fill the patch budget, the server reserves room for the
owner's actual placement cell and invalidates that column's baseline.
If the server ray hits the requested cube itself, the occupied cell gets
the same priority on denial. A hint alone cannot select that cell.
A later complete snapshot replaces the partial update even if a second edit
undoes the first.

A successful placement and an empty cell can arrive together. For example,
a guest may mine the replacement before the builder sees the result.
If the builder's last view also held air, there is no change to send.
The receipt records the successful use. The updated belt still reflects
the cost. Both the host and remote player immediately stop using that
preview for collision and discard any dependent previews. Only a press
that has yet to run can contribute speculative support.

For a confirmed cube the temporary faces stay until every column
touching the cell's one-block apron has published its current mesh. This
includes all four columns at a corner. The replicated terrain supplies
final lighting and neighbor geometry. The placement sound follows the host
receipt. Falling blocks, multi-cell or directional shapes and ambiguous uses
wait for validation.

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
| Held placement and right-click | Existing repeat cadence and eligible previews | Fresh presses stay distinct from repeats. One-shot effects and drops cannot be created by a repeat. |

## Remote poses and delivery

Wire revision 36 checks a registry fingerprint in discovery and login,
including text agents. Upgrade the host, agents and clients together.
Two registries of the same length can still have different mappings.
Graphical QUIC and WebSocket views can use independently compressed LZ4
blocks. Even a quiet view repeats defaults. The host sends a raw block
when compression would save no bytes. Each view lists all nearby actors.
The next view omits actors who left. Terrain uses per-view column deltas
with a full baseline on reentry or cache loss.

Players have an opaque session number and a pose epoch. A visible name or
a texture slot can be reused by another player. The renderer keeps the
previous pose and attachments with the session. A teleport, rejoin or large
discontinuity starts a new pose. An early continuous update starts at the
displayed intermediate point. Standing peers' head and shoulder rotations
take separate short arcs between poses. The local aim stays immediate.
The renderer processes terrain, owner results and effects in order even when
newer poses arrive in the same draw.

At 30 FPS, two successive updates from the server can arrive one draw
apart and then two draws apart. A fixed 50 ms blend would hurry the
walker through the first step and leave them standing still at the
end of the next. For remote views, an early update now carries the
remaining travel time into the next blend. The renderer removes an
eighth of the extra time with each update. Even a missed update
adds less than one tick. Riders, mounts and equipment use the same clock.
Local movement, reach, collision and saves use simulation positions.

## Limits and follow-up

- The wire window covers up to eight sends. Pending placements and temporary
  faces over confirmed blocks share a limit of eight cubes. The action buffer
  has a 64-edge safety stop. Overflow cancels queued controls. The UI bounds
  outstanding inventory and held-use gestures to 16 with a final close or
  cancellation. Repeated clicks within one draw are also bounded.
  Sustained input beyond those limits is outside the lossless test cases.
- Switching hotbar slots ends a held meal, weapon use or brush stroke.
  The sampler retains up to 16 ordinary clicks per draw. It keeps the
  game's priority for conflicting one-shot commands within a slot.
- Future work can add explicit results for contextual uses and conditional
  block shapes. Test a denial and a concurrent edit before adding a new
  preview. Measure each remaining stall from input through presentation.

## Architectural references

The Minecraft mappings separate [client mining](https://mappings.dev/1.21.4/net/minecraft/client/multiplayer/MultiPlayerGameMode.html),
[block prediction](https://mappings.dev/1.21.4/net/minecraft/client/multiplayer/prediction/BlockStatePredictionHandler.html), [server mining](https://mappings.dev/1.21.4/net/minecraft/server/level/ServerPlayerGameMode.html)
and [movement and action handling](https://mappings.dev/1.21.4/net/minecraft/server/network/ServerGamePacketListenerImpl.html).
Microsoft also describes [parallel server validation of block breaking](https://learn.microsoft.com/en-us/minecraft/creator/documents/bedrockserver/server-properties).
RustCraft uses its own survival rules, tick loop and ordered views.
