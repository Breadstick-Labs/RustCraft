#!/usr/bin/env bash
# Run only on the workflow revision. Treat the selected tree's artifacts as data.
set -euo pipefail
[[ "$TAG" =~ ^nightly-[0-9]+-[0-9]+$ && "$SOURCE" =~ ^[0-9a-f]{40}$ ]]
[[ "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
test -s preview/play/engine/rustcraft_bg.wasm
test -s preview/studio/engine/studio_bg.wasm
# Pages limits individual assets to 25 MiB. Ship only static files.
test -z "$(find preview \( -size +26214400c -o -type l -o -name _worker.js -o -name _redirects \) -print -quit)"
node scripts/nightly-site.mjs prepare
tar -czf dist/RustCraft-site.tar.gz -C preview .
node scripts/nightly-site.mjs checksums

site=$(node scripts/nightly-site.mjs origin)
url="https://github.com/$GITHUB_REPOSITORY"
releases="repos/$GITHUB_REPOSITORY/releases"
notes="Test build of [$SOURCE]($url/commit/$SOURCE). Back up worlds and use matching clients and servers. [Current nightly site]($site/)"
id=$(gh api "$releases" --method POST -f tag_name="$TAG" -f target_commitish="$SOURCE" \
  -f name="RustCraft $VERSION nightly · ${SOURCE:0:7}" -F draft=true -F prerelease=true -f body="$notes" --jq .id)
gh release upload "$TAG" dist/*
gh api "$releases/$id" | node scripts/nightly-site.mjs draft
gh api "$releases/$id" --method PATCH -F draft=false -F prerelease=true -f make_latest=false |
  jq -e --arg tag "$TAG" '.tag_name == $tag and .prerelease and (.draft == false)'
echo "[Nightly downloads]($url/releases/tag/$TAG) · [Source]($url/commit/$SOURCE)" >> "$GITHUB_STEP_SUMMARY"

# Use the same public URLs as visitors. Keep the previous site online if
# a published file cannot be downloaded or differs from the verified build.
for file in dist/*; do
  name=${file##*/}
  curl --fail --silent --show-error --location --proto '=https' \
    --retry 4 --retry-all-errors --max-time 120 \
    "$url/releases/download/$TAG/$name" -o "$RUNNER_TEMP/nightly-download"
  cmp "$file" "$RUNNER_TEMP/nightly-download"
  echo "Verified public download: $name"
done

# Only the two small pointer files live in Git. Fast-forward the dedicated
# Pages branch after all files are public. Never force-push a concurrent edit.
manifest="$RUNNER_TEMP/nightly"
git init -q -b nightly-site "$manifest"
git -C "$manifest" remote add origin "$url.git"
if git -C "$manifest" ls-remote --exit-code --heads origin nightly-site; then
  git -C "$manifest" fetch --depth=1 origin nightly-site
  git -C "$manifest" update-ref HEAD FETCH_HEAD
fi
echo "$TAG" > "$manifest/release.txt"
sha256sum dist/RustCraft-site.tar.gz | sed 's|  dist/RustCraft-site.tar.gz$|  site.tar.gz|' > "$manifest/site.sha256"
git -C "$manifest" add release.txt site.sha256
git -C "$manifest" -c user.name=github-actions[bot] -c user.email=41898282+github-actions[bot]@users.noreply.github.com commit -m "Serve $TAG from $SOURCE"
git -C "$manifest" -c 'credential.helper=!gh auth git-credential' push origin HEAD:refs/heads/nightly-site
bash scripts/refresh-nightly.sh
node scripts/nightly-site.mjs verify
echo "[Verified nightly]($site/) · [Play]($site/play/) · [Studio]($site/studio/)" >> "$GITHUB_STEP_SUMMARY"
