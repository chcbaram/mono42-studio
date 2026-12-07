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
    s.box(250, 110, 150, 150, GRAY, "프로젝트 폴더",
          ["cart.json", "design.md", "main.lua", "story.lua", "save.m42"], mono_lines=True)
    s.box(440, 80, 160, 90, PC, "시뮬레이터", ["sim.rs · 30 fps", "화면 · 버튼 · STATS"])
    s.box(440, 210, 160, 80, RT, "runtime-sys", ["C 런타임 + Lua", "정적 링크 (cc)"])
    s.arrow([(210, 108), (250, 140)])
    s.arrow([(210, 188), (250, 188)])
    s.arrow([(400, 170), (440, 135)], "바뀌면", at=(420, 196), anchor="middle")
    s.arrow([(520, 170), (520, 210)], both=True)
    s.arrow([(125, 296), (125, 330), (470, 330), (470, 290)], "창 없이 돌려 보기 (같은 런타임, 빈 저장)", at=(140, 348), anchor="start")
    # 기기
    s.frame(660, 20, 300, 350, DEV, "기기 — MONO42 (RP2350B)")
    s.box(680, 70, 260, 60, DEV, "microSD  /games/<id>/", ["cart.json · *.lua · save.m42"])
    s.box(680, 152, 260, 44, DEV, "런처", ["GAMES 목록에서 고르기"])
    s.box(680, 214, 260, 56, DEV, "Lua 카트 실행기 (m42_app.c)", ["버튼 → 프레임 → RLCD 화면"])
    s.box(680, 290, 260, 50, RT, "runtime", ["PC 와 같은 C 소스"])
    s.arrow([(810, 196), (810, 214)])
    s.arrow([(810, 270), (810, 290)])
    s.arrow([(940, 315), (952, 315), (952, 100), (940, 100)], both=True)
    s.text(970, 208, "읽기 · 저장", 11.5, SUB, anchor="middle", rotate=90)
    # 보내기 (예정)
    s.arrow([(325, 110), (325, 62), (650, 62), (650, 96), (680, 96)], "USB 로 보내기 (예정)", at=(470, 56), dash=True)
    # 런타임 소스 한 벌
    s.box(220, 420, 640, 74, RT, "runtime/ — 게임 런타임 소스 한 벌 (C + Lua 5.4)",
          ["m42_lua.c · m42_fb.c · m42_font.c · m42_spr.c · m42_btn.c · m42_log.c · m42_map.c · m42_ui.c · m42_save.c"])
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
    s.box(20, 270, 350, 70, DEV, "기기 펌웨어", ["RP2350 · m42_app.c"])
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
        ("m42_snd", "소리"), ("m42_io", "진동 · 기울기"),
    ]
    mw = 98
    for i, (t, d) in enumerate(mods):
        r_, c = divmod(i, 5)
        c_ = MAP if t in ("m42_map", "m42_ui") else SAVE if t == "m42_save" else RT
        s.box(rx + 12 + c * (mw + 8), 212 + r_ * 54, mw, 46, c_, t, [d], title_size=12, r=6)
    s.arrow([(105, 320), (105, 372)], both=True)
    s.text(120, 338, "호스트가 넣는 것: 버튼 · 터치 · 기울기 · 파일 읽기 (require · 저장 · 음성)", 12, SUB)
    s.text(120, 358, "호스트가 꺼내는 것: 프레임버퍼 · 소리 샘플 · 진동 세기 · 기록 · 저장 쓰기", 12, SUB)
    s.box(20, 372, lw, 128, DEV, "호스트", ["하드웨어 · OS"], title_size=13.5)
    s.box(rx, 372, 268, 128, DEV, "기기 펌웨어", ["m42_app.c (04 문서)", "LCD · 버튼 · 터치 · IMU", "I2S 스피커 · 진동 모터 · SD"])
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
    ("소리", DEV, "snd.tone  snd.play  snd.voice", ["합성 4 채널 · 음표 글 \"C5 E5 G5\"", "WAV 음성 (대사)"]),
    ("타일 맵", MAP, "map.new  m:draw  m:hit", ["글자 한 칸 = 타일 한 칸", "그리기 · 충돌 · 찾기"]),
    ("대화창 · 메뉴", MAP, "ui.dialog  ui.menu  ui.ask  ui.run", ["초상화 대화 · 고르기", "차례대로 쓰는 이벤트 (코루틴)"]),
    ("저장", SAVE, "save.set  save.get", ["기기를 꺼도 남는다 (16 KB)", "수 · 글 · 표"]),
    ("시간 · 난수", GRAY, "time  frame  rnd", ["30 fps 프레임 · 초", "같은 입력 → 같은 결과"]),
    ("모듈 · 기록", GRAY, "require  log  print", ["파일 나누기 (story.lua …)", "Studio 콘솔 · 시험 출력"]),
]


def api_overview():
    s = Svg(960, 590, "MONO42 Lua API 한눈에")
    s.text(24, 38, "MONO42 Lua API", 22, INK, True)
    s.text(206, 38, "— 게임은 Lua 로, 아래 함수만 부르면 기기와 시뮬레이터에서 똑같이 돈다", 13, SUB)
    # 생명주기 줄
    flow = [("init()", "불러올 때 한 번"), ("update()", "30 fps · 입력 · 움직임"), ("draw()", "화면 그리기")]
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
        ("시간 · 난수", "time frame rnd", "", RT),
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
    s.frame(20, 556, 920, 108, DEV, "호스트 — 기기 m42_app.c  /  PC sim.rs (runtime-sys)")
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
    s.frame(x, 452, w, 270, DEV, "④ 프레임 반복  (cart.json fps, 기본 30)")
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


if __name__ == "__main__":
    overview()
    runtime_simple()
    runtime_stack()
    api_overview()
    runtime()
    files()
    run_flow()
