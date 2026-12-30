import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


class SlintImportTest(unittest.TestCase):
    def test_cleanup_preserves_line_endings_and_leaves_clean_files_alone(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            script = root / "misc/delete_unused_krokiet_slint_imports.py"
            script.parent.mkdir()
            shutil.copyfile(Path(__file__).with_name(script.name), script)
            ui = root / "sample/ui"
            ui.mkdir(parents=True)
            for newline in (b"\n", b"\r\n"):
                with self.subTest(newline=newline):
                    clean = ui / "clean.slint"
                    dirty = ui / "dirty.slint"
                    source = newline.join(
                        [b'import { Used } from "kit.slint";', b"", b"export component Demo inherits Used {}", b""]
                    )
                    clean.write_bytes(source)
                    dirty.write_bytes(source.replace(b"{ Used }", b"{ Unused, Used }"))
                    os.utime(clean, (1_000_000, 1_000_000))
                    original_time = clean.stat().st_mtime_ns
                    subprocess.run([sys.executable, "-I", "-B", str(script), "sample"], check=True, cwd=root)
                    self.assertEqual(clean.read_bytes(), source)
                    self.assertEqual(clean.stat().st_mtime_ns, original_time)
                    self.assertEqual(dirty.read_bytes(), source)


if __name__ == "__main__":
    unittest.main()
