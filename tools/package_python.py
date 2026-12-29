#!/usr/bin/env python3
import argparse
import os
import shutil
import subprocess
import sys
import urllib.request
import zipfile

EMBED_VERSION = "3.12.8"
EMBED_URL = "https://www.python.org/ftp/python/{0}/python-{0}-embed-amd64.zip"


def copy_tree(source, target):
    if os.path.exists(target):
        shutil.rmtree(target)
    shutil.copytree(source, target, symlinks=True)


def package_windows(target):
    url = EMBED_URL.format(EMBED_VERSION)
    archive = os.path.join(target, "python-embed.zip")
    os.makedirs(target, exist_ok=True)
    urllib.request.urlretrieve(url, archive)
    with zipfile.ZipFile(archive) as bundle:
        bundle.extractall(target)
    os.remove(archive)


def package_local(source, target):
    copy_tree(source, target)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", default="dist")
    parser.add_argument("--python-dir")
    parser.add_argument("--windows-embed", action="store_true")
    args = parser.parse_args()
    target = os.path.join(args.output, "python")
    if args.windows_embed:
        package_windows(target)
    elif args.python_dir:
        package_local(args.python_dir, target)
    else:
        parser.error("give --python-dir or --windows-embed")
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    license_source = os.path.join(root, "licenses", "Python-PSF-LICENSE.txt")
    shutil.copyfile(license_source, os.path.join(target, "LICENSE.txt"))
    notice_source = os.path.join(root, "NOTICE")
    shutil.copyfile(notice_source, os.path.join(args.output, "NOTICE"))
    total = 0
    for base, _, names in os.walk(target):
        for name in names:
            total += os.path.getsize(os.path.join(base, name))
    print(target)
    print(total)


if __name__ == "__main__":
    main()
