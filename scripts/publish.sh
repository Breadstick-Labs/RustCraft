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
tag=$(node scripts/release.mjs tag)
version=${tag#v}
candidate="build-${GITHUB_SHA:0:12}-$GITHUB_RUN_ID-$GITHUB_RUN_ATTEMPT"
releases="repos/$GITHUB_REPOSITORY/releases"
# A failed upload can be retried against our own draft. Never replace a public file.
draft_id=$(gh api --paginate "$releases?per_page=100" | jq -rs --arg tag "$tag" --arg sha "$GITHUB_SHA" '
  [ .[][] | select(.tag_name == $tag) ] |
  if length == 0 then ""
  elif length == 1 and .[0].draft and .[0].target_commitish == $sha
       and (.[0].body | contains("<!-- rustcraft-release:" + $sha + " -->")) then .[0].id
  else error("The release version is already in use") end')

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
  destination="${image}:$candidate-$arch"
  [[ "$destination" =~ ^ghcr\.io/[a-z0-9-]+/rustcraft-server:build-[0-9a-f]{12}-[0-9]+-[0-9]+-(amd64|arm64)$ ]]
  docker tag "$local_image" "$destination"
  docker push "$destination"
done
docker buildx imagetools create --metadata-file index.json -t "${image}:$candidate" \
  "${image}:$candidate-amd64" "${image}:$candidate-arm64"
digest=$(jq -er '."containerimage.descriptor".digest' index.json)
docker buildx imagetools inspect --raw "${image}@$digest" |
  jq -e '[.manifests[].platform | select(.os == "linux").architecture] | sort == ["amd64", "arm64"]'

node scripts/release.mjs stage "${image}@$digest"
# Exercise the exact Compose file players will download, including registry access.
(
  export COMPOSE_FILE=dist/compose.yaml COMPOSE_PROJECT_NAME="rustcraft-${GITHUB_RUN_ID}-${GITHUB_RUN_ATTEMPT}"
  export RUSTCRAFT_BIND_IP=127.0.0.1 RUSTCRAFT_PORT=0 RUSTCRAFT_WEB_PORT=0
  # A clean Docker configuration makes this an anonymous registry check.
  export DOCKER_CONFIG="$(mktemp -d)"
  docker compose config --quiet
  docker compose pull --quiet server
  trap 'docker compose down --volumes' EXIT
  docker compose up -d --no-build --pull never --wait --wait-timeout 90
  docker compose exec -T server test -s /data/join-code
)
(cd dist && sha256sum --check SHA256SUMS.txt)
highlights=""
if [[ -s "docs/releases/$version.md" ]]; then
  highlights=$(cat "docs/releases/$version.md")
fi
cat > release-notes.md <<EOF
<!-- rustcraft-release:$GITHUB_SHA -->
[Play in a WebGPU browser](https://rustcraft.baileymiller.workers.dev/play/) or download RustCraft $version for your desktop. Browser worlds are stored on this device. Browsers can join a compatible server and cannot host games.

$highlights

Download and extract the archive for your computer. The player, dedicated server and optional directory are included. Use matching client and server builds. Back up existing worlds before upgrading.

[Playing RustCraft](https://github.com/$GITHUB_REPOSITORY/blob/$GITHUB_SHA/README.md#play) · [Docker quickstart](https://github.com/$GITHUB_REPOSITORY/blob/$GITHUB_SHA/docs/server.md)

The public server image is $image:$version. The standalone compose.yaml pins the tested Linux x64 and ARM64 server image by digest. Verify downloads with SHA256SUMS.txt. macOS builds are ad hoc signed and are not notarized.
EOF
if [[ -z "$draft_id" ]]; then
  draft_id=$(gh api "$releases" --method POST -f tag_name="$tag" -f target_commitish="$GITHUB_SHA" \
    -f name="RustCraft $version" -F draft=true -F prerelease=false -F body=@release-notes.md --jq .id)
fi
gh release upload "$tag" dist/* --clobber
gh api "$releases/$draft_id" | node scripts/release.mjs draft "$tag"
# Promote the same tested index before publishing the stable release. The
# site can then reuse the release even if a later deployment needs a retry.
docker buildx imagetools create -t "${image}:$version" -t "${image}:main" -t "${image}:latest" "${image}@$digest"
for alias in "$version" main latest; do
  published=$(docker buildx imagetools inspect "${image}:$alias" --format '{{.Manifest.Digest}}')
  [[ "$published" == "$digest" ]]
done
gh release edit "$tag" --draft=false --latest
gh api "$releases/latest" | node scripts/release.mjs verify "$tag"
echo "tag=$tag" >> "$GITHUB_OUTPUT"
echo "[Download build $tag](https://github.com/$GITHUB_REPOSITORY/releases/tag/$tag)" >> "$GITHUB_STEP_SUMMARY"
