"""Reads the text layer of a PDF with two independent readers (pdfium, poppler's pdftotext) and checks, for each
test line, that the copied text holds the line and that a phrase crossing the border of the two scripts is found.
Usage: pdf-text-layer.py PDF [PDF ...] | --html (the lines as a page for a reference writer)   (prints one table per PDF; exit 1 when a line fails in both readers)."""
import subprocess, sys, unicodedata

# (name, the line as typed, a phrase that crosses the script border)
CASES = [
    ("number", "تم تسليم 25 نسخة اليوم", "تسليم 25 نسخة"),
    ("english", "افتح برنامج WriteWaraq الآن", "برنامج WriteWaraq الآن"),
    ("brackets", "الاسم (عبدالله) في القائمة", "(عبدالله) في"),
    ("date", "التاريخ 25/12/2026 م", "التاريخ 25/12/2026"),
    ("percent", "نسبة الإنجاز 75% من الخطة", "الإنجاز 75% من"),
    ("phone", "اتصل على 0551234567 للحجز", "على 0551234567 للحجز"),
    ("mostly-english", "The report is called تقرير in Arabic", "called تقرير in"),
    ("tanwin", "شكراً جزيلاً لكم", "شكراً جزيلاً"),
    ("justified", "نص مضبوط من الجهتين يمتد على السطر كله حتى تتمدد الحروف والكلمات بين الهامشين الأيمن والأيسر في هذه الفقرة", "الحروف والكلمات"),
    ("table", "خلية 3 في الجدول", "خلية 3 في"),
    ("list", "البند الأول في القائمة", "البند الأول"),
]
STRIP = dict.fromkeys(map(ord, "\u200e\u200f\u202a\u202b\u202c\u202d\u202e\u2066\u2067\u2068\u2069\u061c"), None)


def norm(s):
    return " ".join(unicodedata.normalize("NFKC", s).translate(STRIP).split())


def pdfium_text(path):
    import pypdfium2 as pdfium
    doc = pdfium.PdfDocument(path)
    return "\n".join(doc[i].get_textpage().get_text_range() for i in range(len(doc)))


def poppler_text(path):
    return subprocess.run(["pdftotext", "-enc", "UTF-8", path, "-"], capture_output=True, check=True).stdout.decode("utf-8")


def html():
    """The test lines as a right-to-left page, for a reference PDF from another writer."""
    rows = "\n".join(f'<p dir="rtl" style="text-align:{"justify" if n == "justified" else "right"}">{line}</p>' for n, line, _ in CASES)
    return f'<!DOCTYPE html><html lang="ar" dir="rtl"><head><meta charset="utf-8"><style>body{{font-family:"Noto Sans Arabic";font-size:16pt}}</style></head><body>\n{rows}\n</body></html>'


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    if sys.argv[1:] == ["--html"]:
        print(html())
        return 0
    bad = 0
    for path in sys.argv[1:]:
        readers = {"pdfium": norm(pdfium_text(path)), "poppler": norm(poppler_text(path))}
        print(f"{path}:")
        for name, line, phrase in CASES:
            row = []
            fails = 0
            for r, text in readers.items():
                ok_line, ok_phrase = norm(line) in text, norm(phrase) in text
                row.append(f"{r} copy {'ok' if ok_line else 'WRONG'} search {'ok' if ok_phrase else 'MISS'}")
                fails += not (ok_line and ok_phrase)
            bad += fails == len(readers)
            mark = "ok  " if fails == 0 else ("FAIL" if fails == len(readers) else "DIFF")
            print(f"  {mark} {name:15} " + " | ".join(row))
    print("text-layer: " + ("FAILED" if bad else "every line copies and is found in at least one reader"))
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
