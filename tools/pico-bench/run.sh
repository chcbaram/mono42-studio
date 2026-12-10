#!/bin/bash
# 빌드 → BOOTSEL 상태의 Pico 2 에 굽기 → USB 로 결과 읽기. 쓰기: tools/pico-bench/run.sh [변형 ...]
# 변형: xip (기본) xip32 ram nohook fast32. 보드가 측정 펌웨어를 돌리고 있으면 읽은 뒤 'b' 로 BOOTSEL 로 돌려 다음 변형을 굽는다.
set -e
cd "$(dirname "$0")"
: "${PICO_SDK_PATH:?PICO_SDK_PATH 가 없다 (docs/12-device-speed.md)}"
[ -f build/build.ninja ] || cmake -S . -B build -G Ninja >/dev/null
cmake --build build >/dev/null
for v in "${@:-xip}"; do
  if ! ls /Volumes/RP2350/INFO_UF2.TXT >/dev/null 2>&1 && ls /dev/cu.usbmodem* >/dev/null 2>&1; then
    python3 -c "import glob,serial; s=serial.Serial(sorted(glob.glob('/dev/cu.usbmodem*'))[0]); s.write(b'b')" || true
  fi
  until ls /Volumes/RP2350/INFO_UF2.TXT >/dev/null 2>&1; do sleep 1; done
  cp -X "build/bench_$v.uf2" /Volumes/RP2350/ 2>/dev/null || true
  sleep 3
  python3 read.py
done
