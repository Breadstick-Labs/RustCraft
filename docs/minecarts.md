# Minecarts and rails

Use a minecart item on a rail to place it. A dispenser facing an open section of track can place one too. Leave room for the cart. Each cart needs its own space.

## Moving carts and passengers

Walk into the back of a cart to push it. A furnace cart can push a line of other carts. They can separate when the engine stops or the front cart rolls downhill. Stand on the track in front of a cart to block it, then step aside to let it pass.

Use an empty rideable cart to sit down. Press **Forward** to get moving and **Sneak** to get out. To load a mob, walk it into an empty cart or let it land inside. A rolling cart can pick up a mob by brushing against it. An animal already carrying a rider cannot board. A powered activator rail ejects a passenger.

| Cart | How to use it |
| --- | --- |
| Rideable | Carries one player or mob. An empty cart slows faster than one with a passenger. |
| Chest | Press **Use** to open 27 slots, even while holding an item. Move stacks in the window. |
| Hopper | Opens five slots and collects items. A powered activator rail disables collection. |
| Furnace | Stand behind it and use coal or charcoal. Each charge provides three minutes at 20 ticks per second. Smoke rises while the engine has fuel. |
| TNT | Combine a minecart with a TNT block in either order. See [Triggers](#triggers) before testing. |

A full chest or hopper cart coasts a shorter distance than an empty one of the same type. Each slot contributes according to the fraction of a stack it holds. A single non-stackable tool weighs as much as a full stack of blocks.

## Building a return track

Lay a straight line of ordinary rail. Place a rail beside its last piece and build back along the adjacent row. The two ends form a U-turn. Removing an interior section leaves the neighboring pieces facing the gap. A connected third arm at a junction lets redstone select the turn.

- Ordinary rails can curve. Use them for corners.
- Powered rails accelerate carts when powered. Without power they act as brakes. Use an ordinary rail for a section where carts should coast.
- Detector rails produce a signal when a cart passes.
- Activator rails operate on the passenger or payload. Power one to eject a rider, disable hopper collection or start a TNT fuse.

## Triggers

Try the TNT cart in a disposable world. Place it on an unpowered activator rail, step away and switch on the rail with a lever. The cart flashes and smokes for 80 simulation ticks, about four seconds. Switching the rail off again does not cancel the fuse. A primed blast spares rails and their immediate supports. Nearby blocks and actors can still take damage.

A fast impact, a burning arrow or a fall of at least three blocks onto a non-rail surface can cause immediate detonation. Fire and nearby explosions can start a shorter fuse. To recover a cart in Survival, break it while it is stopped and unlit.
