import concurrent.futures
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

WRITER = Path(__file__).resolve().parents[1] / "scripts" / "record-usage.py"


class UsageStoreTest(unittest.TestCase):
    def test_concurrent_updates_preserve_counts(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "usage.tsv"
            def launch(_):
                subprocess.run([sys.executable, str(WRITER), str(path), "app:demo"], check=True)
            with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
                list(pool.map(launch, range(12)))
            self.assertEqual(path.read_text(), "app:demo\t12\n")
            self.assertEqual(path.stat().st_mode & 0o777, 0o600)

    def test_corrupt_file_is_empty(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "usage.tsv"
            path.write_bytes(b"\xff\xfe")
            subprocess.run([sys.executable, str(WRITER), str(path), "app:demo"], check=True)
            self.assertEqual(path.read_text(), "app:demo\t1\n")
