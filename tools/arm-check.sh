#!/bin/bash
# runtime/ 을 펌웨어(rp2350-pico2 구조, pico-sdk)와 같은 조건(Cortex-M33, -Wall)으로 컴파일만 해 보고 크기를 보인다.
# 링크는 하지 않는다 (pico-sdk 없이). 쓰기: tools/arm-check.sh [출력 폴더]
cd "$(dirname "$0")/.."
O=${1:-target/arm-check}; mkdir -p "$O"; rm -f "$O"/*.o
FL=(-mcpu=cortex-m33 -mthumb -mfloat-abi=softfp -mfpu=fpv5-sp-d16 -Os -std=c11 -ffunction-sections -fdata-sections -Wall -Wno-format -Wno-unused-function -Wno-maybe-uninitialized)
fail=0
for f in runtime/src/*.c; do arm-none-eabi-gcc "${FL[@]}" -Iruntime/include -Iruntime/lua/src -c "$f" -o "$O/$(basename "$f" .c).o" || fail=1; done
for f in runtime/lua/src/*.c; do arm-none-eabi-gcc "${FL[@]}" -w -Iruntime/lua/src -c "$f" -o "$O/lua_$(basename "$f" .c).o" || fail=1; done
echo "fail=$fail"
arm-none-eabi-gcc --version | head -1
echo "== runtime"; arm-none-eabi-size -t "$O"/m42_*.o
echo "== lua"; arm-none-eabi-size -t "$O"/lua_*.o | tail -1
