#!/usr/bin/env python3
"""Lists Latin text in the Arabic menus the gate opened (`<gate>/ar-*-menu-text.txt`).

Each line of a dump is `menu-<tab>-<nn>-<button><TAB>text`, a word a menu shows. A text with Latin letters
is reported unless a pattern in `scripts/arabic-latin-allow.txt` (one regular expression per line, matched
against the whole text) allows it: font names, file-format names, units, sample text the user typed.

    check-arabic-latin.py <gate dir>            fail when any text is left
    check-arabic-latin.py <gate dir> --report   list them and pass
"""

import pathlib
import re
import sys

ALLOW = pathlib.Path(__file__).resolve().parent / "arabic-latin-allow.txt"
LATIN = re.compile(r"[A-Za-z]")


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    gate = pathlib.Path(sys.argv[1])
    allow = [
        re.compile(line)
        for line in ALLOW.read_text(encoding="utf-8").splitlines()
        if line.strip() and not line.startswith("#")
    ]
    dumps = sorted(gate.glob("ar-*-menu-text.txt"))
    if not dumps:
        sys.exit(f"::error::no Arabic menu dumps in {gate}")
    left = {}
    for dump in dumps:
        for line in dump.read_text(encoding="utf-8").splitlines():
            menu, _, text = line.partition("\t")
            if LATIN.search(text) and not any(a.fullmatch(text) for a in allow):
                left.setdefault(text, set()).add(menu)
    for text in sorted(left):
        print(f"{text}\t{', '.join(sorted(left[text])[:3])}")
    print(f"Latin text in the Arabic menus: {len(left)}")
    if left and "--report" not in sys.argv[2:]:
        print("::error::English words in the Arabic menus; translate them, or allow a name in scripts/arabic-latin-allow.txt")
        sys.exit(1)


if __name__ == "__main__":
    main()
