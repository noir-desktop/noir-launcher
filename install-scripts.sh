#!/bin/sh
# Thin wrapper kept so existing docs and habits keep working.
# The helper scripts live in noir-scripts (vendor/noir-scripts).
set -eu

cd "$(dirname "$0")"

if [ ! -f vendor/noir-scripts/install.sh ]; then
    echo "noir-scripts submodule missing: run git submodule update --init" >&2
    exit 1
fi

exec sh vendor/noir-scripts/install.sh "$@"
