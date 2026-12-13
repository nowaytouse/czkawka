import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from fill_zh_cn_missing import merge_zh_cn  # noqa: E402


class ChineseCatalogTests(unittest.TestCase):
    def test_partial_import_preserves_local_keys_and_chinese_punctuation(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            for name in ("en", "zh-CN", "incoming"):
                (root / name).mkdir()
            filename = "example.ftl"
            (root / "en" / filename).write_text("help = Help\nmessage = Message.\n", encoding="utf-8")
            local = root / "zh-CN" / filename
            local.write_text("help = 帮助\nmessage = 旧内容。\n", encoding="utf-8")
            (root / "incoming" / filename).write_text("message = 新内容。\n", encoding="utf-8")
            merge_zh_cn(root, "example", {}, root / "incoming")
            self.assertEqual(local.read_text(encoding="utf-8"), "help = 帮助\nmessage = 新内容。\n")
            (root / "en" / filename).write_text("new_key = New text\n", encoding="utf-8")
            with self.assertRaisesRegex(SystemExit, "new_key"):
                merge_zh_cn(root, "example", {})
            self.assertEqual(local.read_text(encoding="utf-8"), "help = 帮助\nmessage = 新内容。\n")
