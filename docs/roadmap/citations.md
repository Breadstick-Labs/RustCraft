# Source keys and direct links

Each key points to one published page, section or dated capture. A shared key means that a single source covers several versions.

## From GitHub or a text editor

- For `feedback:360004167871`, open [article 360004167871](https://feedback.minecraft.net/hc/en-us/articles/360004167871). Change the last number in the address to look up a different ID.
- Use the text after `wiki:` as the page path on the [community wiki](https://minecraft.wiki/w/Java_Edition_1.0.0). Keep the page anchor or revision if present.
- For a named source such as `press:pcworld`, follow its link in [Direct links](#direct-links).
- For a dated page, search [the captures](captures.csv) by the timestamp. The easiest way to open all dated sources is the export below.

## Open a source offline

Run these commands from the repository root with Python 3.10 or later. They use the checked-in tables and need no downloads.

```sh
python3 scripts/roadmap/catalog.py resolve feedback:360004167871 archive:20120302113924
python3 scripts/roadmap/catalog.py find --edition Java --version 1.0 --summary
python3 scripts/roadmap/catalog.py export
```

- `resolve` prints the exact URLs for one or more keys. Quote keys that contain shell punctuation.
- `find` prints the version, the proposed RustCraft milestone and a direct source link.
- Open `target/release-explorer.html` to filter the catalog in a browser. Open `target/references/index.html` and search for a key to find any keyed citation in the roadmap or [launch study](../v1/README.md). Following an external link requires a connection.
- `target/references/catalog.csv` and `target/references/console.csv` have the original columns and full HTTPS addresses. Use these exports for spreadsheets and existing tools that expect URLs in `source`. The reader also accepts full addresses in the checked-in tables.

## Reading a key

| Key | Source |
| --- | --- |
| `feedback`, `section`, `directory` | The publisher’s Feedback article ID, section slug or directory query. |
| `news`, `release`, `launcher` | A publisher article slug or a launcher post ID and slug. |
| `archive` | The 14-digit UTC capture time. [Capture records](captures.csv) preserve the original page, protocol and path. |
| `log` | A [console developer log](console.md). Patch rows preserve the original text fragment so compatible browsers can jump to the heading. |
| `education` | A heading in the [Education change log](education.md). |
| `wiki` | The article path, with the original section or revision if specified. |

The [source definitions](../../scripts/roadmap/citations.py) hold common addresses. Keep new one-off links as complete HTTPS URLs. When adding a dated source to [the capture table](captures.csv), use a unique timestamp and a matching origin, or use `original` with its complete URL. A capture time identifies the archived page and may differ from the release date.

## Direct links

| Key | Article |
| --- | --- |
| [press:pcworld](https://www.pcworld.com/article/478402/getting_started_with_minecraft.html) | Launch-day PCWorld walkthrough |
| [press:gamespot](https://www.gamespot.com/reviews/minecraft-review/1900-6346734/) | GameSpot’s November 2011 PC review |
| [press:xbox](https://news.xbox.com/en-us/2024/05/17/minecraft-15-years-most-important-moments/) | Mojang/Xbox retrospective |
| [forum:1899902](https://www.minecraftforum.net/forums/support/server-support-and/1899902-server-commands) | Historical operator commands |
| [mobile:skins](https://blogs.windows.com/windowsexperience/2015/06/05/there-is-even-more-fun-on-the-go-in-the-latest-minecraft-pocket-edition/) | Skins and boats |
| [mobile:crossplay](https://blogs.windows.com/devices/2015/09/09/update-minecraft-pocket-edition-revamped-on-windows-phone/) | Cross-platform play |
| [mobile:circuits](https://blogs.windows.com/windowsexperience/2015/11/19/energize-your-worlds-with-the-latest-free-update-to-minecraft-pocket-edition-and-the-minecraft-windows-10-edition-beta/) | Early circuits |
| [mobile:transport](https://blogs.windows.com/windowsexperience/2016/02/18/the-minecraft-overworld-update-begins-rolling-out-today/) | Automated transport |
| [mobile:hosted](https://news.xbox.com/en-us/2016/06/13/minecraft-realms-friendly-update/) | Hosted worlds |
| [platform:switch2](https://www.minecraft.net/en-us/article/play-minecraft-on-nintendo-switch-2) | Switch 2 rollout |
| [platform:mouse](https://www.minecraft.net/en-us/article/mouse-mode-minecraft-nintendo-switch-2) | Switch 2 mouse support |
| [platform:ps5](https://www.minecraft.net/en-us/article/release-date--minecraft-for-playstation-5-) | PlayStation 5 release |
| [publisher:education](https://edusupport.minecraft.net/hc/en-us/articles/360047556451-Minecraft-Education-Change-Log) | Education change log |
| [publisher:sitemap](https://www.minecraft.net/en-us/sitemap.xml) | Publisher sitemap |
| [snapshot:20w14infinite](https://www.minecraft.net/en-us/article/every-update-imaginable-coming-minecraft) | 20w14infinite announcement |

[Roadmap](README.md) · [Coverage and source review](sources.md)
