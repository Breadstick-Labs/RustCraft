# RustCraft roadmap after 1.0

Start with a first shelter on a phone, then bring a second player into the same world. Protect those saves before adding more materials, places and long-running activities. The [six GitHub milestones](https://github.com/Breadstick-Labs/RustCraft/milestones) follow that order.

[Java releases](java.md) · [Pocket, Bedrock and New Nintendo 3DS](bedrock.md) · [Water and lava](fluids.md) · [Falling blocks](falling.md) · [Search the index](#search) · [Coverage](#catalog) · [Source audit](sources.md)

## Delivery path

**RustCraft 1.2** brings the six stages together in [Millwater Reach](../millwater.md). See the [release checks and timings](millwater-checks.md) for what changed, how to replay each scenario and which device checks still need a physical run.

These are proposed player outcomes. The [launch study](../v1/README.md) remains the reference for existing 1.0 worlds. Historical changes supply regression cases and design questions. Keep new world rules explicit, preserve earlier saves and develop original RustCraft content. The release numbers below belong to the sources. They do not reserve future RustCraft version numbers.

| Stage | Depends on | Acceptance evidence | Release rows |
| --- | --- | --- | ---: |
| [R1 · Controls and inventory](#r1) | Released build | Desktop and touch recordings plus conserved item counts | 180 |
| [R2 · Shared worlds](#r2) | R1 | Two players join, restart and restore | 198 |
| [R3 · Materials and machines](#r3) | R2 | Old saves and a larger registry pass, including updates in progress | 147 |
| [R4 · Terrain](#r4) | R3 | A repeatable route across old and new terrain | 88 |
| [R5 · Settlements](#r5) | R4 | A contested trade and recovery after a disrupted route | 71 |
| [R6 · Expeditions](#r6) | R5 | A shared journey with recoverable rewards | 79 |

The row counts show how many source examples point to each stage. A whole update can matter to several stages, so each row chooses one primary check. The counts do not measure priority, completion or effort. The [GitHub issue descriptions](milestones.json) specify the acceptance checklists and evidence to attach.

### R1

**Build and manage a pack.** Use seed `64` on desktop, iPhone and iPad. Harvest wood, build a shelter, cancel a held action, switch slots mid-use and move an odd stack through a full pack. Record an empty hand, a tool, a flat item, a plant and a block in motion. A rejected use must preserve the item. [Held-item scenes](../v1/creative-visuals.md) · [Pocket inventory transfers](https://feedback.minecraft.net/hc/en-us/articles/360004167871) · [Touch cancellation](https://feedback.minecraft.net/hc/en-us/articles/34397126341389)

[Milestone 1](https://github.com/Breadstick-Labs/RustCraft/milestone/1) · [Tracking issue #47](https://github.com/Breadstick-Labs/RustCraft/issues/47)

### R2

**Host and recover a world.** Repeat R1 in a fresh private world created from the public instructions. Join with native and browser clients, including a trusted WSS endpoint. Carry settings, identities, inventories and edits through a backup and restore. Keep an interrupted restore from overwriting the good world. [Server guide](../server.md) · [Backup precedent](https://feedback.minecraft.net/hc/en-us/articles/360004167331)

[Milestone 2](https://github.com/Breadstick-Labs/RustCraft/milestone/2) · [Tracking issue #48](https://github.com/Breadstick-Labs/RustCraft/issues/48)

### R3

**Extend materials and machines.** Use R2’s recovered world to test a registry with more than 255 states. The [block registry](../../voxel/src/block.rs) and [voxel save format](../../voxel/src/save.rs) now support 16-bit identifiers and preserve the original byte values. Exercise a new workshop component, a cross-chunk channel and a falling stack through a restart. Measure host ticks and visible client frames separately. [Fluid observations](fluids.md) · [Sand and gravel](falling.md) · [Stress guide](../v1/simulation-stress.md)

[Milestone 3](https://github.com/Breadstick-Labs/RustCraft/milestone/3) · [Tracking issue #49](https://github.com/Breadstick-Labs/RustCraft/issues/49)

### R4

**Explore changing terrain.** Use R3’s storage and update rules to introduce a watershed and a cave route behind a generator version. Visit the same signed chunk coordinates in reverse order. Reopen an old world, compare edits and repeat the route on a small screen. Include memory and frame-time measurements. [Performance checks](../v1/performance.md) · [Underground generation](https://feedback.minecraft.net/hc/en-us/articles/4415128577293)

[Milestone 4](https://github.com/Breadstick-Labs/RustCraft/milestone/4) · [Tracking issue #50](https://github.com/Breadstick-Labs/RustCraft/issues/50)

### R5

**Sustain a settlement.** Use R4’s route for one local resource and a settlement exchange. Simultaneous requests for the last available trade must produce one valid result. Obstruct and reopen the path, move a work site, then compare the residents and stock after a checkpoint. [Creature behavior](../v1/mob-behavior.md) · [Work and restocking](https://feedback.minecraft.net/hc/en-us/articles/360030780172)

[Milestone 5](https://github.com/Breadstick-Labs/RustCraft/milestone/5) · [Tracking issue #51](https://github.com/Breadstick-Labs/RustCraft/issues/51)

### R6

**Return from a shared expedition.** Follow a clue supplied at R5’s settlement to a new cooperative destination. Offer two outcomes, a way home and a useful reward. Test solo travel, a late arrival, a full pack, disconnects during reward collection and muted audio. Preserve eligibility without paying twice. [Expedition tests](../../survival/tests/expedition.rs) · [Individual rewards](https://feedback.minecraft.net/hc/en-us/articles/27547857163917)

[Milestone 6](https://github.com/Breadstick-Labs/RustCraft/milestone/6) · [Tracking issue #52](https://github.com/Breadstick-Labs/RustCraft/issues/52)

## Catalog

The December 13, 2026 inventory contains **763 release and platform rows** across 2,084 searchable records. Each row links to a source, summarizes a change and proposes a RustCraft check. Follow the source link for the full list of changes, fixes, known issues and experiments. A platform hotfix can share a build number or publication with another release.

| Edition | Rows | Coverage |
| --- | ---: | --- |
| [Java](java.md) | 105 | Public builds from 1.0 through 26.4, including server-only 1.0.1. Publisher notes cover 103 rows. Archived developer notices cover 1.0.1 and 1.8.9. |
| [Early Pocket and Windows](early-mobile.md) | 43 | Archived listings, announcements and update notes before 0.15.2, including five rollouts or version families |
| [Pocket, Windows 10 and Gear VR](bedrock.md#early-mobile) | 28 | Twelve earlier 0.15 and 0.16 notices filed with previews, then 1.0 through 1.1.5 in the release archive |
| [Bedrock](bedrock.md#bedrock) | 211 | Every listed notice from 1.2 through 26.70, including separate Android and Switch entries for 1.4.1 |
| [New Nintendo 3DS](bedrock.md#new-nintendo-3ds) | 9 | The release archive’s 1.1 through 1.9 notices |
| [Legacy consoles](console.md) | 367 | All numbered headings in seven developer logs covering Xbox 360, Xbox One, PS3, PS4, Vita, Wii U and Switch |

The [catalog CSV](catalog.csv) covers all 1,149 articles in the four [Feedback archives](https://feedback.minecraft.net/api/v2/help_center/en-us/sections.json?per_page=100), plus 262 supplementary publisher sources and 27 archived developer announcements. The [Java inventory](java-builds.csv) lists all 932 [launcher entries](https://piston-meta.mojang.com/mc/game/version_manifest_v2.json). Read individual summaries and bylines for [23 early Java builds](alpha-beta.md) and [210 snapshots and pre-releases](development.md). Development builds can share a notice. They carry no stage assignment.

**Gaps.** The index has no matching notes for 26 Java builds, including 13w38b and 13w47b. Retired platforms and early Pocket releases have incomplete archives. Some announcements record only a few changes. The [source audit](sources.md) explains the gaps and language checks.

**Separate products.** [Education](education.md) and [Dungeons, Dungeons II and Legends](dungeons.md) have their own lists outside those totals.

## Search

Run from the repository root with Python 3.10 or newer. The lookup combines the checked-in CSV files and Markdown tables offline.

For a browser view, run `python scripts/roadmap/catalog.py export` and open `target/release-explorer.html` locally. Filter by edition, topic or milestone, then follow a check to its GitHub issue. The page includes the reviewed summaries, source links and list of missing Java notes. It works without a server. Going to a source or GitHub requires a connection.

For command-line searches, try the following queries.

```sh
python scripts/roadmap/catalog.py find --topic fluids --area Flow --edition Java
python scripts/roadmap/catalog.py find --topic gravity --area Landing
python scripts/roadmap/catalog.py find --topic touch --edition Bedrock --stage R1 --summary
python scripts/roadmap/catalog.py find --ticket MCPE-190308 --include-development
python scripts/roadmap/catalog.py find --ticket MC-280480 --include-development
python scripts/roadmap/catalog.py find --edition Java --version 14w04b --include-development --summary
python scripts/roadmap/catalog.py find --edition Java --version b1.8.1 --include-development --summary
python scripts/roadmap/catalog.py find --edition Java --version 1.14.4 --summary
python scripts/roadmap/catalog.py find --edition Pocket --version 0.6.0 --summary
python scripts/roadmap/catalog.py find --edition "Wii U" --version 24 --summary
python scripts/roadmap/catalog.py find --ticket MCCE-4227 --summary
python scripts/roadmap/catalog.py find --help
```

`topics` matches words in an article or console patch section, including experiments and known issues. Early Pocket tags use the change summary. The `fluids` and `gravity` studies add reviewed observations for matching releases in `catalog.csv`. `--area` selects only those observations. `--summary` shows the main change and any proposed test. These may describe another part of the update.

`tickets` contains 19,545 distinct tracker labels across the article and console indexes. Repeated references can indicate development, follow-up or grouped releases. Some older posts used humorous placeholders. Check the linked article before treating a reference as a fix.

`edition`, `version` and `source` together identify a release row. `channel` distinguishes releases, snapshots, previews, supplemental publisher news, additional launcher notes, legacy posts and archived announcements. See [all channel names](sources.md#what-the-catalog-indexes). An empty `stage` marks a development or support entry or the additional 1.11.2 source. Entries sharing an article also share its tags and ticket references. `digest` is the first 16 hex characters of the SHA-256 of normalized text for change detection. The repository contains original summaries, identifiers and source links. Full source text stays in the ignored local cache.

## Refresh and verify

```sh
python scripts/roadmap/catalog.py check
python -m unittest discover -s scripts/roadmap
python scripts/roadmap/archives.py
python scripts/roadmap/catalog.py check --cache
python scripts/roadmap/catalog.py find --text "falling blocks" --edition Java
```

The first two checks run offline. [The downloader](../../scripts/roadmap/archives.py) follows every numbered API page, verifies unique article counts and stores text only in `scripts/roadmap/.cache/`. It requests no game binaries. [Archived test notices](../../scripts/roadmap/early.py) download one at a time with a pause between requests. Use `--resume` to continue an interrupted first download. The cache check compares the section directory, languages, sitemap and separate product tables with their sources. It also rebuilds `catalog.csv` and `java-builds.csv` in memory and reports drift. A literal `--text` search requires that cache and returns matching fragment numbers for `catalog.csv` records only. The offline check validates the separate [early mobile table](early-mobile.md) and [console CSV](console.csv) against their formats, source links and counts. Review changes to those archived pages manually.

When sources change, review any new or changed posts. Add the version, primary stage, original summary and proposed check to the appropriate Markdown table. If the new entry touches fluid or gravity behavior, update its study too. Run `python scripts/roadmap/catalog.py build`, inspect the CSV diff and update the coverage counts in the [source audit](sources.md) and [offline tests](../../scripts/roadmap/test_catalog.py). Re-run both checks. [The indexer](../../scripts/roadmap/catalog.py) does not publish milestones or issues.
