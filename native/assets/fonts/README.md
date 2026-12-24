# Play fonts

The Latin faces use the same source files as website Studio. Space Grotesk uses static instances of weights 400, 600 and 700. IBM Plex Mono and Silkscreen use their regular faces. Each family has a license here.

Play CJK is a renamed subset of the simplified Chinese 12 px monospaced face from [Fusion Pixel Font 2026.11.10](https://github.com/TakWolf/fusion-pixel-font/releases/tag/2026.11.10). The archive is `fusion-pixel-font-12px-monospaced-ttf.woff2-v2026.11.10.zip` with SHA-256 `48bed8f8b0e8990bc8d3ed124a1987820b6d6c79bacbdb6bfcbbdad549177824`. The [license file](play-cjk-license.txt) includes all four notices from that archive.

The fallback keeps common Han characters from the first level of GB 2312 and JIS X 0208, the precomposed Hangul syllables in KS X 1001, and available characters in U+3000–318F and U+FF01–FFEF. It contains 7,922 character mappings. FontTools removed hinting, layout features and vertical metrics, rescaled outlines from 1200 to 120 units per em, and exported TrueType. Append it after the default families so it never overrides an existing glyph.
