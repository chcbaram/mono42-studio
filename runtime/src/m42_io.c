/*
 * 진동 · 기울기 (기기: 진동 모터, IMU I2C0 0x6A).
 *
 * 진동: 게임이 vibrate(ms) · vibrate({켬, 끔, 켬, …}) 로 정하고, 런타임이 프레임마다 시간을 줄인다
 * (m42_vm_frame 끝에서 1000/fps ms). 호스트는 프레임마다 m42_vibe() 로 세기(0~255)를 읽어 모터를 켠다.
 * 기울기: 호스트가 IMU 를 읽어 m42_tilt_set(x, y, z) (mg) 로 넣는다. 놓은 판 = (0, 0, 1000).
 *   x + : 오른쪽이 내려감 (공이 오른쪽으로 구름), y + : 아래(사람 쪽)가 내려감 (공이 화면 아래로 구름).
 *
 * Lua:
 *   vibrate(ms, [세기 0~1])            ms 동안 (최대 5000). vibrate(0) = 멈춤
 *   vibrate({켬, 끔, 켬, …}, [세기])    무늬 (ms, 16 개까지)
 *   vibrating() -> 참/거짓
 *   tilt() -> x, y, z                  g 단위 (-1 ~ 1 쯤, 놓은 판 = 0, 0, 1)
 */
#include "m42.h"
#include "m42_internal.h"

#include "lauxlib.h"

#define STEPS   16
#define STEP_MS 5000

static uint16_t steps[STEPS];
static int      nsteps, idx;
static int32_t  left;
static uint8_t  level;
static int16_t  tilt_x, tilt_y, tilt_z = 1000;

void m42_vibrate(const uint16_t *ms, int n, uint8_t strength)
{
  if (n > STEPS) n = STEPS;
  nsteps = 0;
  for (int i = 0; i < n; i++) steps[nsteps++] = ms[i] > STEP_MS ? STEP_MS : ms[i];
  idx   = 0;
  left  = nsteps ? steps[0] : 0;
  level = strength;
  m42_vibe_advance(0); /* 0 ms 칸 건너뛰기 */
}

uint8_t m42_vibe(void)
{
  return (nsteps && idx % 2 == 0 && left > 0) ? level : 0;
}

void m42_vibe_advance(int ms)
{
  while (nsteps)
  {
    if (left > ms)
    {
      left -= ms;
      return;
    }
    ms -= left;
    if (++idx >= nsteps)
    {
      nsteps = 0;
      return;
    }
    left = steps[idx];
  }
}

void m42_vibe_reset(void)
{
  nsteps = 0;
  left   = 0;
}

void m42_tilt_set(int x_mg, int y_mg, int z_mg)
{
  int16_t c = 4000; /* ±4 g 로 자름 */
  tilt_x = (int16_t)(x_mg < -c ? -c : x_mg > c ? c : x_mg);
  tilt_y = (int16_t)(y_mg < -c ? -c : y_mg > c ? c : y_mg);
  tilt_z = (int16_t)(z_mg < -c ? -c : z_mg > c ? c : z_mg);
}

void m42_tilt(int *x_mg, int *y_mg, int *z_mg)
{
  if (x_mg) *x_mg = tilt_x;
  if (y_mg) *y_mg = tilt_y;
  if (z_mg) *z_mg = tilt_z;
}

/* ── Lua ── */

static int l_vibrate(lua_State *l)
{
  uint16_t ms[STEPS];
  int      n = 0;
  if (lua_istable(l, 1))
  {
    n = (int)lua_rawlen(l, 1);
    if (n > STEPS) return luaL_error(l, "vibrate: at most %d steps", STEPS);
    for (int i = 0; i < n; i++)
    {
      lua_rawgeti(l, 1, i + 1);
      lua_Integer v = luaL_checkinteger(l, -1);
      lua_pop(l, 1);
      ms[i] = (uint16_t)(v < 0 ? 0 : v > STEP_MS ? STEP_MS : v);
    }
  }
  else
  {
    lua_Integer v = luaL_checkinteger(l, 1);
    ms[0] = (uint16_t)(v < 0 ? 0 : v > STEP_MS ? STEP_MS : v);
    n     = 1;
  }
  lua_Number s = luaL_optnumber(l, 2, 1.0);
  s            = s < 0 ? 0 : s > 1 ? 1 : s;
  m42_vibrate(ms, n, (uint8_t)(s * 255 + 0.5));
  return 0;
}

static int l_vibrating(lua_State *l)
{
  lua_pushboolean(l, m42_vibe() > 0);
  return 1;
}

static int l_tilt(lua_State *l)
{
  int x, y, z;
  m42_tilt(&x, &y, &z);
  lua_pushnumber(l, x / 1000.0);
  lua_pushnumber(l, y / 1000.0);
  lua_pushnumber(l, z / 1000.0);
  return 3;
}

void m42_io_open(lua_State *l)
{
  lua_register(l, "vibrate", l_vibrate);
  lua_register(l, "vibrating", l_vibrating);
  lua_register(l, "tilt", l_tilt);
  m42_vibe_reset();
}
