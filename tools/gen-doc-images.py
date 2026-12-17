#!/usr/bin/env python3
"""docs/images/*.svg 블록도를 만든다 (손으로 좌표를 고치기 쉽게 코드로).

    python3 tools/gen-doc-images.py        # docs/images/ 에 다시 쓴다

그림을 바꾸면 이 파일을 고치고 다시 돌린다 (SVG 를 직접 고치지 않는다).
"""
from pathlib import Path
from xml.sax.saxutils import escape

OUT = Path(__file__).resolve().parent.parent / "docs" / "images"

FONT = "'Apple SD Gothic Neo','Noto Sans KR','Malgun Gothic',sans-serif"
MONO = "Menlo,Consolas,'D2Coding',monospace"

# 색: (바탕, 테두리)
PC = ("#EEF4FB", "#4A78B0")
DEV = ("#FFF6D6", "#C9A227")
RT = ("#EAF6EC", "#3C8D50")
GRAY = ("#F4F4F4", "#8A8A8A")
SAVE = ("#FCEBEF", "#B04A6A")
ERR = ("#FDECEC", "#C0392B")
MAP = ("#EEEAF8", "#6A5AA8")
INK, SUB = "#222", "#555"


class Svg:
    def __init__(self, w, h, title):
        self.w, self.h = w, h
        self.parts = [
            f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">',
            f"<title>{escape(title)}</title>",
            "<defs>"
            '<marker id="a" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse">'
            f'<path d="M0,0 L10,5 L0,10 z" fill="{SUB}"/></marker>'
            "</defs>",
            f'<rect width="{w}" height="{h}" fill="#FFFFFF"/>',
        ]

    def text(self, x, y, s, size=13, color=INK, bold=False, anchor="start", mono=False, rotate=0):
        fam = MONO if mono else FONT
        w = ' font-weight="bold"' if bold else ""
        t = f' transform="rotate({rotate} {x} {y})"' if rotate else ""
        self.parts.append(
            f'<text x="{x}" y="{y}" font-family="{fam}" font-size="{size}" fill="{color}"{w} '
            f'text-anchor="{anchor}"{t}>{escape(s)}</text>'
        )

    def box(self, x, y, w, h, color, title=None, lines=(), r=8, dash=False, title_size=14, center=True, mono_lines=False):
        fill, stroke = color
        d = ' stroke-dasharray="6 4"' if dash else ""
        self.parts.append(
            f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}" fill="{fill}" stroke="{stroke}" stroke-width="1.6"{d}/>'
        )
        n = (1 if title else 0) + len(lines)
        line_h = 17
        ty = y + h / 2 - (n - 1) * line_h / 2 + 5
        cx, anchor = (x + w / 2, "middle") if center else (x + 12, "start")
        if title:
            self.text(cx, ty, title, title_size, INK, True, anchor)
            ty += line_h + 1
        for s in lines:
            self.text(cx, ty, s, 12, SUB, False, anchor, mono_lines)
            ty += line_h

    def frame(self, x, y, w, h, color, title):
        """큰 묶음 (제목은 왼쪽 위)."""
        fill, stroke = color
        self.parts.append(
            f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="12" fill="{fill}" stroke="{stroke}" stroke-width="2"/>'
        )
        self.text(x + 16, y + 26, title, 15, stroke, True)

    def arrow(self, pts, label=None, at=None, both=False, dash=False, anchor="middle"):
        d = "M" + " L".join(f"{x},{y}" for x, y in pts)
        start = ' marker-start="url(#a)"' if both else ""
        da = ' stroke-dasharray="6 4"' if dash else ""
        self.parts.append(
            f'<path d="{d}" fill="none" stroke="{SUB}" stroke-width="1.6" marker-end="url(#a)"{start}{da}/>'
        )
        if label:
            lx, ly = at if at else ((pts[0][0] + pts[-1][0]) / 2 + 6, (pts[0][1] + pts[-1][1]) / 2)
            self.text(lx, ly, label, 11.5, SUB, anchor=anchor)

    def save(self, name):
        OUT.mkdir(parents=True, exist_ok=True)
        (OUT / name).write_text("\n".join(self.parts + ["</svg>", ""]), encoding="utf-8")
        print("wrote", OUT / name)


def overview():
    s = Svg(980, 520, "MONO42 전체 구조")
    # PC
    s.frame(20, 20, 600, 350, PC, "PC — MONO42 Studio (Rust · egui)")
    s.box(40, 80, 170, 56, PC, "편집기", ["찾기 · 문법 색 · ⌘S"])
    s.box(40, 160, 170, 56, PC, "터미널 · Claude Code", ["AI 가 파일을 고친다"])
    s.box(40, 240, 170, 56, PC, "MCP 서버", ["sim_run · sim_explore"])
    s.box(250, 80, 150, 180, GRAY, "프로젝트 폴더",
          ["cart.json", "design.md", "main.lua", "story.lua", "save.m42"], mono_lines=True)
    s.box(440, 80, 160, 90, PC, "시뮬레이터", ["sim.rs · 27 fps", "화면 · 버튼 · STATS"])
    s.box(440, 210, 160, 80, RT, "runtime-sys", ["C 런타임 + Lua", "정적 링크 (cc)"])
    s.arrow([(210, 108), (250, 108)])
    s.arrow([(210, 188), (250, 188)])
    s.arrow([(400, 125), (440, 125)], "바뀌면", at=(420, 118), anchor="middle")
    s.arrow([(520, 170), (520, 210)], both=True)
    s.arrow([(125, 296), (125, 330), (470, 330), (470, 290)], "창 없이 돌려 보기 (같은 런타임, 빈 저장)", at=(140, 348), anchor="start")
    # 기기
    s.frame(660, 20, 300, 350, DEV, "기기 — MONO42 (RP2350B)")
    s.box(680, 70, 260, 60, DEV, "microSD  /games/<id>/", ["cart.json · *.lua · save.m42"])
    s.box(680, 152, 260, 44, DEV, "런처", ["GAMES 목록에서 고르기"])
    s.box(680, 214, 260, 56, DEV, "Lua 카트 실행기 (m42_game.c)", ["버튼 → 프레임 → RLCD 화면"])
    s.box(680, 290, 260, 50, RT, "runtime", ["PC 와 같은 C 소스"])
    s.arrow([(810, 196), (810, 214)])
    s.arrow([(810, 270), (810, 290)])
    s.arrow([(940, 315), (952, 315), (952, 100), (940, 100)], both=True)
    s.text(970, 208, "읽기 · 저장", 11.5, SUB, anchor="middle", rotate=90)
    # 보내기 (예정)
    s.arrow([(325, 80), (325, 62), (650, 62), (650, 96), (680, 96)], "USB 로 보내기 (예정)", at=(470, 56), dash=True)
    # 런타임 소스 한 벌
    s.box(220, 420, 640, 74, RT, "runtime/ — 게임 런타임 소스 한 벌 (C + Lua 5.4)",
          ["m42_ lua · fb · font · spr · btn · io · snd · log · map · ui · save  (.c)"])
    s.arrow([(560, 420), (560, 290)], "cargo 빌드", at=(568, 400), anchor="start")
    s.arrow([(800, 420), (800, 340)], "펌웨어 빌드 (폴더째)", at=(808, 400), anchor="start")
    s.save("overview.svg")


def runtime_simple():
    """런타임 계층을 한눈에: 게임 → 런타임 (기기 · PC 공통) → 호스트 둘 → 장치."""
    s = Svg(760, 470, "MONO42 런타임 계층 (간단히)")
    s.box(20, 20, 720, 60, GRAY, "게임 카트 (Lua)", ["main.lua · story.lua · art.lua …    init() · update() · draw()"])
    s.arrow([(380, 80), (380, 112)], "Lua API (cls · text · btn · snd · ui · save …)", at=(392, 101), anchor="start")
    s.frame(20, 112, 720, 120, RT, "MONO42 런타임  runtime/ (C + Lua 5.4)")
    chips = ["Lua VM", "화면 · 글자", "입력", "소리", "맵 · 대화창", "저장"]
    cw = 106
    for i, t in enumerate(chips):
        s.box(36 + i * (cw + 10), 150, cw, 40, ("#FFFFFF", RT[1]), t, title_size=12.5, r=6)
    s.text(380, 218, "기기와 PC 가 같은 C 소스 한 벌 — 하드웨어 · OS 코드가 없다", 12, SUB, anchor="middle")
    s.arrow([(195, 232), (195, 270)], both=True)
    s.arrow([(565, 232), (565, 270)], both=True)
    s.text(380, 256, "m42_*() — 프레임 · 화면 · 입력 · 소리 · 파일", 11.5, SUB, anchor="middle")
    s.box(20, 270, 350, 70, DEV, "기기 펌웨어", ["RP2350 · m42_game.c"])
    s.box(390, 270, 350, 70, PC, "PC 시뮬레이터", ["Studio · runtime-sys · sim.rs"])
    s.arrow([(195, 340), (195, 372)], both=True)
    s.arrow([(565, 340), (565, 372)], both=True)
    s.box(20, 372, 350, 78, GRAY, "기기 장치", ["LCD 400×300 · 버튼 · 터치", "스피커 · 진동 · IMU · SD"])
    s.box(390, 372, 350, 78, GRAY, "PC", ["창 · 키보드 · 마우스", "스피커 · 프로젝트 폴더"])
    s.save("runtime-simple.svg")


def runtime_stack():
    """02 문서 "계층" 의 층 표: 층 이름 | 하는 일, 층 사이에 주고받는 것."""
    s = Svg(780, 520, "MONO42 런타임 층과 주고받는 것")
    lw, rx, rw = 170, 210, 550

    def row(y, h, color, name, sub, lines):
        s.box(20, y, lw, h, color, name, [sub] if sub else [], title_size=13.5, mono_lines=True)
        s.box(rx, y, rw, h, ("#FFFFFF", color[1]), None, lines, center=False)

    def link(y, label):
        s.arrow([(105, y), (105, y + 34)])
        s.text(120, y + 22, label, 12, SUB)

    row(20, 56, GRAY, "게임 스크립트", "main.lua …", ["전역 함수 init() · update() · draw() 를 정의한다", "story.lua · art.lua 등은 require 로"])
    link(76, "Lua API — cls · text · spr · btn · touch · tilt · vibrate · snd · map · ui · save (아래 표)")
    row(110, 56, RT, "m42_lua.c", "Lua 5.4 VM", ["API 바인딩 · Lua 힙 한도 256 KB", "프레임당 명령 수 세기 (끝없는 반복 막기) · io / os 없음"])
    link(166, "C 함수 호출")
    # 엔진: 모듈 칩 두 줄
    s.box(20, 200, lw, 120, RT, "엔진 (C)", ["하드웨어를 모른다"], title_size=13.5)
    s.box(rx, 200, rw, 120, ("#FFFFFF", RT[1]), None, [])
    mods = [
        ("m42_fb", "화면 1비트"), ("m42_font", "글꼴 · 한글"), ("m42_spr", "스프라이트"), ("m42_btn", "버튼 · 터치"),
        ("m42_log", "기록"), ("m42_map", "타일 맵"), ("m42_ui", "대화창 · 메뉴"), ("m42_save", "저장"),
        ("m42_snd", "소리"), ("m42_io", "진동·기울기·시각"),
    ]
    mw = 98
    for i, (t, d) in enumerate(mods):
        r_, c = divmod(i, 5)
        c_ = MAP if t in ("m42_map", "m42_ui") else SAVE if t == "m42_save" else RT
        s.box(rx + 12 + c * (mw + 8), 212 + r_ * 54, mw, 46, c_, t, [d], title_size=12, r=6)
    s.arrow([(105, 320), (105, 372)], both=True)
    s.text(120, 338, "호스트가 넣는 것: 버튼 · 터치 · 기울기 · 시각 · 파일 읽기 (require · 저장 · 음성)", 12, SUB)
    s.text(120, 358, "호스트가 꺼내는 것: 프레임버퍼 · 소리 샘플 · 진동 세기 · 기록 · 저장 쓰기", 12, SUB)
    s.box(20, 372, lw, 128, DEV, "호스트", ["하드웨어 · OS"], title_size=13.5)
    s.box(rx, 372, 268, 128, DEV, "기기 펌웨어", ["m42_game.c (04 문서)", "LCD · 버튼 · 터치 · IMU", "I2S 스피커 · 진동 모터 · SD"])
    s.box(rx + 282, 372, 268, 128, PC, "PC 시뮬레이터", ["crates/app/src/sim.rs", "창 · 키보드 · 마우스", "스피커 (cpal) · 프로젝트 폴더"])
    s.save("runtime-stack.svg")


# Lua API 한눈에 (공유용): (묶음, 색, 대표 함수, 설명 두 줄). 모든 함수가 아니라 주요 기능만 — 전체는 02 문서 표.
API_GROUPS = [
    ("그리기", RT, "cls  pset  line  rect  circ  gray", ["400×300 1비트 화면", "회색 17단계 (디더)"]),
    ("글자", RT, "text  text_width  font", ["한글 16×16 · 영문 8×16", "글꼴 3종 · 배율 · 테두리 · 줄바꿈"]),
    ("스프라이트", RT, "sprite  spr", ["글자 격자로 그리는 그림", "뒤집기 · 정수 배 · 회색"]),
    ("버튼", PC, "btn  btnp", ["방향키 · A · B · START · SELECT", "누르고 있음 / 막 눌림"]),
    ("터치", PC, "touch  touchp  touchr", ["LCD 터치 한 점 (x, y)", "닿음 · 톡 · 뗌"]),
    ("진동 · 기울기", PC, "vibrate  tilt", ["진동 모터 (ms · 무늬 · 세기)", "IMU 기울기 (g)"]),
    ("소리", DEV, "snd.play  snd.note_on  snd.midi", ["음표 글 · 악기 12 가지 · 8 음 동시", "WAV 음성 (대사) · MIDI 파일"]),
    ("타일 맵", MAP, "map.new  m:draw  m:hit", ["글자 한 칸 = 타일 한 칸", "그리기 · 충돌 · 찾기"]),
    ("대화창 · 메뉴", MAP, "ui.dialog  ui.menu  ui.ask  ui.run", ["초상화 대화 · 고르기", "차례대로 쓰는 이벤트 (코루틴)"]),
    ("저장", SAVE, "save.set  save.get", ["기기를 꺼도 남는다 (16 KB)", "수 · 글 · 표"]),
    ("시간 · 난수", GRAY, "time  fps  date  rnd", ["27 fps 프레임 · 현지 시각", "같은 입력 → 같은 결과"]),
    ("모듈 · 기록", GRAY, "require  log  print", ["파일 나누기 (story.lua …)", "Studio 콘솔 · 시험 출력"]),
]


def api_overview():
    s = Svg(960, 590, "MONO42 Lua API 한눈에")
    s.text(24, 38, "MONO42 Lua API", 22, INK, True)
    s.text(206, 38, "— 게임은 Lua 로, 아래 함수만 부르면 기기와 시뮬레이터에서 똑같이 돈다", 13, SUB)
    # 생명주기 줄
    flow = [("init()", "불러올 때 한 번"), ("update()", "27 fps · 입력 · 움직임"), ("draw()", "화면 그리기")]
    for i, (f, d) in enumerate(flow):
        x = 24 + i * 210
        s.box(x, 56, 180, 46, GRAY, f, [d], title_size=13.5, r=6)
        if i:
            s.arrow([(x - 30, 79), (x - 2, 79)])
    s.arrow([(24 + 2 * 210 + 180, 79), (24 + 2 * 210 + 214, 79), (24 + 2 * 210 + 214, 112), (24 + 210 + 90, 112), (24 + 210 + 90, 103)])
    s.text(700, 74, "색: 0 흰색 · 1 검정 · gray(n)", 12, SUB)
    s.text(700, 94, "좌표: 화면 픽셀 (0,0 = 왼쪽 위)", 12, SUB)
    cw, ch, gx, gy = 296, 102, 12, 12
    for i, (name, color, funcs, desc) in enumerate(API_GROUPS):
        r, c = divmod(i, 3)
        x, y = 24 + c * (cw + gx), 128 + r * (ch + gy)
        fill, stroke = color
        s.parts.append(
            f'<rect x="{x}" y="{y}" width="{cw}" height="{ch}" rx="8" fill="#FFFFFF" stroke="{stroke}" stroke-width="1.6"/>'
        )
        s.parts.append(f'<path d="M{x},{y + 30} L{x},{y + 8} Q{x},{y} {x + 8},{y} L{x + cw - 8},{y} Q{x + cw},{y} {x + cw},{y + 8} L{x + cw},{y + 30} Z" fill="{fill}" stroke="{stroke}" stroke-width="1.6"/>')
        s.text(x + 12, y + 21, name, 14, INK, True)
        ink = {GRAY[1]: "#4A4A4A", DEV[1]: "#8A6A00"}.get(stroke, stroke)  # 흐린 테두리 색은 글자에서 진하게
        s.text(x + 12, y + 52, funcs, 12.5, ink, True, mono=True)
        for k, d in enumerate(desc):
            s.text(x + 12, y + 74 + k * 17, d, 12, SUB)
    s.save("api-overview.svg")


def studio_layout():
    """Studio 화면 구역 (앱처럼 어두운 바탕, 번호 = 03 문서 표)."""
    BG, PANEL, HEAD, LINE, FG, DIM, ACC = "#1E1E1E", "#181818", "#2C2C2E", "#343434", "#CCCCCC", "#808080", "#64B4E6"
    s = Svg(920, 540, "MONO42 Studio 화면 구역")
    P = s.parts

    def rect(x, y, w, h, fill, stroke=None, r=0):
        st = f' stroke="{stroke}" stroke-width="1"' if stroke else ""
        P.append(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}" fill="{fill}"{st}/>')

    def t(x, y, txt, color=FG, size=12, bold=False, mono=True, anchor="start"):
        s.text(x, y, txt, size, color, bold, anchor, mono)

    def section(x, y, w, title):
        rect(x, y, w, 22, HEAD)
        rect(x, y, 3, 22, ACC)
        t(x + 10, y + 15, title, "#E0E0E0", 11.5)

    def badge(x, y, n):
        P.append(f'<circle cx="{x}" cy="{y}" r="11" fill="#E8A33D"/>')
        t(x, y + 4.5, str(n), "#1E1E1E", 12.5, True, False, "middle")

    rect(0, 0, 920, 540, BG)
    # ① 메뉴 막대
    rect(0, 0, 920, 30, PANEL)
    t(14, 20, "File   Edit   Project   Run   Device   AI   View   Help", FG, 12.5)
    badge(470, 15, 1)
    # ② 왼쪽 패널
    rect(0, 31, 200, 476, PANEL)
    section(8, 40, 186, "PROJECT")
    for i, (k, v) in enumerate([("NAME", "바람의 펌웨어 수련기"), ("FOLDER", "…/games/baram"), ("TEMPLATE", "rpg")]):
        t(16, 80 + i * 20, k, DIM, 10.5)
        t(84, 80 + i * 20, v, FG, 10.5, mono=(k != "NAME"))
    section(8, 138, 186, "FILES")
    files = [("art.lua", "#64B4E6"), ("cart.json", "#DCBE64"), ("design.md", "#78D7D7"), ("main.lua", "#64B4E6"),
             ("rpg.lua", "#64B4E6"), ("save.m42", DIM), ("story.lua", "#64B4E6")]
    for i, (f, c) in enumerate(files):
        y = 170 + i * 21
        if f == "main.lua":
            rect(8, y - 14, 186, 20, "#264F78")
        P.append(f'<rect x="18" y="{y - 10}" width="9" height="12" fill="none" stroke="{c}" stroke-width="1"/>')
        t(34, y, f, FG if c != DIM else DIM, 11)
    y = 170 + 7 * 21
    t(10, y, "›", DIM, 12)
    P.append(f'<rect x="18" y="{y - 10}" width="13" height="10" rx="1.5" fill="#DCBE64"/>')
    t(38, y, "v", FG, 11)
    t(186, y, "100", DIM, 11, anchor="end")
    section(8, 340, 186, "ASSETS")
    section(8, 390, 186, "CHECK")
    badge(186, 52, 2)
    # ③ 편집기
    rect(206, 31, 420, 330, BG)
    section(214, 40, 404, "EDITOR — MAIN.LUA")
    code = [("-- main.lua — RPG 킷으로 만든 게임.", "#6A9955"), ("local rpg = require(\"rpg\")", FG),
            ("rpg.start(require(\"story\"), require(\"art\"))", FG)]
    for i, (c, col) in enumerate(code):
        t(222, 82 + i * 19, str(i + 1), DIM, 11)
        t(246, 82 + i * 19, c, col, 11)
    badge(608, 52, 3)
    # ④ 콘솔
    section(214, 370, 404, "CONSOLE")
    t(222, 410, "── load main.lua ──", DIM, 11)
    t(222, 430, "ERROR main.lua:12: …  (빨강, 누르면 그 줄로)", "#F06E6E", 11)
    badge(608, 382, 4)
    # ⑤ 시뮬레이터
    rect(632, 31, 288, 476, PANEL)
    section(640, 40, 272, "SIMULATOR")
    P.append('<rect x="664" y="72" width="224" height="200" rx="14" fill="#F2DE5A" stroke="#C9B23A"/>')
    rect(680, 84, 192, 108, "#202020", r=6)
    rect(690, 92, 172, 92, "#BFC0A8")
    t(776, 132, "400×300 화면", "#333", 11, mono=False, anchor="middle")
    t(776, 150, "(마우스 = 터치)", "#555", 10, mono=False, anchor="middle")
    rect(694, 214, 34, 12, "#3A3A3A", r=2)
    rect(705, 203, 12, 34, "#3A3A3A", r=2)
    P.append('<circle cx="826" cy="222" r="10" fill="#9C3662"/><circle cx="852" cy="216" r="10" fill="#9C3662"/>')
    rect(752, 250, 22, 7, "#777", r=3)
    rect(780, 250, 22, 7, "#777", r=3)
    badge(902, 52, 5)
    # ⑥ STATS
    section(640, 290, 272, "STATS")
    stats = [("FRAME", "1234"), ("TOUCH", "--"), ("TILT", "◎ x +0.00"), ("VIBRATE", "--"), ("BUTTONS", "a"),
             ("LUA HEAP", "176 / 256 KB"), ("LUA OPS", "avg 2k  max 9k"), ("SAVE", "0.2 / 16 KB")]
    for i, (k, v) in enumerate(stats):
        t(650, 330 + i * 21, k, DIM, 10.5)
        t(730, 330 + i * 21, v, FG, 10.5)
    badge(902, 302, 6)
    # ⑦ 상태 줄
    rect(0, 508, 920, 32, PANEL)
    t(14, 529, "○ DEVICE none │ SD -- │ SIM 27 fps │ LUA 177 KB │ ● MCP .mcp.json", FG, 11.5)
    t(906, 529, "F5 run  F8 pause  F10 step  ⌘S save", DIM, 11.5, anchor="end")
    badge(560, 524, 7)
    s.save("studio-layout.svg")


def sim_flow():
    """Studio 시뮬레이터 실행 흐름: F5 로 한 번 불러오기 + 화면 갱신마다 프레임 반복."""
    s = Svg(900, 470, "Studio 시뮬레이터 실행 흐름")
    s.text(20, 26, "F5 — 한 번", 13, SUB, True)
    s.box(20, 38, 170, 58, GRAY, "편집기", ["main.lua (저장 안 해도)"])
    s.box(250, 38, 170, 58, PC, "Sim::load", ["프로젝트 파일 묶음"])
    s.box(480, 38, 400, 58, RT, "m42_vm_load", ["스프라이트 · 기록 · 난수 초기화 → init()"])
    s.arrow([(190, 67), (250, 67)], "F5", at=(220, 60))
    s.arrow([(420, 67), (480, 67)])
    s.frame(10, 124, 880, 336, ("#FAFAFA", "#9A9A9A"), "화면 갱신마다 (되풀이)")
    s.arrow([(680, 96), (680, 168)], "init 뒤 첫 프레임", at=(690, 140), anchor="start", dash=True)
    s.box(30, 168, 170, 64, PC, "egui 화면 갱신", ["창이 다시 그릴 때마다"])
    s.box(250, 168, 200, 64, PC, "Sim::tick", ["지난 시간만큼 27 fps 프레임", "(한 번에 최대 3)"])
    s.arrow([(200, 200), (250, 200)])
    s.box(500, 168, 370, 64, ("#FFFFFF", PC[1]), "입력 넣기", [
        "버튼 = 키보드 · 본체 마우스 / 터치 = 화면 마우스", "기울기 = STATS 의 TILT 패드"])
    s.arrow([(450, 200), (500, 200)])
    s.box(500, 254, 370, 52, RT, "m42_vm_frame", ["update() → draw()"])
    s.arrow([(685, 232), (685, 254)])
    outs = [
        ("화면", ["프레임버퍼 → 텍스처", "정수 배 · NEAREST"]),
        ("소리", ["m42_snd_mix", "→ 스피커 (cpal)"]),
        ("진동", ["m42_vibe()", "→ 본체가 떨림"]),
        ("기록", ["log · print · 오류", "→ CONSOLE"]),
    ]
    ow = 200
    for i, (t, ls) in enumerate(outs):
        x = 30 + i * (ow + 13.3)
        s.box(x, 350, ow, 72, DEV, t, ls, title_size=13)
    xs = [30 + i * (ow + 13.3) + ow / 2 for i in range(4)]
    s.parts.append(f'<path d="M685,306 L685,328 M{xs[0]},328 L{xs[-1]},328" fill="none" stroke="{SUB}" stroke-width="1.6"/>')
    for x in xs:
        s.arrow([(x, 328), (x, 350)])
    s.arrow([(30, 400), (18, 400), (18, 200), (30, 200)], dash=True)
    s.text(26, 446, "오류가 나면 시뮬레이터 아래에 첫 줄을 빨갛게, 전체는 콘솔에 — 고치고 F5", 12, SUB)
    s.save("sim-flow.svg")


def runtime():
    s = Svg(960, 680, "MONO42 게임 런타임 계층")
    s.box(20, 20, 920, 64, GRAY, "게임 카트 (Lua)", ["main.lua · story.lua …   전역 함수 init() · update() · draw()"])
    # API 묶음 (두 줄)
    s.frame(20, 110, 920, 190, RT, "Lua API (m42_lua.c 가 등록)")
    groups = [
        ("그리기", "cls pset line rect", "circ gray", RT),
        ("글자", "text font", "text_width", RT),
        ("스프라이트", "sprite spr", "", RT),
        ("입력", "btn btnp", "", RT),
        ("시간 · 난수", "time frame date rnd", "", RT),
        ("기록 · 모듈", "log print", "require", RT),
        ("타일 맵", "map.new", "m:draw m:hit …", MAP),
        ("대화창 · 메뉴", "ui.dialog ui.menu", "ui.ask ui.run", MAP),
        ("저장", "save.set", "save.get", SAVE),
    ]
    gw = 172
    for i, (t, a, b, c) in enumerate(groups):
        row, col = divmod(i, 5)
        x = 34 + col * (gw + 6)
        s.box(x, 144 + row * 76, gw, 66, c, t, [l for l in (a, b) if l], title_size=13, mono_lines=True)
    s.box(20, 326, 920, 60, RT, "m42_lua.c — Lua 5.4 VM",
          ["API 바인딩 · Lua 힙 한도 256 KB · 프레임당 명령 수 한도 (끝없는 반복 막기) · io / os 없음"])
    # 엔진
    mods = [
        ("m42_fb.c", "화면 1비트", "도형 · 회색", RT),
        ("m42_font.c", "글꼴 · 한글", "", RT),
        ("m42_spr.c", "스프라이트", "", RT),
        ("m42_btn.c", "버튼 · 난수", "", RT),
        ("m42_log.c", "기록 64줄", "", RT),
        ("m42_map.c", "타일 맵", "충돌", MAP),
        ("m42_ui.c", "대화창 · 메뉴", "ui.run", MAP),
        ("m42_save.c", "save.m42", "16 KB", SAVE),
    ]
    mw = 108
    for i, (t, a, b, c) in enumerate(mods):
        x = 20 + i * (mw + 8.857)
        s.box(x, 414, mw, 76, c, t, [l for l in (a, b) if l], title_size=12.5)
    s.arrow([(480, 84), (480, 110)])
    s.arrow([(480, 300), (480, 326)])
    s.arrow([(480, 386), (480, 414)])
    s.text(490, 406, "엔진 (C)", 11.5, SUB)
    # 호스트
    s.frame(20, 556, 920, 108, DEV, "호스트 — 기기 m42_game.c  /  PC sim.rs (runtime-sys)")
    cx = lambda i: 20 + i * (mw + 8.857) + mw / 2
    s.arrow([(cx(0), 556), (cx(0), 490)], "화면 m42_fb()", at=(cx(0) + 6, 526), anchor="start")
    s.arrow([(cx(3), 556), (cx(3), 490)], "버튼 m42_btn_set()", at=(cx(3) + 6, 526), anchor="start")
    s.arrow([(cx(4), 490), (cx(4), 556)], "기록 m42_log_pop()", at=(cx(4) + 6, 546), anchor="start")
    s.arrow([(cx(7), 490), (cx(7), 556)], "reader · writer", at=(cx(7) - 6, 516), both=True, anchor="end")
    s.text(40, 620, "m42_vm_load() → init()    매 프레임 m42_vm_frame() → update() · draw()    m42_vm_close()", 12.5, INK, mono=True)
    s.text(40, 644, "화면 · 버튼 · 파일은 호스트가 맡는다 → runtime/ 에는 하드웨어 · OS 코드가 없다", 12, SUB)
    s.save("runtime.svg")


def files():
    s = Svg(980, 470, "게임 파일은 이렇게 저장된다")
    s.frame(20, 20, 560, 430, GRAY, "PC 프로젝트 폴더  robo-star/")
    rows = [
        ("cart.json", "이름 · 판 · fps · 첫 파일(entry)", "사람 · Studio", RT),
        ("main.lua", "게임 규칙 (첫 파일)", "사람 · Claude Code", RT),
        ("story.lua …", "캐릭터 · 그림 · 대사 (require)", "사람 · Claude Code", RT),
        ("fonts/*.m42f", "카트 글꼴 (예정)", "font 명령", RT),
        ("save.m42", "게임 저장 (Lua 값 글자)", "게임이 save.set", SAVE),
        ("design.md", "설계서 — 사람과 AI 가 같이 봄", "사람 · Claude Code", PC),
        ("CLAUDE.md", "Claude Code 안내 (API · 한도)", "Studio 가 만듦", PC),
        (".mcp.json", "MCP 서버 연결 설정", "Studio 가 만듦", PC),
    ]
    s.text(40, 66, "파일", 12, SUB, True)
    s.text(176, 66, "내용", 12, SUB, True)
    s.text(420, 66, "누가 쓰나", 12, SUB, True)
    for i, (f, what, who, c) in enumerate(rows):
        y = 78 + i * 44
        fill, stroke = c
        s.parts.append(f'<rect x="36" y="{y}" width="528" height="36" rx="6" fill="{fill}" stroke="{stroke}" stroke-width="1.2"/>')
        s.text(48, y + 23, f, 13, INK, True, mono=True)
        s.text(176, y + 23, what, 12.5, INK)
        s.text(420, y + 23, who, 12, SUB)
    # 기기
    s.frame(680, 20, 280, 270, DEV, "기기 microSD  /games/robo-star/")
    for i, f in enumerate(["cart.json", "main.lua", "story.lua …", "fonts/*.m42f", "save.m42"]):
        c = SAVE if f == "save.m42" else RT
        s.box(700, 50 + i * 46, 240, 36, c, None, [f], r=6, mono_lines=True)
    s.arrow([(564, 160), (680, 160)], "USB 로 보내기 (예정)", at=(622, 150), dash=True)
    s.arrow([(680, 244), (564, 266)], "백업 · 가져오기 (예정)", at=(622, 300), dash=True)
    # 범례
    s.frame(680, 310, 280, 140, GRAY, "색")
    for i, (c, t) in enumerate([(RT, "게임 (기기에도 들어감)"), (SAVE, "플레이 기록 (틀에는 안 들어감)"), (PC, "만들 때만 쓰는 문서 · 설정")]):
        y = 344 + i * 32
        s.parts.append(f'<rect x="700" y="{y}" width="22" height="18" rx="4" fill="{c[0]}" stroke="{c[1]}" stroke-width="1.2"/>')
        s.text(732, y + 14, t, 12.5, INK)
    s.save("game-files.svg")


def run_flow():
    s = Svg(980, 810, "게임 실행 과정")
    x, w = 60, 520
    s.box(x, 20, w, 56, GRAY, "① 시작", ["Studio: F5 · 파일이 바뀜 · 프로젝트 열기   /   기기: GAMES 에서 고르기"])
    s.box(x, 104, w, 74, GRAY, "② 파일 모으기",
          ["cart.json → 첫 파일(entry) · fps", "*.lua (require 용) · save.m42 (Studio 플레이 · 기기만)"])
    s.frame(x, 206, w, 214, RT, "③ m42_vm_load()")
    steps = [
        ("지난 게임 닫기", "미뤄 둔 저장을 먼저 쓴다", SAVE),
        ("새 Lua 상태 · API 등록", "스프라이트 · 기록 · 난수 씨앗 초기화", RT),
        ("save.m42 읽기", "빈 환경 · 명령 수 한도 안에서", SAVE),
        ("main.lua 실행 → init()", "전역 함수 정의, require 로 story.lua 등", RT),
    ]
    for i, (t, sub, c) in enumerate(steps):
        y = 244 + i * 44
        s.box(x + 20, y, w - 40, 38, c, None, [], r=6)
        s.text(x + 34, y + 24, t, 13, INK, True)
        s.text(x + 230, y + 24, sub, 12, SUB)
    s.arrow([(x + w / 2, 76), (x + w / 2, 104)])
    s.arrow([(x + w / 2, 178), (x + w / 2, 206)])
    # 프레임 반복
    s.frame(x, 452, w, 270, DEV, "④ 프레임 반복  (cart.json fps, 기본 27)")
    loop = [
        ("버튼 넣기", "m42_btn_set(8개 비트)", DEV),
        ("update()", "대화창 · 메뉴 · ui.run 중이면 UI 가 입력", MAP),
        ("draw() → 대화창 · 메뉴", "게임 그림 위에 UI 를 그린다", MAP),
        ("저장 쓰기", "바뀌었고 1초 지났으면 save.m42", SAVE),
        ("화면 · 기록 내보내기", "m42_fb() → 화면, m42_log_pop()", DEV),
    ]
    for i, (t, sub, c) in enumerate(loop):
        y = 490 + i * 44
        s.box(x + 20, y, w - 80, 38, c, None, [], r=6)
        s.text(x + 34, y + 24, t, 13, INK, True)
        s.text(x + 210, y + 24, sub, 12, SUB, mono=sub.startswith("m42"))
    s.arrow([(x + w - 60, 704), (x + w - 30, 704), (x + w - 30, 509), (x + w - 60, 509)], "다음 프레임", at=(x + w - 24, 610), anchor="start")
    s.arrow([(x + w / 2, 420), (x + w / 2, 452)])
    s.box(x, 746, w, 46, GRAY, "⑤ 끝내기  m42_vm_close()", ["남은 저장을 쓰고 런처로 (Studio 는 F5 · 프로젝트 바꾸기 · 끝내기)"])
    s.arrow([(x + 80, 722), (x + 80, 746)])
    # 오류
    s.box(680, 380, 270, 120, ERR, "오류가 나면",
          ["Lua 오류 · 메모리 · 끝없는 반복", "→ 게임 멈춤 (VM 은 그대로)", "Studio: 빨간 줄 · 콘솔 (줄로 가기)", "고치고 F5 → ① 부터"])
    s.arrow([(580, 400), (680, 420)], dash=True)
    s.arrow([(580, 580), (680, 470)], dash=True)
    # 창 없이 시험
    s.box(680, 130, 270, 110, RT, "창 없이 시험",
          ["run 명령 · MCP sim_run · sim_explore", "② 에서 저장 없이 (빈 저장)", "파일은 쓰지 않는다", "같은 입력 → 같은 결과"])
    s.arrow([(680, 160), (580, 140)], dash=True)
    s.save("run-flow.svg")


def device_tree():
    """기기 펌웨어 폴더 나무: 런타임 (upstream 에서 받음) · 엔진 · 호스트 (m42/) 가 어디에 있나."""
    HW, APP, HOST, ENG, VM = DEV, ("#F1EEF9", MAP[1]), PC, RT, ("#DCEFE0", RT[1])
    rows = [
        (0, "src/", "펌웨어 소스 (mono42 firmware) — rp2350-pico2 구조, 폴더 안 .c 는 모두 빌드", GRAY),
        (1, "main.cpp", "main() → hwInit() → apInit() → apMain()", GRAY),
        (1, "bsp/", "보드 시작 · 클럭 · pico-sdk", HW),
        (1, "hw/", "하드웨어 계층 — hw_def.h 의 _USE_HW_xxx 로 켜고 끔", HW),
        (2, "driver/", "RLCD ST7305 · 버튼 · I2S 소리 · 진동 · IMU · microSD · USB", HW),
        (1, "common/", "def.h · qbuffer 등 공용", GRAY),
        (1, "ap/", "응용 계층", APP),
        (2, "ap.cpp", "apInit() · apMain() → 런처 시작", APP),
        (2, "modules/", "", APP),
        (3, "ui/", "화면을 차지하는 것", APP),
        (4, "launcher/", "런처 — MAIN · EMUL · GAMES · SETTINGS · INFO, 게임 중 PAUSE", APP),
        (4, "gfx/", "그리기", APP),
        (4, "app/game/", "게임 (나중에 gb/ 도 여기, 56 단계)", APP),
        (5, "game.h", "런처 ↔ 게임 경계", APP),
        (5, "m42/", "호스트 — 게임 스레드 (m42_game.c) · 시험 실행기 (m42_bench.c, CLI m42 bench)", HOST),
        (6, "m42.cmake", "런타임 소스를 빌드에 넣는다 (M42_RUNTIME_DIR, 기본 = 아래 upstream)", HOST),
        (6, "m42_config.h", "호스트 설정 — 할당기 (SRAM → PSRAM) · 버퍼 크기 · 명령 수 hook 끔", HOST),
        (0, "firm-sdk/upstream/", "mono42-studio 를 고정 커밋으로 받은 곳 (upstream.json, .gitignore)", GRAY),
        (1, "mono42-studio/runtime/", "← 펌웨어에 복사하지 않는다 (PC 시뮬레이터와 같은 소스)", ENG),
        (2, "include/m42.h", "호스트가 부르는 입구: m42_vm_load · m42_vm_frame · m42_fb …", ENG),
        (2, "src/m42_lua.c", "Lua VM 묶음 + Lua API 등록 (cls · spr · btn · touch · tilt …)", VM),
        (2, "lua/", "Lua 5.4 원본 (손대지 않음)", VM),
        (2, "src/m42_fb.c · font · spr", "화면 버퍼 · 글꼴 · 스프라이트", ENG),
        (2, "src/m42_btn.c · io", "버튼 · 터치 · 진동 시간 · 기울기 값 · 시각 (date)", ENG),
        (2, "src/m42_map.c · ui · iso", "타일 맵 · 대화창 · 메뉴 · 아이소 세상", ENG),
        (2, "src/m42_snd.c · save · log", "소리 합성 · 저장 · 기록", ENG),
        (2, "fonts/", "galmuri9 · 11 · 11b · neodgm (.m42f, 펌웨어가 플래시에 넣는다)", ENG),
    ]
    RH, TOP, IND, X0, DX, RIGHT = 30, 56, 22, 24, 380, 900
    n = len(rows)
    s = Svg(1040, TOP + n * RH + 110, "MONO42 기기 펌웨어 폴더 구조")
    s.text(X0, 32, "기기 펌웨어 — 런타임 · 엔진은 어디에 있나", 16, INK, True)
    ys = [TOP + i * RH for i in range(n)]
    # 안내선
    for i, (lv, *_rest) in enumerate(rows):
        kids = [j for j in range(i + 1, n) if rows[j][0] == lv + 1 and all(rows[k][0] > lv for k in range(i + 1, j + 1))]
        if kids:
            gx = X0 + lv * IND + 26
            s.parts.append(f'<path d="M{gx},{ys[i] + RH - 6} L{gx},{ys[kids[-1]] + RH / 2}" stroke="#B5B5B5" stroke-width="1.2" fill="none"/>')
            for j in kids:
                s.parts.append(f'<path d="M{gx},{ys[j] + RH / 2} L{gx + 12 + 0},{ys[j] + RH / 2}" stroke="#B5B5B5" stroke-width="1.2" fill="none"/>')
    for i, (lv, name, desc, (fill, stroke)) in enumerate(rows):
        x, y = X0 + lv * IND + 22, ys[i]
        s.parts.append(f'<rect x="{x - 6}" y="{y + 3}" width="{RIGHT - x + 6}" height="{RH - 6}" rx="5" fill="{fill}" stroke="{stroke}" stroke-width="1" stroke-opacity="0.45"/>')
        s.text(x + 2, y + RH / 2 + 5, name, 13, INK, name.endswith("/"), mono=True)
        if desc:
            s.text(DX, y + RH / 2 + 5, desc, 12, SUB)
    # 오른쪽 괄호
    def brace(i0, i1, label, color, bx=RIGHT + 10):
        y0, y1 = ys[i0] + 4, ys[i1] + RH - 4
        s.parts.append(f'<path d="M{bx},{y0} L{bx + 8},{y0} L{bx + 8},{y1} L{bx},{y1}" fill="none" stroke="{color}" stroke-width="2"/>')
        for k, line in enumerate(label):
            s.text(bx + 16, (y0 + y1) / 2 + 5 + (k - (len(label) - 1) / 2) * 16, line, 12.5, color, True)
    brace(2, 4, ["하드웨어"], HW[1])
    brace(9, 13, ["런처 · 앱"], MAP[1])
    brace(14, 16, ["호스트"], PC[1])
    brace(20, 21, ["Lua VM"], RT[1])
    brace(22, 26, ["엔진"], RT[1])
    brace(18, 26, ["런타임"], RT[1], RIGHT + 80)
    # 범례
    ly = TOP + n * RH + 30
    items = [(HW, "하드웨어 (펌웨어만)"), (APP, "런처 · 앱"), (HOST, "호스트 (기기마다 다름)"),
             (ENG, "엔진 (C, 하드웨어 모름)"), (VM, "Lua VM · API")]
    x = X0
    for (fill, stroke), label in items:
        s.parts.append(f'<rect x="{x}" y="{ly - 12}" width="16" height="16" rx="3" fill="{fill}" stroke="{stroke}"/>')
        s.text(x + 22, ly + 1, label, 12, SUB)
        x += 40 + len(label) * 10.5
    s.text(X0, ly + 32, "게임 카트는 펌웨어에 없다 — microSD /games/<id>/ (cart.json · *.lua · save.m42) 를 m42_game.c 가 읽어 런타임에 넘긴다.", 12, SUB)
    s.save("device-tree.svg")


if __name__ == "__main__":
    overview()
    runtime_simple()
    runtime_stack()
    api_overview()
    studio_layout()
    sim_flow()
    device_tree()
    runtime()
    files()
    run_flow()
