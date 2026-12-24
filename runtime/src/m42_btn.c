/* 버튼 상태 · 난수. */
#include "m42.h"
#include "m42_internal.h"

const char *const m42_btn_names[M42_BTN_COUNT] = { "up", "down", "left", "right", "a", "b", "start", "select" };

static uint8_t cur[M42_PLAYERS], prev[M42_PLAYERS]; /* 0 = 1번 사람 */

void m42_btn_set2(uint8_t p1, uint8_t p2)
{
  prev[0] = cur[0];
  prev[1] = cur[1];
  cur[0]  = p1;
  cur[1]  = p2;
}

void m42_btn_set(uint8_t mask) { m42_btn_set2(mask, 0); }

static int bit(uint8_t m, int k) { return (k >= 0 && k < M42_BTN_COUNT) ? (m >> k) & 1 : 0; }

int m42_btn_p(int k, int p)  { return p >= 1 && p <= M42_PLAYERS ? bit(cur[p - 1], k) : 0; }
int m42_btnp_p(int k, int p) { return p >= 1 && p <= M42_PLAYERS ? bit((uint8_t)(cur[p - 1] & ~prev[p - 1]), k) : 0; }
int m42_btn(int k)           { return m42_btn_p(k, 1); }
int m42_btnp(int k)          { return m42_btnp_p(k, 1); }

/* ── 터치 ── */

static int t_down, t_prev, t_x, t_y;

void m42_touch_set(int down, int x, int y)
{
  if (m42_net_lockstep()) down = 0; /* 2인용: 상대 기기는 모르는 입력이라 없는 것으로 */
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

/* 2인용을 시작할 때: 앞 게임에서 누르고 있던 것이 첫 btnp 를 가르지 않게 */
void m42_input_reset(void)
{
  cur[0] = cur[1] = prev[0] = prev[1] = 0;
  t_down = t_prev = t_x = t_y = 0;
}

static uint32_t rnd_state = 0x2545F491u;
static uint32_t rnd_other = 0x9E3779B9u; /* 2인용에서 그리는 동안 쓰는 난수 */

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

uint32_t m42_rnd_state(void) { return rnd_state; }

void m42_rnd_swap(void)
{
  uint32_t t = rnd_state;
  rnd_state  = rnd_other;
  rnd_other  = t;
}
