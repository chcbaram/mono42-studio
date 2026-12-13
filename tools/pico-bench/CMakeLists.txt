# MONO42 런타임 속도 측정 펌웨어 (Raspberry Pi Pico 2, RP2350 150 MHz, PSRAM 없음).
# 쓰기: tools/pico-bench/run.sh [변형 ...]   (빌드 → UF2 굽기 → USB 로 결과 읽기). 결과: docs/12-device-speed.md
cmake_minimum_required(VERSION 3.13)
set(PICO_BOARD pico2)
include($ENV{PICO_SDK_PATH}/external/pico_sdk_import.cmake)
project(m42bench C CXX ASM)
pico_sdk_init()

get_filename_component(REPO ${CMAKE_CURRENT_SOURCE_DIR}/../.. ABSOLUTE)
file(GLOB RT_SRC ${REPO}/runtime/src/*.c)
file(GLOB LUA_SRC ${REPO}/runtime/lua/src/*.c)
# iso 측정 돌리는 판 = 앞에 ISO_ROT = true 한 줄
file(READ ${CMAKE_CURRENT_SOURCE_DIR}/bench_iso.lua ISO_SRC)
file(WRITE ${CMAKE_CURRENT_BINARY_DIR}/bench_isorot.lua "ISO_ROT = true\n${ISO_SRC}")
set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS ${CMAKE_CURRENT_SOURCE_DIR}/bench_iso.lua)
configure_file(assets.S.in ${CMAKE_CURRENT_BINARY_DIR}/assets.S @ONLY)

# Lua 32 비트 변형: luaconf.h 가 LUA_32BITS 를 0 으로 못박아 두어서, 빌드 폴더에 복사해 1 로 고친다 (저장소는 그대로).
set(LUA32 ${CMAKE_CURRENT_BINARY_DIR}/lua32)
file(COPY ${REPO}/runtime/lua/src/ DESTINATION ${LUA32})
file(READ ${LUA32}/luaconf.h CONF)
string(REPLACE "#define LUA_32BITS\t0" "#define LUA_32BITS\t1" CONF "${CONF}")
file(WRITE ${LUA32}/luaconf.h "${CONF}")
file(GLOB LUA32_SRC ${LUA32}/*.c)
set_source_files_properties(${LUA_SRC} ${LUA32_SRC} PROPERTIES COMPILE_OPTIONS "-w")

# 변형: 이름 · Lua 소스 폴더
function(bench_target NAME LUADIR)
  file(GLOB SRC ${LUADIR}/*.c)
  add_executable(${NAME} main.c ${CMAKE_CURRENT_BINARY_DIR}/assets.S ${RT_SRC} ${SRC})
  target_include_directories(${NAME} PRIVATE ${CMAKE_CURRENT_SOURCE_DIR} ${REPO}/runtime/include ${LUADIR})
  target_compile_definitions(${NAME} PRIVATE BENCH_NAME="${NAME}")
  target_compile_definitions(${NAME} PRIVATE PICO_MALLOC_PANIC=0)  # 메모리가 모자라면 멈추지 말고 NULL (Lua 오류로)
  target_link_libraries(${NAME} pico_stdlib pico_bootrom hardware_vreg)
  pico_enable_stdio_usb(${NAME} 1)
  pico_enable_stdio_uart(${NAME} 0)
  pico_add_extra_outputs(${NAME})
endfunction()

bench_target(bench_count  ${REPO}/runtime/lua/src)  # 시뮬레이터와 같은 명령 수 hook (명령 수를 보려고)
target_compile_definitions(bench_count PRIVATE M42_COUNT_INSTR=1)
bench_target(bench_xip    ${REPO}/runtime/lua/src)  # 기기 방식: hook 없음 · 타이머 중단, Lua 64 비트
bench_target(bench_fast32 ${LUA32})                 # Lua 32 비트 (int32 · float)
# 오버클럭 (기기 방식 그대로, 클럭만): 200 MHz 는 기본 전압, 250 MHz 는 1.20 V. 플래시는 클럭 / 2 (pico2.h)
bench_target(bench_oc200 ${REPO}/runtime/lua/src)
target_compile_definitions(bench_oc200 PRIVATE BENCH_MHZ=200)
bench_target(bench_oc250 ${REPO}/runtime/lua/src)
target_compile_definitions(bench_oc250 PRIVATE BENCH_MHZ=250 BENCH_VREG=VREG_VOLTAGE_1_20)
# 코드 전체를 SRAM 에서 (XIP 캐시 영향 확인용). 글꼴은 .flashdata 라 플래시에 남는다
bench_target(bench_ram ${REPO}/runtime/lua/src)
pico_set_binary_type(bench_ram copy_to_ram)
