# The presentation press-print.ps1 opens in the shipped exe: four slides, Arabic and English text, a
# picture, a chart, and slide 4 hidden (it must not print). Written on the runner with python-pptx,
# so no binary file lives in the repository.
#
# Usage: python make-deck.py <out.pptx>
import sys

from PIL import Image, ImageDraw
from pptx import Presentation
from pptx.chart.data import CategoryChartData
from pptx.enum.chart import XL_CHART_TYPE
from pptx.util import Inches, Pt

out = sys.argv[1]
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

prs.save(out)
print(f"deck: {out} (4 slides, slide 4 hidden)")
