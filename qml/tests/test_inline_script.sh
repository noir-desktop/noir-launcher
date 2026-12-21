#!/bin/sh
set -eu
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
mkdir "$dir/scripts" "$dir/outside"
printf '#!/bin/sh\nprintf "%%s" "$1"\n' > "$dir/scripts/echo"
printf '#!/bin/sh\nhead -c 65537 /dev/zero\n' > "$dir/scripts/large"
printf '#!/bin/sh\necho outside\n' > "$dir/outside/escape"
chmod +x "$dir/scripts/echo" "$dir/scripts/large" "$dir/outside/escape"
ln -s "$dir/outside/escape" "$dir/scripts/escape"
[ "$(qml/scripts/inline-script "$dir/scripts/echo" "a b" "$dir/scripts")" = "a b" ]
if qml/scripts/inline-script "$dir/scripts/large" "" "$dir/scripts" > "$dir/output"; then exit 1; fi
[ ! -s "$dir/output" ]
if qml/scripts/inline-script "$dir/scripts/escape" "" "$dir/scripts"; then exit 1; fi
echo ALL PASS
