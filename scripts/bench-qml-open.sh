#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
if [ -z "${WAYLAND_DISPLAY:-}" ]; then
    echo "bench-qml-open: a Wayland session is required" >&2
    exit 1
fi
exec python3 - <<'PY'
import os
from pathlib import Path
import re
import statistics
import subprocess
import tempfile
import time

qml = str(Path("qml").resolve())
ipc = ["qs", "-p", qml, "ipc", "call", "launcher"]
def ready():
    result = subprocess.run(ipc + ["status"], capture_output=True, text=True)
    return result.returncode == 0 and result.stdout.strip() in ("visible", "hidden")


if ready():
    raise SystemExit("bench-qml-open: stop the development launcher before measuring")
with tempfile.TemporaryDirectory() as temporary:
    path = Path(temporary) / "launcher.log"
    with path.open("w") as writer:
        daemon = subprocess.Popen(["qs", "-p", qml], env=dict(os.environ, NOIR_LAUNCHER_LOG="1"),
                                  stdout=writer, stderr=writer)
    log = path.open()
    try:
        deadline = time.monotonic() + 10
        while not ready():
            if daemon.poll() is not None or time.monotonic() > deadline:
                raise SystemExit("bench-qml-open: launcher failed to start: " + path.read_text())
            time.sleep(0.05)
        measurements = []
        offset = 0
        for run in range(20):
            started = time.time_ns() // 1_000_000
            subprocess.run(ipc + ["toggle"], check=True, timeout=5)
            deadline = time.monotonic() + 5
            while True:
                log.seek(offset)
                lines = log.read()
                offset = log.tell()
                matches = re.findall(r"visible (\d+)", lines)
                if matches:
                    elapsed = int(matches[-1]) - started
                    measurements.append(elapsed)
                    print(f"run {run + 1}: {elapsed} ms", flush=True)
                    break
                if time.monotonic() > deadline:
                    raise SystemExit("bench-qml-open: no first-frame event: " + path.read_text())
                time.sleep(0.002)
            subprocess.run(ipc + ["hide"], check=True, timeout=5)
            time.sleep(0.15)
        median = statistics.median(measurements)
        print(f"median: {median:.1f} ms", flush=True)
        if median > 150:
            raise SystemExit(1)
    finally:
        log.close()
        daemon.terminate()
        try:
            daemon.wait(timeout=5)
        except subprocess.TimeoutExpired:
            daemon.kill()
            daemon.wait()
PY
