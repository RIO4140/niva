import argparse
import json
import re
import subprocess
import sys
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
VERSION_RE = re.compile(r"([0-9]+)\.([0-9]+)\.([0-9]+)")


def load_build_version(root):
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
    return version


def normalized(tag):
    value = tag.strip()
    if value[:1] in ("v", "V"):
        value = value[1:]
    match = VERSION_RE.fullmatch(value)
    if not match:
        return None
    return ".".join(str(int(part)) for part in match.groups())


def validate_tag(tag, root, tags):
    if not VERSION_RE.fullmatch(tag):
        raise SystemExit(f"tag is outside the numeric convention: {tag}")
    version = load_build_version(root)
    if tag != version:
        raise SystemExit(f"tag {tag} does not match build_version {version}")
    seen = {}
    for item in tags:
        key = normalized(item)
        if key is None:
            continue
        if key in seen and seen[key] != item:
            raise SystemExit(
                f"tags {seen[key]} and {item} resolve to the same file")
        seen[key] = item
    return f"niva-terminal-{version}.apk"


def domain_file_exists(url):
    request = urllib.request.Request(url, method="HEAD")
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            return response.status == 200
    except urllib.error.HTTPError as error:
        if error.code == 404:
            return False
        raise SystemExit(f"domain check failed with HTTP {error.code}")
    except OSError as error:
        raise SystemExit(f"domain check failed: {error}")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("tag")
    parser.add_argument("--root", type=Path, default=ROOT)
    parser.add_argument("--tags-file", type=Path)
    parser.add_argument("--domain-url")
    parser.add_argument("--no-domain-check", action="store_true")
    args = parser.parse_args()
    if args.tags_file:
        tags = [line.strip() for line in
                args.tags_file.read_text(encoding="utf-8").splitlines()
                if line.strip()]
    else:
        result = subprocess.run(
            ["git", "-C", str(args.root), "tag", "--list"],
            check=True, capture_output=True, text=True)
        tags = [line.strip() for line in result.stdout.splitlines()
                if line.strip()]
    file_name = validate_tag(args.tag, args.root, tags)
    if not args.no_domain_check:
        url = args.domain_url or (
            "https://niva-downloads.pages.dev/" + file_name)
        if not domain_file_exists(url):
            raise SystemExit(f"domain file is missing before release: {url}")
    print(file_name)


if __name__ == "__main__":
    main()
