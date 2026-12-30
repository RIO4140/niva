import argparse
import hashlib
import json
import os
import re
import subprocess
import urllib.error
import urllib.request
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
VERSION_RE = re.compile(r"([0-9]+)\.([0-9]+)\.([0-9]+)")


def load_version(root):
    source = root / "terminal" / "version.json"
    if not source.is_file():
        raise SystemExit("terminal/version.json is missing")
    data = json.loads(source.read_text(encoding="utf-8"))
    version = data.get("build_version")
    code = data.get("build_code")
    match = VERSION_RE.fullmatch(version or "")
    if not match:
        raise SystemExit("build_version is not a numeric three-part version")
    if code != int(match.group(3)) + 13:
        raise SystemExit("build_code does not equal patch + 13")
    return version, code


def expected_certificates(root):
    source = root / "terminal" / "src" / "com" / "rio4140" / "niva" / "MainActivity.java"
    if not source.is_file():
        raise SystemExit("expected signing certificate source is missing")
    text = source.read_text(encoding="utf-8")
    match = re.search(
        r"EXPECTED_SIGNING_CERTIFICATES\s*=\s*(.*?);", text, re.S)
    if not match:
        raise SystemExit("expected signing certificate set is missing")
    return {value.lower() for value in
            re.findall(r'"([0-9a-fA-F]{64})"', match.group(1))}


def run(command):
    result = subprocess.run(command, capture_output=True, text=True)
    if result.returncode != 0:
        raise SystemExit(
            "command failed: " + " ".join(command) + "\n"
            + result.stdout + result.stderr)
    return result.stdout + result.stderr


def sha256_file(path):
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def domain_sha256(url):
    request = urllib.request.Request(
        url, headers={"User-Agent": "NivaTerminalGate"})
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            if response.status != 200:
                raise SystemExit(
                    f"domain check failed with HTTP {response.status}")
            digest = hashlib.sha256()
            total = 0
            while True:
                chunk = response.read(1024 * 1024)
                if not chunk:
                    break
                total += len(chunk)
                if total > 100 * 1024 * 1024:
                    raise SystemExit("domain file is larger than the gate limit")
                digest.update(chunk)
            return digest.hexdigest()
    except urllib.error.HTTPError as error:
        if error.code == 404:
            return None
        raise SystemExit(f"domain check failed with HTTP {error.code}")
    except OSError as error:
        raise SystemExit(f"domain check failed: {error}")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("apk", type=Path)
    parser.add_argument("--root", type=Path, default=ROOT)
    parser.add_argument("--aapt2", default=os.environ.get("AAPT2", "aapt2"))
    parser.add_argument(
        "--apksigner", default=os.environ.get("APKSIGNER", "apksigner"))
    parser.add_argument("--checksum-file", type=Path)
    parser.add_argument("--domain-url")
    parser.add_argument("--no-domain-check", action="store_true")
    parser.add_argument("--for-publish", action="store_true")
    args = parser.parse_args()
    version, code = load_version(args.root)
    expected_name = f"niva-terminal-{version}.apk"
    if args.apk.name != expected_name:
        raise SystemExit(
            f"APK file name {args.apk.name} does not equal {expected_name}")
    if not args.apk.is_file() or args.apk.stat().st_size == 0:
        raise SystemExit("APK file is missing or empty")
    try:
        with zipfile.ZipFile(args.apk) as archive:
            names = set(archive.namelist())
            bad = archive.testzip()
    except zipfile.BadZipFile:
        raise SystemExit("APK does not parse as a zip archive")
    if bad is not None:
        raise SystemExit(f"APK zip entry is corrupt: {bad}")
    for required in ("AndroidManifest.xml", "classes.dex",
                     "assets/LICENSE", "assets/NOTICE",
                     "assets/build-info", "lib/arm64-v8a/libniva.so"):
        if required not in names:
            raise SystemExit(f"APK is missing {required}")
    native = [name for name in names
              if name.startswith("lib/") and name.endswith(".so")]
    if native != ["lib/arm64-v8a/libniva.so"]:
        raise SystemExit(f"APK native libraries are not arm64 only: {native}")
    badging = run([args.aapt2, "dump", "badging", str(args.apk)])
    package = re.search(
        r"package: name='([^']+)' versionCode='([0-9]+)' "
        r"versionName='([^']+)'", badging)
    if not package:
        raise SystemExit("APK package identity could not be read")
    if package.group(1) != "com.rio4140.niva":
        raise SystemExit("APK package name does not match")
    if int(package.group(2)) != code:
        raise SystemExit("APK versionCode does not match terminal/version.json")
    if package.group(3) != version:
        raise SystemExit("APK versionName does not match terminal/version.json")
    sdk = re.search(r"sdkVersion:'([0-9]+)'", badging)
    if not sdk or int(sdk.group(1)) != 24:
        raise SystemExit("APK minSdkVersion does not equal 24")
    if "native-code: 'arm64-v8a'" not in badging:
        raise SystemExit("APK native code is not arm64-v8a only")
    signing = run([args.apksigner, "verify", "--verbose",
                   "--print-certs", str(args.apk)])
    if not re.search(r"Verified using v[123] scheme.*: true", signing):
        raise SystemExit("APK is not signed")
    certs = re.findall(
        r"Signer #[0-9]+ certificate SHA-256 digest: ([0-9a-fA-F]{64})",
        signing)
    if not certs:
        raise SystemExit("APK signing certificate could not be read")
    if args.for_publish:
        expected = expected_certificates(args.root)
        if not expected:
            raise SystemExit(
                "APK is not publishable: no expected signing certificate "
                "is recorded")
        if {cert.lower() for cert in certs} != expected:
            raise SystemExit(
                "APK signing certificate does not match the expected set")
        if "CN=Android Debug" in signing:
            raise SystemExit("debug-signed APK must not be published")
    checksum = sha256_file(args.apk)
    line = f"{checksum}  {expected_name}\n"
    if args.checksum_file:
        args.checksum_file.write_text(line, encoding="utf-8")
    if not args.no_domain_check:
        url = args.domain_url or (
            "https://niva-downloads.pages.dev/" + expected_name)
        existing = domain_sha256(url)
        if existing is not None and existing != checksum:
            raise SystemExit(
                "domain file exists with a different checksum; "
                "refusing replacement")
    print(line, end="")
    print(f"version={version} code={code} certificates={len(certs)}")


if __name__ == "__main__":
    main()
