#!/usr/bin/env bash
# Only the main publication job receives package and release permissions.
set -euo pipefail
[[ "$GITHUB_REF" == refs/heads/main ]] || exit 1
[[ "$GITHUB_EVENT_NAME" == push || "$GITHUB_EVENT_NAME" == workflow_dispatch ]] || exit 1
head=$(gh api "repos/$GITHUB_REPOSITORY/commits/main" --jq .sha)
if [[ "$head" != "$GITHUB_SHA" ]]; then
  echo 'Superseded by a newer main commit. Skipping publication.' >> "$GITHUB_STEP_SUMMARY"
  exit 0
fi

# A retry never overwrites an archive that a player may have already downloaded.
tag="main-${GITHUB_SHA:0:12}-$GITHUB_RUN_ID-$GITHUB_RUN_ATTEMPT"
owner=$(printf %s "$GITHUB_REPOSITORY_OWNER" | tr '[:upper:]' '[:lower:]')
image="ghcr.io/$owner/rustcraft-server"
# Check both saved images before the first registry write.
for arch in amd64 arm64; do
  docker load -i "images/$arch.tar.gz"
  local_image="rustcraft-server:$arch"
  revision=$(docker image inspect "$local_image" --format '{{index .Config.Labels "org.opencontainers.image.revision"}}')
  platform=$(docker image inspect "$local_image" --format '{{.Os}}/{{.Architecture}}')
  if [[ "$revision" != "$GITHUB_SHA" || "$platform" != "linux/$arch" ]]; then
    echo "Wrong source revision or platform for $local_image" >&2
    exit 1
  fi
done
echo "$GH_TOKEN" | docker login ghcr.io -u "$GITHUB_ACTOR" --password-stdin
trap 'docker logout ghcr.io' EXIT
for arch in amd64 arm64; do
  local_image="rustcraft-server:$arch"
  destination="${image}:$tag-$arch"
  [[ "$destination" =~ ^ghcr\.io/[a-z0-9-]+/rustcraft-server:main-[0-9a-f]{12}-[0-9]+-[0-9]+-(amd64|arm64)$ ]]
  docker tag "$local_image" "$destination"
  docker push "$destination"
done
docker buildx imagetools create --metadata-file index.json -t "${image}:$tag" \
  "${image}:$tag-amd64" "${image}:$tag-arm64"
digest=$(jq -er '."containerimage.descriptor".digest' index.json)
docker buildx imagetools inspect --raw "${image}@$digest" |
  jq -e '[.manifests[].platform | select(.os == "linux").architecture] | sort == ["amd64", "arm64"]'

node scripts/release.mjs stage "${image}@$digest"
# Exercise the exact Compose file players will download, including registry access.
(
  export COMPOSE_FILE=dist/compose.yaml COMPOSE_PROJECT_NAME="rustcraft-${GITHUB_RUN_ID}-${GITHUB_RUN_ATTEMPT}"
  export RUSTCRAFT_BIND_IP=127.0.0.1 RUSTCRAFT_PORT=0
  docker compose config --quiet
  docker compose pull --quiet server
  trap 'docker compose down --volumes' EXIT
  docker compose up -d --no-build --pull never --wait --wait-timeout 90
  docker compose exec -T server test -s /data/join-code
)
(cd dist && sha256sum --check SHA256SUMS.txt)
cat > release-notes.md <<EOF
Download and extract the archive for your computer. The player, dedicated server and optional directory are included. Use matching client and server builds. Back up existing worlds before upgrading.

[Playing RustCraft](https://github.com/$GITHUB_REPOSITORY/blob/$GITHUB_SHA/README.md#play) · [Docker quickstart](https://github.com/$GITHUB_REPOSITORY/blob/$GITHUB_SHA/docs/server.md)

The standalone compose.yaml pins the tested Linux x64 and ARM64 server image by digest. Verify downloads with SHA256SUMS.txt. macOS builds are ad hoc signed and are not notarized.
EOF
gh release create "$tag" dist/* --target "$GITHUB_SHA" --prerelease \
  --title "RustCraft · main ${GITHUB_SHA:0:12}" --notes-file release-notes.md
gh api "repos/$GITHUB_REPOSITORY/releases/tags/$tag" | node scripts/release.mjs verify "$tag"
# A newer push can arrive while the large archives are uploading. Keep the
# completed prerelease but let the newer run advance the floating tag and site.
if [[ "$(gh api "repos/$GITHUB_REPOSITORY/commits/main" --jq .sha)" != "$GITHUB_SHA" ]]; then
  echo "Build $tag was superseded during upload." >> "$GITHUB_STEP_SUMMARY"
  exit 0
fi
docker buildx imagetools create -t "${image}:main" "${image}@$digest"
echo "tag=$tag" >> "$GITHUB_OUTPUT"
echo "[Download build $tag](https://github.com/$GITHUB_REPOSITORY/releases/tag/$tag)" >> "$GITHUB_STEP_SUMMARY"
