#!/bin/sh
set -eu

usage() {
    echo "Usage: sh scripts/install-test.sh"
    echo "Test scripts/install.sh (plugin install) in a temporary prefix and plugin dir."
}

case "${1-}" in
    -h|--help) usage; exit 0 ;;
esac
if [ "$#" -ne 0 ]; then
    usage >&2
    exit 2
fi

cd "$(dirname "$0")/.."

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

fail() {
    echo "install-test: FAIL ($1)" >&2
    exit 1
}

export XDG_CONFIG_HOME=$tmp/config

# Install into a prefix and the plugin dir derived from XDG_CONFIG_HOME.
sh scripts/install.sh --prefix "$tmp/p" >/dev/null 2>&1 || fail "install failed"
[ -x "$tmp/p/bin/noir-launcher" ] || fail "shim missing or not executable"
[ -x "$tmp/p/bin/noir-launcher-toggle" ] || fail "toggle missing or not executable"
plugin=$tmp/config/noir-shell/plugins/noir-launcher
[ -f "$plugin/manifest.json" ] || fail "plugin manifest missing"
[ -f "$plugin/Plugin.qml" ] || fail "Plugin.qml missing"
[ -f "$plugin/Launcher.qml" ] || fail "Launcher.qml missing"
[ -d "$plugin/lib" ] || fail "plugin lib missing"
[ -d "$plugin/noir-ui" ] || fail "plugin noir-ui missing"
[ ! -e "$plugin/tests" ] || fail "tests shipped in the plugin copy"
grep -q '"id"[[:space:]]*:[[:space:]]*"noir-launcher"' "$plugin/manifest.json" || fail "wrong plugin id"

# A second run succeeds and changes nothing.
sum=$(cksum "$tmp/p/bin/noir-launcher" "$tmp/p/bin/noir-launcher-toggle")
sh scripts/install.sh --prefix "$tmp/p" >/dev/null 2>&1 || fail "second install failed"
[ "$sum" = "$(cksum "$tmp/p/bin/noir-launcher" "$tmp/p/bin/noir-launcher-toggle")" ] || fail "second install changed the binaries"

# --dry-run prints and installs nothing.
out=$(sh scripts/install.sh --prefix "$tmp/d" --dry-run) || fail "dry run exit code"
echo "$out" | grep -q "would install" || fail "dry run prints nothing"
[ ! -e "$tmp/d" ] || fail "dry run created files"

# An explicit --plugin-dir wins over XDG_CONFIG_HOME.
sh scripts/install.sh --prefix "$tmp/p" --plugin-dir "$tmp/custom" >/dev/null 2>&1 || fail "custom plugin dir failed"
[ -f "$tmp/custom/noir-launcher/manifest.json" ] || fail "custom plugin dir not used"

# A foreign directory at the target stops the install.
mkdir -p "$tmp/foreign/noir-launcher"
echo foreign >"$tmp/foreign/noir-launcher/note.txt"
code=0
sh scripts/install.sh --prefix "$tmp/p" --plugin-dir "$tmp/foreign" >/dev/null 2>&1 || code=$?
[ "$code" -ne 0 ] || fail "foreign dir was not refused"
[ -f "$tmp/foreign/noir-launcher/note.txt" ] || fail "foreign dir was touched"

# A dev symlink at the target is replaced by the copy.
rm -rf "$tmp/link"
mkdir -p "$tmp/link/src"
ln -s "$tmp/link/src" "$tmp/link/noir-launcher"
sh scripts/install.sh --prefix "$tmp/p" --plugin-dir "$tmp/link" >/dev/null 2>&1 || fail "symlink replace failed"
[ ! -L "$tmp/link/noir-launcher" ] || fail "symlink still a symlink"
[ -f "$tmp/link/noir-launcher/manifest.json" ] || fail "symlink target not populated"

# A stale standalone link under share/ is pruned, a real directory is kept.
mkdir -p "$tmp/p/share/noir-launcher"
ln -s "$tmp/nowhere" "$tmp/p/share/noir-launcher/qml"
mkdir -p "$tmp/p/share/noir-launcher/keep"
sh scripts/install.sh --prefix "$tmp/p" >/dev/null 2>&1 || fail "prune run failed"
[ ! -L "$tmp/p/share/noir-launcher/qml" ] || fail "stale standalone link kept"
[ -d "$tmp/p/share/noir-launcher/keep" ] || fail "real share content removed"

# Uninstall removes the binaries and the plugin copy, and reruns cleanly.
sh scripts/install.sh --prefix "$tmp/p" --uninstall >/dev/null 2>&1 || fail "uninstall failed"
[ ! -e "$tmp/p/bin/noir-launcher" ] || fail "shim still present"
[ ! -e "$tmp/p/bin/noir-launcher-toggle" ] || fail "toggle still present"
[ ! -e "$plugin" ] || fail "plugin copy still present"
sh scripts/install.sh --prefix "$tmp/p" --uninstall >/dev/null 2>&1 || fail "second uninstall failed"

# Help and usage errors.
sh scripts/install.sh --help >/dev/null || fail "help exit code"
code=0
sh scripts/install.sh --bogus >/dev/null 2>&1 || code=$?
[ "$code" -eq 2 ] || fail "unknown flag exit code is $code, not 2"

echo "install-test: PASS"
