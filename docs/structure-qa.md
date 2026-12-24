# Compare a structure sample block by block

Use a [desktop Studio build](item-studio.md#build-from-source), Python 3.10+ and a local template you created or supplied. Run from the source checkout. Keep templates, maps and reports in a local scratch directory such as `target/`.

## Check the original piece

```sh
target/desktop/rustcraft-studio structures pieces
target/desktop/rustcraft-studio structures piece end_city/ship 0 target/ship.json
python3 -B scripts/structure_qa.py target/ship.nbt target/ship.json --source
target/desktop/rustcraft-studio structures substitutions
```

Studio exports built-in states and namespaced placement markers under `rustcraft:`. For a local pack with a different prefix, add `--source-namespace demo` to both Python commands to translate `demo:` to `rustcraft:`. Other prefixes stay unchanged.

The source export includes explicit air, local coordinates, sorted state properties and placement markers. Use a new output filename. For a piece with multiple palettes, pass the same zero-based number to Studio and to the comparison with `--palette`. The substitution report groups placement counts by original material and RustCraft replacement across all palettes. It counts alternate palettes separately. It cannot measure changes to individual properties.

To verify every supplied template, point the compiler at a local ZIP containing a `structure/` or `structures/` directory. The check compares the indexed tables and a digest covering all 1,234,741 source records. The Rust test decodes the tables and recalculates the digest, including piece names, dimensions, palette indices, positions, states and markers.

```sh
python3 -B scripts/compile_structures.py target/pack.zip --check
cargo test --locked -p rustcraft-voxel --lib templates::
```

Omit `--check` only when updating the checked-in tables. Leave archives and extracted NBT files outside version control.

## Compare an assembled sample

```sh
target/desktop/rustcraft-studio structures list
target/desktop/rustcraft-studio structures data 0 target/sample.json
python3 -B scripts/structure_qa.py target/demo.nbt target/sample.json
```

Replace `0` with the zero-based index from the list. Studio exports the sample name, seed, world origin and blocks. Each block has a signed `pos` relative to that origin in world X, Y, Z order and a case-sensitive RustCraft `state`. Compare templates in the same orientation. Use `--offset X Y Z` for the Studio position of the template's local corner `[0,0,0]`. For example, if template position `[3,1,5]` should land at the sample origin, use `--offset -3 -1 -5`. The tool adds this offset without rotating, mirroring or fitting the sample.

Use raw or gzip-compressed big-endian NBT with a root compound containing `size`, `blocks` (each with `pos` and a zero-based `state` index), and a `palette` of compounds. For multiple `palettes`, select one explicitly with `--palette 0` or another zero-based index. The reader accepts UTF-8 names and state strings, up to 16 MiB uncompressed, two million tags and 64 levels of nesting.

## Check a generated cage

Export **Monster Room** with `structures data`. The configured cage has a `spawnEgg` object containing `name` and `meta`. Use the block's `state` as well. Baby Zombie shares Zombie's numeric metadata, and ranged and slow ranged can display the same mob. Add `pos` to the sample origin to get the in-game position. The [spawner routes](structures.md#verify-the-spawners) list all seven samples.

## Review state mappings

Without a map or `--source`, the comparison lists all used reference keys under `unmapped_states` and exits with status 1. Create `target/states.json` with the correspondences you can verify. Keys preserve the full `Name` and all string `Properties` sorted by property name. For example, an original test palette might use this map.

```json
{
  "demo:blank": "Air",
  "demo:floor": "Stone",
  "demo:marker[axis=y,lit=false]": "Dirt"
}
```

Each variant needs an explicit decision. Mapping several variants to one Studio state makes those differences invisible. Leave unsupported states unmapped to keep them in the report.

```sh
python3 -B scripts/structure_qa.py target/demo.nbt target/sample.json \
  --map target/states.json --offset -3 -1 -5 --limit 50
```

## Read the JSON report

The comparison visits every position present on either side, treating absent blocks as `Air`. It counts matches, missing blocks, extra blocks, changed states and unmapped references. An unmapped reference takes precedence at its position. The first 20 differences by Studio X, Y, Z appear by default. `--limit` affects only the detail list. `omitted` gives the remaining difference count.

For a single piece within a larger sample, add `--crop` to exclude Studio blocks outside the translated template bounds. Review `excluded` for the number of positions dropped. Holes within those bounds still count as air.

Exit status 0 means all compared positions match under the given mapping. Status 1 means differences or unmapped states. Status 2 means invalid input. The [Studio sample](structures.md) can omit terrain and water. This comparison checks one preview and skips entities, block entity data, loot and behavior. Verify placement and interactions in the world separately.

Run the synthetic CLI tests with `python3 -B scripts/structure_qa_test.py -v`.


## Check the expanded worlds

Run the signed-height regression suite and the paired timing pass from the workspace root.

```sh
cargo test --locked -p rustcraft-voxel --test height
cargo test --locked --release -p rustcraft-voxel --lib scale_cost -- --ignored --nocapture
cargo test --locked --profile desktop -p rustcraft-native --bin rustcraft-native -- lit_mesh_throughput eight_chunk_residency_stays_bounded_on_route --include-ignored --test-threads=1 --nocapture
```

The voxel pass compares previous and current generators over matching sets of 72 columns per dimension. It discards the warm-up, alternates order and reports medians over nine runs. Section payloads exclude allocation overhead and lighting. The native pass reports mesh timings and follows a radius-eight route out and back on seed 9472. Check the 16 MiB mesh limit separately from total process memory.

For a manual check, place blocks at Y −64 and 319 across an Overworld column seam. Revisit from both sides with a second client. Save, unload and reload. Verify the edits, the trial chamber below zero and its creature labels in Studio. Reopen an existing 128-block world and check that its upper limit and structure positions stayed the same.
