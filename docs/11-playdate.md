# Playdate 게임 옮기기

Playdate 와 MONO42 는 닮았다: 둘 다 **Lua 5.4**, **1 비트 흑백**, 폭 **400 px**, 30 fps 안팎 (MONO42 는 27), 방향키 + A · B.
그래서 Playdate 의 Lua 게임은 코드를 거의 그대로 두고, Playdate API 를 흉내 내는 **호환 층** 을 깔아 돌릴 수 있다.
2026-12-11 에 1-Bit Fantasy 로 시험해 끝까지 돌아가는 것을 확인했고, 게임은 저장소에서 다시 뺐다 (아래 "시험 결과"). 변환 도구 `tools/pd2m42.py` 는 남겼다.

## 다른 점

| | Playdate | MONO42 | 옮길 때 |
|---|---|---|---|
| 화면 | 400×240 | 400×300 | 가운데에 그리고 위아래 30 px 띠 |
| 문법 | Lua 5.4 + `+=` `-=` … `!=` | 표준 Lua 5.4 | `tools/pd2m42.py` 가 고침 |
| 파일 | `import "a/b"` | `require "a.b"` | 호환 층의 `import` |
| 그림 | PNG · `.pdi` (`imagetable`, `image`) | 글자 스프라이트 | `pd2m42.py` 가 그림 표를 칸마다 `pd_art.lua` 로 |
| 글꼴 | `.fnt` · 시스템 글꼴 (Asheville · Roobert) | 내장 3 종 | 크기로 짝지음 |
| 소리 | `sampleplayer` · `sequence` (MIDI) · 합성기 | `snd.voice` · `snd.midi` · `snd.tone` | 호환 층 |
| 크랭크 | 있음 | 없음 | (계획) 기울기 · 버튼 · 터치로 |
| 메모리 | 16 MB | Lua 힙 1 MB · 스프라이트 128 KB | 그림은 쓰는 칸만 |

## 순서

1. **라이선스 확인** — 코드 · 그림 · 소리 각각 재배포 · 수정이 되는지 (MIT · Unlicense · CC0 · CC BY 등). 라이선스 없는 저장소는 쓰지 않는다. 남의 게임 IP 를 베낀 팬 이식 (예: 유명 게임의 Playdate 판) 도 피한다.
2. **API 사용 조사** — `grep -rhoE '(gfx|playdate|pd)\.[a-zA-Z_.]+' source | sort | uniq -c | sort -rn`. 크랭크 · `pushContext` · `gfx.sprite` 를 많이 쓰면 호환 층이 커진다.
3. **변환** — `python3 tools/pd2m42.py 원본/source games/새이름 [--table 표이름=쓰는칸,…]`. Lua 복사 + 문법 고침, `.wav` · `.mid` 복사, 그림 표 → `pd_art.lua`, `pdxinfo` → `src/pdxinfo.lua`.
4. **호환 층** — `playdate.lua` (Playdate API 를 MONO42 함수로) 와 진입점 `main.lua` (`require("playdate")` → `import("main")` → `draw()` 마다 `playdate.update()` 후 위아래 띠) 를 쓴다. 시험 때 만든 대응은 아래 "시험 결과" 표.
5. **확인** — `mono42-studio run games/새이름 --press … --png …` 로 장면마다 화면을 보고, 힙 최대치를 본다.

## 후보로 본 게임 (2026-12-11 조사)

| 게임 | 라이선스 | 규모 | 판단 |
|---|---|---|---|
| [1-Bit Fantasy](https://github.com/brettchalupa/1_bit_fantasy) | Unlicense + CC0 그림 | Lua 2.7 천 줄, 크랭크 없음 | 시험으로 옮김 → 확인 뒤 뺌 |
| [Moon is Friend](https://github.com/paigeruten/moon-is-friend) | MIT | 8.3 천 줄, 도형 위주 | 다음 후보 — 크랭크 · 디더 무늬 · 이미지 버퍼가 필요 |
| [Propeller Rat](https://github.com/SquidGodDev/propeller-rat) | MIT | 5 천 줄 | `gfx.sprite` · 애니메이션 · LDtk · 크랭크 — 호환 층이 많이 커짐 |
| BrickCrusher2020, PickPackPup | 라이선스 없음 | | 쓰지 않음 |
| Celeste Classic 이식 등 | 원작 IP | | 쓰지 않음 |

## 시험 결과 (1-Bit Fantasy, 2026-12-11)

원본 코드는 그대로 두고 `pd2m42.py` 가 `+=` 26 줄만 고침, 그림은 쓰는 칸만 (타일 36 · 괴물 11). 제목 → 필드 → 전투 → 승리 → 필드 · 메뉴 · 크레딧까지 `run` 으로 확인. **Lua 힙 최대 약 590 KB** (한도 1 MB 가 필요했다), 프레임당 Lua 명령 평균 약 4,600.
사용자 요청으로 게임 폴더는 지움 (음악 MIDI 의 출처 문제도 있었다).

호환 층이 맞춘 것:

| Playdate | MONO42 |
|---|---|
| 화면 400×240, `playdate.update()` | 400×300 가운데 + 위아래 30 px 띠 (프레임 끝에 다시 칠해 밖으로 나간 그림을 가림), `draw()` 에서 한 번 |
| `import "a/b"` | `require "src.a.b"` (`CoreLibs/*` 무시) |
| `setColor` · `fillRect` · `fill/drawRoundRect` · `fillCircleAtPoint` · `clear` | `rect` · `circ` · `line` · `pset` (둥근 모서리는 원 · 4 분의 1 원) |
| `drawText` (폭이 있으면 줄바꿈, `*굵게*` 표시는 뺌), `kDrawModeFillWhite` | `text` (흰 글자) |
| `font.new` | 24 px 는 `default` 2 배, 나머지 `galmuri11` |
| `imagetable` · `image:draw` · `drawScaled` · `tilemap` | `pd_art.lua` 칸을 처음 그릴 때 `sprite()`, 보이는 칸만 `spr` |
| `buttonJustPressed` · `buttonJustReleased` | `btn` · `btnp` + 앞 프레임 상태 |
| `timer.keyRepeatTimerWithDelay` · `performAfterDelay`, `getElapsedTime` | 프레임 시계 (`1000 / fps()` ms) |
| `datastore` | `save.get` · `save.set` |
| `getSystemMenu` 체크 항목 | START 로 여는 작은 메뉴 (열린 동안 게임 멈춤) |
| `sampleplayer` · `sequence` (MIDI) | `snd.voice` · `snd.midi` |

음악을 쓸 때: 곡이 공개 도메인이어도 MIDI 파일 자체의 권리를 본다. 출처가 분명한 Mutopia Project 같은 곳의 파일을 쓴다 (`games/jukebox` 처럼).
