# The presentation press-print.ps1 opens in the shipped exe: five slides, Arabic and English text,
# Arabic as an Arabic user writes it (slide 2: right-to-left paragraphs, runs tagged ar-SA, with
# punctuation, brackets, a number and an English word), a picture, a chart, and slide 5 hidden (it
# must not print). Slide 1's line has no language, as python-pptx writes it: it shows the way
# PowerPoint shows such a run, which is not the order an Arabic reader expects. Written on the runner with python-pptx,
# so no binary file lives in the repository.
#
# Usage: python make-deck.py <out.pptx> [--heavy]
# --heavy: 60 slides, each a large photo-like picture, so a print job runs long enough to cancel.
import os
import sys

from PIL import Image, ImageDraw
from pptx import Presentation
from pptx.chart.data import CategoryChartData
from pptx.enum.chart import XL_CHART_TYPE
from pptx.util import Inches, Pt

out = sys.argv[1]
heavy = "--heavy" in sys.argv[2:]
prs = Presentation()
prs.slide_width, prs.slide_height = Inches(13.333), Inches(7.5)
blank = prs.slide_layouts[6]


def text(slide, s, left, top, width, height, size):
    box = slide.shapes.add_textbox(Inches(left), Inches(top), Inches(width), Inches(height))
    p = box.text_frame.paragraphs[0]
    p.text = s
    p.runs[0].font.size = Pt(size)
    return box


s1 = prs.slides.add_slide(blank)
text(s1, "عروض ورق: مرحباً بالعالم", 1, 1.5, 11, 1.5, 48)
text(s1, "SlidesWaraq print check, slide 1", 1, 3.5, 11, 1, 28)

sa = prs.slides.add_slide(blank)
box = sa.shapes.add_textbox(Inches(1), Inches(1), Inches(11.3), Inches(5))
lines = [
    "عروض ورق: النسخة 2026 (تجريبية)، مع Waraq.",
    "التاريخ 24/12/2026 - الصفحة 3 من «التقرير».",
    "السؤال: هل الطباعة صحيحة؟ نعم، 100%!",
]
for n, line in enumerate(lines):
    p = box.text_frame.paragraphs[0] if n == 0 else box.text_frame.add_paragraph()
    p.text = line
    p._p.get_or_add_pPr().set("rtl", "1")
    p._p.get_or_add_pPr().set("algn", "r")
    for r in p.runs:
        r.font.size = Pt(36)
        r._r.get_or_add_rPr().set("lang", "ar-SA")

s2 = prs.slides.add_slide(blank)
picture = out + ".png"
img = Image.new("RGB", (800, 450), (40, 110, 200))
d = ImageDraw.Draw(img)
d.ellipse((250, 75, 550, 375), fill=(240, 180, 40))
img.save(picture)
s2.shapes.add_picture(picture, Inches(1), Inches(1.5), Inches(6.4), Inches(3.6))
text(s2, "صورة ودائرة صفراء", 8, 2.5, 4.5, 1, 32)

s3 = prs.slides.add_slide(blank)
data = CategoryChartData()
data.categories = ["Q1", "Q2", "Q3", "Q4"]
data.add_series("2026", (12, 19, 15, 23))
s3.shapes.add_chart(XL_CHART_TYPE.COLUMN_CLUSTERED, Inches(1), Inches(1), Inches(11), Inches(5.5), data)
text(s3, "مخطط أعمدة", 1, 0.2, 6, 0.8, 28)

s4 = prs.slides.add_slide(blank)
text(s4, "HIDDEN SLIDE: must not print", 1, 3, 11, 1, 40)
s4._element.set("show", "0")

if heavy:
    noise = out + ".noise.png"
    # Large enough that the library's preparation (before anything reaches the queue) takes seconds,
    # so the exe's Cancel printing can be pressed while it still stops the job.
    Image.frombytes("RGB", (4800, 2700), os.urandom(4800 * 2700 * 3)).save(noise)
    for n in range(60):
        s = prs.slides.add_slide(blank)
        s.shapes.add_picture(noise, 0, 0, prs.slide_width, prs.slide_height)
        text(s, f"شريحة ثقيلة {n + 1}", 1, 0.5, 8, 1, 32)

prs.save(out)
print(f"deck: {out} ({len(prs.slides)} slides, slide 5 hidden)")
