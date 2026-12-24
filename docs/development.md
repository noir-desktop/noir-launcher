# Development

Tests, the benchmark and the submodule.

```sh
QT_QPA_PLATFORM=offscreen /usr/lib/qt6/bin/qmltestrunner -input qml/tests
/usr/lib/qt6/bin/qmllint qml/*.qml
sh qml/tests/test_scan_scripts.sh
python3 -m pytest qml/tests/test_plugin_host_contract.py -q
sh scripts/install-test.sh
```

`sh scripts/bench-qml-open.sh` measures the time from IPC toggle to the
first visible frame over 20 runs in a Wayland session. The median was
44 ms after provider integration; above 150 ms fails the task.

The default colors, motion numbers, shape tokens and Lucide icons come
from the [`noir-ui`](https://github.com/noir-desktop/noir-ui) submodule at
`qml/noir-ui`. A clone without `--recurse-submodules` holds an empty
`qml/noir-ui`; run `git submodule update --init` in that case.

## Rust version

The last Rust launcher is the `v0.6.0` tag and the `legacy/rust`
branch. The Rust tree (`src/`, `Cargo.toml`, `Cargo.lock`) was removed at
the QML cutover; the QML module above is the launcher now.
