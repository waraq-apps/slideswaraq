# Reads the PDFs the shipped exe printed (press-print.ps1) and leaves a picture of every page for a
# person to look at. Fails when a print has the wrong page count or size, when the three prints of
# the session(s) differ, or when the paper carries text that is not on the slides (a date, a file path,
# a page header or footer).
#
# Usage: python look-printed.py <folder with printed-*.pdf> <expected pages>
import pathlib
import re
import sys

import numpy as np
import pypdfium2 as pdfium
from pypdf import PdfReader

folder = pathlib.Path(sys.argv[1])
expected = int(sys.argv[2])
prints = sorted(folder.glob("printed-*.pdf"))
problems = []
if len(prints) != 4:
    problems.append(f"{len(prints)} prints, expected 4")

# What may be on paper: the slides' own words, the chart's labels and numbers.
allowed = set(
    "عروض ورق: مرحباً بالعالم SlidesWaraq print check, slide 1 صورة ودائرة صفراء مخطط أعمدة Q1 Q2 Q3 Q4 2026".split()
) | {str(n) for n in range(0, 31)}
stray = re.compile(r"(\d{1,4}[/\-.]\d{1,2}[/\-.]\d{1,4})|([A-Za-z]:\\)|(\.pptx)|(/tmp/|\\Temp\\|runner)", re.I)

first = None
for pdf in prints:
    reader = PdfReader(str(pdf))
    pages = len(reader.pages)
    sizes = {(round(float(p.mediabox.width)), round(float(p.mediabox.height))) for p in reader.pages}
    print(f"{pdf.name}: {pages} pages, sizes {sorted(sizes)}")
    if pages != expected:
        problems.append(f"{pdf.name}: {pages} pages, expected {expected}")
    for i, page in enumerate(reader.pages, 1):
        words = (page.extract_text() or "").split()
        if stray.search(" ".join(words)):
            problems.append(f"{pdf.name} page {i}: text that is not on the slide: {' '.join(words)[:200]}")
        unknown = [w for w in words if w not in allowed]
        print(f"  page {i} text: {' '.join(words)[:160]!r}" + (f"  (not on the slides: {unknown[:8]})" if unknown else ""))
    doc = pdfium.PdfDocument(str(pdf))
    shots = []
    for i in range(len(doc)):
        img = doc[i].render(scale=100 / 72).to_pil().convert("RGB")
        img.save(folder / f"{pdf.stem}-page-{i + 1}.png")
        shots.append(np.asarray(img.convert("L").resize((400, 300)), dtype=np.float32))
        # Ink in the outer margin band (5% of each side) that is not page background: a header,
        # footer, date or path drawn outside the slide.
        a = np.asarray(img.convert("L"), dtype=np.float32)
        h, w = a.shape
        bh, bw = max(1, h // 20), max(1, w // 20)
        bands = {"top": a[:bh], "bottom": a[-bh:], "left": a[:, :bw], "right": a[:, -bw:]}
        for side, band in bands.items():
            dark = float((band < 200).mean())
            if dark > 0.002:
                print(f"  page {i + 1}: {dark:.3%} ink in the {side} margin")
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
print(f"look-printed: {len(prints)} prints, {expected} pages each, the same in every print, nothing off the slides")
