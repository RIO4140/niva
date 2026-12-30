import subprocess
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TOOL = ROOT / "tools" / "compare_apk_entries.py"


def write_apk(path, entries, compression=zipfile.ZIP_DEFLATED):
    with zipfile.ZipFile(path, "w", compression) as archive:
        for name, content in entries.items():
            archive.writestr(name, content)


class ApkCustodyTest(unittest.TestCase):
    def run_tool(self, built, signed):
        return subprocess.run(
            [sys.executable, str(TOOL), str(built), str(signed)],
            capture_output=True, text=True)

    def test_signing_entries_and_compression_are_ignored(self):
        with tempfile.TemporaryDirectory() as directory:
            built = Path(directory) / "built.apk"
            signed = Path(directory) / "signed.apk"
            write_apk(built, {
                "classes.dex": b"dex" * 100,
                "lib/arm64-v8a/libniva.so": b"native",
                "META-INF/MANIFEST.MF": b"old",
            })
            write_apk(signed, {
                "classes.dex": b"dex" * 100,
                "lib/arm64-v8a/libniva.so": b"native",
                "META-INF/MANIFEST.MF": b"new manifest",
                "META-INF/NIVA.SF": b"signature",
                "META-INF/NIVA.RSA": b"certificate",
            }, zipfile.ZIP_STORED)
            result = self.run_tool(built, signed)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertIn("2 content entries", result.stdout)

    def test_changed_missing_and_extra_entries_fail(self):
        with tempfile.TemporaryDirectory() as directory:
            built = Path(directory) / "built.apk"
            signed = Path(directory) / "signed.apk"
            write_apk(built, {"a": b"one", "b": b"two"})
            write_apk(signed, {"a": b"changed", "c": b"three"})
            result = self.run_tool(built, signed)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("changed entry: a", result.stderr)
            self.assertIn("missing in signed APK: b", result.stderr)
            self.assertIn("extra in signed APK: c", result.stderr)

    def test_duplicate_and_same_path_fail(self):
        with tempfile.TemporaryDirectory() as directory:
            built = Path(directory) / "built.apk"
            signed = Path(directory) / "signed.apk"
            with zipfile.ZipFile(built, "w") as archive:
                archive.writestr("a", b"one")
                archive.writestr("a", b"one")
            write_apk(signed, {"a": b"one"})
            result = self.run_tool(built, signed)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("duplicate content entry", result.stderr)
            result = self.run_tool(signed, signed)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("paths must differ", result.stderr)


if __name__ == "__main__":
    unittest.main()
