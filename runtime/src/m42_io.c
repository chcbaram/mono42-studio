/*
 * 진동 · 기울기 (기기: 진동 모터, IMU I2C0 0x6A).
 *
 * 진동: 게임이 vibrate(ms) · vibrate({켬, 끔, 켬, …}) 로 정하고, 런타임이 프레임마다 시간을 줄인다
 * (m42_vm_frame 처음에 앞 프레임 몫 1000/fps ms). 호스트는 프레임마다 m42_vm_frame 뒤에 m42_vibe() 로 세기(0~255)를
 * 읽어 모터를 켠다 — 켠 칸은 한 프레임보다 짧아도 한 번은 읽히고, ceil(ms / 프레임) 프레임 동안 켜진다.
 * 기울기: 호스트가 IMU 를 읽어 m42_tilt_set(x, y, z) (mg) 로 넣는다. 놓은 판 = (0, 0, 1000).
 *   x + : 오른쪽이 내려감 (공이 오른쪽으로 구름), y + : 아래(사람 쪽)가 내려감 (공이 화면 아래로 구름).
 *
 * Lua:
 *   vibrate(ms, [세기 0~1])            ms 동안 (최대 5000). vibrate(0) = 멈춤
 *   vibrate({켬, 끔, 켬, …}, [세기])    무늬 (ms, 16 개까지)
 *   vibrating() -> 참/거짓
 *   tilt() -> x, y, z                  g 단위 (-1 ~ 1 쯤, 놓은 판 = 0, 0, 1)
 *
 * 시각: 호스트가 현지 시각을 m42_clock_set(초) 로 넣는다 (1970-01-01 00:00 부터, 시간대를 더한 값 — 기기 RTC 는
 * 현지 시각 그대로라 그대로 바꾸면 된다). 런타임은 프레임마다 1/fps 초씩 앞으로 센다 (m42_clock_tick).
 * 호스트가 다시 넣을 때까지 이어 세므로, RTC 는 가끔 (예: 1분마다) 읽어도 된다.
 *   date() -> { year, month, day, hour, min, sec, wday (1 = 일요일 … 7 = 토요일), yday }, 모르면 nil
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
static int64_t  clk_base;  /* m42_clock_set 의 초 */
static uint32_t clk_frames;
static int      clk_fps = M42_FPS_DEFAULT, clk_ok;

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
  int off = m42_net_lockstep(); /* 2인용: 놓은 판 */
  if (x_mg) *x_mg = off ? 0 : tilt_x;
  if (y_mg) *y_mg = off ? 0 : tilt_y;
  if (z_mg) *z_mg = off ? 1000 : tilt_z;
}

void m42_clock_set(int64_t sec)
{
  clk_base   = sec;
  clk_frames = 0;
  clk_ok     = 1;
}

void m42_clock_tick(int fps)
{
  if (fps > 0 && fps != clk_fps) /* fps 가 바뀌면 지금까지 센 것을 초에 넣고 다시 */
  {
    clk_base += clk_frames / clk_fps;
    clk_frames = 0;
    clk_fps    = fps;
  }
  clk_frames++;
}

int m42_clock(int64_t *sec)
{
  if (sec) *sec = clk_base + clk_frames / clk_fps;
  return clk_ok && !m42_net_lockstep(); /* 2인용: 두 기기의 시계가 달라 모르는 것으로 */
}

/* 1970-01-01 부터 날 수 → 년 · 월 · 일 (그레고리력, H. Hinnant civil_from_days) */
static void civil(int64_t z, int *y, int *m, int *d)
{
  z += 719468;
  int64_t  era = (z >= 0 ? z : z - 146096) / 146097;
  uint32_t doe = (uint32_t)(z - era * 146097);
  uint32_t yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
  uint32_t doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
  uint32_t mp  = (5 * doy + 2) / 153;
  *d           = (int)(doy - (153 * mp + 2) / 5 + 1);
  *m           = (int)(mp < 10 ? mp + 3 : mp - 9);
  *y           = (int)(yoe + era * 400 + (*m <= 2));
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

static int l_date(lua_State *l)
{
  int64_t s;
  if (!m42_clock(&s))
  {
    lua_pushnil(l);
    return 1;
  }
  int64_t days = s >= 0 ? s / 86400 : (s - 86399) / 86400;
  int     sod  = (int)(s - days * 86400);
  int     y, m, d;
  civil(days, &y, &m, &d);
  int64_t jan1;
  { /* 1월 1일의 날 수 (yday 를 구하려고) */
    int64_t yy = y - 1, era = (yy >= 0 ? yy : yy - 399) / 400;
    int64_t yoe = yy - era * 400, doe = yoe * 365 + yoe / 4 - yoe / 100 + 306;
    jan1 = era * 146097 + doe - 719468;
  }
  lua_createtable(l, 0, 8);
  lua_pushinteger(l, y);                            lua_setfield(l, -2, "year");
  lua_pushinteger(l, m);                            lua_setfield(l, -2, "month");
  lua_pushinteger(l, d);                            lua_setfield(l, -2, "day");
  lua_pushinteger(l, sod / 3600);                   lua_setfield(l, -2, "hour");
  lua_pushinteger(l, sod / 60 % 60);                lua_setfield(l, -2, "min");
  lua_pushinteger(l, sod % 60);                     lua_setfield(l, -2, "sec");
  lua_pushinteger(l, ((days % 7 + 7) % 7 + 4) % 7 + 1); lua_setfield(l, -2, "wday"); /* 1970-01-01 = 목요일 */
  lua_pushinteger(l, days - jan1 + 1);              lua_setfield(l, -2, "yday");
  return 1;
}

void m42_io_open(lua_State *l)
{
  lua_register(l, "date", l_date);
  lua_register(l, "vibrate", l_vibrate);
  lua_register(l, "vibrating", l_vibrating);
  lua_register(l, "tilt", l_tilt);
  m42_vibe_reset();
}
