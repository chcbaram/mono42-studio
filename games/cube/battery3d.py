#!/usr/bin/env python3
"""CUBE 배터리 셀 — 손 도트 배터리 (전달 문서의 12×18) 에 깊이를 붙인 입체 그림 + 반짝임 장면.

    python3 games/cube/battery3d.py            # art_battery.lua 를 다시 쓴다
    python3 games/cube/battery3d.py --show     # 터미널에 장면들을 찍어 본다

사선 투영: 앞면은 손 도트 그대로 (번개 · 충전 막대가 또렷), 뒤로 D px 깊이를 오른쪽 위로 붙인다.
윗면 밝은 회색 · 오른쪽 옆면 어두운 회색, 모서리 검정, + 단자도 작은 상자. 둘레 1 px 흰 테두리.
장면 0 = 기본, 1 ~ 4 = 앞면을 비스듬히 지나가는 반짝임 (게임이 가끔 돌린다).
"""
import sys

# 전달 문서 「배터리 셀 12×18」 의 몸통 (단자 두 줄 뺀 16 줄). # 검정, . 빈칸 → 흰색
FRONT = [
    ".##########.",
    "#..........#",
    "#.#........#",
    "#.#....##..#",
    "#.#...##...#",
    "#.#..##....#",
    "#...######.#",
    "#.....##...#",
    "#....##....#",
    "#...##.....#",
    "#..........#",
    "#.########.#",
    "#.########.#",
    "#.########.#",
    "#..........#",
    ".##########.",
]
D = 3                 # 깊이 (px)
NUB_X0, NUB_X1 = 4, 7  # 단자 (앞면 기준 열)
NUB_H = 2
GLINT = [1, 4, 7, 10]  # 반짝임 줄이 지나가는 자리 (앞면 열, 아래로 갈수록 왼쪽으로 기움)

FW, FH = len(FRONT[0]), len(FRONT)
W = FW + D + 2
H = FH + D + NUB_H + 2
OX, OY = 1, D + NUB_H + 1  # 앞면 왼쪽 위 자리


def base():
    g = [["." for _ in range(W)] for _ in range(H)]
    # 오른쪽 옆면 (어두움): 앞면 오른쪽 열을 i 만큼 오른쪽 위로
    for i in range(1, D + 1):
        for y in range(1, FH - 1):
            g[OY + y - i][OX + FW - 1 + i] = "%"
    # 윗면 (밝음)
    for i in range(1, D + 1):
        for x in range(1, FW - 1):
            g[OY - i][OX + x + i] = ":"
    # 단자: 윗면 가운데 (깊이 가운데) 에 작은 상자
    di = (D + 1) // 2
    for h in range(1, NUB_H + 1):
        for x in range(NUB_X0, NUB_X1 + 1):
            g[OY - di - h][OX + x + di] = "+" if x < NUB_X1 else "%"
    for x in range(NUB_X0, NUB_X1 + 1):
        g[OY - di - NUB_H - 1][OX + x + di + 0] = "#"
    for h in range(1, NUB_H + 1):
        g[OY - di - h][OX + NUB_X0 + di - 1] = "#"
        g[OY - di - h][OX + NUB_X1 + di + 1] = "#"
    # 앞면 (손 도트)
    for y, row in enumerate(FRONT):
        for x, ch in enumerate(row):
            if ch == "#":
                g[OY + y][OX + x] = "#"
            elif 0 < x < FW - 1 and 0 < y < FH - 1:
                g[OY + y][OX + x] = "o"
    # 모서리 선: 윗면 · 옆면의 바깥 테두리
    for i in range(1, D + 1):
        g[OY - i][OX + i] = "#"                      # 왼쪽 위 비스듬한 모서리
        g[OY + FH - 2 - i][OX + FW - 1 + i] = "#"    # 오른쪽 아래 비스듬한 모서리
        g[OY - i][OX + FW - 1 + i] = "#"             # 오른쪽 위 모서리 (윗면과 옆면 사이)
    for x in range(1, FW - 1):
        g[OY - D][OX + x + D] = "#"                  # 윗면 뒤 모서리
    for y in range(1, FH - 1):
        g[OY + y - D][OX + FW - 1 + D] = "#"         # 옆면 뒤 모서리
    g[OY][OX + FW - 1] = "#"                         # 앞면 오른쪽 위 둥근 모서리와 옆면을 잇는다
    return g


def halo(g):
    out = [row[:] for row in g]
    for y in range(H):
        for x in range(W):
            if g[y][x] == "." and any(0 <= x + a < W and 0 <= y + b < H and g[y + b][x + a] != "."
                                      for a in (-1, 0, 1) for b in (-1, 0, 1)):
                out[y][x] = "o"
    return out


def glint(g, c):
    """앞면 흰 칸 위로 비스듬한 회색 줄 (위 오른쪽 → 아래 왼쪽) 두 줄."""
    out = [row[:] for row in g]
    for y in range(1, FH - 1):
        for k, ch in ((0, ":"), (1, ":")):
            x = c + k - y // 3
            if 0 < x < FW - 1 and out[OY + y][OX + x] == "o":
                out[OY + y][OX + x] = ch
    return out


def main():
    g = base()
    frames = [halo(g)] + [halo(glint(g, c + 4)) for c in GLINT]
    rows = [["".join(r) for r in f] for f in frames]
    keep = [y for y in range(H) if any(set(f[y]) != {"."} for f in rows)]
    rows = [[f[y] for y in range(keep[0], keep[-1] + 1)] for f in rows]
    if "--show" in sys.argv:
        for y in range(len(rows[0])):
            print("  ".join(f[y] for f in rows))
        return
    lines = ["-- art_battery.lua — 배터리 셀: 손 도트 앞면 + 깊이 (battery3d.py 가 만든다. 손으로 고쳐도 된다)",
             "-- 장면 1 = 기본, 2 ~ 5 = 반짝임. 글자: # 검정 · o 흰색 · : + % 회색 25 · 50 · 75 % · . 투명", "return {"]
    for f in rows:
        lines.append("  {")
        lines += ['    "%s",' % r for r in f]
        lines.append("  },")
    lines.append("}")
    path = __file__.rsplit("/", 1)[0] + "/art_battery.lua"
    open(path, "w").write("\n".join(lines) + "\n")
    print("wrote", path, "%d frames %dx%d" % (len(rows), W, len(rows[0])))


if __name__ == "__main__":
    main()
