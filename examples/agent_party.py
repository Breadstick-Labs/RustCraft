"""Launch a disposable multiplayer game and 2–32 text players. Python 3.9+, no packages."""
import argparse
import asyncio
from contextlib import asynccontextmanager
import json
import os
from pathlib import Path
import secrets
import tempfile


async def start(binary, *args, env):
    return await asyncio.create_subprocess_exec(
        binary, *args, stdin=asyncio.subprocess.PIPE, stdout=asyncio.subprocess.PIPE,
        env=env, limit=1024 * 1024,
    )


async def play(player, **controls):
    player.stdin.write(json.dumps(controls).encode() + b"\n")
    await player.stdin.drain()
    line = await asyncio.wait_for(player.stdout.readline(), 25)
    if not line:
        raise RuntimeError("Player disconnected")
    view = json.loads(line)
    if "error" in view:
        raise RuntimeError(view["error"])
    return view


async def close(process):
    process.stdin.close()
    try:
        code = await asyncio.wait_for(process.wait(), 15)
    except asyncio.TimeoutError:
        process.kill()
        await process.wait()
        raise
    if code:
        raise RuntimeError(f"Process exited with {code}")


@asynccontextmanager
async def server(folder, count, world, *options):
    suffix = ".exe" if os.name == "nt" else ""
    # Keep a real host's settings and credentials out of this temporary game.
    env = {k: v for k, v in os.environ.items() if not k.startswith("RUSTCRAFT_")}
    env["RUSTCRAFT_JOIN_CODE"] = secrets.token_hex(16)
    host = await start(
        folder / ("rustcraft-server" + suffix), "--world", world, "--bind",
        "127.0.0.1:0", "--no-lan", "--seed", "64", "--capacity", str(count), *options, env=env,
    )
    players = []
    try:
        line = await asyncio.wait_for(host.stdout.readline(), 15)
        startup, separator, fingerprint = line.strip().partition(b" certificate ")
        if not startup.startswith(b"Game listening on ") or not separator:
            raise RuntimeError("Server failed to start")
        address = startup.split()[3].decode()

        async def join(name):
            player = await start(
                folder / ("rustcraft-agent" + suffix), "--join", address,
                "--fingerprint", fingerprint.decode(), "--name", name,
                "--temporary", env=env,
            )
            players.append(player)
            return player

        yield join
    finally:
        try:
            await asyncio.gather(*(close(p) for p in players))
        finally:
            if host.returncode is None:
                host.stdin.write(b"stop\n")
            await close(host)


async def party(folder, count, world):
    async with server(folder, count, world) as join:
        players = [await join(f"Scout{i+1}") for i in range(count)]

        # Each controller sees only its own responses. Replace this policy with a model.
        await asyncio.gather(*(play(p) for p in players))
        await asyncio.gather(*(play(p, action="chat", text="Ready") for p in players))

        async def scout(i, player):
            view = await play(player, turn=360 * i / count - 180, forward=1, ticks=10)
            # Look for a tree. Only use the angle of a visible surface.
            for _ in range(4):
                log = next((item for item in view["legend"].values()
                            if item["name"] == "Log"), None)
                if log:
                    view = await play(player, turn=log["turn"], tilt=log["tilt"])
                    break
                view = await play(player, turn=80)
            print(f"Scout{i+1} sees {view['crosshair']}")

        await asyncio.gather(*(scout(i, p) for i, p in enumerate(players)))
        await play(players[0], action="chat", text="Regroup")
        others = await asyncio.gather(*(play(p) for p in players[1:]))
        if not all("<Scout1> Regroup" in view["chat"] for view in others):
            raise RuntimeError("A player missed the group message")
        print(f"All {count} players shared one game.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path, help="Directory containing the server and agent")
    parser.add_argument("--count", type=int, choices=range(2, 33), default=2)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        asyncio.run(party(args.folder.resolve(), args.count, tmp))
