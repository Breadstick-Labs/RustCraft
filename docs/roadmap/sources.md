# Release sources and coverage

[Roadmap and lookup commands](README.md) · [Catalog CSV](catalog.csv) · [Java launcher builds](java-builds.csv) · [Education](education.md) · [Dungeons and Legends](dungeons.md) · [Source keys and direct links](citations.md)

The December 13, 2026 [article index](catalog.csv) has **1,674 records linked to 1,411 publisher URLs and 27 developer announcements**. A record identifies a version or notice, an edition and a source. The 353 records assigned to RustCraft stages cover shipped versions or platform announcements. The others are development notes, test content, support articles and a second source for 1.11.2. Build numbers, publication counts and binary counts differ.

The offline lookup adds 410 manually reviewed rows from the [early Pocket table](early-mobile.md) and [seven console logs](console.md). Together those sources give **2,084 searchable records**, with **763 linked to a proposed RustCraft check**. The article index and platform supplements have different units. A single console page can supply dozens of patch headings.

## What the catalog indexes

| Channel | Source URLs | Records | Of which assigned to stages | Coverage |
| --- | ---: | ---: | ---: | --- |
| `releases` | 277 | 285 | 285 | Every article in [Release Changelogs · `section:360001186971-Release-Changelogs`](citations.md). Seven notices cover multiple builds, including [26.41 through 26.43 · `feedback:48021584755341`](citations.md). |
| `previews` | 468 | 494 | 12 | Every [Beta and Preview · `section:360001185332-Beta-and-Preview-Information-and-Changelogs`](citations.md) entry, including early mobile releases and help pages. Twenty-six titles identify two builds. |
| `snapshots` | 403 | 484 | 0 | Every [Java snapshot article · `section:360002267532-Snapshot-Information-and-Changelogs`](citations.md), including combined posts and a prototype data pack. |
| `archive` | 1 | 1 | 0 | The [Beta and Snapshots Archive · `section:360002480951-Beta-and-Snapshots-Archive`](citations.md) holds a [second 22w14a post · `feedback:9219154873485`](citations.md). Its [other notice · `feedback:5346567775885`](citations.md) is already in the snapshot channel. |
| `news` | 7 | 8 | 8 | Additional publisher release announcements, including [1.11.1 and 1.11.2 together · `release:1112-released`](citations.md) and [26.1.2 · `release:java-edition-26-1-2`](citations.md). |
| `development` | 43 | 63 | 0 | Additional publisher build notes. Examples include [16w50a · `news:snapshot-16w50a`](citations.md), [three 18w07 builds · `release:snapshot-18w07a`](citations.md) and [the April 2026 experiment · `news:the-herdcraft-update`](citations.md). |
| `historical` | 122 | 210 | 0 | [Earlier Java test builds](development.md) from 119 preserved publisher pages or feeds and three developer messages. |
| `alpha-beta` | 22 | 23 | 0 | [Early Java builds](alpha-beta.md) from 19 original developer blog posts and three shorter messages. |
| `supplement` | 39 | 39 | 0 | Launcher posts without an exact Feedback title match. The article text in the snapshot channel can cover the same build. |
| `legacy` | 47 | 53 | 34 | Every numbered game post across eight pages of [old launcher news](https://mcupdate.tumblr.com/). These also document 14 beta builds, four pre-releases and a second [1.11.2 notice · `launcher:154722948989/1112-released`](citations.md). |
| `mojang` | 7 | 12 | 12 | Original posts preserved by the Internet Archive. Several Mojang.com pages were revised in place as follow-up builds shipped. |
| `developer` | 2 | 2 | 2 | Archived developer notices for server-only [1.0.1](https://web.archive.org/web/20130731192133/https://twitter.com/jeb_/status/139688276922613761) and [1.8.9](https://web.archive.org/web/20180610213249/https://twitter.com/SeargeDP/status/674573431317405696). |

The [Feedback section directory · `directory:en-us/sections.json?per_page=100`](citations.md) lists four base-game change archives and two related products. The [locales endpoint · `directory:locales.json`](citations.md) lists only `en-us`. Every indexed Feedback article specifies it as the source language. The [publisher sitemap · `publisher:sitemap`](citations.md#direct-links) names 21 language and region combinations plus a default. The 3,070 distinct article paths in its alternate links all have a canonical counterpart among the 3,071 article paths. This comparison uses URLs. It cannot establish that localized text is identical. The index uses one publisher page per version when possible and preserves separate archive entries even if they overlap.

## Older Java notes

The [old launcher news feed](https://mcupdate.tumblr.com/) retains 72 posts, including [the original 1.0 notes · `launcher:13198722495/10`](citations.md). The index excludes promotions and unrelated launcher announcements. [Beta 1.3 · `wiki:Java_Edition_Beta_1.3`](citations.md) maps to the archived re-upload `b1.3b`. The [Beta 1.6.3 bulletin · `launcher:5864608090/beta-163`](citations.md) has distinct sections for 1.6.1, 1.6.2 and 1.6.3. The [1.4.4 · `launcher:35704186352/144`](citations.md), [1.7.2 · `launcher:65040832258/172`](citations.md) and [1.7.4 · `launcher:69579395178/173-174`](citations.md) posts explicitly include four earlier test builds.

The [1.2 release announcement · `archive:20120302113924`](citations.md) identifies 1.2.1 as the shipped build and explains the subsequent 1.2.2 patch. The preserved [1.7.8 article · `archive:20140413185151`](citations.md) also describes the compatibility change in 1.7.6 and profile migration in 1.7.7. That migration guidance is the surviving evidence for the 1.7.7 row. The publishers also combined [1.9.1 and 1.9.2 · `archive:20160330191727`](citations.md), [1.9.3 and 1.9.4 · `archive:20160516005559`](citations.md) and [1.10.1 and 1.10.2 · `archive:20160623134608`](citations.md) in three articles.

For two versions the evidence is shorter than a full changelog. The [1.0.1 server notice](https://web.archive.org/web/20130731192133/https://twitter.com/jeb_/status/139688276922613761) describes two fixes. The [1.8.9 announcement](https://web.archive.org/web/20180610213249/https://twitter.com/SeargeDP/status/674573431317405696) confirms availability and embeds a Realms team post about main-screen notifications. The [individual release rows](java.md) draw from those posts. Other preserved announcements may cover only part of what changed. Community histories provide context for chronology and naming.

The [test build table](development.md) records the author and change for each identified build from 2012 through 2018. The [13w25 article · `archive:20130910191937`](citations.md) separates the original list, a water placement correction in the second build and a Creative inventory fix in the third. Other posts identify a build without a fix list. Searches use each article’s text after removing common download instructions. Shared articles can match tickets from multiple builds.

Preserved RSS feeds supply both complete posts and short notices. The [April 2014 feed](https://web.archive.org/web/20140407225009if_/https://mojang.com/feed/) retains the fixes for 1.7.6-pre2. The [May 2017 feed · `archive:20170511104218`](citations.md) names 1.12-pre1 without listing changes. The [September 14 feed · `archive:20170914095433`](citations.md) records a 1.12.2 pre-release between the first two build timestamps. Its [current article · `release:java-edition-1122-pre-release`](citations.md) describes the second build. The [Dutch-region capture · `archive:20181019100450`](citations.md) preserves an English 1.13.2-pre2 section, which the index extracts separately.

The [13w38 post · `archive:20140122053128`](citations.md) identifies the first and third snapshots of the week. The [13w47 feed](https://web.archive.org/web/20131122122320if_/https://mojang.com/feed/) names the third snapshot in its title and links to the first build’s article. The inspected sources do not identify either intermediate build. Launcher timestamps put 13w38b about 86 minutes before 13w38c, and 13w47b about 13 minutes before 13w47c.

The [early developer posts](alpha-beta.md) add 14 builds from the launcher's `old_alpha` group, including Classic, and nine from `old_beta`. All except the named Halloween Update identify the client version directly. A [publisher retrospective · `news:block-week-netherrack`](citations.md) supplies the number for that update. The [context section](alpha-beta.md#context-for-unmatched-builds) keeps unspecified patches, undifferentiated variants and developer replies outside the totals.

## Launcher reconciliation

The [Java](https://launchercontent.mojang.com/v2/javaPatchNotes.json) and [Bedrock](https://launchercontent.mojang.com/v2/bedrockPatchNotes.json) feeds and their [older Java](https://launchercontent.mojang.com/javaPatchNotes.json) and [older Bedrock](https://launchercontent.mojang.com/bedrockPatchNotes.json) equivalents are checked for missing version labels. Bedrock `1.21.0` in the launcher is `1.21` on Feedback. A few titles require reading their sections. The [second article titled 20w29a · `feedback:360046692751`](citations.md) describes 20w30a. The [1.14 PRE2 notice · `feedback:360027735772`](citations.md) describes two pre-releases for 1.14.1.

[Mojang’s manifest](https://piston-meta.mojang.com/mc/game/version_manifest_v2.json) contains 932 Java build identifiers. The [build CSV](java-builds.csv) preserves the publisher’s type, timestamp and metadata URL. Build timestamps can precede public availability.

| Coverage | Builds | Interpretation |
| --- | ---: | --- |
| `release` | 104 | The Java release table contains one extra entry for server-only 1.0.1. See [Java history](java.md) for the 1.5 and 1.7.3 classifications. |
| `development` | 802 | At least one publisher or developer notice identifies the build, sometimes in a grouped heading. |
| `metadata` | 26 | 21 old alpha, three old beta and two snapshots (13w38b and 13w47b) have metadata without a matching note in this index. |

The latest test posts at collection were Java `26.4.1-rc-1` and Bedrock `27.0.22`. Their appearance in development channels does not establish a release.

## Other platforms

The [console CSV](console.csv) records 367 separate headings from 4J Studios. The [mobile supplement](early-mobile.md) covers 43 versions or rollouts from 41 archived publisher, store and developer pages and names 13 gaps. It distinguishes family-level evidence and version-only listings. For both supplements the offline checks cover structure and attribution. The downloads and content hashes below the article index apply only to its own sources.

These selected first-party announcements help interpret platform changes. They often lack a build number or describe a planned rollout. The catalog keeps version assignments tied to the numbered notices. A complete historic roster for the retired console, Apple TV and early Pocket editions could not be established from these sources.

| Platform | What the publisher documented |
| --- | --- |
| Pocket, Windows 10 and Gear VR | [The Pocket 1.0.5 changelog · `news:105-changelog-pocket-and-win-10`](citations.md) complements the [early mobile table](bedrock.md#early-mobile). The [cross-play announcement · `news:consoles-mobile-and-win-10-play-together`](citations.md) preceded the [initial rollout · `news:better-together-update-here`](citations.md) for Xbox, mobile, VR and Windows 10. |
| Apple TV | The [launch notice · `news:apple-tv-edition-released`](citations.md) describes an initial release without Realms or Xbox Live. |
| Legacy console | A [holiday preview · `news:consoles-holiday`](citations.md) preceded [expanded travel and new locations · `news:update-110-and-more-console-today`](citations.md). Later updates introduced [a timed gliding mode · `news:glide-mini-game-consoles-tomorrow`](citations.md) and [a lower-memory interface · `news:console-updates-continue`](citations.md). |
| Xbox 360, PlayStation 3, Vita and Wii U | The [aquatic rollout notice · `news:update-aquatic-coming-legacy-console-editions`](citations.md) identifies this as the last major feature effort for those platforms. Smaller platform updates may have followed. |
| New Nintendo 3DS | The [launch page · `release:new-3ds`](citations.md) compares the initial feature set with Pocket 0.15.4. Later [content and fixes · `news:new-nintendo-3ds-edition-updated`](citations.md) and the [final update · `news:new-nintendo-3ds-update`](citations.md) complement [nine numbered notices](bedrock.md#new-nintendo-3ds). |
| Nintendo Switch | The [original launch · `release:launches-nintendo-switch`](citations.md) came before [the move to shared play · `news:better-together-nintendo-switch`](citations.md). The [Switch 2 rollout · `platform:switch2`](citations.md#direct-links) and [mouse support · `platform:mouse`](citations.md#direct-links) are separate announcements. |
| PlayStation 4 | [R10 · `news:r10-update-on-ps4`](citations.md) describes lamps and workstations. See also [save migration · `news:enjoy-saving-your-playstation-game-`](citations.md), [Bedrock adoption · `news:ps4-news`](citations.md), [VR · `release:gets-playstation-vr`](citations.md) and [server support · `news:servers-and-realms-are-coming-playstation`](citations.md). |
| PlayStation 5 | The [native preview · `release:playstation-5`](citations.md) preceded the [release announcement · `platform:ps5`](citations.md#direct-links). |

## Separate products

The [Education index](education.md) covers the current change log, including early client updates and companion compatibility. [Dungeons, Dungeons II and Legends](dungeons.md) have separate publisher feeds. Their version identifiers stay outside the base-game totals and GitHub stage assignments.

The publisher posted a [final Earth build and closure notice · `release:earth-coming-end`](citations.md). These sources do not provide a complete versioned Earth archive. The coverage above also excludes website updates, launchers’ own versions, third-party ports and standalone promotional content. The [refresh instructions](README.md#refresh-and-verify) explain how to detect changes in the retained sources.
