#!/bin/sh
set -eu
temp=$(mktemp -d)
trap 'rm -rf "$temp"' EXIT
mkdir -p "$temp/bin" "$temp/runtime"
cat > "$temp/bin/qs" <<'FAKE'
#!/bin/sh
case "$*" in
    '-c noir-shell ipc call launcher status') echo 'Target not found.' ;;
    *'launcher status') echo hidden ;;
    *'launcher dmenu '*)
        for id do :; done
        dir=$XDG_RUNTIME_DIR/noir-launcher
        [ -p "$dir/$id.out" ] && [ -f "$dir/$id.in" ] && [ -f "$dir/$id.json" ] || exit 1
        if [ "${TEST_CANCEL:-0}" = 1 ]; then
            (printf 'CANCEL\n' > "$dir/$id.out") &
        else
            (printf 'OK\n'; head -n 1 "$dir/$id.in") > "$dir/$id.out" &
        fi ;;
    *) exit 1 ;;
esac
FAKE
chmod +x "$temp/bin/qs"
export PATH="$temp/bin:$PATH" XDG_RUNTIME_DIR="$temp/runtime"
output=$(printf 'a\nb\n' | sh bin/noir-launcher --dmenu --placeholder "Pick a row")
[ "$output" = a ]
if printf 'a\n' | TEST_CANCEL=1 sh bin/noir-launcher --dmenu; then exit 1; fi
[ -z "$(find "$XDG_RUNTIME_DIR/noir-launcher" -type f -o -type p)" ]
sh bin/noir-launcher --background --emoji
sh bin/noir-launcher --background --script Translate
sh bin/noir-launcher --help --background >/dev/null
if sh bin/noir-launcher --help --unknown >/dev/null 2>&1; then exit 1; fi
if sh bin/noir-launcher --script '   ' >/dev/null 2>&1; then exit 1; fi
echo ALL PASS
