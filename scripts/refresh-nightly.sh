#!/usr/bin/env bash
# Ask the dedicated Worker to rebuild only the checked nightly-site branch.
set -euo pipefail
origin=https://rustcraft-nightly-refresh.baileymiller.workers.dev
token=$(curl -fsS --max-time 20 -H "Authorization: bearer $ACTIONS_ID_TOKEN_REQUEST_TOKEN" \
  "$ACTIONS_ID_TOKEN_REQUEST_URL&audience=$origin" | jq -er .value)
echo "::add-mask::$token"
curl --fail --silent --show-error --max-time 30 --retry 2 \
  --request POST --header "Authorization: Bearer $token" "$origin/"
