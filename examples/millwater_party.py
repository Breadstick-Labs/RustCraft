"""Play the Millwater route with two text clients. Python 3.9+, no packages."""
import argparse
import asyncio
import math
from pathlib import Path
import tempfile
from time import monotonic

from agent_party import play, server


def check(view, **expect):
    for key, value in expect.items():
        if view.get(key) != value:
            raise RuntimeError(f"Expected {key} {value!r}, got {view.get(key)!r}")


class Traveler:
    """Seed 64 starts facing 0.53 radians. All controls are relative degrees."""

    def __init__(self, process):
        self.process = process
        self.yaw = math.degrees(0.53)
        self.pitch = 0

    async def face(self, yaw, pitch=0, **action):
        turn = (yaw - self.yaw + 180) % 360 - 180
        tilt = pitch - self.pitch
        self.yaw, self.pitch = yaw, pitch
        return await play(self.process, turn=turn, tilt=tilt, **action)

    async def walk(self, yaw, ticks, **action):
        return await self.face(yaw, forward=1, ticks=ticks, **action)

    async def use(self, yaw, pitch, name):
        view = await self.face(yaw, pitch)
        check(view.get("crosshair") or {}, name=name, reachable=True)
        return await play(self.process, action="use")


async def trade(player):
    # Walk around the counter to the two stalks on the near edge of the bed.
    await player.walk(90, 86)
    await player.walk(0, 32)
    await player.walk(90, 12)
    for yaw, pitch in [(-30, -45), (25, -46)]:
        view = await player.face(yaw, pitch)
        check(view.get("crosshair") or {}, name="Sunreed", reachable=True)
        await play(player.process, action="mine")
        view = await play(player.process, ticks=14)
    check(view, belt=["Sunreed ×2"] + [None] * 8)
    await player.walk(-90, 12)
    await player.walk(180, 32)
    await player.walk(90, 32)
    sale = await player.use(1, -29, "MillCounter")
    check(sale, belt=["Bread ×2"] + [None] * 8)


async def cross(player, angle, reward, items):
    # Sink below the arch before swimming up.
    view = await player.walk(90, 126)
    check(view["millwater"], title="Air ahead")
    view = await player.walk(90, 25, jump=True)
    check(view["millwater"], title="2 / 3   Dry landing")
    await play(player.process, ticks=12)
    await player.walk(90, 104)
    await player.use(angle, -26, reward)
    view = await player.use(90, -20, "MillCounter")
    check(view, belt=items + [None] * (9 - len(items)))
    check(await play(player.process, action="use"), belt=view["belt"])
    home = await player.use(angle, -26, reward)
    check(home["millwater"], title="Back at Millwater")


async def expedition(folder, world):
    start = monotonic()

    def mark(message):
        print(f"{monotonic() - start:5.1f}s  {message}", flush=True)

    async with server(folder, 2, world, "--difficulty", "peaceful") as join:
        first = Traveler(await join("Scout1"))
        await trade(first)
        mark("Scout1 traded two Sunreed for two loaves.")
        late = Traveler(await join("Scout2"))
        view = await late.walk(90, 118)
        check(view["millwater"], title="2 / 3   The miller's clue")
        mark("Scout2 joined late and picked up the clue.")
        await asyncio.gather(
            cross(first, 27, "Waylamp", ["Bread ×2", "Waylamp"]),
            cross(late, 153, "Dayglass", ["Dayglass ×4"]),
        )
        mark("Both returned home. Each got their chosen reward exactly once.")
        # Place a lamp along the path, then use it for a second trip home.
        await first.walk(-90, 54, slot=2)
        view = await first.face(-90, -45, action="use")
        check(view, belt=["Bread ×2"] + [None] * 8)
        view = await first.use(-90, -28, "Waylamp")
        check(view["millwater"], title="Back at Millwater")
        mark("Scout1 built a Waylamp and traveled back to the wharf.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path, help="Directory containing the server and agent")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        asyncio.run(expedition(args.folder.resolve(), tmp))
