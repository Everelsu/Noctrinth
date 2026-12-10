#!/usr/bin/env bash
set -euo pipefail

pnpm exec tauri "$@"
if [[ ${1:-} != build ]]; then
  exit 0
fi

root="$(git rev-parse --show-toplevel)"
version="$(node -p "require('../app-frontend/package.json').version")"
shopt -s nullglob
packages=("$root"/target/release/bundle/deb/*_"$version"_*.deb)
if (( ${#packages[@]} != 1 )); then
  echo "Expected exactly one Debian installer for $version" >&2
  exit 1
fi

package="${packages[0]}"
filename="$(basename "$package")"
work="$(mktemp -d "$(dirname "$package")/.noctrinth-deb.XXXXXX")"
trap 'rm -rf -- "$work"' EXIT

ar p "$package" debian-binary > "$work/debian-binary"
ar p "$package" control.tar.gz > "$work/control.tar.gz"
ar p "$package" data.tar.gz | gzip -dc | xz -3 > "$work/data.tar.xz"
(
  cd "$work"
  ar crD "$filename" debian-binary control.tar.gz data.tar.xz
  dpkg-deb --info "$filename" >/dev/null
)

if [[ -f "$package.sig" || -n ${TAURI_SIGNING_PRIVATE_KEY:-} || -n ${TAURI_SIGNING_PRIVATE_KEY_PATH:-} ]]; then
  pnpm exec tauri signer sign --app-version "$version" "$work/$filename"
  mv -f -- "$work/$filename.sig" "$package.sig"
fi
mv -f -- "$work/$filename" "$package"
