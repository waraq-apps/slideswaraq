#!/usr/bin/env python3
"""Waraq release print check, part 2 of 2 (shared by every Waraq program).

Reads the manifest a program's own print test wrote (one entry per PDF: each job as sent, what
the file printer made of it, and the program's own export) and checks each PDF:

  * page count equals the program's laid-out count;
  * every page has the expected paper size and orientation (MediaBox with /Rotate, within 3 pt);
  * no page is blank (it has ink when drawn);
  * Arabic text is present where the entry says so: U+0600..U+06FF in the extracted text, or,
    for a printer's output that keeps no text layer, every page's TEXT drawn like the job as sent
    (`source`), whose Arabic is checked as text;
  * with `source`, every printed page's text ink matches the page sent (see below).

How "matches" is measured (the text, not the white paper or the table lines): each page is drawn
at high resolution; dark pixels are ink; rows and columns that are mostly ink (rules, borders)
are removed; both pages are cropped to their ink and brought to one size; the page is cut into a
40 x 40 grid and, in every tile with ink, the F1 of ink pixels that find ink within 1 px in the
other page is taken; the page's score is the 10th percentile of those tiles, so one damaged word
among many good ones still pulls it down. Blank paper does not count at all.

The check proves it can tell: for every printed page it also scores three damaged copies of that
page against the page sent, and each must score below the threshold:
  * boxes    - every glyph shape replaced by its outline box (missing-font "tofu");
  * removed  - every third glyph shape erased;
  * mirrored - every glyph shape flipped left to right.
All scores are printed. A damaged copy that passes fails the check (the measure is too weak).

Manifest (JSON): {"entries": [{"label": "...", "file": "...", "pages": 3,
    "page_size": [595.3, 841.9], "arabic": true, "source": "optional: the PDF as sent"}, ...]}

Usage: python check-pdf.py [manifest.json] [--pictures DIR] [--self-test FIXTURES]
--self-test first proves the measure on real pages: FIXTURES/sent.pdf, printed-ok.pdf (must pass)
and any printed-*.pdf that is wrong, such as printed-boxes.pdf and printed-unjoined.pdf (must fail).
Needs: pip install pypdf pypdfium2 numpy scipy pillow
--pictures writes every printed page beside the page sent (readable resolution) for the gate.
"""
import json
import os
import sys

import numpy as np
import pypdfium2 as pdfium
from PIL import Image
from pypdf import PdfReader
from scipy import ndimage

TOLERANCE = 3.0  # points
THRESHOLD = 0.75  # text-ink score a printed page must reach against the page sent
# Measured on real Windows spooler output (Microsoft Print To PDF, Dec 2026): right pages 0.88-0.99;
# Arabic as boxes 0.00-0.18; Arabic with unjoined letters 0.00-0.36; synthetic damage up to 0.61.
RULE = 80  # px: the shortest straight run taken for a rule, not a letter
DPI = 150  # drawing resolution for comparing and for the gate pictures
SIZE = (1400, 1400)  # comparing size after cropping to ink (aspect kept by padding)


def page_size(page):
    box = page.mediabox
    w, h = float(box.width), float(box.height)
    if int(page.get("/Rotate", 0) or 0) % 180 == 90:
        w, h = h, w
    return w, h


def draw(path):
    doc = pdfium.PdfDocument(path)
    return [doc[i].render(scale=DPI / 72, grayscale=True).to_pil().convert("L") for i in range(len(doc))]


def text_ink(img):
    """Marked pixels (any mark darker than light grey: small grey chart labels are text too), without
    rows or columns that are mostly ink (rules, borders, fills)."""
    m = np.asarray(img) < 200
    rows = m.mean(axis=1) > 0.5
    cols = m.mean(axis=0) > 0.5
    m = m.copy()
    m[rows, :] = False
    m[:, cols] = False
    # Shorter rules too: a slide frame on a notes page or a chart axis is a line, not text, and a
    # driver may draw it a shade lighter (below the ink level) than the page sent. A straight run of
    # RULE px (over 13 mm at DPI) is a rule; no letter has one.
    lines = ndimage.binary_opening(m, structure=np.ones((1, RULE))) | ndimage.binary_opening(m, structure=np.ones((RULE, 1)))
    m &= ~ndimage.binary_dilation(lines, iterations=1)
    # What is left of a rule's ends or a frame's corners: specks of a few pixels, smaller than any
    # letter's dot, that would move the ink's crop.
    labels, _ = ndimage.label(m, structure=np.ones((3, 3)))
    sizes = np.bincount(labels.ravel())
    m &= sizes[labels] > 3
    return m


def normalise(m):
    """Crop to the ink and fit into SIZE (aspect kept), so a shrink-to-fit or offset compares."""
    ys, xs = np.nonzero(m)
    if len(xs) == 0:
        return np.zeros(SIZE[::-1], bool)
    crop = m[ys.min() : ys.max() + 1, xs.min() : xs.max() + 1]
    h, w = crop.shape
    s = min(1.0, SIZE[0] / w, SIZE[1] / h)  # never enlarge: that magnifies a 1 px shift
    img = Image.fromarray((crop * 255).astype(np.uint8)).resize((max(1, round(w * s)), max(1, round(h * s))), Image.BILINEAR)
    out = np.zeros(SIZE[::-1], bool)
    a = np.asarray(img) > 100
    out[: a.shape[0], : a.shape[1]] = a
    return out


def same_scale(printed, sent):
    """The printed page's ink brought to the size of the sent page's ink. A driver that fits a page
    to other paper (a 960 x 540 pt slide on Letter, say) prints the same marks smaller or larger;
    comparing them at one scale measures the marks, not the paper."""
    ys, xs = np.nonzero(printed)
    crop = printed[ys.min() : ys.max() + 1, xs.min() : xs.max() + 1]
    sy, sx = np.nonzero(sent)
    h, w = sy.max() - sy.min() + 1, sx.max() - sx.min() + 1
    if crop.shape == (h, w):
        return crop
    img = Image.fromarray((crop * 255).astype(np.uint8)).resize((int(w), int(h)), Image.BILINEAR)
    return np.asarray(img) > 100


GRID = 40  # tiles per side for the local comparison
PERCENTILE = 10  # the score is this low percentile of the inked tiles' scores


def score(sent, printed):
    """Text-ink likeness of two pages: F1 of ink within 1 px, tile by tile over a GRID x GRID
    grid, and the PERCENTILE-th lowest of the tiles that have ink in either page. A whole-page
    figure would hide a damaged word among many good ones; the low percentile does not."""
    if not sent.any() or not printed.any():
        return 0.0
    a, b = normalise(sent), normalise(same_scale(printed, sent))
    da = ndimage.binary_dilation(a, iterations=1)
    db = ndimage.binary_dilation(b, iterations=1)
    th, tw = a.shape[0] // GRID, a.shape[1] // GRID
    floor = max(4, th * tw // 200)  # ignore tiles with only a few stray pixels
    scores = []
    for y in range(GRID):
        for x in range(GRID):
            sl = (slice(y * th, (y + 1) * th), slice(x * tw, (x + 1) * tw))
            na, nb = a[sl].sum(), b[sl].sum()
            if na < floor and nb < floor:
                continue
            p = (b[sl] & da[sl]).sum() / nb if nb else 0.0
            r = (a[sl] & db[sl]).sum() / na if na else 0.0
            scores.append(2 * p * r / (p + r) if p + r else 0.0)
    return float(np.percentile(scores, PERCENTILE)) if scores else 0.0


def damaged(m):
    """The three damaged copies of a page's text ink."""
    labels, n = ndimage.label(m, structure=np.ones((3, 3)))
    boxes, removed, mirrored = np.zeros_like(m), m.copy(), np.zeros_like(m)
    for i, sl in enumerate(ndimage.find_objects(labels), 1):
        if sl is None:
            continue
        part = labels[sl] == i
        y0, y1, x0, x1 = sl[0].start, sl[0].stop - 1, sl[1].start, sl[1].stop - 1
        boxes[y0, x0 : x1 + 1] = boxes[y1, x0 : x1 + 1] = True
        boxes[y0 : y1 + 1, x0] = boxes[y0 : y1 + 1, x1] = True
        if i % 3 == 0:
            removed[sl][part] = False
        mirrored[sl] |= part[:, ::-1]
    return {"boxes": boxes, "removed": removed, "mirrored": mirrored}


def fonts_note(reader):
    fonts, mapped = set(), set()
    for page in reader.pages:
        res = page.get("/Resources") or {}
        for _, ref in (res.get("/Font") or {}).items():
            f = ref.get_object()
            name = str(f.get("/BaseFont", "?"))
            fonts.add(name)
            if "/ToUnicode" in f:
                mapped.add(name)
    return f"{len(fonts)} fonts, {len(mapped)} with a text map"


def check(entry, pictures):
    label, path = entry["label"], entry["file"]
    problems, notes = [], []
    reader = PdfReader(path)
    pages = reader.pages
    if len(pages) != entry["pages"]:
        problems.append(f"{len(pages)} pages, expected {entry['pages']}")
    want = entry.get("page_size")
    text = ""
    for i, page in enumerate(pages, 1):
        w, h = page_size(page)
        if want and (abs(w - want[0]) > TOLERANCE or abs(h - want[1]) > TOLERANCE):
            problems.append(f"page {i} is {w:.1f} x {h:.1f} pt, expected {want[0]:.1f} x {want[1]:.1f}")
        try:
            text += page.extract_text() or ""
        except Exception as e:
            notes.append(f"page {i} text not readable: {e}")
    drawn = draw(path)
    for i, img in enumerate(drawn, 1):
        if (np.asarray(img) < 200).mean() < 0.002:
            problems.append(f"page {i} is blank")
    arabic = sum(1 for c in text if "\u0600" <= c <= "\u06ff")
    matched = None
    if entry.get("source"):
        sent = draw(entry["source"])
        if len(sent) != len(drawn):
            problems.append(f"{len(drawn)} pages printed for {len(sent)} sent")
        matched = len(sent) == len(drawn)
        for i, (s, p) in enumerate(zip(sent, drawn), 1):
            ms, mp = text_ink(s), text_ink(p)
            real = score(ms, mp)
            bad = {name: score(ms, m) for name, m in damaged(mp).items()}
            line = f"page {i}: printed {real:.3f}; damaged copies " + ", ".join(f"{k} {v:.3f}" for k, v in bad.items())
            notes.append(line + f" (threshold {THRESHOLD})")
            if real < THRESHOLD:
                matched = False
                problems.append(f"page {i}: the printed text does not match the text sent ({real:.3f} < {THRESHOLD})")
            for k, v in bad.items():
                if v >= THRESHOLD:
                    problems.append(f"page {i}: the measure cannot tell a '{k}' page ({v:.3f} >= {THRESHOLD})")
            if pictures:
                stem = os.path.splitext(os.path.basename(path))[0]
                both = Image.new("L", (s.width + p.width + 20, max(s.height, p.height)), 128)
                both.paste(s, (0, 0))
                both.paste(p, (s.width + 20, 0))
                both.save(os.path.join(pictures, f"{stem}-page{i}-sent-left-printed-right.png"))
    if entry.get("arabic") and arabic == 0:
        if matched:
            notes.append("no text layer from the printer (" + fonts_note(reader) + "); its Arabic is drawn as in the job sent")
        else:
            problems.append("no Arabic text found (" + fonts_note(reader) + ")")
    size = f"{page_size(pages[0])[0]:.0f}x{page_size(pages[0])[1]:.0f}" if len(pages) else "-"
    status = "OK  " if not problems else "FAIL"
    print(f"{status} {label}: {len(pages)} pages, {size} pt, {arabic} Arabic letters as text ({path})")
    for n in notes:
        print(f"     . {n}")
    for p in problems:
        print(f"     - {p}")
    return not problems


def self_test(folder):
    """The measure must tell right from wrong on real pages: fixtures/sent.pdf against
    printed-ok.pdf must pass, and against every other printed-*.pdf (boxes, unjoined letters, ...)
    must fail. Returns True when it does."""
    sent = text_ink(draw(os.path.join(folder, "sent.pdf"))[0])
    ok = True
    for name in sorted(os.listdir(folder)):
        if not name.startswith("printed-") or not name.endswith(".pdf"):
            continue
        value = score(sent, text_ink(draw(os.path.join(folder, name))[0]))
        should_pass = name == "printed-ok.pdf"
        right = (value >= THRESHOLD) == should_pass
        ok &= right
        verdict = "passes" if value >= THRESHOLD else "fails"
        print(f"{'OK  ' if right else 'FAIL'} self-test {name}: {value:.3f} {verdict} (threshold {THRESHOLD}, should {'pass' if should_pass else 'fail'})")
    return ok


def main():
    args = sys.argv[1:]
    if "--self-test" in args:
        i = args.index("--self-test")
        folder = args[i + 1]
        del args[i : i + 2]
        if not self_test(folder):
            print("print-check: the measure cannot tell right from wrong pages")
            return 1
        if not args:
            return 0
    pictures = None
    if "--pictures" in args:
        i = args.index("--pictures")
        pictures = args[i + 1]
        os.makedirs(pictures, exist_ok=True)
        del args[i : i + 2]
    manifest = json.load(open(args[0], encoding="utf-8"))
    entries = manifest["entries"]
    if not entries:
        print("FAIL the manifest has no entries")
        return 1
    ok = all([check(e, pictures) for e in entries])
    print("print-check: all passed" if ok else "print-check: FAILED")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
