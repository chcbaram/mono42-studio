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
$BIN font "$SRC/Galmuri11-Bold.bdf" runtime/fonts/galmuri11b.m42f --set ko
cp "$SRC/LICENSE.txt" runtime/fonts/OFL-Galmuri.txt

# 네오둥근모 (neodgm): BDF 를 내놓지 않아 TTF 를 16 px 로 찍어 BDF 로 (tools/ttf2bdf.py).
# Pillow · fontTools 판을 고정해야 같은 결과가 나온다.
NVER=1.530
NSRC=target/fonts-src/neodgm-$NVER
NSHA=562c7812312cd2c878de8e7aed9fb8c25c5291480aab1a6b35627215fb101595
LSHA=c1997f54b659ff8bbe2addf4e7f03fb823db7d1b81b043fb2633183b1fc0c2f0
if [ ! -f "$NSRC/neodgm.ttf" ]; then
  mkdir -p "$NSRC"
  curl -sSfL -o "$NSRC/neodgm.ttf" "https://github.com/neodgm/neodgm/releases/download/v$NVER/neodgm.ttf"
  curl -sSfL -o "$NSRC/LICENSE.txt" "https://raw.githubusercontent.com/neodgm/neodgm/v$NVER/LICENSE.txt"
fi
echo "$NSHA  $NSRC/neodgm.ttf" | shasum -a 256 -c -
echo "$LSHA  $NSRC/LICENSE.txt" | shasum -a 256 -c -
VENV=target/fonts-src/venv
if [ ! -x "$VENV/bin/python" ]; then
  python3 -m venv "$VENV"
  "$VENV/bin/pip" install -q pillow==11.3.0 fonttools==4.60.2
fi
"$VENV/bin/python" tools/ttf2bdf.py "$NSRC/neodgm.ttf" 16 "$NSRC/neodgm16.bdf"
$BIN font "$NSRC/neodgm16.bdf" runtime/fonts/neodgm.m42f --set ko
cp "$NSRC/LICENSE.txt" runtime/fonts/OFL-neodgm.txt
