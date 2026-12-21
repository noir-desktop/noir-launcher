#!/bin/sh
set -eu
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp/root/nested" "$tmp/outside"
printf '#!/bin/sh\n# @launcher.title Inside\n' > "$tmp/root/nested/inside"
printf '#!/bin/sh\n# @launcher.title Outside\n' > "$tmp/outside/outside"
chmod +x "$tmp/root/nested/inside" "$tmp/outside/outside"
ln -s "$tmp/outside/outside" "$tmp/root/escape"
output=$(sh qml/scripts/scan-scripts "$tmp/root" | tr "\000" "\n")
printf '%s\n' "$output" | grep -q Inside
if printf '%s\n' "$output" | grep -q Outside; then exit 1; fi
echo ALL PASS
