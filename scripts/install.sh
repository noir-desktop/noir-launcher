#!/bin/sh
set -eu

usage() {
    echo "Usage: sh scripts/install.sh [--prefix DIR] [--plugin-dir DIR] [--dry-run] [--uninstall]"
    echo "Install noir-launcher as a noir-shell plugin (the only supported mode)."
    echo
    echo "It copies bin/noir-launcher and bin/noir-launcher-toggle into DIR/bin"
    echo "(default: \$HOME/.local) and the qml/ tree (without tests) into the shell"
    echo "plugin directory as noir-launcher. Then enable \"Launcher\" in the shell"
    echo "Settings under Plugins and press Rescan."
    echo
    echo "Options:"
    echo "  --prefix DIR      install binaries under DIR instead of \$HOME/.local"
    echo "  --plugin-dir DIR  install the plugin under DIR instead of"
    echo "                    \$XDG_CONFIG_HOME/noir-shell/plugins (fallback ~/.config)"
    echo "  --dry-run         print what would be installed and change nothing"
    echo "  --uninstall       remove the installed files and the plugin copy"
    echo "  -h, --help        print this help"
}

prefix=
plugin_dir=
dry_run=0
uninstall=0
while [ "$#" -gt 0 ]; do
    case "$1" in
        -h|--help) usage; exit 0 ;;
        --prefix)
            [ "$#" -ge 2 ] || { usage >&2; exit 2; }
            prefix=$2
            shift 2
            ;;
        --plugin-dir)
            [ "$#" -ge 2 ] || { usage >&2; exit 2; }
            plugin_dir=$2
            shift 2
            ;;
        --dry-run) dry_run=1; shift ;;
        --uninstall) uninstall=1; shift ;;
        *) echo "install: unknown option: $1" >&2; usage >&2; exit 2 ;;
    esac
done

if [ -z "$prefix" ]; then
    if [ -z "${HOME-}" ]; then
        echo "install: HOME is not set; pass --prefix" >&2
        exit 1
    fi
    prefix=$HOME/.local
fi
if [ -z "$plugin_dir" ]; then
    if [ -z "${HOME-}" ]; then
        echo "install: HOME is not set; pass --plugin-dir" >&2
        exit 1
    fi
    config_home=${XDG_CONFIG_HOME:-$HOME/.config}
    plugin_dir=$config_home/noir-shell/plugins
fi
bin=$prefix/bin
target=$plugin_dir/noir-launcher

say() {
    if [ "$dry_run" -eq 1 ]; then
        echo "would install $1"
    else
        echo "install: installed $1"
    fi
}

if [ "$uninstall" -eq 1 ]; then
    if [ "$dry_run" -eq 1 ]; then
        echo "would remove $bin/noir-launcher $bin/noir-launcher-toggle $target"
        exit 0
    fi
    rm -f "$bin/noir-launcher" "$bin/noir-launcher-toggle"
    if [ -e "$target" ] && [ ! -L "$target" ]; then
        if [ -f "$target/manifest.json" ] && grep -q '"id"[[:space:]]*:[[:space:]]*"noir-launcher"' "$target/manifest.json" 2>/dev/null; then
            rm -rf "$target"
        else
            echo "install: kept $target (not a noir-launcher plugin copy)" >&2
            exit 1
        fi
    else
        rm -f "$target"
    fi
    echo "install: removed noir-launcher and the noir-launcher plugin"
    exit 0
fi

cd "$(dirname "$0")/.."
for f in bin/noir-launcher bin/noir-launcher-toggle qml/Plugin.qml qml/Launcher.qml qml/manifest.json; do
    if [ ! -f "$f" ]; then
        echo "install: $f is missing; run from the repository checkout" >&2
        exit 1
    fi
done
if [ ! -d qml/noir-ui ]; then
    echo "install: qml/noir-ui is missing; run git submodule update --init" >&2
    exit 1
fi

if [ "$dry_run" -eq 1 ]; then
    say "$bin/noir-launcher"
    say "$bin/noir-launcher-toggle"
    say "$target/"
    exit 0
fi

install -Dm755 bin/noir-launcher "$bin/noir-launcher"
say "$bin/noir-launcher"
install -Dm755 bin/noir-launcher-toggle "$bin/noir-launcher-toggle"
say "$bin/noir-launcher-toggle"

legacy_link=$prefix/share/noir-launcher/qml
if [ -L "$legacy_link" ]; then
    if [ "$dry_run" -eq 1 ]; then
        echo "would remove $legacy_link"
    else
        rm -f "$legacy_link"
        echo "install: removed stale standalone link $legacy_link"
    fi
fi

if [ -L "$target" ]; then
    rm -f "$target"
elif [ -e "$target" ]; then
    if [ -f "$target/manifest.json" ] && grep -q '"id"[[:space:]]*:[[:space:]]*"noir-launcher"' "$target/manifest.json" 2>/dev/null; then
        rm -rf "$target"
    else
        echo "install: $target exists and is not a noir-launcher plugin copy; pass --plugin-dir or move it away" >&2
        exit 1
    fi
fi
mkdir -p "$target"
tar -cf - --exclude=tests -C qml . | tar -xf - -C "$target"
say "$target/"

if pgrep -f "qs .*-p .*noir-launcher" >/dev/null 2>&1; then
    echo "install: a standalone launcher daemon is still running;" >&2
    echo "install: quit it and use the shell plugin instead (one mode only)" >&2
fi

echo "install: enable \"Launcher\" in the shell Settings under Plugins and press Rescan"
