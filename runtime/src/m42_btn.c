/* 버튼 상태 · 난수. */
#include "m42.h"

const char *const m42_btn_names[M42_BTN_COUNT] = { "up", "down", "left", "right", "a", "b", "start", "select" };

static uint8_t cur, prev;

void m42_btn_set(uint8_t mask)
{
  prev = cur;
  cur  = mask;
}

int m42_btn(int k)
{
  return (k >= 0 && k < M42_BTN_COUNT) ? (cur >> k) & 1 : 0;
}

int m42_btnp(int k)
{
  return (k >= 0 && k < M42_BTN_COUNT) ? ((cur & ~prev) >> k) & 1 : 0;
}

/* ── 터치 ── */

static int t_down, t_prev, t_x, t_y;

void m42_touch_set(int down, int x, int y)
{
  t_prev = t_down;
  t_down = down != 0;
  if (t_down) /* 떼면 자리는 그대로 (touchr 가 마지막 자리를 준다) */
  {
    t_x = x < 0 ? 0 : x >= M42_SCREEN_W ? M42_SCREEN_W - 1 : x;
    t_y = y < 0 ? 0 : y >= M42_SCREEN_H ? M42_SCREEN_H - 1 : y;
  }
}

static int touch_out(int on, int *x, int *y)
{
  if (on)
  {
    if (x) *x = t_x;
    if (y) *y = t_y;
  }
  return on;
}

int m42_touch(int *x, int *y) { return touch_out(t_down, x, y); }
int m42_touchp(int *x, int *y) { return touch_out(t_down && !t_prev, x, y); }
int m42_touchr(int *x, int *y) { return touch_out(!t_down && t_prev, x, y); }

static uint32_t rnd_state = 0x2545F491u;

void m42_rnd_seed(uint32_t seed)
{
  rnd_state = seed ? seed : 0x2545F491u;
}

uint32_t m42_rnd_u32(void)
{
  uint32_t x = rnd_state;
  x ^= x << 13;
  x ^= x >> 17;
  x ^= x << 5;
  return rnd_state = x;
}
