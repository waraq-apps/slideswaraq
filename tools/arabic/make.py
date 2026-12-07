# Writes a deckcraft-cli command file with Arabic cases. usage: make.py plex|default out.txt
import json, sys
variant, out = sys.argv[1], sys.argv[2]
L = []
def cmd(i, p=None): L.append(i if p is None else i + '=' + json.dumps(p, ensure_ascii=False))
def box(rect, text, rtl=True, size=24):
    cmd('insert.textBox', {'rect': rect, 'text': text})
    if variant == 'plex': cmd('format.font', {'family': 'IBM Plex Sans Arabic', 'complexScript': 'IBM Plex Sans Arabic'})
    cmd('format.size', {'size': size})
    if rtl: cmd('format.rtl', {'on': True})
cmd('slide.new', {'layout': 'blank'})
box([40, 20, 880, 60], 'عرض تقديمي عربي: اختبار ورق', size=32)
box([40, 90, 880, 50], 'الحروف المتصلة: المناقصات والمشاريع الهندسية')
box([40, 145, 880, 50], 'لام ألف: أقلام، الإلزامي، الآن، لا، مبلّغ')
box([40, 200, 880, 50], 'التشكيل: بِسْمِ اللَّهِ الرَّحْمَٰنِ الرَّحِيمِ، مُهَنْدِسٌ')
box([40, 255, 880, 50], 'مختلط: نسبة الإنجاز 75% في مشروع Riyadh Metro لعام 2026')
box([40, 310, 880, 50], 'أقواس وأرقام: (المرحلة 3) [الدفعة 12.5] - ١٢٣٤٥')
box([40, 365, 880, 100], 'النقطة الأولى في القائمة\nالنقطة الثانية: Design 100%\nسطر طويل يلتف تلقائيًا ليتأكد من ترتيب الأسطر من اليمين إلى اليسار عند الالتفاف داخل مربع النص العريض')
box([40, 480, 880, 45], 'بدون ضبط اتجاه: مرحبا بكم في ورق 2026', rtl=False)
cmd('slide.new', {'layout': 'titleAndContent', 'title': 'عنوان الشريحة بالعربي', 'body': 'البند الأول\nالبند الثاني مع English words\nالبند الثالث 2026'})
cmd('slide.new', {'layout': 'blank'})
cmd('insert.chart', {'type': 'column', 'rect': [60, 40, 840, 440], 'categories': ['الرياض', 'جدة', 'الدمام'], 'series': [{'name': 'العقود', 'values': [12, 9, 5]}]})
cmd('format.languageAll', {'lang': 'ar-SA'})
open(out, 'w', encoding='utf-8').write('\n'.join(L) + '\n')
