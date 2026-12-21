#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
other=../noir-shell/shell/scripts/plugin-host.py
if [ ! -f "$other" ]; then
    echo SYNC SKIP
    exit 0
fi
if cmp -s "$other" qml/scripts/plugin-host.py; then
    echo SYNC OK
else
    echo SYNC DIFFERENT
    exit 1
fi
