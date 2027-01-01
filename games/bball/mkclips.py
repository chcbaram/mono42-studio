#!/usr/bin/env python3
"""모션 캡처 클립 (전달 파일의 clips.json) → clips.lua.

  python3 games/bball/mkclips.py <clips.json>

clips.json: 30 fps, 관절 19 개 × (x, y, z), 로컬 좌표 (엉덩이 경로가 원점, 앞 = +x, 왼쪽 = +y, 위 = +z), cm int16 LE base64.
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


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    d = json.load(open(sys.argv[1]))
    nj = len(d["joints"])
    out = ["-- clips.lua — 모션 캡처 클립. mkclips.py 가 만든다 (직접 고치지 않음).",
           "-- 원본: CMU Graphics Lab Motion Capture Database (mocap.cs.cmu.edu), 06_02 · 06_06 · 06_08 · 06_14 · 124_05.",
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
