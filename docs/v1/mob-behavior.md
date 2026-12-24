# Creature behavior

Try holding wheat near a herd, then walking away. Adults approach while you hold it. Young animals follow a nearby adult of their own species. A hit scatters nearby members of that species for a few seconds. Foraging leaves farms and terrain intact.

In multiplayer the host decides what each creature can see, who it follows and when it acts. Creative players can lead animals and keep pets. Monsters ignore Creative players, fallen players and anyone reading the ending when choosing new targets.

## What to look for

| Creature | Behavior |
| --- | --- |
| Sheep | Graze on grass and run from visible wild wolves. Shorn sheep regrow their colored fleece after an uninterrupted graze. A lamb inherits the color of one parent. |
| Cow | Visit the bank beside water and regroup with other cows. |
| Pig | Root around dirt and farmland. A ridden pig chooses its own route. A lost pig leaves its saddle with its other drops. |
| Chicken | Make short, fast trips to wheat and tall grass, fall slowly and lay eggs as adults. |
| Mooshroom | Seek mycelium and mushrooms. After shearing, adopt the cow routine. |
| Wolf | Travel in packs, stalk sheep and approach a player holding a bone. A tame wolf follows its owner, defends them and stays put when told to sit. Its owner can feed it raw or cooked beef, pork or chicken to heal it, even while it sits. |
| Squid | Change course and depth within water. A stranded squid loses health. |
| Villager | Gather by day, seek nearby cover or return home at night, and flee visible threats. |
| Snow golem | Patrol near the construction site, leave snow and back away while throwing snowballs at visible enemies. |
| Zombie | Pursue a visible player or a closer villager. Seek nearby shade in sunlight. |
| Skeleton | Move sideways at bow range, retreat at close range and seek shade. |
| Creeper | Approach, stop to prime, and cool down if sight breaks. Charging by lightning increases blast power. |
| Spider | Stay calm by day unless attacked. Pursue at night and climb walls. |
| Cave spider | Climb, advance quickly and poison on contact. |
| Silverfish | Rally nearby silverfish when hit and approach from different sides. |
| Slime | Hop, land and pause between jumps. Smaller split slimes keep hopping. |
| Enderman | Roam until a player meets their gaze or attacks them. Blink away from water or close the gap to a distant opponent. |
| Pigman | Travel in neutral groups. Only the nearby group retaliates against the player who attacked it. |
| Magma cube | Make higher, less frequent jumps than slimes. Small cubes split from a parent stay small. |
| Blaze | Adjust altitude, circle and fire in three-shot bursts with recovery time. |
| Ghast | Float farther from a target, rise and fire individual fireballs. |
| Dragon | Alternate high patrols with low passes, divert to a surviving crystal when wounded and make more runs after the crystals are gone. |

## Simulation and saves

[The shared world step](../../survival/src/life.rs) runs at 20 ticks per second in solo play and on the host. It reads player state once. [Each brain](../../survival/src/life/wildlife/brain.rs) has its own destination, memories and cooldowns. Most decisions are revisited every four to seven ticks. Movement, fuses, attacks and projectiles use individual tick timing. The [dragon](../../survival/src/dragon.rs) has its own flight and encounter state.

[Movement](../../survival/src/life/wildlife/navigation.rs) checks block shapes, footing, headroom and hazards. A blocked ground route can search up to 48 nearby positions. Each dimension shares up to 12 such searches per tick with rotating priority. Creatures can navigate local obstacles. Long mazes and sealed enclosures may leave a destination unreachable. Ordinary creatures sleep outside 64 blocks of all players. A standing pet can regroup near its owner if it finds safe ground.

The world checkpoint includes goals, alarms, remaining routes and cooldowns. Earlier worlds initialize these records on demand. Clients still receive the same entity and encounter snapshots. A saved position or route alone cannot authorize a hit through cover.

## Verification

Run from the repository root.

```sh
cargo test --locked --profile desktop -p rustcraft-survival
cargo test --locked --profile desktop -p rustcraft-net --lib wildlife_tests
cargo test --locked --profile desktop -p rustcraft-survival --lib crowd_tick_cost -- --nocapture
```

The [scenario tests](../../survival/src/life/wildlife/tests) exercise species behavior, terrain changes, daylight and player eligibility, generated terrain in all three dimensions, and replay across a checkpoint. The [host test](../../multiplayer/src/realm/wildlife_tests.rs) compares two players’ frames and checks movement after restarting the same world. The crowd test prints headless world-step timings for 24, 256 and 512 animals and 256 pursuers facing a new wall. Rendering and network transmission are outside that measurement.
