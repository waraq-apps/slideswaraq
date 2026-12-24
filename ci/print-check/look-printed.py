# Reads the PDFs the shipped exe printed (press-print.ps1) and leaves a picture of every page for a
# person to look at. Fails when a print has the wrong page count, when the prints differ from each
# other, when a page has ink in its outer margin (a date, a file path, a header or footer drawn off
# the slide), or, with --slides, when a page does not show what the program exports for its slide.
#
# --slides DIR: slide-NN.png from `SlidesWaraq-cli render FILE --all DIR`, the program's own picture
# of each slide. Page k is compared with the k-th slide that is not hidden (--hidden N, 1-based, may
# repeat); a side-by-side picture of every pair is kept.
#
# --glob PATTERN: the prints to read (default printed-*.pdf). --order 2,3,2,3: the slide of each page, in
# place of the slides that are not hidden (a range printed in copies).
#
# Usage: python look-printed.py <folder with printed-*.pdf> <pages> <prints> [--slides DIR] [--hidden N ...]
#        [--glob PATTERN] [--order N,N,...]
import pathlib
import sys

import numpy as np
import pypdfium2 as pdfium
from PIL import Image
from pypdf import PdfReader

folder = pathlib.Path(sys.argv[1])
expected = int(sys.argv[2])
expected_prints = int(sys.argv[3])
rest = sys.argv[4:]
slides_dir = pathlib.Path(rest[rest.index("--slides") + 1]) if "--slides" in rest else None
hidden = {int(rest[i + 1]) for i, a in enumerate(rest) if a == "--hidden"}
pattern = rest[rest.index("--glob") + 1] if "--glob" in rest else "printed-*.pdf"
order = [int(n) for n in rest[rest.index("--order") + 1].split(",")] if "--order" in rest else None
prints = sorted(folder.glob(pattern))
problems = []
if len(prints) != expected_prints:
    problems.append(f"{len(prints)} prints, expected {expected_prints}")


def slide_for_page(k):
    if order:
        return order[k - 1] if k <= len(order) else None
    n = 0
    for i in range(1, 1000):
        if i in hidden:
            continue
        n += 1
        if n == k:
            return i
    return None


def place(page, slide):
    """The slide picture placed on the printed page the way print fits it: centred, as large as the
    page allows less a margin. Returns (mean difference 0..255, box) for the best fit."""
    pg = np.asarray(page.convert("L"), dtype=np.float32)
    h, w = pg.shape
    best = None
    for fill in np.arange(0.80, 1.0001, 0.0025):
        k = min(w * fill / slide.width, h * fill / slide.height)
        tw, th = max(1, round(slide.width * k)), max(1, round(slide.height * k))
        x0, y0 = (w - tw) // 2, (h - th) // 2
        sl = np.asarray(slide.convert("L").resize((tw, th), Image.LANCZOS), dtype=np.float32)
        d = float(np.abs(pg[y0 : y0 + th, x0 : x0 + tw] - sl).mean())
        if best is None or d < best[0]:
            best = (d, (x0, y0, tw, th))
    return best


first = None
for pdf in prints:
    reader = PdfReader(str(pdf))
    pages = len(reader.pages)
    sizes = {(round(float(p.mediabox.width)), round(float(p.mediabox.height))) for p in reader.pages}
    print(f"{pdf.name}: {pages} pages, sizes {sorted(sizes)}")
    if pages != expected:
        problems.append(f"{pdf.name}: {pages} pages, expected {expected}")
    doc = pdfium.PdfDocument(str(pdf))
    shots = []
    for i in range(len(doc)):
        img = doc[i].render(scale=100 / 72).to_pil().convert("RGB")
        img.save(folder / f"{pdf.stem}-page-{i + 1}.png")
        shots.append(np.asarray(img.convert("L").resize((400, 300)), dtype=np.float32))
        a = np.asarray(img.convert("L"), dtype=np.float32)
        h, w = a.shape
        bh, bw = max(1, h // 25), max(1, w // 25)
        for side, band in {"top": a[:bh], "bottom": a[-bh:], "left": a[:, :bw], "right": a[:, -bw:]}.items():
            dark = float((band < 160).mean())
            if dark > 0.001:
                problems.append(f"{pdf.name} page {i + 1}: ink in the {side} margin ({dark:.2%})")
        if slides_dir:
            n = slide_for_page(i + 1)
            sp = slides_dir / f"slide-{n:02}.png"
            if not sp.exists():
                problems.append(f"{pdf.name} page {i + 1}: no exported picture {sp.name}")
                continue
            slide = Image.open(sp).convert("RGB")
            d, (x0, y0, tw, th) = place(img, slide)
            print(f"  page {i + 1} vs slide {n}: mean difference {d:.1f} (slide at {x0},{y0} {tw}x{th})")
            pair = Image.new("RGB", (tw * 2 + 20, th), "white")
            pair.paste(img.crop((x0, y0, x0 + tw, y0 + th)), (0, 0))
            pair.paste(slide.resize((tw, th), Image.LANCZOS), (tw + 20, 0))
            pair.save(folder / f"{pdf.stem}-page-{i + 1}-vs-slide-{n}.png")
            if d > 6.0:
                problems.append(f"{pdf.name} page {i + 1} differs from its slide {n} as exported (mean {d:.1f})")
    if first is None:
        first = (pdf.name, shots)
    elif len(shots) == len(first[1]):
        for i, (a, b) in enumerate(zip(first[1], shots), 1):
            diff = float(np.abs(a - b).mean())
            if diff > 2.0:
                problems.append(f"{pdf.name} page {i} differs from {first[0]} (mean {diff:.1f})")

if problems:
    print("PROBLEMS:\n  " + "\n  ".join(problems))
    sys.exit(1)
print(
    f"look-printed: {len(prints)} prints, {expected} pages each, the same in every print, nothing in the margins"
    + (", every page as its slide is exported" if slides_dir else "")
)
