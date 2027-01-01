#!/usr/bin/env python3
"""모션 캡처 클립 (전달 파일의 clips.json) → clips.lua.

  python3 games/bball/mkclips.py <clips.json> <09_01.bvh>      (numpy 가 있어야 한다)

clips.json: 30 fps, 관절 19 개 × (x, y, z), 로컬 좌표 (엉덩이 경로가 원점, 앞 = +x, 왼쪽 = +y, 위 = +z), cm int16 LE base64.
09_01.bvh: CMU 데이터베이스의 달리기 (BVH 판, github.com/meshula/cmu-mocap 의 data/009) → run 클립 (공 없이 달리기, 한 주기 22 프레임).
그대로 옮기되 한 프레임을 글 한 조각 (114 바이트) 으로 두어, 게임이 string.unpack 한 번으로 꺼낸다.
"""
import base64
import json
import os
import sys

WRAP = 120


def lua_str(b64):
    """긴 글은 여러 줄로 (Lua 의 \\z 는 다음 줄 앞 빈칸을 건너뛴다)"""
    return '"' + "\\z\n  ".join(b64[i:i + WRAP] for i in range(0, len(b64), WRAP)) + '"'


def bvh_clip(path, keep, first, n, blend=5):
    """BVH 의 달리기 한 주기 → 클립. 크기 · 로컬 좌표는 전달 파일의 다른 클립과 같은 방법 (머리 관절 1.78 m, 엉덩이 경로가 원점)"""
    import numpy as np
    hier, motion = open(path).read().split("MOTION")
    tok, joints, stack, i = hier.split(), [], [], 0
    while i < len(tok):
        t = tok[i]
        if t in ("ROOT", "JOINT", "End"):
            name = joints[stack[-1]]["name"] + "_end" if t == "End" else tok[i + 1]
            joints.append({"name": name, "up": stack[-1] if stack else -1, "ch": []})
            i += 2
        elif t == "{":
            stack.append(len(joints) - 1)
            i += 1
        elif t == "}":
            stack.pop()
            i += 1
        elif t == "OFFSET":
            joints[-1]["off"] = np.array([float(v) for v in tok[i + 1:i + 4]])
            i += 4
        elif t == "CHANNELS":
            k = int(tok[i + 1])
            joints[-1]["ch"] = tok[i + 2:i + 2 + k]
            i += 2 + k
        else:
            i += 1
    rows = motion.strip().split("\n")
    step = round(1 / float(rows[1].split(":")[1]) / 30)
    data = [[float(v) for v in r.split()] for r in rows[2:] if r.strip()][::step]

    def rot(axis, deg):
        c, s = np.cos(np.radians(deg)), np.sin(np.radians(deg))
        return np.array({"X": [[1, 0, 0], [0, c, -s], [0, s, c]], "Y": [[c, 0, s], [0, 1, 0], [-s, 0, c]], "Z": [[c, -s, 0], [s, c, 0], [0, 0, 1]]}[axis])

    P = np.zeros((len(data), len(joints), 3))
    for f, row in enumerate(data):
        R, k = [], 0
        for j, jt in enumerate(joints):
            t, r = jt["off"].copy(), np.eye(3)
            for c in jt["ch"]:
                if c.endswith("position"):
                    t["XYZ".index(c[0])] = row[k] if jt["up"] < 0 else t["XYZ".index(c[0])] + row[k]
                else:
                    r = r @ rot(c[0], row[k])
                k += 1
            u = jt["up"]
            P[f, j] = t if u < 0 else P[f, u] + R[u] @ t
            R.append(r if u < 0 else R[u] @ r)
    names = [j["name"] for j in joints]
    P = P[:, [names.index(k) for k in keep]] * (1.78 / 24.4)
    P = np.stack([P[..., 0], -P[..., 2], P[..., 1]], -1)  # Y 위 → Z 위
    at = {k: i for i, k in enumerate(keep)}
    P[..., 2] -= np.percentile(np.minimum(P[:, at["LeftToeBase"], 2], P[:, at["RightToeBase"], 2]), 3) - 0.03

    def smooth(a, k=15):
        return np.convolve(np.pad(a, k // 2, mode="edge"), np.ones(k) / k, "valid")

    side = P[:, at["LeftUpLeg"], :2] - P[:, at["RightUpLeg"], :2]
    head = smooth(np.unwrap(np.arctan2(-side[:, 0], side[:, 1])))
    x0, y0 = smooth(P[:, 0, 0]), smooth(P[:, 0, 1])
    speed = np.hypot(np.gradient(x0), np.gradient(y0)) * 30
    x, y = P[..., 0] - x0[:, None], P[..., 1] - y0[:, None]
    c, s = np.cos(head)[:, None], np.sin(head)[:, None]
    L = np.stack([c * x + s * y, c * y - s * x, P[..., 2]], -1)[first:first + n]
    for i in range(blend):  # 끝을 첫 프레임 쪽으로 섞어 이음매를 없앤다
        a = (i + 1) / (blend + 1)
        L[n - blend + i] = L[n - blend + i] * (1 - a) + L[0] * a
    return {"n": n, "speed": float(np.median(speed[first:first + n])), "pose": base64.b64encode(np.round(L * 100).astype("<i2").tobytes()).decode()}


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    d = json.load(open(sys.argv[1]))
    d["clips"]["run"] = bvh_clip(sys.argv[2], d["joints"], 7, 22)
    nj = len(d["joints"])
    out = ["-- clips.lua — 모션 캡처 클립. mkclips.py 가 만든다 (직접 고치지 않음).",
           "-- 원본: CMU Graphics Lab Motion Capture Database (mocap.cs.cmu.edu), 06_02 · 06_06 · 06_08 · 06_14 · 124_05 · 09_01 (달리기).",
           "-- The data used in this project was obtained from mocap.cs.cmu.edu. The database was created with funding from NSF EIA-0196217.",
           "-- pose = 프레임마다 관절 %d 개 x, y, z (cm, int16 LE), ball = 프레임마다 공 x, y, z. base64." % nj,
           "return {", "fps = %d," % d["fps"],
           "joints = { " + ", ".join('"%s"' % j for j in d["joints"]) + " },"]
    total = 0
    for name, c in d["clips"].items():
        raw = base64.b64decode(c["pose"])
        assert len(raw) == c["n"] * nj * 6, name
        total += len(raw)
        head = "n = %d, speed = %.3f" % (c["n"], c["speed"])
        for k in ("rel", "gather"):
            if k in c:
                head += ", %s = %d" % (k, c[k])
        out.append("%s = { %s," % (name, head))
        if "ball" in c:
            assert len(base64.b64decode(c["ball"])) == c["n"] * 6, name
            out.append("  ball = %s," % lua_str(c["ball"]))
        out.append("  pose = %s }," % lua_str(c["pose"]))
    out.append("}")
    path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "clips.lua")
    open(path, "w").write("\n".join(out) + "\n")
    print("clips.lua", os.path.getsize(path), "bytes, pose", total, "bytes")


if __name__ == "__main__":
    main()
