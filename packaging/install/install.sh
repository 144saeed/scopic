#!/bin/sh
# ScOpic installer for Linux and macOS (§16.2).
#
#   curl -fsSL https://github.com/144saeed/scopic/releases/latest/download/install.sh | sh
#
# Environment:
#   SCOPIC_VERSION      version to install, e.g. 0.1.0 (default: the latest release)
#   SCOPIC_INSTALL_DIR  where to put `scopic` (default: $HOME/.local/bin)
#   SCOPIC_DOWNLOAD_BASE  release download URL prefix (testing and mirrors)
#
# Downloads the release archive for this machine, checks it against SHA256SUMS and
# copies the binary. It needs no root and changes nothing else.
set -eu

REPO="144saeed/scopic"
BASE="${SCOPIC_DOWNLOAD_BASE:-https://github.com/$REPO/releases}"
DEST="${SCOPIC_INSTALL_DIR:-$HOME/.local/bin}"

say() { printf 'scopic-install: %s\n' "$*" >&2; }
die() { say "error: $*"; exit 1; }

fetch() { # url dest
  if command -v curl >/dev/null 2>&1; then
    curl --proto '=https,http' -fsSL "$1" -o "$2"
  elif command -v wget >/dev/null 2>&1; then
    wget -q "$1" -O "$2"
  else
    die "needs curl or wget"
  fi
}

case "$(uname -s)" in
  Linux) os="unknown-linux-musl" ;;
  Darwin) os="apple-darwin" ;;
  *) die "unsupported OS $(uname -s); on Windows use install.ps1" ;;
esac
case "$(uname -m)" in
  x86_64 | amd64) arch="x86_64" ;;
  aarch64 | arm64) arch="aarch64" ;;
  *) die "unsupported CPU $(uname -m)" ;;
esac
target="$arch-$os"

version="${SCOPIC_VERSION:-}"
if [ -z "$version" ]; then
  # The latest release's tag, from the redirect of /releases/latest.
  if command -v curl >/dev/null 2>&1; then
    url="$(curl -fsSLI -o /dev/null -w '%{url_effective}' "$BASE/latest")"
  else
    url="$(wget -q --max-redirect=5 --server-response "$BASE/latest" 2>&1 | sed -n 's/^ *Location: *//p' | tail -1)"
  fi
  version="${url##*/v}"
  case "$version" in
    [0-9]*) ;;
    *) die "could not find the latest release (set SCOPIC_VERSION)" ;;
  esac
fi
version="${version#v}"

name="scopic-$version-$target"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT INT TERM

say "downloading $name.tar.gz"
fetch "$BASE/download/v$version/$name.tar.gz" "$tmp/$name.tar.gz"
fetch "$BASE/download/v$version/SHA256SUMS" "$tmp/SHA256SUMS"

want="$(grep " $name.tar.gz\$" "$tmp/SHA256SUMS" | cut -d' ' -f1)"
[ -n "$want" ] || die "$name.tar.gz is not listed in SHA256SUMS"
if command -v sha256sum >/dev/null 2>&1; then
  got="$(sha256sum "$tmp/$name.tar.gz" | cut -d' ' -f1)"
else
  got="$(shasum -a 256 "$tmp/$name.tar.gz" | cut -d' ' -f1)"
fi
[ "$got" = "$want" ] || die "checksum mismatch for $name.tar.gz"

tar -xzf "$tmp/$name.tar.gz" -C "$tmp"
mkdir -p "$DEST"
cp "$tmp/$name/scopic" "$DEST/scopic.tmp"
chmod 755 "$DEST/scopic.tmp"
mv -f "$DEST/scopic.tmp" "$DEST/scopic"
say "installed $("$DEST/scopic" version | cut -d' ' -f1-2) to $DEST/scopic"

case ":$PATH:" in
  *":$DEST:"*) ;;
  *) say "add $DEST to your PATH to run \`scopic\`" ;;
esac
