import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SOURCE = ROOT / "terminal" / "version.json"
MANIFEST = ROOT / "terminal" / "AndroidManifest.xml"
LINK_FILES = [
    "README.md",
    "README.ar.md",
    "terminal/README.md",
    "terminal/README.ar.md",
    "docs/en/README.md",
    "docs/ar/README.md",
    "docs/src/download.md",
    "docs/src/public-surface.md",
    "docs/src/public-surface.ar.md",
]
VERSION_RE = re.compile(r"1\.2\.(\d+)")


def expected_code(version):
    match = VERSION_RE.fullmatch(version)
    if not match:
        raise SystemExit(f"unsupported version line: {version}")
    return int(match.group(1)) + 13


def load_source():
    data = json.loads(SOURCE.read_text(encoding="utf-8"))
    build = data["build_version"]
    published = data["published_version"]
    code = data["build_code"]
    if code != expected_code(build):
        raise SystemExit(f"build_code {code} != {expected_code(build)} for {build}")
    expected_code(published)
    if tuple(map(int, published.split("."))) > tuple(map(int, build.split("."))):
        raise SystemExit("published_version is newer than build_version")
    return build, code, published


def sync_manifest(build, code, check):
    text = MANIFEST.read_text(encoding="utf-8")
    updated = re.sub(r'android:versionCode="\d+"', f'android:versionCode="{code}"', text, count=1)
    updated = re.sub(r'android:versionName="[0-9.]+"', f'android:versionName="{build}"', updated, count=1)
    if updated != text:
        if check:
            raise SystemExit("AndroidManifest.xml out of sync with terminal/version.json")
        MANIFEST.write_text(updated, encoding="utf-8")


def sync_links(published, check):
    for relative in LINK_FILES:
        path = ROOT / relative
        text = path.read_text(encoding="utf-8")
        updated = VERSION_RE.sub(published, text)
        if updated != text:
            if check:
                raise SystemExit(f"{relative} download links out of sync with published_version {published}")
            path.write_text(updated, encoding="utf-8")


def main():
    check = "--check" in sys.argv[1:]
    build, code, published = load_source()
    sync_manifest(build, code, check)
    sync_links(published, check)
    print(f"build={build} code={code} published={published} check={check}")


if __name__ == "__main__":
    main()
