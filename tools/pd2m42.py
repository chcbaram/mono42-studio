#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Playdate (Lua) 게임 소스 → MONO42 게임 폴더의 src/ · pd_art.lua.

    python3 tools/pd2m42.py PD_SOURCE_DIR GAME_DIR [--table NAME=1,2,3 ...]

하는 일
  1. *.lua 를 GAME_DIR/src/ 로 복사하며 Playdate 전용 문법을 표준 Lua 5.4 로 바꾼다:
     `a += b` → `a = a + (b)` (-= *= /= //= %= 도), `!=` → `~=`.
  2. .wav · .mid 를 같은 상대 경로로 복사한다 (게임은 "src/" 를 붙여 연다 — playdate.lua 가 함).
  3. 그림 표 images/NAME-table-W-H.png 를 칸마다 잘라 GAME_DIR/pd_art.lua 에 글자 스프라이트로 넣는다
     (검정 `#`, 흰색 `o`, 투명 `.`). `--table NAME=번호,…` 로 쓰는 칸만 고를 수 있다 (1 부터, 줄 우선).
     안 고르면 모두 (단 한 색으로만 된 빈 칸은 뺀다).
  4. pdxinfo → src/pdxinfo.lua (playdate.metadata).

GAME_DIR 의 main.lua · playdate.lua (호환 층) 는 손으로 둔다 (docs/11-playdate.md "시험 결과").
원본 라이선스가 재배포 · 수정을 허락하는지 먼저 확인한다.
PIL (Pillow) 이 필요하다.
"""
import argparse
import os
import re
import shutil
import sys

from PIL import Image

COMPOUND = re.compile(r"^(\s*)([A-Za-z_][\w.\[\]\"']*)\s*(\+|-|\*|//|/|%)=\s*(.+?)\s*$")


def split_comment(line):
    """줄을 (코드, 주석) 으로. 글자열 안의 -- 는 건드리지 않는다 (간단히 따옴표만 센다)."""
    q = None
    i = 0
    while i < len(line):
        ch = line[i]
        if q:
            if ch == "\\":
                i += 1
            elif ch == q:
                q = None
        elif ch in "\"'":
            q = ch
        elif line.startswith("--", i):
            return line[:i], line[i:]
        i += 1
    return line, ""


def convert_lua(text):
    out = []
    changed = 0
    for line in text.split("\n"):
        code, comment = split_comment(line)
        m = COMPOUND.match(code)
        if m:
            ind, lhs, op, rhs = m.groups()
            code = f"{ind}{lhs} = {lhs} {op} ({rhs})"
            changed += 1
        if "!=" in code:
            code = code.replace("!=", "~=")
            changed += 1
        out.append(code + (" " + comment if comment and m else comment))
    return "\n".join(out), changed


def tile_rows(im, x0, y0, w, h):
    rows = []
    for y in range(y0, y0 + h):
        r = []
        for x in range(x0, x0 + w):
            p = im.getpixel((x, y))
            if p[3] < 128:
                r.append(".")
            else:
                lum = 0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2]
                r.append("o" if lum >= 128 else "#")
        rows.append("".join(r))
    return rows


def convert_table(path, keep):
    m = re.search(r"-table-(\d+)-(\d+)\.png$", path)
    tw, th = int(m.group(1)), int(m.group(2))
    im = Image.open(path).convert("RGBA")
    cols, nrows = im.width // tw, im.height // th
    tiles = {}
    for i in range(cols * nrows):
        idx = i + 1
        if keep is not None and idx not in keep:
            continue
        rows = tile_rows(im, (i % cols) * tw, (i // cols) * th, tw, th)
        if keep is None and len(set("".join(rows))) <= 1:
            continue
        tiles[idx] = rows
    return tw, th, tiles


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("src")
    ap.add_argument("dst")
    ap.add_argument("--table", action="append", default=[], help="NAME=1,2,3 (쓰는 칸만)")
    a = ap.parse_args()

    keep = {}
    for t in a.table:
        name, ids = t.split("=", 1)
        keep[name] = {int(v) for v in ids.split(",") if v}

    out_src = os.path.join(a.dst, "src")
    os.makedirs(out_src, exist_ok=True)
    total = 0
    tables = []
    for root, _, files in os.walk(a.src):
        rel = os.path.relpath(root, a.src)
        for f in sorted(files):
            sp = os.path.join(root, f)
            dp = os.path.normpath(os.path.join(out_src, rel, f))
            if f.endswith(".lua"):
                os.makedirs(os.path.dirname(dp), exist_ok=True)
                text, n = convert_lua(open(sp, encoding="utf-8").read())
                open(dp, "w", encoding="utf-8").write(text)
                total += n
            elif f.endswith((".wav", ".mid")):
                os.makedirs(os.path.dirname(dp), exist_ok=True)
                shutil.copyfile(sp, dp)
            elif re.search(r"-table-\d+-\d+\.png$", f):
                tables.append(sp)
            elif f == "pdxinfo":
                meta = {}
                for line in open(sp, encoding="utf-8"):
                    if "=" in line:
                        k, v = line.rstrip("\n").split("=", 1)
                        meta[k.strip()] = v.strip()
                body = "".join(f"  {k} = {v!r},\n".replace("'", '"') for k, v in sorted(meta.items()))
                open(os.path.join(out_src, "pdxinfo.lua"), "w", encoding="utf-8").write(
                    "-- pdxinfo (pd2m42.py 가 만듦)\nreturn {\n" + body + "}\n")

    art = ["-- pd_art.lua — Playdate 그림 표 → 글자 스프라이트 (tools/pd2m42.py 가 만듦, 손으로 고치지 않음).",
           "-- 검정 #, 흰색 o, 투명 .  playdate.lua 가 처음 그릴 때 sprite() 로 등록한다.",
           "return {"]
    for p in sorted(tables):
        name = re.sub(r"-table-\d+-\d+\.png$", "", os.path.basename(p))
        tw, th, tiles = convert_table(p, keep.get(name))
        art.append(f'  ["{name}"] = {{ w = {tw}, h = {th}, tiles = {{')
        for idx, rows in sorted(tiles.items()):
            art.append(f"    [{idx}] = [[")
            art.extend(rows)
            art.append("]],")
        art.append("  } },")
        print(f"{name}: {len(tiles)} tiles {tw}x{th}", file=sys.stderr)
    art.append("}")
    open(os.path.join(a.dst, "pd_art.lua"), "w", encoding="utf-8").write("\n".join(art) + "\n")
    print(f"lua lines rewritten: {total}", file=sys.stderr)


if __name__ == "__main__":
    main()
