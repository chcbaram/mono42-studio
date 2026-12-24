# Lua 원본

- 판: **Lua 5.4.9** (https://www.lua.org/ftp/lua-5.4.9.tar.gz, 2026-12-06 받음)
- sha256: `2335b6c582a52654f94612bf10d2f4672805d05329aa6568b1d8cd9e5c6fb8e6`
- 라이선스: MIT (`lua.h` 끝의 저작권 문구)
- `src/` 는 원본 그대로 두되, 쓰지 않는 파일은 뺐다: 실행 파일 `lua.c` · `luac.c`, 라이브러리 `linit.c` · `liolib.c` · `loslib.c` · `loadlib.c` · `ldblib.c` (게임에 파일 · OS · 디버그를 열지 않는다, `runtime/src/m42_lua.c` 가 필요한 것만 연다).
  남은 파일은 **폴더째 모두 빌드하면 된다** — 펌웨어(rp2350-pico2 구조)의 `GLOB_RECURSE ap/*.c` 와 시뮬레이터 `build.rs` 가 같은 목록을 쓴다.
- 남은 파일은 수정하지 않는다. 예외 하나: `luaconf.h` 끝의 「Local configuration」 자리 (Lua 가 고쳐 쓰라고 비워 둔 곳) 에 `luai_makeseed` · `l_randomizePivot` 를 고정했다 (2026-12-24, 2인용에서 두 기기의 `pairs` 차례가 같게 — docs/15-net.md). 판을 올릴 때 다시 넣는다 (그 밖의 설정은 빌드 쪽 `-D` 나 `runtime/src/m42_config.h` 로).
