#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""캐릭터 그림 시트 (PNG) → MONO42 스프라이트 글자 그림 (Lua).

    python3 tools/png2sprite.py SHEET.png OUT.lua [--height 44] [--crop X0 Y0 X1 Y1]
                                [--mode clean|gray] [--name gd] [--scale S] [--tidy] [--halo]

흰 바탕 위에 캐릭터가 띄엄띄엄 놓인 시트를 읽어
  1. 테두리와 이어진 흰 바탕을 투명으로 잡고, 줄 · 칸 단위로 캐릭터를 하나씩 잘라낸다 (왼→오, 위→아래).
  2. 가장 큰 캐릭터의 키가 --height 가 되게 모두 같은 비율로 줄인다 (프레임끼리 크기가 같아야 애니메이션이 튀지 않음).
  3. 원본의 진한 외곽선은 검정 `#`, 나머지는 밝기로 `o` 흰색 · `:` `+` `%` 회색 디더, 투명 `.`.
  4. 실루엣 가장자리에 검은 테두리를 두른다 (어두운 배경에서도 보이게).

--mode clean (기본): 밝은 색은 흰색으로 모아 점무늬를 줄인다 (흑백 화면에서 더 깔끔).
--mode gray: 회색 4 단을 다 쓴다.

결과는 `return { name = "...", frames = { {줄, ...}, ... }, foot = { x, ... } }` — 게임에서
`for i, rows in ipairs(F.frames) do sprite(F.name .. i, rows) end` 로 등록한다.
foot[i] = i 번째 프레임의 기준 x (몸통 가운데, 높이 45 ~ 70 % 줄의 불투명 점 평균) — 폭이 달라도
이 점을 캐릭터 위치에 맞춰 그리면 프레임끼리 튀지 않는다 (발 평균이면 걸을 때 몸이 출렁인다).
모든 프레임은 투명 여백을 덧대 기준 x · 오른쪽 끝 · 높이를 4 의 배수로 맞춘다 (런타임이 회색 무늬를 스프라이트
왼쪽 위에 맞춰 찍으므로, 그래야 장이 바뀌어도 몸에 대한 무늬가 그대로 — 안 그러면 50 % 바둑판이 깜빡인다).
위에 덧댄 줄 수는 top = { ... } (그림 위쪽을 기준으로 그릴 때 뺀다).
자동 변환이라 눈 · 입 · 손 같은 작은 부분은 몇 픽셀 손으로 다듬는 것을 전제로 한다.
그림은 재배포가 허락된 것 (직접 만든 것 · CC0 등) 만 저장소에 넣는다.

PIL (Pillow) 이 필요하다: `python3 -m pip install --user pillow`.
"""
import argparse
import sys
from collections import deque

from PIL import Image

LEVELS = {
    # (밝기 하한, 글자) — 위에서부터 처음 맞는 것
    "clean": [(160, "o"), (120, ":"), (90, "+"), (0, "#")],
    "gray": [(205, "o"), (175, ":"), (135, "+"), (100, "%"), (0, "#")],
}
INK = 95  # 이보다 어두우면 외곽선 (검정) — --ink 로 바꿈


def lum(c):
    return 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]


def is_bg(c):
    return lum(c) > 232 and max(c) - min(c) < 30


def outside_mask(px, w, h):
    """테두리와 이어진 흰 바탕 = 1."""
    out = bytearray(w * h)
    q = deque()
    for x in range(w):
        q.append((x, 0))
        q.append((x, h - 1))
    for y in range(h):
        q.append((0, y))
        q.append((w - 1, y))
    while q:
        x, y = q.popleft()
        i = y * w + x
        if out[i] or not is_bg(px[x, y]):
            continue
        out[i] = 1
        if x > 0:
            q.append((x - 1, y))
        if x < w - 1:
            q.append((x + 1, y))
        if y > 0:
            q.append((x, y - 1))
        if y < h - 1:
            q.append((x, y + 1))
    return out


def bands(counts, gap=8, minsz=40):
    """0 이 아닌 구간들 (gap 이하의 빈틈은 이어 봄, minsz 미만은 버림)."""
    res, start, last = [], None, None
    for i, n in enumerate(counts):
        if n:
            if start is None:
                start = i
            last = i
        elif start is not None and i - last > gap:
            if last - start >= minsz:
                res.append((start, last))
            start = None
    if start is not None and last - start >= minsz:
        res.append((start, last))
    return res


def find_boxes(out, w, h):
    rowc = [sum(1 for x in range(w) if not out[y * w + x]) for y in range(h)]
    boxes = []
    for y0, y1 in bands(rowc):
        colc = [sum(1 for y in range(y0, y1 + 1) if not out[y * w + x]) for x in range(w)]
        for x0, x1 in bands(colc):
            ys = [y for y in range(y0, y1 + 1)
                  if any(not out[y * w + x] for x in range(x0, x1 + 1))]
            boxes.append((x0, ys[0], x1, ys[-1]))
    return boxes


def convert(px, out, w0, box, s, levels, ink):
    x0, y0, x1, y1 = box
    w = int((x1 - x0 + 1) / s + 0.999)
    h = int((y1 - y0 + 1) / s + 0.999)
    g = []
    for ty in range(h):
        row = []
        for tx in range(w):
            sx0, sy0 = x0 + int(tx * s), y0 + int(ty * s)
            sx1 = max(sx0 + 1, min(x1 + 1, x0 + int((tx + 1) * s)))
            sy1 = max(sy0 + 1, min(y1 + 1, y0 + int((ty + 1) * s)))
            n = n_out = dark = 0
            tot = 0.0
            for yy in range(sy0, sy1):
                for xx in range(sx0, sx1):
                    n += 1
                    if out[yy * w0 + xx]:
                        n_out += 1
                        continue
                    L = lum(px[xx, yy])
                    if L < ink:
                        dark += 1
                    else:
                        tot += L
            inside = n - n_out
            if n_out > n * 0.5:
                row.append(".")
            elif dark > inside * 0.30:
                row.append("#")
            else:
                L = tot / max(1, inside - dark)
                row.append(next(ch for lo, ch in levels if L > lo or lo == 0))
        g.append(row)
    # 실루엣 테두리
    edge = [(x, y) for y in range(h) for x in range(w) if g[y][x] != "." and any(
        not (0 <= x + dx < w and 0 <= y + dy < h) or g[y + dy][x + dx] == "."
        for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)))]
    for x, y in edge:
        g[y][x] = "#"
    return ["".join(r) for r in g]


N4 = ((1, 0), (-1, 0), (0, 1), (0, -1))
N8 = N4 + ((1, 1), (1, -1), (-1, 1), (-1, -1))


def tidy(rows):
    """자동 변환의 지저분한 점을 정리한다 (손으로 찍은 점처럼). 실루엣 테두리를 두른 뒤, halo 전에.
      1. 외톨이 점: 8 방향 모두 투명인 점 → 투명
      2. 바늘구멍: 4 방향 모두 불투명인 투명 점 → 검정
      3. 회색 잡티: 4 방향이 모두 같은 회색인 다른 회색 · 흰 점 → 그 회색 (검정 점은 눈 · 단추일 수 있어 둔다)
      4. 외곽선 계단 모서리: 바깥 쪽 두 방향이 투명이고 나머지 두 방향 (가로 하나 · 세로 하나) 이 검정이며
         그 사이 대각선이 칠한 안쪽 (검정 아님) 인 검정 점 → 투명 (ㄱ 자 꺾임을 대각선으로).
         대각선도 검정이면 끈 · 칼처럼 가는 부분이라 깎지 않는다."""
    h, w = len(rows), len(rows[0])
    g = [list(r) for r in rows]

    def at(x, y):
        return g[y][x] if 0 <= x < w and 0 <= y < h else "."

    # 1 · 2
    for y in range(h):
        for x in range(w):
            if g[y][x] != "." and all(at(x + dx, y + dy) == "." for dx, dy in N8):
                g[y][x] = "."
            elif g[y][x] == "." and all(at(x + dx, y + dy) != "." for dx, dy in N4):
                g[y][x] = "#"
    # 3
    src = [r[:] for r in g]
    for y in range(h):
        for x in range(w):
            c = src[y][x]
            if c not in ":+%o":
                continue
            nb = {src[y + dy][x + dx] if 0 <= x + dx < w and 0 <= y + dy < h else "." for dx, dy in N4}
            if len(nb) == 1:
                n = nb.pop()
                if n in ":+%" and n != c:
                    g[y][x] = n
    # 4
    src = [r[:] for r in g]
    for y in range(h):
        for x in range(w):
            if src[y][x] != "#":
                continue
            s = lambda dx, dy: src[y + dy][x + dx] if 0 <= x + dx < w and 0 <= y + dy < h else "."
            for hx in (1, -1):
                for vy in (1, -1):
                    if (s(hx, 0) == "#" and s(0, vy) == "#" and s(-hx, 0) == "." and s(0, -vy) == "."
                            and s(hx, vy) not in ".#"):
                        g[y][x] = "."
    return ["".join(r) for r in g]


def add_halo(rows):
    """실루엣 바깥에 1 px 흰 테두리 (어두운 배경에서도 검은 머리 · 옷이 보이게). 폭 · 높이 +2."""
    h, w = len(rows) + 2, len(rows[0]) + 2
    g = [["."] * w for _ in range(h)]
    for y, r in enumerate(rows):
        for x, ch in enumerate(r):
            g[y + 1][x + 1] = ch
    for y in range(h):
        for x in range(w):
            if g[y][x] != ".":
                continue
            if any(0 <= x + dx < w and 0 <= y + dy < h and g[y + dy][x + dx] not in ".O"
                   for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1))):
                g[y][x] = "O"
    return ["".join(r).replace("O", "o") for r in g]


def whole(im, w, h, levels, atkinson):
    """그림 한 장을 통째로 w×h 로 (타이틀 · 컷신 · 먼 배경). 투명 없음.
    atkinson: 회색을 쓰지 않고 # · o 두 가지로 오차 확산 (삽화에 어울림)."""
    g = im.convert("L").resize((w, h), Image.BOX)
    v = [[float(g.getpixel((x, y))) for x in range(w)] for y in range(h)]
    rows = []
    for y in range(h):
        row = []
        for x in range(w):
            L = v[y][x]
            if atkinson:
                ch = "o" if L >= 128 else "#"
                e = (L - (255 if ch == "o" else 0)) / 8
                for dx, dy in ((1, 0), (2, 0), (-1, 1), (0, 1), (1, 1), (0, 2)):
                    if 0 <= x + dx < w and y + dy < h:
                        v[y + dy][x + dx] += e
            else:
                ch = next(c for lo, c in levels if L > lo or lo == 0)
            row.append(ch)
        rows.append("".join(row))
    return rows


def main():
    ap = argparse.ArgumentParser(description="PNG 시트 → MONO42 스프라이트")
    ap.add_argument("src")
    ap.add_argument("out")
    ap.add_argument("--height", type=int, default=44, help="가장 큰 캐릭터의 키 (px, 최대 300)")
    ap.add_argument("--crop", type=int, nargs=4, metavar=("X0", "Y0", "X1", "Y1"),
                    help="이 영역만 (글씨 · 아이콘 같은 것 빼기)")
    ap.add_argument("--mode", choices=sorted(LEVELS), default="clean")
    ap.add_argument("--name", default="spr", help="스프라이트 이름 앞부분")
    ap.add_argument("--ink", type=float, default=INK,
                    help="이보다 어두우면 외곽선 # (기본 95). 짙은 옷이 외곽선과 뭉치면 낮춘다 (예 45)")
    ap.add_argument("--dark", type=float,
                    help="외곽선이 아닌 곳 중 이보다 밝으면 % (회색 75%%) — 짙은 옷을 검정과 나눌 때 (예 45)")
    ap.add_argument("--whole", type=int, nargs=2, metavar=("W", "H"),
                    help="자르지 않고 그림 한 장을 통째로 W×H 로 (최대 400×300 — 타이틀 · 컷신 · 배경)")
    ap.add_argument("--atkinson", action="store_true",
                    help="--whole 에서 회색 대신 검정 · 흰색 오차 확산 (삽화)")
    ap.add_argument("--white", type=float,
                    help="이보다 밝으면 흰색 `o` (기본: 모드의 값, gray 205) — 회색으로 칠한 원본의 살색이 회색 얼룩이 될 때 낮춤")
    ap.add_argument("--tidy", action="store_true",
                    help="외톨이 점 · 바늘구멍 · 회색 잡티 · 외곽선 계단 모서리를 정리 (손으로 찍은 점처럼)")
    ap.add_argument("--halo", action="store_true",
                    help="바깥에 1 px 흰 테두리 (어두운 · 회색 배경 위에서 잘 보이게)")
    ap.add_argument("--knot", help="프레임마다 매듭 위치 파일 (한 줄에 '번호 x y', 시트 원본 픽셀) → knot = { {x, y}, ... } (머리띠 끈을 코드로 휘날릴 자리)")
    ap.add_argument("--scale", type=float,
                    help="원본 몇 px 를 1 px 로 (여러 시트를 같은 축척으로: 첫 시트에서 찍힌 값을 다음 시트에)")
    a = ap.parse_args()

    im = Image.open(a.src).convert("RGB")
    if a.crop:
        im = im.crop(tuple(a.crop))
    w0, h0 = im.size
    px = im.load()
    if a.whole:
        W, H = a.whole
        if not (0 < W <= 400 and 0 < H <= 300):
            sys.exit("--whole 은 400×300 까지")
        rows = whole(im, W, H, LEVELS[a.mode], a.atkinson)
        with open(a.out, "w", encoding="utf-8") as f:
            f.write("-- tools/png2sprite.py --whole 로 만듦 (%s, %dx%d)\n" % (a.src.split("/")[-1], W, H))
            f.write('return {\n  name = "%s",\n  frames = {\n    {\n' % a.name)
            f.write("".join('      "%s",\n' % r for r in rows))
            f.write("    },\n  },\n  foot = { %d },\n}\n" % (W // 2))
        print("한 장 %dx%d → %s" % (W, H, a.out))
        return
    out = outside_mask(px, w0, h0)
    boxes = find_boxes(out, w0, h0)
    if not boxes:
        sys.exit("캐릭터를 찾지 못함 (흰 바탕인지 확인)")
    tall = max(b[3] - b[1] + 1 for b in boxes)
    s = a.scale or tall / min(a.height, 300)
    levels = LEVELS[a.mode]
    if a.white is not None:
        levels = [(a.white, "o")] + [lv for lv in levels if lv[1] != "o" and lv[0] < a.white]
    if a.dark is not None:
        levels = [lv for lv in levels if lv[1] != "#" and lv[0] > a.dark]
        levels += [(a.dark, "%"), (0, "#")]
    frames = [convert(px, out, w0, b, s, levels, a.ink) for b in boxes]
    knot = None
    if a.knot:
        cx, cy = (a.crop[0], a.crop[1]) if a.crop else (0, 0)
        pts = {}
        for ln in open(a.knot, encoding="utf-8"):
            f = ln.split()
            if len(f) >= 3 and f[0].isdigit():
                pts[int(f[0])] = (float(f[1]) - cx, float(f[2]) - cy)
        pad = 1 if a.halo else 0
        knot = []
        for i, b in enumerate(boxes, 1):
            if i not in pts:
                sys.exit("%s: %d 번 프레임 매듭 위치가 없음" % (a.knot, i))
            x, y = pts[i]
            knot.append((round((x - b[0]) / s) + pad, round((y - b[1]) / s) + pad))
    if a.tidy:
        frames = [tidy(f) for f in frames]
    if a.halo:
        frames = [add_halo(f) for f in frames]
    if any(len(f[0]) > 400 or len(f) > 300 for f in frames):
        sys.exit("400×300 을 넘는 프레임이 있음 (--height 를 줄이거나 --crop)")

    # 기준 x = 몸통 가운데 (높이 45 ~ 70 % 줄의 불투명 점 평균). 발 평균으로 하면 다리를 벌린 프레임과
    # 모은 프레임에서 기준이 달라 걸을 때 몸이 앞뒤로 출렁인다.
    foot = []
    for fr in frames:
        h = len(fr)
        xs = [x for y in range(int(h * 0.45), max(int(h * 0.45) + 1, int(h * 0.70))) for x, ch in enumerate(fr[y]) if ch != "."]
        foot.append(round(sum(xs) / len(xs)) if xs else len(fr[0]) // 2)

    # 망점 위상 맞춤: 런타임은 회색 무늬 (Bayer 4×4) 를 스프라이트 왼쪽 위에 맞춰 찍는다. 프레임마다 왼쪽 위가
    # 몸에서 다른 거리에 있으면 장이 바뀔 때 무늬가 1 ~ 3 px 밀리고, 50 % 바둑판은 1 px 만 밀려도 흑백이 뒤집혀
    # 걸을 때 바지가 깜빡인다. 투명 여백을 덧대 기준 x · 오른쪽 끝 (뒤집을 때) · 높이를 4 의 배수에 맞춘다:
    # 그러면 몸 (기준점 · 발바닥) 에 대한 무늬 위상이 모든 장 · 양쪽 방향에서 같다.
    top = []                                   # 위에 덧댄 줄 수 (그림 위쪽을 기준으로 그릴 때 빼도록)
    for i, fr in enumerate(frames):
        fx = foot[i]
        pl = (-fx) % 4
        w = len(fr[0]) + pl
        pr = (-(w - 1 - (fx + pl))) % 4
        pt = (-len(fr)) % 4
        fr = ["." * pl + r + "." * pr for r in fr]
        frames[i] = ["." * len(fr[0])] * pt + fr
        foot[i] = fx + pl
        top.append(pt)
        if knot:
            knot[i] = (knot[i][0] + pl, knot[i][1] + pt)

    with open(a.out, "w", encoding="utf-8") as f:
        f.write("-- tools/png2sprite.py 로 만듦 (%s, 키 %d, %s)\n" % (a.src.split("/")[-1], a.height, a.mode))
        f.write('return {\n  name = "%s",\n  frames = {\n' % a.name)
        for i, fr in enumerate(frames, 1):
            f.write("    { -- %d (%dx%d)\n" % (i, len(fr[0]), len(fr)))
            f.write("".join('      "%s",\n' % r for r in fr))
            f.write("    },\n")
        f.write("  },\n  foot = { %s },\n" % ", ".join(str(v) for v in foot))
        if any(top):
            f.write("  top = { %s },\n" % ", ".join(str(v) for v in top))
        if knot:
            f.write("  knot = { %s },\n" % ", ".join("{ %d, %d }" % k for k in knot))
        f.write("}\n")
    print("%d 프레임, --scale %.3f 로 줄임 → %s" % (len(frames), s, a.out))


if __name__ == "__main__":
    main()
