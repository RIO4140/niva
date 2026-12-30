import argparse
import re
import sys
import zipfile
from pathlib import Path

SIGNING_ENTRY = re.compile(
    r"META-INF/(MANIFEST\.MF|[^/]+\.(SF|RSA|DSA|EC))", re.IGNORECASE)


def content_entries(path):
    entries = {}
    try:
        with zipfile.ZipFile(path) as archive:
            for info in archive.infolist():
                if SIGNING_ENTRY.fullmatch(info.filename):
                    continue
                if info.filename in entries:
                    raise SystemExit(
                        f"duplicate content entry in {path}: {info.filename}")
                entries[info.filename] = (info.CRC, info.file_size)
    except zipfile.BadZipFile:
        raise SystemExit(f"not a readable zip archive: {path}")
    except OSError as error:
        raise SystemExit(f"cannot read {path}: {error}")
    return entries


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("built_apk", type=Path)
    parser.add_argument("signed_apk", type=Path)
    args = parser.parse_args()
    if args.built_apk.resolve() == args.signed_apk.resolve():
        raise SystemExit("built and signed APK paths must differ")
    built = content_entries(args.built_apk)
    signed = content_entries(args.signed_apk)
    problems = []
    for name in sorted(built.keys() - signed.keys()):
        problems.append(f"missing in signed APK: {name}")
    for name in sorted(signed.keys() - built.keys()):
        problems.append(f"extra in signed APK: {name}")
    for name in sorted(built.keys() & signed.keys()):
        if built[name] != signed[name]:
            problems.append(
                f"changed entry: {name} "
                f"built crc={built[name][0]:08x} size={built[name][1]} "
                f"signed crc={signed[name][0]:08x} size={signed[name][1]}")
    if problems:
        for problem in problems:
            print(problem, file=sys.stderr)
        raise SystemExit(
            f"APK custody comparison failed: {len(problems)} problem(s)")
    print(f"APK custody comparison passed: {len(built)} content entries")


if __name__ == "__main__":
    main()
