#!/bin/bash
# runtime/fonts/ 의 내장 글꼴(.m42f)을 원본에서 다시 만든다. 원본은 target/fonts-src/ 에 받는다 (체크섬 확인).
# 쓰기: tools/gen-fonts.sh
set -euo pipefail
cd "$(dirname "$0")/.."

VER=2.40.4
ZIP=Galmuri-v$VER.zip
SHA=c8b3d9861a62ae73c8b1178091401cd79994812437ef386413f6dd54856e60e7
SRC=target/fonts-src/galmuri-$VER

if [ ! -f "$SRC/Galmuri9.bdf" ]; then
  mkdir -p "$SRC"
  curl -sSfL -o "$SRC/$ZIP" "https://github.com/quiple/galmuri/releases/download/v$VER/$ZIP"
  echo "$SHA  $SRC/$ZIP" | shasum -a 256 -c -
  unzip -q -o "$SRC/$ZIP" -d "$SRC"
fi

cargo build -q -p mono42-studio
BIN=target/debug/mono42-studio
# 한국어 세트 (영문 · 문장 부호 · 기호 · 한글 자모 · 한글 음절 11,172자 · 전각), crates/assets/src/ranges.rs
$BIN font "$SRC/Galmuri9.bdf"  runtime/fonts/galmuri9.m42f  --set ko
$BIN font "$SRC/Galmuri11.bdf" runtime/fonts/galmuri11.m42f --set ko
cp "$SRC/LICENSE.txt" runtime/fonts/OFL-Galmuri.txt
