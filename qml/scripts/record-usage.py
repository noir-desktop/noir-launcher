#!/usr/bin/env python3
"""Update the launch count under the shared Rust launcher lock."""
import fcntl
import os
from pathlib import Path
import sys
import tempfile

path = Path(sys.argv[1])
key = sys.argv[2].replace("\\", "\\\\").replace("\t", "\\t").replace("\n", "\\n").replace("\r", "\\r")
path.parent.mkdir(parents=True, exist_ok=True)
with open(path.with_suffix(".lock"), "a", opener=lambda name, flags: os.open(name, flags, 0o600)) as lock:
    fcntl.flock(lock, fcntl.LOCK_EX)
    counts = {}
    if path.exists():
        for line in path.read_text().splitlines():
            name, separator, count = line.partition("\t")
            if name and separator and count.isascii() and count.isdecimal():
                counts[name] = int(count)
    counts[key] = min(2**64 - 1, counts.get(key, 0) + 1)
    with tempfile.NamedTemporaryFile(dir=path.parent, mode="w", delete=False) as temporary:
        for name, count in sorted(counts.items()):
            temporary.write(f"{name}\t{count}\n")
        temporary.flush()
        os.fsync(temporary.fileno())
    os.replace(temporary.name, path)
