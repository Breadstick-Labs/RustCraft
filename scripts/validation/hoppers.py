"""Independent hard boundaries for restored hopper transfers."""
from checks import expect, require

DIRECTIONS = {
    "down": [0, -1, 0], "north": [0, 0, -1], "south": [0, 0, 1],
    "west": [-1, 0, 0], "east": [1, 0, 0],
}
TOOLS = {0: 300, 270: 45, 274: 23, 257: 15, 278: 12, 285: 8}


def validate(cases):
    product = dict(id=210, meta={"material": 0}, count=1)
    require("hopper_table", cases.get("hopper_table", {}).keys(), ["workbench"])
    expect(cases["hopper_table"]["workbench"], "hopper_table/workbench",
           product=product, belt=product, left=[None] * 9)
    states = cases.get("hopper_state", {})
    require("hopper_state", states.keys(), (
        f"{name}/{enabled}/{tool}" for name in DIRECTIONS
        for enabled in (0, 1) for tool in TOOLS
    ))
    base = states["down/1/0"].get("state")
    if type(base) is not int or not 0 < base <= 65526:
        raise ValueError("hopper_state base address")
    for i, (name, step) in enumerate(DIRECTIONS.items()):
        for enabled in (0, 1):
            for tool, ticks in TOOLS.items():
                key = f"{name}/{enabled}/{tool}"
                expect(states[key], "hopper_state/" + key,
                       face=step, id=210, enabled=bool(enabled),
                       state=base + i + 5 * (1 - enabled),
                       picked=product, drop=product if tool else None, ticks=ticks)

    levels = cases.get("hopper_signal", {})
    require("hopper_signal", levels.keys(), map(str, range(321)))
    for amount in range(321):
        expect(levels[str(amount)], f"hopper_signal/{amount}",
               level=1 + 14 * amount // 320 if amount else 0)

    routes = cases.get("hopper_route", {})
    require("hopper_route", routes.keys(), DIRECTIONS.keys())
    for name, (x, y, z) in DIRECTIONS.items():
        expect(routes[name], "hopper_route/" + name, source=[-1, 112, 3],
               hopper=[-1, 111, 3], target=[x-1, y+111, z+3],
               ticks=list(range(1, 1201, 8)), stored=150, remaining=0,
               cooldown=1, slots=[dict(id=265, meta=0, count=1)] + [None] * 4)


def validate_physics(cases):
    declared = {str(r["state"]) for r in cases["hopper_state"].values()}
    placed = {k for k, r in cases["state"].items() if r["material"] == 210}
    require("hopper poses", placed, declared)
    for address in placed:
        expect(cases["piston"][address], "piston/" + address, response="stop")
        expect(cases["transmission"][address], "transmission/" + address, conducts=False)


def validate_freight(cases):
    rail = dict(id=211, meta={"material": 0}, count=1)
    tools = {0: 21, 270: 11, 274: 6, 257: 4, 278: 3, 285: 2}
    directions = (("ns", None), ("ew", None), ("east", [1, 0]), ("west", [-1, 0]),
                  ("south", [0, 1]), ("north", [0, -1]))
    base = cases["hopper_state"]["down/1/0"]["state"] + 10
    poses = cases.get("freight_state", {})
    require("freight_state", poses.keys(), (
        f"{name}/{on}/{wet}/{tool}" for name, _ in directions
        for on in (0, 1) for wet in (0, 1) for tool in tools
    ))
    for i, (name, rise) in enumerate(directions):
        for on in (0, 1):
            for wet in (0, 1):
                for tool, ticks in tools.items():
                    key = f"{name}/{on}/{wet}/{tool}"
                    expect(poses[key], "freight_state/" + key,
                           id=211, state=base + i + 6 * on + 12 * wet, axis=1 <= i <= 3,
                           powered=bool(on), wet=bool(wet), rise=rise,
                           picked=rail, drop=rail, ticks=ticks)
    require("activator poses",
            (k for k, r in cases["state"].items() if r["material"] == 211),
            map(str, range(base, base + 24)))

    tables = cases.get("freight_table", {})
    require("freight_table", tables.keys(), ["rail", "cart", "reversed"])
    for name in tables:
        product = dict(id=408, meta={"material": 0}, count=1) if name != "rail" else dict(rail, count=6)
        expect(tables[name], "freight_table/" + name, made=product, belt=product, left=[None] * 9)

    flow = cases.get("freight_flow", {})
    require("freight_flow", flow.keys(), map(str, range(1, 41)))
    for tick in range(1, 41):
        paused = 11 <= tick <= 20
        transferred = min(tick, 10) + max(tick - 20, 0)
        expect(flow[str(tick)], f"freight_flow/{tick}",
               cell=[-1, 111, 3], tick=tick, cargo=transferred - int(tick >= 16),
               chest=40 - transferred, enabled=not paused, powered=paused)
