# Creature behavior

Try holding wheat near a herd, then walking away. Adults approach while you hold it. Young animals follow a nearby adult of their own species. A hit scatters nearby members of that species for a few seconds. Foraging leaves farms and terrain intact.

In multiplayer the host decides what each creature can see, who it follows and when it acts. Creative players can lead animals and keep pets. Monsters ignore Creative players, fallen players and anyone reading the ending when choosing new targets.

## What to look for

| Creature | Behavior |
| --- | --- |
| Sheep | Graze on grass and run from visible wild wolves. Shorn sheep regrow their colored fleece after an uninterrupted graze. A lamb inherits the color of one parent. |
| Cow | Visit the bank beside water and regroup with other cows. |
| Pig | Root around dirt and farmland. A ridden pig chooses its own route. A lost pig leaves its saddle with its other drops. Lightning can turn a pig into a zombified piglin carrying a golden sword or, more rarely, a golden spear. |
| Chicken | Make short, fast trips to wheat and tall grass, fall slowly and lay eggs as adults. |
| Mooshroom | Feed a brown mooshroom a flower, then use a bowl for suspicious stew. Milking leaves the flower effect for the next bowl. Shearing turns it into a cow. |
| Nautilus | A wild adult can rush an attacker or hunt a pufferfish. Interacting with a wild nautilus keeps it in the world even if you move away. A lead alone does not tame it. |
| Panda | Drop bamboo or cake near a free adult. Watch it approach the food and stop to eat. |
| Fox | A fox can sleep near a player it trusts. Another visitor can still wake it, even behind a wall. On Peaceful it ignores passing players. |
| Hoglin | Watch from Creative as a calf spots an adult five to sixteen blocks away. An idle calf follows the nearest visible adult and stops within four blocks. Danger takes priority. |
| Piglin | Drop a gold ingot to barter. Adults and young piglins also pocket whole piles of gold nuggets without paying a reward. They keep up to eight stacks, toss back excess nuggets and drop the stored stacks on death or conversion. A hungry piglin with a free slot can pick up a raw or cooked porkchop. You can still hand an adult an ingot when mob griefing is off. |
| Dolphin | Row a boat or ride a nautilus past a dolphin. It can catch up and swim ahead while you keep moving. |
| Allay | Give it a sample to start collecting matching items. Turning off mob griefing stops new pickups. It can still deliver what it already carries. |
| Foals and young llamas | A growing animal can step away from a fence. If a wall, player or another animal leaves too little space, it stays young until the way is clear. |
| Llama | Lead one animal to form a caravan. Watch the others fall in behind it. |
| Goat | A charging goat can knock an armor stand aside when mob griefing is on. The equipment travels with the stand. |
| Turtle | A lightning strike kills an exposed turtle. An adult struck this way can leave a bowl. |
| Mannequin | An operator can [summon a figure](../server.md) in a fixed pose. Give it equipment to show in place. |
| Wolf | Travel in packs, stalk sheep and approach a player holding a bone. A tame wolf follows its owner, defends them and stays put when told to sit. Its owner can feed it raw or cooked beef, pork or chicken to heal it, even while it sits. |
| Squid | Change course and depth within water. A stranded squid loses health. |
| Villager | Gather by day, seek nearby cover or return home at night, and flee visible threats. After a successful raid defense, stay in sight of a villager during the day. A villager can walk over and toss you a gift. The profession affects what you receive. |
| Snow golem | Patrol near the construction site, leave snow and back away while throwing snowballs at visible enemies. |
| Zombie | Pursue a visible player or a closer villager. Seek nearby shade in sunlight. |
| Warden | Once the Warden has a target, another player cannot redirect its sonic attack by hitting it. If the target leaves, the Warden can turn toward the other attacker. |
| Phantom | Duck behind cover during a dive. The phantom checks whether it can still see you at the moment of the bite. If the cover blocks its view, it breaks off the pass. |
| Frostbite | A close hit can freeze you. It takes a second and a half to swing again. Back up five blocks and it can start throwing ice balls while it recovers. |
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

Switching to Peaceful clears a piglin’s player target while preserving an ingot it already accepted. A piglin, sulfur cube, zombie horse, zombie nautilus, camel husk or shulker can remain in the world on Peaceful. Check the space beside and below a bed for threats if you cannot sleep. The game checks a creature’s body, including a small juvenile or the top of a tall creature on a lower floor.

[The shared world step](../../survival/src/life.rs) runs at 20 ticks per second in solo play and on the host. It reads player state once. [Each brain](../../survival/src/life/wildlife/brain.rs) has its own destination, memories and cooldowns. Most decisions are revisited every four to seven ticks. Movement, fuses, attacks and projectiles use individual tick timing. The [dragon](../../survival/src/dragon.rs) has its own flight and encounter state.

[Movement](../../survival/src/life/wildlife/navigation.rs) checks block shapes, footing, headroom and hazards. A blocked ground route can search up to 48 nearby positions. Each dimension shares up to 12 such searches per tick with rotating priority. Creatures can navigate local obstacles. Long mazes and sealed enclosures may leave a destination unreachable. Ordinary creatures sleep outside 64 blocks of all players. A standing pet can regroup near its owner if it finds safe ground.

The world checkpoint includes goals, alarms, remaining routes and cooldowns. Earlier worlds initialize these records on demand. Clients receive the visible pose and equipment. The host keeps the original gear and its contents. A saved position or route alone cannot authorize a hit through cover.

## Defending a village

Ring a bell when raiders are close. A raider within 32 blocks can start a short resonance. After about two seconds, nearby raiders within 48 blocks glow for three seconds. Other players in view can see the glow too. A note block with a bell sound plays the chime without revealing anyone.

For species with a young form, try using a matching spawn egg on an adult to bring its young into the world. A fox kit hatched this way trusts the player who used the egg. It remembers you even if you tame your first pet in another dimension. An undead creature that hatches from an egg can roll the same equipment and pickup ability as one that appeared naturally.

## Verification

Run from the repository root.

```sh
cargo test --locked --profile desktop -p rustcraft-survival
cargo test --locked --profile desktop -p rustcraft-net --lib wildlife_tests
cargo test --locked --profile desktop -p rustcraft-survival --lib crowd_tick_cost -- --nocapture
```

The [scenario tests](../../survival/src/life/wildlife/tests) exercise species behavior, terrain changes, daylight and player eligibility, generated terrain in all three dimensions, and replay across a checkpoint. The [host test](../../multiplayer/src/realm/wildlife_tests.rs) compares two players’ frames and checks movement after restarting the same world. The crowd test prints headless world-step timings for 24, 256 and 512 animals and 256 pursuers facing a new wall. Rendering and network transmission are outside that measurement.
