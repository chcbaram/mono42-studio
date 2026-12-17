# 픽셀 TTF 를 원래 크기로 찍어 BDF 로 (neodgm 16 px). tools/gen-fonts.sh 가 부른다.
# 쓰기: ttf2bdf.py in.ttf size out.bdf   (Pillow · fontTools 필요 — gen-fonts.sh 가 venv 에 받는다)
# 펌웨어 세션이 만든 변환기 (2026-12-18) 를 그대로 옮겼다.
import sys
from PIL import Image, ImageDraw, ImageFont
from fontTools.ttLib import TTFont

src, size, out = sys.argv[1], int(sys.argv[2]), sys.argv[3]
f = ImageFont.truetype(src, size)
cmap = TTFont(src).getBestCmap()
asc, desc = f.getmetrics()
glyphs = []
for cp in sorted(cmap):
    if cp < 0x20 or cp > 0xFFFF:
        continue
    ch = chr(cp)
    adv = round(f.getlength(ch))
    im = Image.new('1', (size * 3, size * 3), 0)
    d = ImageDraw.Draw(im)
    d.fontmode = '1'
    d.text((size, size), ch, font=f, fill=1)
    bb = im.getbbox()
    if bb is None:
        glyphs.append((cp, adv, 0, 0, 0, 0, []))
        continue
    x0, y0, x1, y1 = bb
    w, h = x1 - x0, y1 - y0
    rows = []
    for y in range(y0, y1):
        v = 0
        for x in range(x0, x1):
            v = (v << 1) | (1 if im.getpixel((x, y)) else 0)
        nb = (w + 7) // 8
        v <<= nb * 8 - w
        rows.append('%0*X' % (nb * 2, v))
    xoff = x0 - size
    yoff = (size + asc) - y1  # 기준선 = size + asc
    glyphs.append((cp, adv, w, h, xoff, yoff, rows))
with open(out, 'w') as o:
    o.write(f'STARTFONT 2.1\nFONT -neodgm-{size}\nSIZE {size} 75 75\nFONTBOUNDINGBOX {size*2} {asc+desc} 0 {-desc}\n')
    o.write(f'STARTPROPERTIES 2\nFONT_ASCENT {asc}\nFONT_DESCENT {desc}\nENDPROPERTIES\nCHARS {len(glyphs)}\n')
    for cp, adv, w, h, xo, yo, rows in glyphs:
        o.write(f'STARTCHAR U+{cp:04X}\nENCODING {cp}\nSWIDTH {adv*1000//size} 0\nDWIDTH {adv} 0\nBBX {w} {h} {xo} {yo}\nBITMAP\n')
        o.write(''.join(r + '\n' for r in rows))
        o.write('ENDCHAR\n')
    o.write('ENDFONT\n')
print(len(glyphs), 'glyphs, ascent', asc, 'descent', desc)
