"""Compile a local structure pack into RustCraft's indexed text tables."""
import argparse
from hashlib import sha256
from itertools import groupby
from math import prod
from pathlib import Path
import re
import zipfile

from structure_qa import marker, reference, remap, require, template


def pieces(archive):
    seen = set()
    for path in sorted(archive.namelist()):
        match = re.fullmatch(r"(?:[a-zA-Z0-9_.-]+/)*?structures?/([a-z0-9_/-]+)\.nbt", path)
        if match:
            name = match[1]
            require(name not in seen, f"duplicate template {name}")
            seen.add(name)
            yield name, template(zipfile.Path(archive, path), metadata=True)
    require(seen, "no structure files found")


def compile_pack(path, namespace=None):
    states, lines = {}, []
    digest = sha256()
    total = variants = 0
    with zipfile.ZipFile(path) as archive:
        for name, root in pieces(archive):
            extras = {}
            for cell in root["blocks"]:
                if value := marker(cell):
                    extras[tuple(cell["pos"])] = remap(value, namespace)
            palettes = []
            count = len(root.get("palettes", [None]))
            for i in range(count):
                cells, size, _ = reference(root, i, (0, 0, 0), namespace=namespace)
                require(prod(size) <= 1_000_000, "template volume too large")
                palettes.append(cells)
                variants += 1
                total += len(cells)
                # Independent oracle in y,z,x order, including explicit air.
                digest.update(f"{name} {i} {' '.join(map(str, size))}\n".encode())
                for xyz in sorted(cells, key=lambda p: (p[1], p[2], p[0])):
                    x, y, z = xyz
                    digest.update(f"{x} {y} {z} {cells[xyz]} {extras.get(xyz, '')}\n".encode())

            # Zero is an omitted cell. Each other entry holds a state per variant.
            grid = [0] * prod(size)
            local = {}
            for xyz in palettes[0]:
                x, y, z = xyz
                row = []
                for palette in palettes:
                    key = palette[xyz]
                    require("|" not in key and key.isprintable(), "invalid state")
                    if xyz in extras:
                        key += "|" + extras[xyz]
                    row.append(str(states.setdefault(key, len(states))))
                grid[(y * size[2] + z) * size[0] + x] = local.setdefault(",".join(row), len(local) + 1)
            runs = []
            for slot, group in groupby(grid):
                length = sum(1 for _ in group)
                runs.append(f"{slot}*{length}" if length > 1 else str(slot))
            lines.append(f"{name}\t{' '.join(map(str, size))}\t{' '.join(local)}\t{' '.join(runs)}\n")
    print(f"{len(lines)} templates, {variants} palettes, {len(states)} states with markers, "
          f"{total} cells, sha256 {digest.hexdigest()}")
    return {"pieces.txt": "".join(lines), "states.txt": "".join(k + "\n" for k in states),
            "cells.sha256": digest.hexdigest() + "\n"}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("--check", action="store_true", help="verify without writing")
    parser.add_argument("--source-namespace", help="translate this input namespace to rustcraft")
    args = parser.parse_args()
    folder = Path(__file__).resolve().parents[1] / "voxel/src/templates"
    for filename, data in compile_pack(args.archive, args.source_namespace).items():
        output = folder / filename
        if args.check:
            require(output.read_bytes() == data.encode(), f"{filename} differs")
        else:
            output.write_bytes(data.encode())
