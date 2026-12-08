#!/usr/bin/env bash
# Stage the x64 mpv payload for tauri.windows-bundle.json on the release builder.
set -euo pipefail

repo=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
target="$repo/src-tauri/target"
mkdir -p "$target"
stage=$(mktemp -d "$target/.windows-mpv.XXXXXX")
trap 'rm -rf -- "$stage"' EXIT

version=v0.42.0
archive="mpv-$version-x86_64-w64-mingw32-full.zip"
base=https://github.com/mpv-player/mpv/releases/download
curl --fail --silent --show-error --location "$base/$version/$archive" -o "$stage/$archive"
curl --fail --silent --show-error --location \
    "https://raw.githubusercontent.com/mpv-player/mpv/$version/Copyright" -o "$stage/Copyright"

(
    cd "$stage"
    sha256sum --check <<EOF
c7d4ff6a67dd33659f71d81efa56335fea2213c7522fd67235f3abf0d9ea1dbd  $archive
bfe9ee4cceabcb8ecbfadf208d04156f73d801e6a57369a5606bb8341e204a23  Copyright
EOF
    unzip -q "$archive" mpv.exe LICENSE.GPL
)

mkdir -p "$target/windows-mpv"
mv -- "$stage/mpv.exe" "$stage/LICENSE.GPL" "$stage/Copyright" "$target/windows-mpv/"
