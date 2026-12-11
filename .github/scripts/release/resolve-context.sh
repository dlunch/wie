#!/usr/bin/env bash

set -euo pipefail

target_sha=$(git rev-parse 'HEAD^{commit}')
previous_tag=

if [[ "$GITHUB_REF" == "refs/heads/main" ]]; then
  channel=nightly
  frontend_url=https://wie-dev.dlunch.net/
  release_tag="nightly-${target_sha:0:12}"
  base_version=$(cargo metadata --no-deps --format-version 1 | jq -r '.packages[] | select(.name == "wie-app") | .version')
  # MSI prerelease identifiers must be numeric and at most 65535; epoch days keep nightly versions monotonic.
  app_version="${base_version}-$(($(date -u +%s) / 86400))"
  asset_identity=nightly
  updater_artifacts=false
  if [[ "$GITHUB_EVENT_NAME" == workflow_dispatch ]]; then
    should_build=true
  elif [[ $(git rev-parse --verify "refs/tags/${release_tag}^{commit}" 2>/dev/null || true) == "$target_sha" ]]; then
    should_build=false
  else
    should_build=true
  fi
elif [[ "$GITHUB_REF" =~ ^refs/tags/(v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*))$ ]]; then
  channel=stable
  frontend_url=https://wie.dlunch.net/
  tag=${BASH_REMATCH[1]}
  release_tag=$tag
  app_version=${tag#v}
  asset_identity=$tag
  updater_artifacts=true
  should_build=true
  while IFS= read -r candidate; do
    [[ "$candidate" =~ ^v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$ ]] || continue
    if [[ "$candidate" == "$tag" ]]; then
      break
    fi
    previous_tag=$candidate
  done < <(git tag --list 'v*' --sort=version:refname)
else
  echo "Unsupported release ref: $GITHUB_REF" >&2
  exit 1
fi

# App Store Connect needs a CFBundleVersion that grows with every upload of the same app version.
tauri_config=$(jq -c --arg version "$app_version" --arg url "$frontend_url" --argjson updater_artifacts "$updater_artifacts" --arg bundle_version "$GITHUB_RUN_NUMBER" '
  {version: $version, build: {frontendDist: $url}, bundle: {createUpdaterArtifacts: $updater_artifacts, iOS: {bundleVersion: $bundle_version}}, app: {security: {capabilities: .app.security.capabilities}}}
  | .app.security.capabilities[0].remote.urls = [$url + "*"]
' wie-app/tauri.conf.json)

{
  echo "asset_identity=$asset_identity"
  echo "channel=$channel"
  echo "should_build=$should_build"
  echo "target_sha=$target_sha"
  echo "tauri_config=$tauri_config"
  echo "app_version=$app_version"
  echo "previous_tag=$previous_tag"
  echo "release_tag=$release_tag"
} >> "$GITHUB_OUTPUT"
