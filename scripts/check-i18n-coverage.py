#!/usr/bin/env python3
"""Fails when the pinned waraq-i18n has lost Arabic rows that SlidesWaraq had before.

`crates/ui-egui/i18n/ar-keys.lock` lists every (context, English) source that has an Arabic
translation: the pin's `locales/ar/common.tsv` and `locales/ar/deckwaraq.tsv`, plus this app's own
`crates/ui-egui/i18n/ar.tsv`. A bump of `waraq-i18n.rev` that drops any of them fails here, so a
tag cut from an older line can't quietly turn Arabic words back into English (0.20.12 lost 165).

    check-i18n-coverage.py <waraq-i18n checkout>            check
    check-i18n-coverage.py <waraq-i18n checkout> --update   rewrite the lock (after a reviewed removal)
"""

import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
LOCK = ROOT / "crates/ui-egui/i18n/ar-keys.lock"
LOCAL = ROOT / "crates/ui-egui/i18n/ar.tsv"


def keys(path):
    """The (context, English) sources a TSV file translates, skipping comments and empty Arabic."""
    found = set()
    if not path.is_file():
        return found
    for line in path.read_text(encoding="utf-8").splitlines():
        if not line or line.startswith("#") or line.count("\t") < 2:
            continue
        context, english, arabic = line.split("\t", 2)
        if arabic.strip():
            found.add(f"{context}\t{english}")
    return found


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    pin = pathlib.Path(sys.argv[1]) / "locales" / "ar"
    covered = keys(pin / "common.tsv") | keys(pin / "deckwaraq.tsv") | keys(LOCAL)
    if not covered:
        sys.exit(f"::error::no Arabic rows found under {pin}")
    if "--update" in sys.argv[2:]:
        LOCK.write_text("".join(k + "\n" for k in sorted(covered)), encoding="utf-8", newline="\n")
        print(f"ar-keys.lock: {len(covered)} sources")
        return
    locked = {line for line in LOCK.read_text(encoding="utf-8").splitlines() if line}
    lost = sorted(locked - covered)
    if lost:
        for k in lost[:200]:
            print("lost:", k.replace("\t", " | "))
        print(f"::error::the waraq-i18n pin lost {len(lost)} Arabic rows that the previous pin had; "
              "restore them in waraq-i18n, or run this script with --update after a reviewed removal")
        sys.exit(1)
    print(f"Arabic coverage: {len(covered)} sources, none lost ({len(covered) - len(locked)} new)")


if __name__ == "__main__":
    main()
