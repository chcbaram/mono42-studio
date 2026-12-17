#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""그림 (PNG · JPG) → 게임 표지 cover.pbm (200×150, 1 비트).

    python3 tools/png2cover.py IN.png games/<id>/cover.pbm [--mode fs|bayer|threshold]
                               [--box X0 Y0 X1 Y1] [--gamma G] [--contrast C] [--invert]

1. 가운데를 4:3 으로 자르고 (--box 로 직접 고를 수도 있다) 200×150 으로 줄인다.
2. 밝기를 늘려 펴고 (아래 · 위 1 % 를 버림), --gamma · --contrast 로 다듬는다. --white 보다 밝은 곳은 흰색,
   --black 보다 어두운 곳은 검정으로 모은다 (흰 바탕의 옅은 얼룩이 흩어진 점이 되지 않게).
3. 1 비트로: fs = 오차 확산 (Floyd–Steinberg, 사진 · 그림에), bayer = 4×4 무늬 (런타임 gray() 와 같은 무늬,
   면이 고르게), threshold = 문턱 하나 (선 그림 · 실루엣).
4. OUT.pbm (PBM P4, 1 = 검정, 줄마다 25 바이트 — 기기 형식 그대로) 와 OUT 옆에 `<이름>_preview.png`
   (세 방식을 2 배로 나란히, 고른 것에 밑줄) 를 쓴다. 미리보기를 보고 --mode 를 바꿔 다시 돌린다.

cart.json 에 "cover": "cover.pbm" 을 적으면 기기 런처가 쓴다 (docs/13-cover.md). 없으면 기기가 게임 화면을 찍어 만든다.
그림은 재배포가 허락된 것 (직접 만든 것 · Apache-2.0 모델로 생성한 것 · CC0 등) 만 넣는다.
필요: Pillow, numpy.
"""
import argparse
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageOps

W, H = 200, 150
B4 = np.array([[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]]) / 16 + 1 / 32
MODES = ("fs", "bayer", "threshold")


def prepare(img, box, gamma, contrast, white, black):
    g = img.convert("L")
    if box:
        g = g.crop(box)
    else:  # 가운데 4:3
        w, h = g.size
        if w * 3 > h * 4:
            nw = h * 4 // 3
            g = g.crop(((w - nw) // 2, 0, (w - nw) // 2 + nw, h))
        else:
            nh = w * 3 // 4
            g = g.crop((0, (h - nh) // 2, w, (h - nh) // 2 + nh))
    g = g.resize((W, H), Image.LANCZOS)
    g = ImageOps.autocontrast(g, cutoff=1)
    a = np.asarray(g, dtype=np.float64) / 255.0  # 0 검정 .. 1 흰색
    a = np.clip((a - 0.5) * contrast + 0.5, 0, 1) ** gamma
    a[a >= white] = 1.0  # 거의 흰 바탕의 얼룩이 흩어진 점이 되지 않게
    a[a <= black] = 0.0
    return a


def dither(a, mode):
    """돌려주는 값: 참 = 검정."""
    if mode == "threshold":
        return a < 0.5
    if mode == "bayer":
        t = np.tile(B4, (H // 4 + 1, W // 4 + 1))[:H, :W]
        return a < t
    e = a.copy()  # Floyd–Steinberg
    out = np.zeros((H, W), bool)
    for y in range(H):
        for x in range(W):
            v = e[y, x]
            n = 1.0 if v >= 0.5 else 0.0
            out[y, x] = n == 0.0
            d = v - n
            if x + 1 < W:
                e[y, x + 1] += d * 7 / 16
            if y + 1 < H:
                if x > 0:
                    e[y + 1, x - 1] += d * 3 / 16
                e[y + 1, x] += d * 5 / 16
                if x + 1 < W:
                    e[y + 1, x + 1] += d * 1 / 16
    return out


def write_pbm(path, ink):
    bits = np.packbits(ink.astype(np.uint8), axis=1)  # MSB 가 왼쪽, 1 = 검정
    assert bits.shape == (H, W // 8 + (W % 8 > 0))
    with open(path, "wb") as f:
        f.write(b"P4\n%d %d\n" % (W, H))
        f.write(bits.tobytes())


def to_image(ink):
    return Image.fromarray(np.where(ink, 0, 255).astype(np.uint8))


def preview(path, inks, chosen):
    s, pad, top = 2, 12, 22
    sheet = Image.new("L", (len(inks) * (W * s + pad) + pad, H * s + top + pad + 6), 200)
    d = ImageDraw.Draw(sheet)
    for i, (mode, ink) in enumerate(inks):
        x = pad + i * (W * s + pad)
        sheet.paste(to_image(ink).resize((W * s, H * s), Image.NEAREST), (x, top))
        d.text((x, 5), mode, fill=0)
        if mode == chosen:
            d.rectangle((x, top + H * s + 3, x + W * s - 1, top + H * s + 6), fill=0)
    sheet.save(path)


def main():
    ap = argparse.ArgumentParser(description="그림 → 게임 표지 cover.pbm (200×150, 1 비트)")
    ap.add_argument("src")
    ap.add_argument("out", help="예: games/cube/cover.pbm")
    ap.add_argument("--mode", choices=MODES, default="fs")
    ap.add_argument("--box", type=int, nargs=4, metavar=("X0", "Y0", "X1", "Y1"), help="원본에서 쓸 사각형 (4:3 권장)")
    ap.add_argument("--gamma", type=float, default=1.0, help="1 보다 크면 어둡게, 작으면 밝게")
    ap.add_argument("--contrast", type=float, default=1.0, help="1 보다 크면 대비를 세게")
    ap.add_argument("--white", type=float, default=0.85, help="이보다 밝으면 흰색으로 (0 ~ 1, 기본 0.85)")
    ap.add_argument("--black", type=float, default=0.08, help="이보다 어두우면 검정으로 (기본 0.08)")
    ap.add_argument("--invert", action="store_true", help="흑백 뒤집기")
    o = ap.parse_args()

    a = prepare(Image.open(o.src), o.box, o.gamma, o.contrast, o.white, o.black)
    if o.invert:
        a = 1 - a
    inks = [(m, dither(a, m)) for m in MODES]
    ink = dict(inks)[o.mode]
    out = Path(o.out)
    write_pbm(out, ink)
    prev = out.with_name(out.stem + "_preview.png")
    preview(prev, inks, o.mode)
    print(f"wrote {out} ({o.mode}, {out.stat().st_size} B, black {ink.mean() * 100:.0f} %), preview {prev}")


if __name__ == "__main__":
    sys.exit(main())
