# 13. 게임 표지 (cover)

기기 런처가 게임을 고를 때 보여 주는 그림. 2026-12-18 펌웨어 세션 · 사용자와 정했다 (펌웨어 52 런처 · 53 SD 카트).

## 규격

| 항목 | 값 |
|---|---|
| 파일 | 카트 폴더의 `cover.pbm`, `cart.json` 에 `"cover": "cover.pbm"` (카트 안 상대 경로) |
| 형식 | **PBM P4** (바이너리) 200 × 150, 1 = 검정, 줄마다 25 바이트, MSB 가 왼쪽 점 — 런타임 화면 버퍼와 같은 뜻. 머리 `P4\n200 150\n` (11 B) + 3,750 B |
| 런처 | 카드 보기 가운데 200 × 150 그대로, 이웃 카드 80 × 60 으로 줄임, 목록 보기 오른쪽 200 × 150 |
| 없을 때 | 기기가 게임을 화면 없이 30 프레임 돌려 찍고 400 × 300 → 200 × 150 (2 × 2 에 검정이 하나라도 있으면 검정 — 평균을 내면 글자가 사라짐). `cover` 가 있어도 크기가 다르거나 읽을 수 없으면 이 방식 |

- PBM 은 표준이라 맥에서 그대로 열린다 (Finder 미리보기 · 미리보기 앱 · `sips`). VS Code 는 못 열어서 변환기가 PNG 미리보기를 같이 만든다.
- `run` 명령은 `cover` 가 있는데 파일이 없거나 200 × 150 PBM P4 가 아니면 「주의」 줄을 낸다 (`Project::cover_problem`).

## 만드는 법: 그림 생성 → 1 비트

사용자가 고른 방법 (2026-12-18): 로컬 그림 생성 환경 `~/hdd/develop/ai-img` (ComfyUI + FLUX.2 klein 4B, Apache-2.0 — 그 폴더의 `CLAUDE.md`) 으로 큰 그림을 만들고 `tools/png2cover.py` 로 줄인다. 시뮬레이터 화면 고르기 · `cover.lua` 는 하지 않기로.

```sh
cd ~/hdd/develop/ai-img && source env.sh
python tools/gen.py "black and white high contrast illustration, <게임 장면>, bold large shapes, clean flat shading, strong silhouette, white background, no text, video game cover art, 1-bit style" -W 1024 -H 768 -n 8 --seed 300 --name <id>_cover
cd ~/hdd/git/mono42-studio
python3 tools/png2cover.py <배치>/<id>_cover_s30N.png games/<id>/cover.pbm --mode threshold
```

- `png2cover.py`: 가운데 4:3 (또는 `--box`) → 200 × 150 → 밝기 펴기 → `--white` 보다 밝은 곳은 흰색 · `--black` 보다 어두운 곳은 검정 → 1 비트 (`fs` 오차 확산 · `bayer` 4×4 무늬 · `threshold` 문턱). `<이름>_preview.png` 에 세 방식을 2 배로 나란히 보여 주니 보고 `--mode` 를 고른다.
- 요령 (CUBE 로 해 봄): 흰 바탕 · 큰 덩어리 · 강한 명암으로 시키면 200 × 150 에서도 또렷하다. 선 · 면이 분명한 그림은 `threshold` 가 가장 깨끗하고, 회색이 많은 그림은 `fs`. 글자는 그림에 넣지 않는다 (작아서 뭉개진다 — 제목은 런처가 따로 쓴다).
- 캐릭터가 게임 속 모습과 같아야 하면 게임 그림을 참조로 주는 편집 생성 (`--ref`) 을 쓴다 (ai-img `CLAUDE.md`).
- 넣은 표지: `games/cube/cover.pbm` (2026-12-18, 애니풍 — 게임 화면과 달라도 된다. 출처 · 지시문 · 변환 값은 `games/cube/design.md` 「표지」).
- `games/bball/cover.pbm` (2027-01-02, 점프 슛과 블록 — `games/bball/design.md` 「표지」).
- 그림은 재배포가 허락된 것만 (직접 만든 것 · Apache-2.0 모델로 생성한 것 · CC0).
