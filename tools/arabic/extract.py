import sys, pymupdf
d = pymupdf.open(sys.argv[1])
txt = '\n'.join(p.get_text() for p in d)
open(sys.argv[2], 'w', encoding='utf-8').write(txt)
for i, p in enumerate(d): p.get_pixmap(dpi=110).save(f'{sys.argv[3]}-{i+1}.png')
hits = {w: any(p.search_for(w) for p in d) for w in ['أقلام', 'الإلزامي', 'الآن', 'مبلّغ', 'المناقصات', 'الإنجاز']}
fonts = sorted({f[3] for p in d for f in p.get_fonts()})
open(sys.argv[2] + '.report', 'w', encoding='utf-8').write(f'search: {hits}\nfonts: {fonts}\n')
