# Legacy console patches

[Roadmap](README.md) · [Patch-by-patch CSV](console.csv) · [Mobile releases](bedrock.md) · [Source keys and direct links](citations.md)

The [console table](console.csv) covers all 367 update headings in the seven change logs below. Each was published from a **4J Studios** account on the community forum. Each row records a platform, its own patch identifier, the date when available, a representative change, a proposed RustCraft test and one primary milestone. Tags and issue IDs come from the whole section for that patch. Several releases share changes and dates. Platform-specific fixes have their own rows.

## What the logs cover

| Developer log | Headings | First to last heading in release order | Numbers without a separate heading through the last one |
| --- | ---: | --- | --- |
| [Xbox 360 · `log:xbox360`](citations.md) | 70 | TU2–TU74 | TU1, TU40, TU67, TU68 |
| [Xbox One · `log:xboxone`](citations.md) | 50 | CU3–CU56 | CU1, CU2, CU24, CU28, CU29, CU31 |
| [PS3 · `log:ps3`](citations.md) | 67 | 1.03–1.83 | 1.01, 1.02, 1.27, 1.32, 1.43, 1.46, 1.48, 1.62, 1.63, 1.65, 1.69, 1.70, 1.72, 1.74, 1.75, 1.79 |
| [PS4 · `log:ps4`](citations.md) | 68 | 1.02–1.95 | 1.01, 1.04, 1.05, 1.06, 1.07, 1.08, 1.09, 1.27, 1.32, 1.45, 1.47, 1.49, 1.51, 1.58, 1.59, 1.60, 1.61, 1.63, 1.69, 1.71, 1.72, 1.74, 1.75, 1.80, 1.82, 1.86, 1.87 |
| [Vita · `log:vita`](citations.md) | 58 | 1.01–1.83 | 1.03, 1.04, 1.05, 1.06, 1.07, 1.08, 1.09, 1.27, 1.32, 1.43, 1.46, 1.48, 1.54, 1.58, 1.59, 1.60, 1.62, 1.63, 1.69, 1.71, 1.72, 1.74, 1.75, 1.78, 1.80 |
| [Wii U · `log:wiiu`](citations.md) | 39 | 2–43 | 1, 22, 25, 36, 37 |
| [Switch · `log:switch`](citations.md) | 15 | 1–16 | 10 |

An absent number is a gap in these headings. Numbering may jump, releases may have been combined, or a platform may have received later updates outside the thread. The range ends at the developer's last post revision. For example, the Switch thread labels patches with integers. The [Xbox One migration announcement · `news:xbox-one-update-reminder`](citations.md) is separate from that console's numbered patch history.

- The Xbox 360 post gives no date for TU2 through TU5. Those date fields are blank. The first two Switch headings give weekdays and May dates. The following dated posts and the calendar place both in 2017.
- Wii U calls both the June 27 and June 29, 2017 entries **Patch 24**. Keep both dates when joining data. Several PlayStation entries share a date but have different patch numbers.
- The exported CSV links jump to the printed heading in browsers that understand text fragments. Otherwise use the page search for the patch number. Import the version column as text to preserve labels like `1.10`.
- Tags cover the patch body without the forum navigation, signatures or replies. The 161 distinct tracker labels normalize variants such as `MCCE #48` and `MCCE-#7401`. A mention can describe an old or recurring problem. For a patch that only says there were fixes, the test is a proposal.

## How to use the cases

| Stage | Rows | First case to try |
| --- | ---: | --- |
| [R1](README.md#r1) | 65 | [Switch Patch 2 · `log:switch#:~:text=Change%20log%20for%20Patch%202%20%2D%20Friday%2019th%20May`](citations.md) covers unexpected presses and control swaps. Test the first touch after switching back from a mouse. |
| [R2](README.md#r2) | 78 | [Vita 1.02 · `log:vita#:~:text=Change%20log%20for%20Patch%201.02%20%2D%20October%2024th%202014`](citations.md) covers save reliability. Recover a world after resetting controls. |
| [R3](README.md#r3) | 104 | [Xbox 360 TU32 · `log:xbox360#:~:text=Change%20log%20for%20Title%20Update%2032%20%2D%20January%2020th%202016`](citations.md) reports water forming unintended sources. Check the source count after filling and draining a channel. |
| [R4](README.md#r4) | 42 | [Xbox One CU6 · `log:xboxone#:~:text=Change%20log%20for%20Content%20Update%206%20%E2%80%93%2010th%20December%202014`](citations.md) supports map expansion. Revisit both sides of an old region boundary. |
| [R5](README.md#r5) | 30 | [PS4 1.93 · `log:ps4#:~:text=Change%20log%20for%20Patch%201.93%20%2D%20June%2025th%202019`](citations.md) concerns settlements and trade persistence. Save immediately after a trade and reopen it. |
| [R6](README.md#r6) | 48 | [PS3 1.47 · `log:ps3#:~:text=Change%20log%20for%20Patch%201.47%20%2D%20April%2025th%202017`](citations.md) ties a finish to checkpoints. Try skipping an intermediate point and reconnecting. |

Run these queries from the repository root.

```sh
python scripts/roadmap/catalog.py find --edition "Xbox 360" --version TU32 --summary
python scripts/roadmap/catalog.py find --edition "Wii U" --version 24 --summary
python scripts/roadmap/catalog.py find --ticket MCCE-4227 --summary
```
