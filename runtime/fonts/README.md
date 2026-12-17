# runtime/fonts — 내장 글꼴

호스트(시뮬레이터 · 펌웨어)가 시작할 때 `m42_font_add` 로 등록하는 `.m42f` 글꼴. 형식 · 쓰는 법은 [`docs/05-fonts.md`](../../docs/05-fonts.md).

| 이름 (Lua `font("...")`) | 파일 | 원본 | 글자 | 줄 높이 | 크기 |
|---|---|---|---|---|---|
| `default` | (코드에 내장) | nu40dk-kit `hangul` 조합형 | 영문 · 한글 음절 | 16 | 14 KB |
| `galmuri9` | `galmuri9.m42f` | Galmuri9.bdf | 12,204 (한국어 세트) | 12 | 335 KB |
| `galmuri11` | `galmuri11.m42f` | Galmuri11.bdf | 12,257 (한국어 세트) | 16 | 408 KB |
| `galmuri11b` | `galmuri11b.m42f` | Galmuri11-Bold.bdf | 11,975 (한국어 세트) | 16 | 401 KB |
| `neodgm` | `neodgm.m42f` | neodgm.ttf 를 16 px 로 찍은 BDF (`tools/ttf2bdf.py`) | 11,994 (한국어 세트) | 16 | 450 KB |

- 원본: Galmuri **v2.40.4** (https://github.com/quiple/galmuri), `Galmuri-v2.40.4.zip` sha256 `c8b3d986…56e60e7`
- 라이선스: SIL Open Font License 1.1 — `OFL-Galmuri.txt` 를 글꼴과 함께 배포한다. 예약된 글꼴 이름(RFN) 없음
- 네오둥근모 원본: **v1.530** (https://github.com/neodgm/neodgm), `neodgm.ttf` sha256 `562c7812…fb101595`, `LICENSE.txt` sha256 `c1997f54…1fc0c2f0`. BDF 를 내놓지 않아 TTF 를 16 px 로 찍어 BDF 로 바꾼다 (Pillow 11.3.0 · fontTools 4.60.2 고정, `target/fonts-src/venv`)
- 네오둥근모 라이선스: SIL OFL 1.1 — `OFL-neodgm.txt` 를 함께 배포한다. **예약된 글꼴 이름(RFN) 있음**: "Neo둥근모" · "Neo둥근모 Code" · "NeoDunggeunmo" · "NeoDunggeunmo Code". 한국어 세트로 골라 담은 이 파일은 수정본이라 이 이름들을 글꼴 이름으로 쓰지 않는다 (Lua 이름 `neodgm` — 출처 밝히기는 된다)
- 2026-12-18 `galmuri11b` (굵음) · `neodgm` (둥근모꼴) 을 더했다. 펌웨어 런처용으로 골랐다가 런처 글자는 갈무리11 하나로 정해져서, 지금은 게임용 (기기 · 시뮬레이터 모두 등록)
- 다시 만들기: `tools/gen-fonts.sh` (받기 · 체크섬 확인 · 변환). 이 폴더의 `.m42f` 를 손으로 고치지 않는다
- 이 폴더에는 `.c` 가 없다 — 펌웨어 GLOB 빌드에 영향 없음. 펌웨어는 이 파일들을 플래시에 넣어(`.incbin` 또는 C 배열) 등록한다
