/* Pico 2 (SRAM 520 KB, PSRAM 없음) 에 맞춘 런타임 설정. 실기기는 PSRAM 에 Lua 힙 1 MB · 스프라이트 128 KB. */
#define M42_SPR_POOL_BYTES     (32 * 1024)
#define M42_LOG_LINES          16
/* 한도는 크게 두고 실제 SRAM (malloc 실패) 이 막게 한다 — Lua 는 실패하면 GC 를 다 돌리고 다시 해 본다 */
#define M42_HEAP_LIMIT_DEFAULT (1024u * 1024u)
/* 기기 방식: 명령 수 hook 없음, 타이머가 m42_vm_interrupt. 변형 "count" 만 1 (명령 수 보기) */
#ifndef M42_COUNT_INSTR
#define M42_COUNT_INSTR 0
#endif
