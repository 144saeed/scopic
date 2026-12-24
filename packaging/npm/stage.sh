#!/usr/bin/env bash
# Stage and pack the npm packages (§16.4) from the release archives.
#
#   packaging/npm/stage.sh <archives-dir> <out-dir>
#
# <archives-dir> holds the scopic-<version>-<target>.{tar.gz,zip} files of release.yml.
# Each platform package gets its binary from the matching archive; every package gets
# the licences and notices. Writes one `npm pack` tarball per package to <out-dir>.
# With SCOPIC_STAGE_ALLOW_MISSING=1 (pull-request dry runs, which build no macOS
# archives) a platform without an archive is skipped instead of failing.
set -euo pipefail

archives="$(cd "$1" && pwd)"
mkdir -p "$2"
out="$(cd "$2" && pwd)"
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

version="$(node -p "require('$here/scopic/package.json').version")"
cp -R "$here/scopic" "$here/platforms" "$work/"

for dir in "$work"/platforms/*/; do
  target="$(node -p "require('${dir}package.json').scopic.target")"
  name="scopic-$version-$target"
  exe=scopic; [[ "$target" == *windows* ]] && exe=scopic.exe
  tmp="$work/unpack-$target"
  mkdir -p "$tmp" "${dir}bin"
  if [[ -f "$archives/$name.tar.gz" ]]; then
    tar -xzf "$archives/$name.tar.gz" -C "$tmp"
  elif [[ -f "$archives/$name.zip" ]]; then
    (cd "$tmp" && unzip -q "$archives/$name.zip")
  elif [[ "${SCOPIC_STAGE_ALLOW_MISSING:-}" == 1 ]]; then
    echo "stage.sh: no $name archive, skipping its package"
    rm -rf "$dir"
    continue
  else
    echo "stage.sh: missing $name archive in $archives" >&2
    exit 1
  fi
  cp "$tmp/$name/$exe" "${dir}bin/$exe"
  chmod 755 "${dir}bin/$exe"
done

for dir in "$work/scopic/" "$work"/platforms/*/; do
  cp "$repo/LICENSE-MIT" "$repo/LICENSE-APACHE" "$repo/THIRD_PARTY_NOTICES.md" "$dir"
  (cd "$dir" && npm pack --silent --pack-destination "$out" >/dev/null)
done
ls -1 "$out"
