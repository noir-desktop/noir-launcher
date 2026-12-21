#!/bin/sh
set -eu
# The shim talks to the shell plugin when it answers, refuses to start a
# standalone instance while the shell is up but the plugin is off, and keeps
# the standalone fallback for when the shell is down.
temp=$(mktemp -d)
trap 'rm -rf "$temp"' EXIT
mkdir -p "$temp/bin"
cat > "$temp/bin/qs" <<'FAKE'
#!/bin/sh
printf '%s\n' "$*" >> "$QS_LOG"
case "$*" in
    '-c noir-shell ipc call plugins launcherList')
        if [ "${SHELL_UP:-0}" = 1 ]; then echo '[]'; else exit 1; fi ;;
    '-c noir-shell ipc call launcher status') exit 1 ;;
    '-n -d -p '*) exit 0 ;;
    *) exit 1 ;;
esac
FAKE
chmod +x "$temp/bin/qs"
export PATH="$temp/bin:$PATH" QS_LOG="$temp/qs.log" XDG_CONFIG_HOME="$temp/config"
mkdir -p "$XDG_CONFIG_HOME/noir-shell/plugins/noir-launcher"

# Shell up, plugin off: toggle and background refuse and never spawn standalone.
export SHELL_UP=1
code=0
sh bin/noir-launcher >/dev/null 2>&1 || code=$?
[ "$code" -ne 0 ] || { echo "toggle did not refuse with the plugin off"; exit 1; }
code=0
sh bin/noir-launcher --background >/dev/null 2>&1 || code=$?
[ "$code" -ne 0 ] || { echo "background did not refuse with the plugin off"; exit 1; }
code=0
printf 'a\n' | sh bin/noir-launcher --dmenu >/dev/null 2>&1 || code=$?
[ "$code" -ne 0 ] || { echo "dmenu did not refuse with the plugin off"; exit 1; }
if grep -q -- '-n -d -p' "$QS_LOG"; then echo "spawned standalone with the plugin off"; exit 1; fi

# Shell up, plugin not installed: background falls back to standalone.
rm -rf "$XDG_CONFIG_HOME"
: > "$QS_LOG"
export SHELL_UP=1
sh bin/noir-launcher --background >/dev/null 2>&1 || { echo "background failed without the plugin"; exit 1; }
grep -q -- '-n -d -p' "$QS_LOG" || { echo "no standalone fallback without the plugin"; exit 1; }

# Shell down: background still starts the standalone fallback.
export SHELL_UP=0
: > "$QS_LOG"
sh bin/noir-launcher --background >/dev/null 2>&1 || { echo "background failed with the shell down"; exit 1; }
grep -q -- '-n -d -p' "$QS_LOG" || { echo "no standalone fallback with the shell down"; exit 1; }

echo ALL PASS
