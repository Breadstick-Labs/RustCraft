# Legacy console patches

[Roadmap](README.md) · [Patch-by-patch CSV](console.csv) · [Mobile releases](bedrock.md)

The [console table](console.csv) covers all 367 update headings in the seven change logs below. Each was published from a **4J Studios** account on Minecraft Forum. Each row records a platform, its own patch identifier, the date when available, a representative change, a proposed RustCraft test and one primary milestone. Tags and issue IDs come from the whole section for that patch. Several releases share changes and dates. Platform-specific fixes have their own rows.

## What the logs cover

| Developer log | Headings | First to last heading in release order | Numbers without a separate heading through the last one |
| --- | ---: | --- | --- |
| [Xbox 360](https://www.minecraftforum.net/forums/minecraft-editions/minecraft-xbox-360-edition/mcx360-discussion/2064202-mcxbla-title-update-change-logs) | 70 | TU2–TU74 | TU1, TU40, TU67, TU68 |
| [Xbox One](https://www.minecraftforum.net/forums/minecraft-editions/minecraft-xbox-one-edition/mcxone-discussion/2230175-xbox-one-content-update-change-logs) | 50 | CU3–CU56 | CU1, CU2, CU24, CU28, CU29, CU31 |
| [PS3](https://www.minecraftforum.net/forums/minecraft-editions/minecraft-playstation-3-edition/mcps3-discussion/2070908-minecraft-playstation-3-edition-patch-change-logs) | 67 | 1.03–1.83 | 1.01, 1.02, 1.27, 1.32, 1.43, 1.46, 1.48, 1.62, 1.63, 1.65, 1.69, 1.70, 1.72, 1.74, 1.75, 1.79 |
| [PS4](https://www.minecraftforum.net/forums/minecraft-editions/minecraft-playstation-4-edition/mcps4-discussion/2230179-ps4-patch-change-logs) | 68 | 1.02–1.95 | 1.01, 1.04, 1.05, 1.06, 1.07, 1.08, 1.09, 1.27, 1.32, 1.45, 1.47, 1.49, 1.51, 1.58, 1.59, 1.60, 1.61, 1.63, 1.69, 1.71, 1.72, 1.74, 1.75, 1.80, 1.82, 1.86, 1.87 |
| [Vita](https://www.minecraftforum.net/forums/minecraft-editions/minecraft-playstation-vita/mcpsvita-discussion-2/2242711-minecraft-playstation-vita-edition-patch-change) | 58 | 1.01–1.83 | 1.03, 1.04, 1.05, 1.06, 1.07, 1.08, 1.09, 1.27, 1.32, 1.43, 1.46, 1.48, 1.54, 1.58, 1.59, 1.60, 1.62, 1.63, 1.69, 1.71, 1.72, 1.74, 1.75, 1.78, 1.80 |
| [Wii U](https://www.minecraftforum.net/forums/minecraft-editions/minecraft-wii-u-edition/mcwiiu-discussion/2600838-minecraft-wiiu-edition-patch-change-logs) | 39 | 2–43 | 1, 22, 25, 36, 37 |
| [Switch](https://www.minecraftforum.net/forums/minecraft-editions/minecraft-nintendo-switch/mcswitch-discussion/2822437-minecraft-switch-edition-patch-change-logs) | 15 | 1–16 | 10 |

An absent number is a gap in these headings. Numbering may jump, releases may have been combined, or a platform may have received later updates outside the thread. The range ends at the developer's last post revision. For example, the Switch thread labels patches with integers. The [Xbox One migration announcement](https://www.minecraft.net/en-us/article/xbox-one-update-reminder) is separate from that console's numbered patch history.

- The Xbox 360 post gives no date for TU2 through TU5. Those date fields are blank. The first two Switch headings give weekdays and May dates. The following dated posts and the calendar place both in 2017.
- Wii U calls both the June 27 and June 29, 2017 entries **Patch 24**. Keep both dates when joining data. Several PlayStation entries share a date but have different patch numbers.
- The CSV links jump to the printed heading in browsers that understand text fragments. Otherwise use the page search for the patch number. Import the version column as text to preserve labels like `1.10`.
- Tags cover the patch body without the forum navigation, signatures or replies. The 161 distinct tracker labels normalize variants such as `MCCE #48` and `MCCE-#7401`. A mention can describe an old or recurring problem. For a patch that only says there were fixes, the test is a proposal.

## How to use the cases

| Stage | Rows | First case to try |
| --- | ---: | --- |
| [R1](README.md#r1) | 65 | [Switch Patch 2](https://www.minecraftforum.net/forums/minecraft-editions/minecraft-nintendo-switch/mcswitch-discussion/2822437-minecraft-switch-edition-patch-change-logs#:~:text=Change%20log%20for%20Patch%202%20%2D%20Friday%2019th%20May) covers unexpected presses and control swaps. Test the first touch after switching back from a mouse. |
| [R2](README.md#r2) | 78 | [Vita 1.02](https://www.minecraftforum.net/forums/minecraft-editions/minecraft-playstation-vita/mcpsvita-discussion-2/2242711-minecraft-playstation-vita-edition-patch-change#:~:text=Change%20log%20for%20Patch%201.02%20%2D%20October%2024th%202014) covers save reliability. Recover a world after resetting controls. |
| [R3](README.md#r3) | 104 | [Xbox 360 TU32](https://www.minecraftforum.net/forums/minecraft-editions/minecraft-xbox-360-edition/mcx360-discussion/2064202-mcxbla-title-update-change-logs#:~:text=Change%20log%20for%20Title%20Update%2032%20%2D%20January%2020th%202016) reports water forming unintended sources. Check the source count after filling and draining a channel. |
| [R4](README.md#r4) | 42 | [Xbox One CU6](https://www.minecraftforum.net/forums/minecraft-editions/minecraft-xbox-one-edition/mcxone-discussion/2230175-xbox-one-content-update-change-logs#:~:text=Change%20log%20for%20Content%20Update%206%20%E2%80%93%2010th%20December%202014) supports map expansion. Revisit both sides of an old region boundary. |
| [R5](README.md#r5) | 30 | [PS4 1.93](https://www.minecraftforum.net/forums/minecraft-editions/minecraft-playstation-4-edition/mcps4-discussion/2230179-ps4-patch-change-logs#:~:text=Change%20log%20for%20Patch%201.93%20%2D%20June%2025th%202019) concerns settlements and trade persistence. Save immediately after a trade and reopen it. |
| [R6](README.md#r6) | 48 | [PS3 1.47](https://www.minecraftforum.net/forums/minecraft-editions/minecraft-playstation-3-edition/mcps3-discussion/2070908-minecraft-playstation-3-edition-patch-change-logs#:~:text=Change%20log%20for%20Patch%201.47%20%2D%20April%2025th%202017) ties a finish to checkpoints. Try skipping an intermediate point and reconnecting. |

Run these queries from the repository root.

```sh
python scripts/roadmap/catalog.py find --edition "Xbox 360" --version TU32 --summary
python scripts/roadmap/catalog.py find --edition "Wii U" --version 24 --summary
python scripts/roadmap/catalog.py find --ticket MCCE-4227 --summary
```
