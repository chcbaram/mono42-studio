/*
 * MONO42 런타임 속도 측정 (Pico 2). 측정할 Lua 를 차례로 불러 프레임마다 m42_vm_frame 시간과 Lua 명령 수를 잰다.
 * 결과는 USB CDC 로 되풀이해 보낸다. 'b' 를 받으면 BOOTSEL 로 다시 켠다 (다음 UF2 굽기용).
 */
#include <stdio.h>
#include <string.h>

#include "m42.h"

void m42_poly_fx(const int32_t *xy, int n, int c); /* 런타임 안쪽 (m42_internal.h) — 정수 poly */
#include "pico/bootrom.h"
#include "pico/stdlib.h"
#include "hardware/clocks.h"
#include "hardware/vreg.h"

#define A(n) extern const char a_##n[], a_##n##_end[];
A(lua) A(int) A(tab) A(flt) A(loop) A(cube) A(cube_st) A(cube_art) A(cube_bat) A(draw) A(iso) A(isorot) A(blocks) A(bricks) A(bugtap) A(tiltball) A(galmuri11) A(galmuri9)

typedef struct { const char *name; const char *src; const char *end; int frames; } work_t;
static const work_t works[] = {
  { "lua",      a_lua,      a_lua_end,      120 },
  { "int",      a_int,      a_int_end,      60 },
  { "tab",      a_tab,      a_tab_end,      60 },
  { "flt",      a_flt,      a_flt_end,      60 },
  { "loop",     a_loop,     a_loop_end,     1 },
  { "cube",     a_cube,     a_cube_end,     300 },
  { "draw",     a_draw,     a_draw_end,     60 },
  { "iso",      a_iso,      a_iso_end,      60 },
  { "isorot",   a_isorot,   a_isorot_end,   60 },
  { "blocks",   a_blocks,   a_blocks_end,   600 },
  { "bricks",   a_bricks,   a_bricks_end,   600 },
  { "bugtap",   a_bugtap,   a_bugtap_end,   600 },
  { "tiltball", a_tiltball, a_tiltball_end, 600 },
};
#define NW (int)(sizeof(works) / sizeof(works[0]))

typedef struct { int ok; int done; uint32_t load_us, avg_us, max_us, avg_ki, max_ki, peak_kb; char err[96]; } res_t;
static res_t res[NW];
static int16_t snd_buf[600];
static uint32_t mix_us_idle, mix_us_8;

/* 프레임 f 의 버튼: 8 프레임마다 바뀌는 흉내 입력 (start · a 로 게임을 시작시키고 방향키를 섞는다). */
/* require 가 읽는 파일 (CUBE) */
static const char *reader(void *ctx, const char *path, size_t *len)
{
  (void)ctx;
  if (strcmp(path, "stages.lua") == 0) { *len = (size_t)(a_cube_st_end - a_cube_st); return a_cube_st; }
  if (strcmp(path, "art.lua") == 0) { *len = (size_t)(a_cube_art_end - a_cube_art); return a_cube_art; }
  if (strcmp(path, "art_battery.lua") == 0) { *len = (size_t)(a_cube_bat_end - a_cube_bat); return a_cube_bat; }
  return NULL;
}

/* 끝없는 반복 막기: 프레임 (불러오기) 하나가 LIMIT_MS 를 넘으면 타이머가 Lua 를 멈춘다 */
#define LIMIT_MS 1000
static int64_t on_limit(alarm_id_t id, void *ud)
{
  (void)id; (void)ud;
  m42_vm_interrupt();
  return 0;
}

static uint8_t fake_btn(int f)
{
  static const uint8_t pat[] = { 1 << M42_BTN_START, 0, 1 << M42_BTN_A, 1 << M42_BTN_LEFT, 1 << M42_BTN_RIGHT, 0,
                                 1 << M42_BTN_RIGHT, 1 << M42_BTN_A, 1 << M42_BTN_DOWN, 1 << M42_BTN_UP, 1 << M42_BTN_LEFT, 0 };
  return pat[(f / 8) % sizeof(pat)];
}

static void run_one(int i)
{
  const work_t *w = &works[i];
  res_t *r = &res[i];
  memset(r, 0, sizeof(*r));
  uint64_t   t0 = time_us_64();
  alarm_id_t al = add_alarm_in_ms(LIMIT_MS, on_limit, NULL, true);
  int        le = m42_vm_load(w->src, (size_t)(w->end - w->src), w->name);
  cancel_alarm(al);
  if (le)
  {
    snprintf(r->err, sizeof(r->err), "load: %s", m42_vm_error());
    return;
  }
  r->load_us = (uint32_t)(time_us_64() - t0);
  uint64_t sum_us = 0, sum_i = 0;
  for (int f = 0; f < w->frames; f++)
  {
    m42_btn_set(fake_btn(f));
    m42_touch_set((f / 20) % 2, (f * 7) % 400, (f * 13) % 300);
    m42_tilt_set(((f / 30) % 3 - 1) * 300, ((f / 45) % 3 - 1) * 300, 950);
    uint64_t   a  = time_us_64();
    alarm_id_t fa = add_alarm_in_ms(LIMIT_MS, on_limit, NULL, true);
    int        e  = m42_vm_frame();
    uint32_t   us = (uint32_t)(time_us_64() - a);
    cancel_alarm(fa);
    if (e)
    {
      snprintf(r->err, sizeof(r->err), "frame %d after %lu ms: %s", f, (unsigned long)(us / 1000), m42_vm_error());
      r->done = f;
      break;
    }
    r->done = f + 1;
    uint32_t ki = m42_vm_instr() / 1000;
    sum_us += us; sum_i += ki;
    if (us > r->max_us) r->max_us = us;
    if (ki > r->max_ki) r->max_ki = ki;
    char line[M42_LOG_LINE_MAX];
    while (m42_log_pop(line, sizeof(line)) >= 0) {}
  }
  if (r->done == 0) return;
  r->avg_us  = (uint32_t)(sum_us / r->done);
  r->avg_ki  = (uint32_t)(sum_i / r->done);
  r->peak_kb = (uint32_t)(m42_vm_heap_peak() / 1024);
  r->ok = 1;
  m42_vm_close();
}

static void bench_mix(void)
{
  m42_snd_reset();
  uint64_t a = time_us_64();
  for (int k = 0; k < 30; k++) m42_snd_mix(snd_buf, 533);
  mix_us_idle = (uint32_t)(time_us_64() - a) / 30;
  m42_snd_program(1, m42_snd_inst_find("piano"));
  for (int k = 0; k < 8; k++) m42_snd_note_on(1, 48 + k * 3, 100);
  a = time_us_64();
  for (int k = 0; k < 30; k++) m42_snd_mix(snd_buf, 533);
  mix_us_8 = (uint32_t)(time_us_64() - a) / 30;
  m42_snd_reset();
}

/* C 기준: 같은 일을 C 로 (정수 표 훑기 4096 번 × 4) — Lua 가 C 보다 몇 배 느린지. */
static volatile int32_t cgrid[1024];
static uint32_t c_us;
static void bench_c(void)
{
  for (int i = 0; i < 1024; i++) cgrid[i] = i % 7;
  uint64_t a = time_us_64();
  int32_t s = 0;
  for (int k = 0; k < 100; k++)
    for (int r = 0; r < 4; r++)
      for (int y = 0; y < 32; y++)
        for (int x = 1; x <= 32; x++) s += cgrid[y * 32 + x - 1] * (x / 3);
  c_us = (uint32_t)((time_us_64() - a) / 100);
  cgrid[0] = s;
}

/* C 그리기 함수별 시간 (µs, 한 번) */
static uint32_t d_cls, d_clsg, d_rect, d_rectg, d_hl, d_dl, d_txt, d_txt11, d_spr;
static uint32_t d_pq36, d_pq150, d_po150, d_pw150, d_fx1, d_fx36, d_ln24; /* poly 채우기 (×10 µs): 4 각 36 줄 · 4 각 150 줄 · 8 각 150 줄 · 4 각 150 줄 넓게 */
#define TIME(var, n, stmt) do { uint64_t _a = time_us_64(); for (int _k = 0; _k < (n); _k++) { stmt; } var = (uint32_t)((time_us_64() - _a) / (n)); } while (0)
static void bench_draw_c(void)
{
  static char rows[16 * 16 + 1];
  for (int i = 0; i < 256; i++) rows[i] = "#o:+%."[(i * 7 + i / 16) % 6];
  m42_spr_def("t", 16, 16, rows);
  int si = m42_spr_find("t");
  TIME(d_cls, 20, m42_cls(0));
  TIME(d_clsg, 20, m42_cls(M42_GRAY(8)));
  TIME(d_rect, 20, m42_rect(0, 0, 400, 300, 1, 1));
  TIME(d_rectg, 20, m42_rect(0, 0, 400, 300, M42_GRAY(8), 1));
  TIME(d_hl, 200, m42_line(0, _k % 300, 399, _k % 300, 1));
  TIME(d_dl, 200, m42_line(0, 0, 399, 299, 1));
  TIME(d_txt, 50, m42_text(0, 0, "MONO42 speed test 0123456789", 1));
  m42_font_use("galmuri11");
  TIME(d_txt11, 50, m42_text(0, 0, "MONO42 속도 시험 0123456789", 1));
  m42_font_use("default");
  TIME(d_spr, 200, m42_spr_draw(si, (_k * 13) % 380, (_k * 7) % 280, 0, 1));
  /* poly: CUBE 옆면 크기 (24 × 36 줄) · 큰 것 · 변 8 개 · 넓은 것 — 회색, 10 번 평균의 10 배 (소수 한 자리) */
  static const double q36[]  = { 224, 112, 200, 124, 200, 100, 224, 88 };
  static const double q150[] = { 124, 112, 100, 124, 100, 250, 124, 238 };
  static const double o150[] = { 112, 100, 120, 110, 124, 140, 124, 238, 112, 250, 104, 240, 100, 200, 100, 112 };
  static const double w150[] = { 324, 100, 20, 124, 20, 250, 324, 226 };
  uint64_t a;
  a = time_us_64(); for (int k = 0; k < 100; k++) m42_poly(q36, 4, M42_GRAY(8), 1); d_pq36 = (uint32_t)((time_us_64() - a) / 10);
  a = time_us_64(); for (int k = 0; k < 100; k++) m42_poly(q150, 4, M42_GRAY(8), 1); d_pq150 = (uint32_t)((time_us_64() - a) / 10);
  a = time_us_64(); for (int k = 0; k < 100; k++) m42_poly(o150, 8, M42_GRAY(8), 1); d_po150 = (uint32_t)((time_us_64() - a) / 10);
  a = time_us_64(); for (int k = 0; k < 100; k++) m42_poly(w150, 4, M42_GRAY(8), 1); d_pw150 = (uint32_t)((time_us_64() - a) / 10);
  /* 정수 poly (iso · 정수 좌표 Lua poly 가 쓰는 길): 한 줄짜리 (= 한 번 고정 몫) · 36 줄. 선 24 점 (iso 테두리 한 변) */
  static const int32_t f1[]  = { 200 * 256, 100 * 256, 224 * 256, 100 * 256, 224 * 256, 101 * 256, 200 * 256, 101 * 256 };
  static const int32_t f36[] = { 224 * 256, 112 * 256, 200 * 256, 124 * 256, 200 * 256, 100 * 256, 224 * 256, 88 * 256 };
  a = time_us_64(); for (int k = 0; k < 100; k++) m42_poly_fx(f1, 4, M42_GRAY(8)); d_fx1 = (uint32_t)((time_us_64() - a) / 10);
  a = time_us_64(); for (int k = 0; k < 100; k++) m42_poly_fx(f36, 4, M42_GRAY(8)); d_fx36 = (uint32_t)((time_us_64() - a) / 10);
  a = time_us_64(); for (int k = 0; k < 100; k++) m42_line(200, 100, 224, 112, 1); d_ln24 = (uint32_t)((time_us_64() - a) / 10);
}

static void report(void)
{
  printf("\n=== %s  clk %lu MHz ===\n", BENCH_NAME, (unsigned long)(clock_get_hz(clk_sys) / 1000000));
  printf("%-9s %8s %8s %8s %8s %8s %7s %6s\n", "work", "load_ms", "avg_ms", "max_ms", "avg_ki", "max_ki", "us/ki", "heapKB");
  for (int i = 0; i < NW; i++)
  {
    const res_t *r = &res[i];
    if (!r->ok) { printf("%-9s ERROR %.60s\n", works[i].name, r->err); continue; }
    printf("%-9s %8.1f %8.2f %8.2f %8lu %8lu %7.2f %6lu\n", works[i].name, r->load_us / 1000.0, r->avg_us / 1000.0,
           r->max_us / 1000.0, (unsigned long)r->avg_ki, (unsigned long)r->max_ki,
           r->avg_ki ? (double)r->avg_us / r->avg_ki : 0.0, (unsigned long)r->peak_kb);
    if (r->err[0]) printf("%-9s   (%d frames, then %.60s)\n", "", r->done, r->err);
  }
  printf("snd_mix 533 samples (1 frame @30fps): idle %.2f ms, 8 notes %.2f ms\n", mix_us_idle / 1000.0, mix_us_8 / 1000.0);
  printf("C same as 'int' (4096 iters): %lu us  => %lu cycles/iter\n", (unsigned long)c_us,
         (unsigned long)(c_us * (clock_get_hz(clk_sys) / 1000000) / 4096));
  printf("draw (us): cls %lu, cls gray %lu, rect fill 400x300 %lu, gray %lu, hline 400 %lu, diag 400x300 %lu,\n"
         "           text 28 chars default %lu, galmuri11 %lu, spr 16x16 %lu\n",
         (unsigned long)d_cls, (unsigned long)d_clsg, (unsigned long)d_rect, (unsigned long)d_rectg, (unsigned long)d_hl,
         (unsigned long)d_dl, (unsigned long)d_txt, (unsigned long)d_txt11, (unsigned long)d_spr);
  printf("poly fill gray (us x10): quad 36 rows %lu, quad 150 rows %lu, oct 150 rows %lu, wide quad 150 rows %lu\n",
         (unsigned long)d_pq36, (unsigned long)d_pq150, (unsigned long)d_po150, (unsigned long)d_pw150);
  printf("poly_fx (us x10): 1 row %lu, 36 rows %lu; line 24 pts %lu\n", (unsigned long)d_fx1, (unsigned long)d_fx36, (unsigned long)d_ln24);
  printf("=== end ===\n");
}

int main(void)
{
#ifdef BENCH_MHZ
#ifdef BENCH_VREG
  vreg_set_voltage(BENCH_VREG);
  sleep_ms(10);
#endif
  set_sys_clock_khz(BENCH_MHZ * 1000, true);
#endif
  stdio_init_all();
  m42_vm_set_reader(reader, NULL);
  m42_font_add("galmuri9", (const uint8_t *)a_galmuri9, (size_t)(a_galmuri9_end - a_galmuri9));
  m42_font_add("galmuri11", (const uint8_t *)a_galmuri11, (size_t)(a_galmuri11_end - a_galmuri11));
  for (int i = 0; i < NW; i++) run_one(i);
  bench_mix();
  bench_c();
  bench_draw_c();
  while (true)
  {
    report();
    for (int k = 0; k < 30; k++)
    {
      int c = getchar_timeout_us(100000);
      if (c == 'b') reset_usb_boot(0, 0);
    }
  }
}
