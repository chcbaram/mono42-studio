#!/usr/bin/env python3
"""기본 펌웨어에 넣을 게임 목록 (cart.json 의 "builtin": true).

펌웨어 빌드가 이것을 읽어 내장 게임 (자산 · 런처 목록) 을 만든다. 게임마다 기기에 필요한 파일만 고른다:
Lua · 표지 · 소리 같은 자료는 넣고, 설계서 (*.md) · 도구 (*.py) · 저장 (save.m42) · Studio 가 만드는 파일 · 숨은 파일은 뺀다.

  tools/builtin-games.py              # JSON: [{id, title, version, author, fps, entry, cover, files: [...]}, ...]
  tools/builtin-games.py --all        # builtin 이 아닌 게임도 (각 항목에 "builtin")
  tools/builtin-games.py --ids        # 이름만 한 줄씩
  tools/builtin-games.py --games DIR  # games 폴더 (기본: 이 저장소의 games/)

files 는 게임 폴더 기준 경로 (하위 폴더는 "/"), 정렬. entry 파일은 늘 들어 있다.
"""
import argparse
import json
import os
import sys

SKIP_NAMES = {"cart.json", "CLAUDE.md", ".mcp.json", "save.m42"}
SKIP_EXT = {".md", ".py"}


def game_files(d):
    out = []
    for root, dirs, files in os.walk(d):
        dirs[:] = sorted(x for x in dirs if not x.startswith(".") and x != "__pycache__")
        for f in files:
            if f.startswith(".") or f in SKIP_NAMES or os.path.splitext(f)[1].lower() in SKIP_EXT:
                continue
            out.append(os.path.relpath(os.path.join(root, f), d).replace(os.sep, "/"))
    return sorted(out)


def main():
    here = os.path.dirname(os.path.abspath(__file__))
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--games", default=os.path.join(here, "..", "games"))
    ap.add_argument("--all", action="store_true")
    ap.add_argument("--ids", action="store_true")
    a = ap.parse_args()

    games = []
    for name in sorted(os.listdir(a.games)):
        d = os.path.join(a.games, name)
        cart_path = os.path.join(d, "cart.json")
        if not os.path.isfile(cart_path):
            continue
        with open(cart_path, encoding="utf-8") as f:
            cart = json.load(f)
        builtin = bool(cart.get("builtin", False))
        if not builtin and not a.all:
            continue
        g = {
            "id": cart.get("id", name),
            "title": cart.get("title", name),
            "version": cart.get("version", "0.1.0"),
            "author": cart.get("author", ""),
            "fps": cart.get("fps", 27),
            "entry": cart.get("entry", "main.lua"),
            "cover": cart.get("cover", ""),
            "dir": name,
            "files": game_files(d),
        }
        if a.all:
            g["builtin"] = builtin
        if g["entry"] not in g["files"]:
            sys.exit(f"{name}: entry {g['entry']} 이 없다")
        games.append(g)

    if a.ids:
        for g in games:
            print(g["id"])
    else:
        json.dump(games, sys.stdout, ensure_ascii=False, indent=2)
        print()


if __name__ == "__main__":
    main()
