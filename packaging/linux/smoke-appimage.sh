#!/usr/bin/env bash
# Boots the AppImage (phase 123, item M145): extract it without FUSE and open
# the pinned Jet fixture, the bundled samples and a throwaway CSV directory
# through the bundled CLI. An artifact nobody boots is unverified
# (LESSONS #27).
#
# Usage: packaging/linux/smoke-appimage.sh <path-to-AppImage>
set -euo pipefail

appimage=$(readlink -f "$1")
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
workdir=$(mktemp -d)
trap 'rm -rf "$workdir"' EXIT

# --appimage-extract needs no FUSE; the image is mounted only for the GUI.
(cd "$workdir" && "$appimage" --appimage-extract >/dev/null)
base="$workdir/squashfs-root"
cli="$base/usr/bin/datacraft-cli"

assert_open() {
  local label="$1" path="$2" out rc
  set +e
  out=$("$cli" open "$path" --json 2>"$workdir/stderr.txt")
  rc=$?
  set -e
  if [ "$rc" -ne 0 ] || ! grep -q 'DatabaseOpened' <<<"$out"; then
    echo "::error::AppImage smoke ${label} failed (rc=${rc})" >&2
    echo "--- stdout ---" >&2
    printf '%s\n' "$out" >&2
    echo "--- stderr ---" >&2
    cat "$workdir/stderr.txt" >&2
    exit 1
  fi
  echo "AppImage smoke ${label}: ok"
}

assert_open "jet-fixture" "$root/fixtures/testV2000.mdb"
assert_open "samples-demo" "$base/samples/bike_shop.mdb"
mkdir -p "$workdir/csvdb"
printf 'id,name\n1,Ada\n' >"$workdir/csvdb/people.csv"
printf 'person_id,city\n1,Berlin\n' >"$workdir/csvdb/cities.csv"
assert_open "csv-directory" "$workdir/csvdb"
