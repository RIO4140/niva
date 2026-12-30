import json
import subprocess
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def write_root(base, version="1.2.30", code=43):
    terminal = base / "terminal"
    terminal.mkdir(parents=True)
    source = terminal / "src" / "com" / "rio4140" / "niva"
    source.mkdir(parents=True)
    (source / "MainActivity.java").write_text(
        "EXPECTED_SIGNING_CERTIFICATES = Collections.emptySet();",
        encoding="utf-8")
    (terminal / "version.json").write_text(json.dumps({
        "build_version": version,
        "build_code": code,
        "published_version": "1.2.28",
    }), encoding="utf-8")


def run_tool(script, *args):
    return subprocess.run(
        [sys.executable, str(ROOT / "tools" / script), *map(str, args)],
        capture_output=True, text=True)


class ReleaseGateTests(unittest.TestCase):
    def test_tag_numeric_exact(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp)
            write_root(base)
            tags = base / "tags.txt"
            tags.write_text("1.2.28\n", encoding="utf-8")
            result = run_tool(
                "check_release_tag.py", "1.2.30", "--root", base,
                "--tags-file", tags, "--no-domain-check")
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(result.stdout.strip(),
                             "niva-terminal-1.2.30.apk")

    def test_tag_rejections(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp)
            write_root(base)
            tags = base / "tags.txt"
            tags.write_text("1.2.30\nv1.2.30\n", encoding="utf-8")
            for tag in ("v1.2.30", "1.2.29", "1.2.30-rc1", "1.2"):
                result = run_tool(
                    "check_release_tag.py", tag, "--root", base,
                    "--tags-file", tags, "--no-domain-check")
                self.assertNotEqual(result.returncode, 0, tag)

    def test_tag_collision_protection(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp)
            write_root(base)
            tags = base / "tags.txt"
            for content in ("1.2.30\nv1.2.30\n",
                            "1.2.30\n01.2.30\n"):
                tags.write_text(content, encoding="utf-8")
                result = run_tool(
                    "check_release_tag.py", "1.2.30", "--root", base,
                    "--tags-file", tags, "--no-domain-check")
                self.assertNotEqual(result.returncode, 0, content)

    def test_missing_version_source_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp)
            tags = base / "tags.txt"
            tags.write_text("", encoding="utf-8")
            result = run_tool(
                "check_release_tag.py", "1.2.30", "--root", base,
                "--tags-file", tags, "--no-domain-check")
            self.assertNotEqual(result.returncode, 0)

    def make_apk(self, base, name="niva-terminal-1.2.30.apk"):
        apk = base / name
        with zipfile.ZipFile(apk, "w") as archive:
            for entry in ("AndroidManifest.xml", "classes.dex",
                          "assets/LICENSE", "assets/NOTICE",
                          "assets/build-info", "lib/arm64-v8a/libniva.so"):
                archive.writestr(entry, b"x")
        aapt2 = base / "aapt2"
        aapt2.write_text(
            "#!/bin/sh\n"
            "echo \"package: name='com.rio4140.niva' "
            "versionCode='43' versionName='1.2.30'\"\n"
            "echo \"sdkVersion:'24'\"\n"
            "echo \"native-code: 'arm64-v8a'\"\n",
            encoding="utf-8")
        aapt2.chmod(0o755)
        signer = base / "apksigner"
        signer.write_text(
            "#!/bin/sh\n"
            "echo 'Verified using v2 scheme (APK Signature Scheme v2): true'\n"
            "echo 'Signer #1 certificate SHA-256 digest: "
            + "a" * 64 + "'\n"
            "echo 'Signer #1 certificate DN: CN=Android Debug, O=Android, C=US'\n",
            encoding="utf-8")
        signer.chmod(0o755)
        return apk, aapt2, signer

    def test_apk_gate_and_checksum_line(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp)
            write_root(base)
            apk, aapt2, signer = self.make_apk(base)
            checksum = base / "sum.txt"
            result = run_tool(
                "check_terminal_apk.py", apk, "--root", base,
                "--aapt2", aapt2, "--apksigner", signer,
                "--checksum-file", checksum, "--no-domain-check")
            self.assertEqual(result.returncode, 0, result.stderr)
            line = checksum.read_text(encoding="utf-8")
            self.assertRegex(
                line, r"^[0-9a-f]{64}  niva-terminal-1\.2\.30\.apk\n$")

    def test_apk_gate_rejections(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp)
            write_root(base)
            apk, aapt2, signer = self.make_apk(base, "wrong.apk")
            result = run_tool(
                "check_terminal_apk.py", apk, "--root", base,
                "--aapt2", aapt2, "--apksigner", signer,
                "--no-domain-check")
            self.assertNotEqual(result.returncode, 0)
            apk, aapt2, signer = self.make_apk(base)
            result = run_tool(
                "check_terminal_apk.py", apk, "--root", base,
                "--aapt2", aapt2, "--apksigner", signer,
                "--no-domain-check", "--for-publish")
            self.assertNotEqual(result.returncode, 0)


if __name__ == "__main__":
    unittest.main()
