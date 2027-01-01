#!/usr/bin/env python3
"""큰 글 ("뺏었다!" · "3점!") 에 쓰는 글자 그림 → glyphs.lua.

  python3 games/bball/mkwords.py <BlackHanSans-Regular.ttf>      (Pillow · numpy 필요)

글꼴: Black Han Sans (SIL OFL 1.1, github.com/google/fonts 의 ofl/blackhansans). 글꼴 파일은 저장소에 두지 않는다.
글자마다: 기울이기 → 검은 윤곽 → 오른쪽 아래로 두께 → 아래쪽 회색. 새 글을 쓰려면 WORDS 에 넣고 다시 만든다.
"""
import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFont

WORDS = ("블록! 막혔다! 뺏었다! 가로챘다! 뺏겼다! 상대 2점! 3점! 승리! 패배 에어볼! 아깝다! 빗나갔다! "
         "24초 초과! 11점 먼저! 공격 수비 이겼다! 모두 이겼다! 졌다 "
         "레이업! 덩크! 상대 덩크 필살 덩크! 불꽃 슛! VS 계속 처음부터 상대 고르기 카메라 "
         "동네 친구 골목대장 3점 슈터 키다리 전설 꼬마 번개 덩크왕 "
         "3점슛 대회 자유투 덩크 대회 신기록!")  # 끝 두 줄 = 상대 이름 (ai.lua) · 미니 게임 (mini.lua)
SHEAR, SS = 0.2, 8                         # 기울기 · 몇 배로 그려 줄이나
SIZE = {"": (58, 3, 6), "s": (27, 2, 3)}   # 이름 앞글자: (글자 크기, 윤곽, 두께 px). s0 ~ s9 = 전광판 점수 (hud.lua)
GRAY = 0.66                                # 글자 높이의 이 아래는 회색


def glyph(ch, ft, top, H, OUT, EXT):
    big = int(H * SS * 1.5)
    w = ft.getlength(ch)
    im = Image.new("L", (int(w) + big, big), 0)
    ImageDraw.Draw(im).text((big // 3, H * SS * 0.12 - top), ch, font=ft, fill=255)
    im = im.transform(im.size, Image.AFFINE, (1, SHEAR, -SHEAR * H * SS * 0.9, 0, 1, 0), Image.BICUBIC)
    f = np.array(im.resize((im.width // SS, im.height // SS), Image.BOX)) > 127
    f = np.pad(f, OUT + EXT + 2)
    o = np.zeros_like(f)
    for dy in range(-OUT, OUT + 1):
        for dx in range(-OUT, OUT + 1):
            if dx * dx + dy * dy <= OUT * OUT + 1:
                o |= np.roll(np.roll(f, dy, 0), dx, 1)
    e = o.copy()
    for k in range(1, EXT + 1):
        e |= np.roll(np.roll(o, k, 0), k, 1)
    g = np.full(f.shape, ".")
    g[e] = "#"
    g[f] = "o"
    g[(g == "o") & (np.arange(g.shape[0])[:, None] >= OUT + EXT + 2 + int(H * GRAY))] = ":"
    return g, w / SS, big // 3 / SS + OUT + EXT + 2


def pack(row):  # 같은 점이 이어지면 글자 + 개수 (1 은 생략)
    s, i = "", 0
    while i < len(row):
        j = i
        while j < len(row) and row[j] == row[i]:
            j += 1
        s += row[i] + (str(j - i) if j - i > 1 else "")
        i = j
    return s


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    gs, y0 = {}, {}
    for pre, (H, OUT, EXT) in SIZE.items():
        ft = ImageFont.truetype(sys.argv[1], int(H * SS * 1.08))
        top = ft.getbbox("블" if pre == "" else "0")[1]
        for c in sorted(set(WORDS) - {" "}) if pre == "" else "0123456789":
            gs[pre + c] = glyph(c, ft, top, H, OUT, EXT)
        y0[pre] = min(np.where((g != ".").any(1))[0][0] for c, (g, _, _) in gs.items() if len(c) == len(pre) + 1)
    chars = list(gs)
    out = ["-- glyphs.lua — 큰 글에 쓰는 글자 그림. mkwords.py 가 만든다 (직접 고치지 않음). 글꼴: Black Han Sans (SIL OFL 1.1).",
           "-- 글자 = { 나아갈 폭, 그림 왼쪽, 그림 위, 줄마다 점 + 개수 }", "return {"]
    bits = 0
    for c in chars:
        g, w, org = gs[c]
        ys, xs = np.where(g != ".")
        t = g[ys.min():ys.max() + 1, xs.min():xs.max() + 1]
        bits += (t.shape[1] + 7) // 8 * 3 * t.shape[0]
        out.append('["%s"] = { %d, %d, %d, "%s" },' % (c, round(w), xs.min() - round(org), ys.min() - y0[c[:-1]], "\\n".join(pack(r) for r in t)))
    out.append("}")
    p = os.path.join(os.path.dirname(os.path.abspath(__file__)), "glyphs.lua")
    open(p, "w", encoding="utf-8").write("\n".join(out) + "\n")
    print("%d 글자, %d B, 스프라이트 %d B" % (len(chars), os.path.getsize(p), bits))


main()
