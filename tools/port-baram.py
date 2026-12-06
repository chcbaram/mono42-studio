#!/usr/bin/env python3
"""「바람의 펌웨어 수련기」(nu40dk-kit 11_game) 를 RPG 킷 데이터로 옮긴다 — 한 번 옮길 때 쓴 변환기.

    python3 tools/port-baram.py ~/hdd/git/nu40dk-kit/firmware/11_game/nu40dk-kit-game/tools/rpg games/baram [--voice]

읽는 것: story.py (이야기) · gen_assets.py (16×16 글자 그림) · (--voice) out/rpg/v/*.WAV (gen_voice.py 가 만든 대사 음성)
만드는 것: games/baram/story.lua · games/baram/art.lua · (--voice) games/baram/v/<CRC32>.wav
옮긴 뒤에는 Lua 파일이 원본이다 (이 스크립트를 다시 돌리면 손으로 고친 것을 덮어쓴다).
음성 파일 이름 = 대사 쪽 글 (줄을 "\n" 으로 이은 UTF-8) 의 CRC32 — RPG 킷 엔진이 쪽마다 같은 이름을 찾아 튼다.
옮긴 뒤에는 Lua 파일이 원본이다 (이 스크립트를 다시 돌리면 손으로 고친 것을 덮어쓴다).
"""
import os
import sys

src_dir, out_dir = sys.argv[1], sys.argv[2]
want_voice = '--voice' in sys.argv[3:]

# ── 원본 읽기 ──
ga = open(os.path.join(src_dir, 'gen_assets.py'), encoding='utf-8').read()
ga = ga.split('# 이야기 (story.py)')[0]
env = {'__file__': os.path.join(src_dir, 'gen_assets.py')}
exec(ga, env)
TILES, MAP_CHARS, SPRITES, PORTRAITS, BATTLE = env['TILES'], env['MAP_CHARS'], env['SPRITES'], env['PORTRAITS'], env['BATTLE']
sys.path.insert(0, src_dir)
import story as S  # noqa: E402

W, H = S.W, S.H

# 원본 글자 그림 → MONO42: '#' 검정 · '.' 흰색 · 'x' 50% · '-' 25% · ' ' 투명
CONV = {'#': '#', '.': 'o', 'x': '+', '-': ':', ' ': '.'}


def conv(rows, scale=1):
    out = []
    for r in rows:
        line = ''.join(CONV[c] * scale for c in r)
        out += [line] * scale
    return out


def q(s):
    return '"' + s.replace('\\', '\\\\').replace('"', '\\"').replace('\n', '\\n') + '"'


# ── 이름 붙이기 ──
ROOM_IDS = ['village', 'square', 'lakeside', 'lake', 'forest_gate', 'forest', 'canyon_gate', 'canyon',
            'foothill', 'mountains', 'oasis', 'desert', 'shrine']
SKILL_IDS = {'printf': 'printf', '중단점': 'brk', '레지스터': 'reg', '분석기': 'analyzer', '뮤텍스': 'mutex',
             '슬립모드': 'sleep', '근본원인': 'rootcause'}
ENEMY_IDS = {'버그 애벌레': 'larva', '잔상 유령': 'ghost', '경고 나방': 'warnmoth', '키 씹힘 벌레': 'keybug',
             '매직넘버 애벌레': 'magic', '스택 오버플로': 'stack', '오프바이원 나방': 'offbyone',
             '레이스 컨디션 쌍둥이': 'race', '메모리 누수 애벌레': 'leak', '데드락 골렘': 'deadlock',
             '워치독 나방': 'watchdog', '누설전류 모래벌레': 'sandworm', '수련용 버그': 'dummy', '하드폴트': 'hardfault'}
ITEM_IDS = {'커피': 'coffee', '에너지드링크': 'drink', '고무오리': 'duck'}
EQUIP_IDS = {'멀티미터': 'multimeter', '오실로스코프': 'oscope', 'JTAG': 'jtag'}
HERO_SPR = {'hero_down0': 'hero_down', 'hero_down1': 'hero_down2', 'hero_up0': 'hero_up', 'hero_up1': 'hero_up2',
            'hero_side0': 'hero_side', 'hero_side1': 'hero_side2'}

# ── art.lua ──
a = []
a.append('-- art.lua — 「바람의 펌웨어 수련기」 그림 (nu40dk-kit 11_game tools/rpg/gen_assets.py 에서 옮김).')
a.append("-- '#' 검정, 'o' 흰색, ':' 회색 25%, '+' 50%, '%' 75%, '.' 투명. 맵 · 사람은 16×16 을 2 배(32px 칸).")
a.append('-- 주인공: hero_down · hero_up · hero_side (오른쪽, 왼쪽은 뒤집기), 끝에 2 = 걸음 그림.')
a.append('-- 적 그림 b_* 은 32×32, 전투에서 3 배. 초상화 p_baram 은 32×32 를 2 배로 늘려 64×64.')
a.append('')
a.append('local sprites = {}')
a.append('')


def emit(name, rows, comment=None):
    if comment:
        a.append('-- ' + comment)
    a.append('sprites.%s = [[' % name)
    for r in rows:
        a.append(r)
    a.append(']]')


a.append('-- ── 바닥 타일 (투명 없음) ──')
for name, walk, rows in TILES:
    emit(name, conv(rows))
a.append('')
a.append('-- ── 주인공 · 사람 · 버그 (맵 위, 공백은 투명) ──')
for name, rows in SPRITES:
    emit(HERO_SPR.get(name, name), conv(rows))
a.append('')
a.append('-- ── 전투 그림 ──')
for name, rows in BATTLE:
    emit(name, conv(rows))
a.append('')
a.append('-- ── 초상화 ──')
for name, rows in PORTRAITS:
    emit('p_' + name, conv(rows, 2))
a.append('')
a.append('-- 맵 글자 → 타일. solid = 막힘')
a.append('local tiles = {')
walk = {t[0]: t[1] for t in TILES}
for ch, name in sorted(MAP_CHARS.items()):
    a.append('  [%s] = { spr = %s%s },' % (q(ch), q(name), '' if walk[name] else ', solid = true'))
a.append('  [";"] = { spr = "grass2" },   -- 풀 (무늬 다른 것). 원본은 칸 자리로 골랐는데 맵에 글자로 적었다')
a.append('}')
a.append('')
a.append('return { sprites = sprites, tiles = tiles }')
open(os.path.join(out_dir, 'art.lua'), 'w', encoding='utf-8').write('\n'.join(a) + '\n')

# ── story.lua ──
L = []


def pages(lines):
    out, cur = [], []
    for ln in lines:
        if ln == '':
            if cur:
                out.append(cur)
            cur = []
        else:
            cur.append(ln)
    if cur:
        out.append(cur)
    for p in out:
        assert len(p) <= 3, p
    return ['\n'.join(p) for p in out]


def say(who, lines, ind):
    ps = pages(lines)
    w = 'nil' if who is None else q(who)
    if len(ps) == 1:
        return ind + 'g.say(%s, %s)' % (w, q(ps[0]))
    return ind + 'g.say(%s, { %s })' % (w, ', '.join(q(p) for p in ps))


def cond(c):
    parts = []
    if c.get('need'):
        parts.append('g.flag(%s)' % q(c['need']))
    if c.get('nope'):
        parts.append('not g.flag(%s)' % q(c['nope']))
    return ' and '.join(parts)


def body(sc, ind):
    owner, c, pre, quiz, act, post = sc
    out = [say(who, lines, ind) for who, lines in pre]
    if quiz:
        qq, choices, ans, right, wrong = S.QUIZZES[quiz]
        who = pre[-1][0] if pre else None
        out.append(ind + '-- 문답: 맞힐 때까지')
        out.append(ind + 'repeat until g.quiz(%s, %s, { %s }, %d, %s, %s)' % (
            'nil' if who is None else q(who), q('\n'.join(qq)), ', '.join(q(x) for x in choices), ans + 1,
            q('\n'.join(right)), q('\n'.join(wrong))))
    if act.get('set'):
        out.append(ind + 'g.set(%s)' % q(act['set']))
    if act.get('skill'):
        out.append(ind + 'g.learn(%s, true)' % q(SKILL_IDS[act['skill']]))
    if act.get('item'):
        name, n = act['item']
        out.append(ind + 'g.give(%s, %d, true)' % (q(ITEM_IDS[name]), n))
    if act.get('equip'):
        out.append(ind + 'g.give(%s, 1, true)' % q(EQUIP_IDS[act['equip']]))
    if act.get('battle'):
        out.append(ind + 'if not g.battle(%s) then return end' % q(ENEMY_IDS[act['battle']]))
        if act.get('win_set'):
            out.append(ind + 'g.set(%s)' % q(act['win_set']))
    out += [say(who, lines, ind) for who, lines in post]
    if act.get('end'):
        out.append(ind + 'g.finish()')
    return out, bool(act.get('chain')), bool(act.get('end'))


def talk_fn(owner, ind):
    """ind = 함수 안 첫 줄의 들여쓰기. 함수 끝 end 는 두 칸 덜."""
    scs = [s for s in S.SCRIPTS if s[0] == owner]
    out = ['function(g)']
    if len(scs) == 1 and not cond(scs[0][1]):
        out += body(scs[0], ind)[0]
        out.append(ind[:-2] + 'end')
        return out
    loop = any(s[4].get('chain') for s in scs)
    top = ind + '  ' if loop else ind          # if · elseif 줄
    inner = top + '  '                         # 그 안
    if loop:
        out.append(ind + 'while true do   -- chain: 이어서 다음 조건을 다시 찾는다')
    for k, sc in enumerate(scs):
        cd = cond(sc[1])
        if cd:
            out.append(top + '%s %s then' % ('if' if k == 0 else 'elseif', cd))
        else:
            out.append(top + 'else')
        b, chain, end = body(sc, inner)
        out += b
        if loop and not chain:
            out.append(inner + 'return')
        if not cd:
            break
    else:
        if loop:
            out.append(top + 'else')
            out.append(inner + 'return')
    out.append(top + 'end')
    if loop:
        out.append(ind + 'end')
    out.append(ind[:-2] + 'end')
    return out


L.append('-- story.lua — 「바람의 펌웨어 수련기」 이야기 (nu40dk-kit 11_game tools/rpg/story.py 에서 옮김, tools/port-baram.py).')
L.append('-- 7 장, 방 13 개를 동서로 잇는다. 장마다 A 방: 스승 (문답 → 기술), B 방: 보스 버그가 동쪽 철문 앞을 막는다.')
L.append('-- 마지막 커널 사당에서 펌웨어 고수의 수련 3 단계 → 하드폴트 → 엔딩.')
L.append('-- 형식은 design.md "RPG 킷 사용법". 사람 · 물건 자리는 맵의 숫자 글자 (방마다 1 부터).')
L.append('')
L.append('return {')
L.append('  title = "바람의 펌웨어 수련기",')
L.append('  cover = { subtitle = "디버깅으로 버그를 무찌르는 RPG", border = "T", vs = "hardfault" },   -- 제목 화면 (원본 배치)')
L.append('  tile = 32, scale = 2,          -- 16×16 그림을 2 배, 12×8 칸 방')
L.append('  font = "default",              -- 원본 게임기 16×16 한글 글꼴 (대화창 · 메뉴도)')
L.append('  move = "grid",                 -- 칸 이동 (톡 = 한 번, 누르고 있으면 이어 걷기)')
L.append('  walk = 4,                      -- 한 칸 거리에 4 프레임')
L.append('  step = 1,                      -- 한 번에 한 칸 (0.5 = 반 칸)')
L.append('  hold = 6,                      -- 6 프레임 넘게 누르고 있으면 이어 걷기')
L.append('  hero = { name = "바람", spr = "hero", hp = 20, grow = 3 },   -- 이길 때마다 레벨 업, 최대 HP +3')
L.append('  faces = { ["바람"] = "p_baram" },')
r0, sx, sy = S.START
L.append('  start = { room = %s, x = %d, y = %d },' % (q(ROOM_IDS[r0]), sx, sy))
L.append('')
L.append('  -- 원본 게임의 전투 문구')
L.append('  words = {')
L.append('    hit = "{n} 데미지", weak = "효과가 굉장했다!", boosted = "오리 덕분에",')
L.append('    attack = "{msg}", hurt = "{h은} {n} 데미지를 입었다.", win = "{e을} 고쳤다!",')
L.append('    lose = { "바람의 시스템이 리셋되었다...\\n마지막 쉼터에서 다시 시작한다." },')
L.append('    run_ok = "버그를 TODO 로 미뤄 두고 도망쳤다...", no_run = "이 시험에서는 도망칠 수 없다!",')
L.append('  },')
L.append('')
L.append('  skills = {')
for i, (name, lo, hi, msg) in enumerate(S.SKILLS):
    L.append('    %s = { name = %s, min = %d, max = %d, msg = %s%s },' % (
        SKILL_IDS[name], q(name), lo, hi, q(msg), ', known = true' if i == 0 else ''))
L.append('  },')
L.append('')
L.append('  items = {')
for name, kind, val in S.ITEMS:
    iid = ITEM_IDS[name]
    if kind == 'heal':
        L.append('    %s = { name = %s, heal = %d, msg = "{i을} 마셨다!\\nHP {n} 회복" },' % (iid, q(name), val))
    else:
        L.append('    %s = { name = %s, boost = 2, msg = "고무오리에게 버그를 설명했다.\\n약점이 보인다! 다음 공격 2 배" },' % (iid, q(name)))
for name, atk in S.EQUIPS:
    L.append('    %s = { name = %s, atk = %d },   -- 장비' % (EQUIP_IDS[name], q(name), atk))
L.append('  },')
L.append('')
L.append('  -- hard = 약점 말고는 1/3, boss = 도망 못 감 (원본의 "단단함")')
L.append('  enemies = {')
for name, spr, hp, atk, msg, weak, desc, tough in S.ENEMIES:
    extra = ''
    if weak:
        extra += ', weak = %s' % q(SKILL_IDS[weak])
    if tough:
        extra += ', hard = true, boss = true'
    L.append('    %s = { name = %s, spr = %s, scale = 3, hp = %d, atk = %d, msg = %s, info = %s%s },' % (
        ENEMY_IDS[name], q(name), q(spr), hp, atk, q(msg), q(desc), extra))
L.append('  },')
L.append('')
L.append('  intro = function(g)')
for who, lines in S.INTRO:
    L.append(say(who, lines, '    '))
L.append('  end,')
L.append('')

gate_open = S.GATE_OPEN
L.append('  rooms = {')
for ri, (name, border, ckpt, art) in enumerate(S.ROOMS):
    rows = art.strip('\n').split('\n')
    rows = [[border if (c == 'T' and (y in (0, H - 1) or x in (0, W - 1))) else c for x, c in enumerate(r)]
            for y, r in enumerate(rows)]
    for y in range(H):
        for x in range(W):
            if rows[y][x] == '.' and (x * 7 + y * 5 + ri * 3) % 4 == 0:
                rows[y][x] = ';'
    things = []
    n = 0
    for (er, ex, ey, spr, kind, val) in S.ENTITIES:
        if er != ri:
            continue
        n += 1
        ch = str(n)
        under = rows[ey][ex]
        rows[ey][ex] = ch
        things.append((ch, under, spr, kind, val))
    rid = ROOM_IDS[ri]
    L.append('    %s = {' % rid)
    L.append('      name = %s,' % q(name))
    if ckpt:
        rx, ry = (sx, sy) if ri == r0 else (1, 4)
        L.append('      rest = { x = %d, y = %d },   -- 쉼터: 쓰러지면 여기서 다시' % (rx, ry))
    L.append('      map = {')
    for r in rows:
        L.append('        %s,' % q(''.join(r)))
    L.append('      },')
    if ri > 0:
        L.append('      west = %s,' % q(ROOM_IDS[ri - 1]))
    if ri < len(S.ROOMS) - 1:
        L.append('      east = %s,' % q(ROOM_IDS[ri + 1]))
    L.append('      things = {')
    gate = S.GATES.get(ri)
    if gate:
        L.append('        G = { spr = "gate", floor = ":", hide = %s },   -- 철문: 보스를 이기면 열린다' % q(gate))
    for ch, under, spr, kind, val in things:
        fl = '' if under in ('.',) else ', floor = %s' % q(under)
        if kind == 'NPC':
            L.append('        [%s] = { spr = %s%s, talk = %s' % (q(ch), q(spr), fl, talk_fn(val, '          ')[0]))
            L += talk_fn(val, '          ')[1:]
            L[-1] += ' },'
        elif kind == 'BUG':
            ename, flag = val
            line = '        [%s] = { spr = %s, foe = %s%s' % (q(ch), q(spr), q(ENEMY_IDS[ename]), fl)
            if flag:
                L.append(line + ', win = function(g)')
                L.append('          g.set(%s)' % q(flag))
                if flag == gate:
                    for who, lines in gate_open:
                        L.append(say(who, lines, '          '))
                L.append('        end },')
            else:
                L.append(line + ' },')
        else:
            tile = MAP_CHARS[under]
            sprite = q(tile)
            if tile == 'chest':
                opened = [s for s in S.SCRIPTS if s[0] == val and s[4].get('set')][0][4]['set']
                sprite = 'function(g) return g.flag(%s) and "chest_open" or "chest" end' % q(opened)
            L.append('        [%s] = { spr = %s, floor = ".", talk = %s' % (q(ch), sprite, talk_fn(val, '          ')[0]))
            L += talk_fn(val, '          ')[1:]
            L[-1] += ' },'
    L.append('      },')
    L.append('    },')
L.append('  },')
L.append('}')
open(os.path.join(out_dir, 'story.lua'), 'w', encoding='utf-8').write('\n'.join(L) + '\n')
print('wrote', os.path.join(out_dir, 'art.lua'), os.path.join(out_dir, 'story.lua'))

# ── 대사 음성 (선택) ──
if want_voice:
    import shutil
    vin = os.path.join(src_dir, 'out', 'rpg', 'v')
    vout = os.path.join(out_dir, 'v')
    os.makedirs(vout, exist_ok=True)
    # 지금 대사에 쓰이는 것만 (옛 대사로 만든 파일은 뺀다): story.lua 의 글마다 CRC32
    import re
    import zlib
    used = set()
    for lit in re.findall(r'"((?:[^"\\]|\\.)*)"', '\n'.join(L)):
        text = lit.replace('\\n', '\n').replace('\\"', '"').replace('\\\\', '\\')
        used.add('%08X' % (zlib.crc32(text.encode('utf-8')) & 0xFFFFFFFF))
    n = 0
    for f in sorted(os.listdir(vin)):
        if f.lower().endswith('.wav') and len(f) == 12 and f[:8].upper() in used:
            shutil.copy(os.path.join(vin, f), os.path.join(vout, f[:8].upper() + '.wav'))
            n += 1
    print('copied', n, 'voice files to', vout)
