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
    try:
        lines = path.read_text(encoding="utf-8").splitlines()
    except (FileNotFoundError, UnicodeDecodeError):
        lines = []
    for line in lines:
        name, separator, count = line.partition("\t")
        if name and separator and count.isascii() and count.isdecimal() and len(count) <= 20:
            value = int(count)
            if value <= 2**64 - 1:
                counts[name] = value
    counts[key] = min(2**64 - 1, counts.get(key, 0) + 1)
    temporary_path = None
    try:
        with tempfile.NamedTemporaryFile(dir=path.parent, mode="w", encoding="utf-8", delete=False) as temporary:
            temporary_path = Path(temporary.name)
            for name, count in sorted(counts.items()):
                temporary.write(f"{name}\t{count}\n")
            temporary.flush()
            os.fsync(temporary.fileno())
        os.replace(temporary_path, path)
    finally:
        if temporary_path is not None:
            temporary_path.unlink(missing_ok=True)
