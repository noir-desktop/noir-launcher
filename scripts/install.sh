#!/bin/sh
set -eu

usage() {
    echo "Usage: sh scripts/install.sh [--prefix DIR] [--skip-build] [--no-restart] [--uninstall]"
    echo "Install noir-launcher and noir-launcher-toggle into DIR/bin (default: \$HOME/.local)."
    echo
    echo "Options:"
    echo "  --prefix DIR   install under DIR instead of \$HOME/.local"
    echo "  --skip-build   copy the existing release build without running cargo"
    echo "  --no-restart   leave a running background launcher alone"
    echo "  --uninstall    remove both files"
    echo "  -h, --help     print this help"
}

prefix=
skip_build=0
restart=1
uninstall=0
while [ "$#" -gt 0 ]; do
    case "$1" in
        -h|--help) usage; exit 0 ;;
        --prefix)
            [ "$#" -ge 2 ] || { usage >&2; exit 2; }
            prefix=$2
            shift 2
            ;;
        --skip-build) skip_build=1; shift ;;
        --no-restart) restart=0; shift ;;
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
bin=$prefix/bin

if [ "$uninstall" -eq 1 ]; then
    rm -f "$bin/noir-launcher" "$bin/noir-launcher-toggle"
    echo "install: removed noir-launcher and noir-launcher-toggle from $bin"
    exit 0
fi

cd "$(dirname "$0")/.."
if [ "$skip_build" -eq 0 ]; then
    cargo build --release --locked
fi
if [ ! -x target/release/noir-launcher ]; then
    echo "install: target/release/noir-launcher is missing; run cargo build --release" >&2
    exit 1
fi

install -Dm755 target/release/noir-launcher "$bin/noir-launcher"
install -Dm755 scripts/toggle.sh "$bin/noir-launcher-toggle"
echo "install: installed noir-launcher and noir-launcher-toggle into $bin"

# A running daemon keeps the old code in memory, so replace it with the new one.
# Only restart when one was running: never start a resident process unasked.
if [ "$restart" -eq 1 ]; then
    pids=$(pgrep -f 'noir-launcher --background$' || true)
    if [ -n "$pids" ]; then
        # shellcheck disable=SC2086
        kill $pids
        waited=0
        while pgrep -f 'noir-launcher --background$' >/dev/null 2>&1 && [ "$waited" -lt 20 ]; do
            sleep 0.1
            waited=$((waited + 1))
        done
        if [ -n "${WAYLAND_DISPLAY-}" ]; then
            setsid "$bin/noir-launcher" --background >/dev/null 2>&1 &
            echo "install: restarted the background launcher"
        else
            echo "install: stopped the background launcher; no Wayland session, start it with: noir-launcher --background"
        fi
    fi
fi
