#!/usr/bin/env python3
"""Every interface text is written in pt-BR inside @tr() and needs an en-US entry in the
.po catalogue. Fails on missing or unused entries.

    python3 app/scripts/check-translations.py
"""
import pathlib
import re
import sys

desktop = pathlib.Path(__file__).resolve().parent.parent / "apps/desktop"
catalogue = (desktop / "lang/en_US/LC_MESSAGES/apply-nook-desktop.po").read_text(encoding="utf-8")

known = set()
for block in re.split(r"\n\n+", catalogue):
    match = re.search(r'^msgid ((?:".*"\n?)+)', block, re.M)
    if match:
        known.add("".join(re.findall(r'^"(.*)"$', match.group(1).replace('" "', '"\n"'), re.M)))

used = {}
for source in sorted((desktop / "ui").rglob("*.slint")):
    for match in re.finditer(r'@tr\(\s*"((?:[^"\\]|\\.)*)"', source.read_text(encoding="utf-8")):
        used.setdefault(match.group(1), source.relative_to(desktop))

missing = [(text, where) for text, where in used.items() if text not in known]
unused = sorted(known - set(used) - {""})
for text, where in missing:
    print(f"missing in the .po ({where}): {text}")
for text in unused:
    print(f"in the .po but unused: {text}")
if missing or unused:
    sys.exit(1)
print(f"translations: {len(used)} texts, all translated")
