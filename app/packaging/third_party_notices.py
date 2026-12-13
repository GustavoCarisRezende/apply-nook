#!/usr/bin/env python3
"""Writes the licenses of everything built into the programs: the Rust crates (from the
registry sources) and the fonts.

    python3 packaging/third_party_notices.py dist/THIRD-PARTY.txt
"""
import json
import pathlib
import subprocess
import sys

APP = pathlib.Path(__file__).resolve().parent.parent
NAMES = ("license", "licence", "copying", "notice", "unlicense", "copyright")
FONTS = ["apps/desktop/fonts/inter/LICENSE.txt", "apps/desktop/fonts/space-grotesk/OFL.txt", "apps/pdf/fonts/LICENSE.txt"]


def license_files(folder):
    return sorted(p for p in folder.iterdir() if p.is_file() and p.name.lower().startswith(NAMES))


def main(out):
    meta = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--locked"], cwd=APP))
    own = set(meta["workspace_members"])
    used = {node["id"] for node in meta["resolve"]["nodes"]}
    parts = [
        "Apply Nook is licensed under Apache-2.0 (see LICENSE). It is made with Slint (https://slint.dev), used under the",
        "Slint Royalty-free license. The programs include the software and fonts below.\n",
    ]
    for font in FONTS:
        parts.append(f"{'=' * 78}\nFont license: {font}\n{'=' * 78}\n{(APP / font).read_text(encoding='utf-8', errors='replace')}")
    listed, texts = [], {}
    for package in sorted(meta["packages"], key=lambda p: (p["name"], p["version"])):
        if package["id"] in own or package["id"] not in used:
            continue
        name = f"{package['name']} {package['version']}"
        listed.append(f"{name} ({package.get('license') or 'see files'}) {package.get('repository') or ''}".rstrip())
        for file in license_files(pathlib.Path(package["manifest_path"]).parent):
            texts.setdefault(file.read_text(encoding="utf-8", errors="replace").strip(), []).append(name)
    parts.append(f"{'=' * 78}\nCrates\n{'=' * 78}\n" + "\n".join(listed) + "\n")
    # Most crates carry the same license files: each text is written once.
    for text, names in texts.items():
        parts.append(f"{'=' * 78}\nLicense text of: {', '.join(dict.fromkeys(names))}\n{'=' * 78}\n{text}\n")
    out = pathlib.Path(out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text("\n".join(parts), encoding="utf-8")
    print(f"{out}: {out.stat().st_size // 1024} KiB")


if __name__ == "__main__":
    main(sys.argv[1])
