"""Compare a local structure template with a RustCraft Studio block sample."""

import argparse
from collections import Counter
import gzip
import io
import json
from pathlib import Path
import struct
import zlib

from validation.reference import decode


def require(condition, message):
    if not condition:
        raise ValueError(message)


def template(path, *, metadata=False):
    """Read a bounded, big-endian NBT compound. Only retain structure fields."""
    limit = 16 * 1024 * 1024
    with path.open("rb") as source:
        if source.peek(2)[:2] == b"\x1f\x8b":
            source = gzip.GzipFile(fileobj=source)
        data = source.read(limit + 1)
    require(len(data) <= limit, "template exceeds 16 MiB uncompressed")
    stream = io.BytesIO(data)

    def read(n):
        value = stream.read(n)
        require(len(value) == n, "truncated NBT")
        return value

    def length():
        n = struct.unpack(">i", read(4))[0]
        require(0 <= n <= limit, "invalid NBT length")
        return n

    def string():
        return read(int.from_bytes(read(2), "big")).decode("utf-8")

    budget = 2_000_000

    def tag(kind, depth, keep=True):
        nonlocal budget
        budget -= 1
        require(depth <= 64 and budget >= 0, "NBT too deeply nested or too many tags")
        if kind == 3:
            return struct.unpack(">i", read(4))[0]
        if kind in (1, 2, 4, 5, 6, 7, 11, 12):
            # Advance over other numerics and arrays in metadata.
            if kind in (7, 11, 12):
                read(length() * {7: 1, 11: 4, 12: 8}[kind])
            else:
                read({1: 1, 2: 2, 4: 8, 5: 4, 6: 8}[kind])
            return None
        if kind == 8:
            raw = read(int.from_bytes(read(2), "big"))
            return raw.decode("utf-8") if keep else None
        if kind == 9:
            child = read(1)[0]
            n = length()
            require(child <= 12 and (not n or child), "invalid NBT list type")
            if keep:
                return [tag(child, depth + 1) for _ in range(n)]
            for _ in range(n):
                tag(child, depth + 1, False)
            return None
        require(kind == 10, "invalid NBT tag")
        result = {}
        while child := read(1)[0]:
            key = string()
            wanted = keep and (depth or key in ("palette", "palettes", "size", "blocks"))
            if wanted:
                require(key not in result, f"duplicate NBT key {key!r}")
                result[key] = tag(child, depth + 1, metadata or not (depth == 2 and key == "nbt"))
            else:
                tag(child, depth + 1, False)
        return result

    require(read(1) == b"\x0a", "expected NBT root compound")
    string()
    root = tag(10, 0)
    require(not stream.read(1), "trailing NBT data")
    return root


def xyz(value):
    require(isinstance(value, list) and len(value) == 3 and all(type(n) is int for n in value),
            "expected three integer coordinates")
    return tuple(value)


def state_key(entry):
    require(isinstance(entry, dict), "invalid palette entry")
    name = entry.get("Name", entry.get("id"))
    props = entry.get("Properties", entry.get("properties", {}))

    def valid(s):
        return isinstance(s, str) and s and not set("[]=,").intersection(s)

    require(valid(name) and isinstance(props, dict)
            and all(valid(k) and valid(v) for k, v in props.items()), "invalid palette state")
    fields = ",".join(f"{k}={v}" for k, v in sorted(props.items()))
    return f"{name}[{fields}]" if props else name


def marker(cell):
    nbt = cell.get("nbt") or {}
    require(isinstance(nbt, dict), "invalid block metadata")
    value = nbt.get("final_state", nbt.get("metadata", ""))
    require(isinstance(value, str) and value.isprintable(), "invalid marker")
    return value


def with_marker(state, value):
    require(isinstance(value, str) and "|" not in state, "invalid source record")
    return f"{state}|{value}" if value else state


def remap(value, namespace):
    if namespace and value.startswith(namespace + ":"):
        return "rustcraft:" + value[len(namespace) + 1:]
    return value


def reference(root, index, offset, *, source=False, namespace=None):
    size = xyz(root.get("size"))
    require(min(size) > 0, "template size must be positive")
    require(("palette" in root) != ("palettes" in root), "expected palette or palettes")
    palettes = root.get("palettes", [root.get("palette")])
    require(isinstance(palettes, list) and palettes, "invalid palettes")
    if index is None:
        require(len(palettes) == 1, "select a variant with --palette INDEX")
        index = 0
    require(0 <= index < len(palettes), "palette index out of range")
    require(isinstance(palettes[index], list), "invalid palette")
    keys = [remap(state_key(entry), namespace) for entry in palettes[index]]
    result = {}
    blocks = root.get("blocks")
    require(isinstance(blocks, list) and blocks, "expected a nonempty template blocks list")
    for block in blocks:
        require(isinstance(block, dict), "invalid template block")
        pos = xyz(block.get("pos"))
        require(all(0 <= n < end for n, end in zip(pos, size)), "block outside template")
        pos = tuple(n + d for n, d in zip(pos, offset))
        require(pos not in result, f"duplicate template position {pos}")
        state = block.get("state")
        require(type(state) is int and 0 <= state < len(keys), f"invalid state index at {pos}")
        result[pos] = with_marker(keys[state], remap(marker(block), namespace)) if source else keys[state]
    return result, size, index


def sample(document, *, source=False):
    require(isinstance(document, dict) and isinstance(document.get("blocks"), list),
            "expected Studio blocks list")
    result = {}
    for block in document["blocks"]:
        require(isinstance(block, dict), "invalid Studio block")
        pos = xyz(block.get("pos"))
        require(pos not in result, f"duplicate Studio position {pos}")
        state = block.get("state")
        require(isinstance(state, str) and state, f"invalid Studio state at {pos}")
        result[pos] = with_marker(state, block.get("marker", "")) if source else state
    return result


def compare(args):
    root = template(args.template, metadata=args.source)
    refs, size, index = reference(root, args.palette, args.offset, source=args.source,
                                  namespace=args.source_namespace)
    document = decode(args.sample.read_text(encoding="utf-8"))
    actual = sample(document, source=args.source)
    if args.source:
        if "size" in document:
            require(xyz(document["size"]) == size, "different source dimensions")
        if "palette" in document:
            require(document["palette"] == index, "different source palette")
    mapping = (decode(args.map.read_text(encoding="utf-8")) if args.map else
               {key: key for key in refs.values()} if args.source else {})
    require(isinstance(mapping, dict) and all(isinstance(s, str) and s for s in mapping.values()),
            "expected a JSON object mapping palette keys to Studio state names")
    counts = dict(matched=0, missing=0, extra=0, changed=0, unmapped=0)
    unknown = Counter()
    differences = []
    outside = 0
    for pos in sorted(refs.keys() | actual.keys()):
        if args.crop and any(not 0 <= n - d < end for n, d, end in zip(pos, args.offset, size)):
            outside += 1
            continue
        key = refs.get(pos)
        expected = mapping.get(key) if key is not None else "Air"
        observed = actual.get(pos, "Air")
        if args.source and pos not in refs:
            kind = "extra"
        elif args.source and pos not in actual:
            kind = "missing"
        elif expected is None:
            kind = "unmapped"
            unknown[key] += 1
        elif expected == observed:
            kind = "matched"
        elif expected == "Air":
            kind = "extra"
        elif observed == "Air":
            kind = "missing"
        else:
            kind = "changed"
        counts[kind] += 1
        if kind != "matched" and len(differences) < args.limit:
            differences.append(dict(pos=pos, kind=kind, reference=key,
                                    expected=expected, actual=observed))
    total = sum(counts.values()) - counts["matched"]
    return dict(size=size, palette=index, offset=args.offset, crop=args.crop,
                excluded=outside, counts=counts, unmapped_states=unknown,
                differences=differences, omitted=total - len(differences)), bool(total)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("template", type=Path)
    parser.add_argument("sample", type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--map", type=Path, help="JSON reference key to Studio state mapping")
    mode.add_argument("--source", action="store_true", help="compare original source states verbatim")
    parser.add_argument("--source-namespace", help="translate this input namespace to rustcraft")
    parser.add_argument("--offset", nargs=3, type=int, default=[0, 0, 0], metavar=("X", "Y", "Z"),
                        help="Studio coordinates of template position 0 0 0")
    parser.add_argument("--palette", type=int, help="zero-based variant index")
    parser.add_argument("--crop", action="store_true", help="exclude sample outside template bounds")
    parser.add_argument("--limit", type=int, default=20, help="maximum differences to print")
    args = parser.parse_args()
    try:
        require(args.limit >= 0, "limit must be nonnegative")
        report, failed = compare(args)
    except (OSError, EOFError, ValueError, RecursionError, zlib.error) as error:
        parser.error(str(error))
    print(json.dumps(report, indent=2))
    return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
