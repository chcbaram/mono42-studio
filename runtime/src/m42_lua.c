/*
 * Lua 5.4 VM 과 게임 API v1 바인딩.
 *
 * - 힙은 m42_vm_set_heap_limit 한도까지만 (기기 Lua 힙 한도를 시뮬레이터에서도 같게).
 * - 끝없는 반복 막기 두 가지 (M42_COUNT_INSTR):
 *   1 (시뮬레이터) 프레임마다 Lua 명령 수를 센다 (1000 단위 hook). M42_FRAME_INSTR_MAX 를 넘으면 오류로 멈춘다.
 *   0 (기기)       hook 을 걸지 않는다 — Lua 5.4 는 hook 이 있으면 명령마다 검사해서 Lua 가 2 배 느려진다 (docs/12).
 *                  호스트 타이머가 시간을 넘기면 m42_vm_interrupt() 를 부르고, 그때 건 hook 이 오류를 낸다.
 * - 여는 라이브러리: base(일부 제외) · string · table · math · utf8 · coroutine. 파일 · OS · 디버그는 열지 않는다.
 *
 * API (docs/00-handoff.md 5.4절 초안 중 지금 되는 것):
 *   cls([c])  pset(x,y,[c])  pget(x,y)  line(x0,y0,x1,y1,[c])
 *   clip([x,y,w,h])  screen_save()  screen_load([dx, dy])  fog(blobs, [opt])
 *   rect(x,y,w,h,[c],[fill])  circ(x,y,r,[c],[fill])  poly({x1,y1,x2,y2,...} 또는 {{x,y},...},[c],[fill])
 *   text(x,y,s,[c | {c=, font=, scale=, outline=, wrap=}]) -> w   text_width(s,[opt]) -> w, h
 *   font([name]) -> 이전 이름   font_height() -> 줄 높이
 *   sprite(name, {"..##..", ...} 또는 [[ 줄들 ]]) -> w, h   spr(name,x,y,[{flip=bool, flipy=bool, scale=n}])
 *   btn(k)  btnp(k)        k = "up" "down" "left" "right" "a" "b" "start" "select" (또는 0..7)
 *   touch() touchp() touchr() -> x, y (닿아 있음 · 막 닿음 · 막 뗌) 아니면 nil
 *   vibrate(ms | {켬, 끔, …}, [세기])  vibrating()  tilt() -> x, y, z   date()   (m42_io.c)
 *   time()  frame()  rnd([n])  log(fmt, ...)  print(...)
 *   require(name) -> 모듈 값  ("story" → story.lua, "data.items" → data/items.lua. 호스트 m42_vm_set_reader 가 읽음)
 *   save.set(k, v)  save.get(k, [기본값])  save.keys()  save.clear()   (m42_save.c, 파일 M42_SAVE_FILE)
 *   map.new(rows, legend, [opt]) -> room   room:draw/get/set/solid/hit/cell/find/all   (m42_map.c)
 *   ui.dialog  ui.menu  ui.ask  ui.run  ui.wait  ui.busy  ui.close   (m42_ui.c, 열려 있으면 update() 는 쉰다)
 *   gray(n) -> 회색 색 값 (n = 0 흰색 .. 16 검정, Bayer 4x4 디더)
 *   색 c 는 0 흰색 / 1 검정 / gray(n), 생략하면 1 (cls 는 0).
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "m42.h"
#include "m42_internal.h"

#include "lauxlib.h"
#include "lua.h"
#include "lualib.h"

#define INSTR_STEP 1000

/* Lua 힙 할당기. 기본은 C 표준 realloc · free. 펌웨어는 m42_config.h 에서 바꾼다 (예: PSRAM 할당기). */
#ifndef M42_REALLOC
#define M42_REALLOC(p, n) realloc(p, n)
#endif
#ifndef M42_FREE
#define M42_FREE(p) free(p)
#endif

static lua_State *L;
static int        running;
static m42_read_fn reader;
static void      *reader_ctx;
static char       err_msg[512];
static size_t     heap_used, heap_peak, heap_limit = M42_HEAP_LIMIT_DEFAULT;
static uint32_t   instr_frame, instr_last;
static uint32_t   frames;
static int        fps = 30;

/* ── 힙 ── */

static void *l_alloc(void *ud, void *ptr, size_t osize, size_t nsize)
{
  (void)ud;
  if (ptr == NULL) osize = 0; /* ptr 이 없으면 osize 는 크기가 아니라 형 */
  if (nsize == 0)
  {
    M42_FREE(ptr);
    heap_used -= osize;
    return NULL;
  }
  if (nsize > osize && heap_used + (nsize - osize) > heap_limit) return NULL; /* Lua 가 메모리 오류를 낸다 */
  void *p = M42_REALLOC(ptr, nsize);
  if (p == NULL) return NULL;
  heap_used = heap_used - osize + nsize;
  if (heap_used > heap_peak) heap_peak = heap_used;
  return p;
}

/* ── 명령 수 ── */

#if M42_COUNT_INSTR
static void count_hook(lua_State *l, lua_Debug *ar)
{
  (void)ar;
  instr_frame += INSTR_STEP;
  if (instr_frame > M42_FRAME_INSTR_MAX)
    luaL_error(l, "frame too long: more than %d Lua instructions (endless loop?)", (int)M42_FRAME_INSTR_MAX);
}
#endif

/* 타이머가 부른 뒤 다음 Lua 명령에서 멈춘다 (M42_COUNT_INSTR 0). */
static volatile int interrupted;
static void stop_hook(lua_State *l, lua_Debug *ar)
{
  (void)ar;
  lua_sethook(l, NULL, 0, 0);
  interrupted = 0;
  luaL_error(l, "frame too long: over the time limit (endless loop?)");
}

void m42_vm_interrupt(void)
{
  if (!L || interrupted) return;
  interrupted = 1;
  /* lua_sethook 은 시그널 · 인터럽트에서 불러도 된다 (Lua 매뉴얼) */
  lua_sethook(L, stop_hook, LUA_MASKCALL | LUA_MASKRET | LUA_MASKCOUNT, 1);
}

/* 프레임 처음: 지난 프레임 끝에 늦게 들어온 interrupt 는 버린다. */
static void hook_reset(void)
{
#if !M42_COUNT_INSTR
  if (interrupted)
  {
    lua_sethook(L, NULL, 0, 0);
    interrupted = 0;
  }
#endif
}

/* ── 인자 도우미 ── */

/* 색 인자: nil → def, 불 → 0/1, 0 흰색, gray(n) 값은 그대로, 그 밖의 수는 검정. */
static int opt_color(lua_State *l, int i, int def)
{
  if (lua_isnoneornil(l, i)) return def;
  if (lua_isboolean(l, i)) return lua_toboolean(l, i);
  lua_Integer c = luaL_checkinteger(l, i);
  if (c >= M42_GRAY(0) && c <= M42_GRAY(M42_GRAY_LEVELS)) return (int)c;
  return c ? 1 : 0;
}

/* gray(n) : 회색 색 값. n = 0 (흰색) .. 16 (검정), 8 = 50%. */
static int l_gray(lua_State *l)
{
  lua_Integer n = luaL_checkinteger(l, 1);
  luaL_argcheck(l, n >= 0 && n <= M42_GRAY_LEVELS, 1, "0..16");
  lua_pushinteger(l, M42_GRAY(n));
  return 1;
}

static int check_btn(lua_State *l, int i)
{
  if (lua_type(l, i) == LUA_TNUMBER) return (int)luaL_checkinteger(l, i);
  const char *s = luaL_checkstring(l, i);
  for (int k = 0; k < M42_BTN_COUNT; k++)
    if (strcmp(s, m42_btn_names[k]) == 0) return k;
  return luaL_argerror(l, i, "button: up down left right a b start select");
}

static int geti(lua_State *l, int i)
{
  return (int)luaL_checknumber(l, i);
}

/* ── 그리기 ── */

static int l_cls(lua_State *l)   { m42_cls(opt_color(l, 1, 0)); return 0; }
static int l_pset(lua_State *l)  { m42_pset(geti(l, 1), geti(l, 2), opt_color(l, 3, 1)); return 0; }
static int l_pget(lua_State *l)  { lua_pushinteger(l, m42_pget(geti(l, 1), geti(l, 2))); return 1; }
static int l_line(lua_State *l)  { m42_line(geti(l, 1), geti(l, 2), geti(l, 3), geti(l, 4), opt_color(l, 5, 1)); return 0; }

static int l_rect(lua_State *l)
{
  m42_rect(geti(l, 1), geti(l, 2), geti(l, 3), geti(l, 4), opt_color(l, 5, 1), lua_toboolean(l, 6));
  return 0;
}

static int l_circ(lua_State *l)
{
  m42_circ(geti(l, 1), geti(l, 2), geti(l, 3), opt_color(l, 4, 1), lua_toboolean(l, 5));
  return 0;
}

/* clip(x, y, w, h) : 그리기 사각형. 인자 없으면 화면 전체. */
static int l_clip(lua_State *l)
{
  if (lua_isnoneornil(l, 1)) m42_clip_reset();
  else m42_clip(geti(l, 1), geti(l, 2), geti(l, 3), geti(l, 4));
  return 0;
}
static int l_screen_save(lua_State *l) { (void)l; m42_screen_save(); return 0; }
static int l_screen_load(lua_State *l)
{
  if (lua_gettop(l) >= 2) m42_screen_load_at((int)luaL_checkinteger(l, 1), (int)luaL_checkinteger(l, 2));
  else m42_screen_load();
  return 0;
}

/* fog(blobs, [opt]) : blobs = {cx, cy, rx, ry, a, …} (5 개씩), opt = {c = 1, jitter = 0, max = 1} */
static int l_fog(lua_State *l)
{
  static float b[5 * M42_FOG_MAX];
  luaL_checktype(l, 1, LUA_TTABLE);
  lua_Integer len = luaL_len(l, 1);
  luaL_argcheck(l, len % 5 == 0, 1, "cx, cy, rx, ry, a groups");
  luaL_argcheck(l, len <= 5 * M42_FOG_MAX, 1, "too many blobs (256 max)");
  for (lua_Integer i = 1; i <= len; i++)
  {
    lua_rawgeti(l, 1, i);
    b[i - 1] = (float)luaL_checknumber(l, -1);
    lua_pop(l, 1);
  }
  int   c = 1;
  float jitter = 0, vmax = 1;
  if (lua_istable(l, 2))
  {
    if (lua_getfield(l, 2, "c") != LUA_TNIL) c = opt_color(l, -1, 1);
    lua_pop(l, 1);
    if (lua_getfield(l, 2, "jitter") != LUA_TNIL) jitter = (float)luaL_checknumber(l, -1);
    lua_pop(l, 1);
    if (lua_getfield(l, 2, "max") != LUA_TNIL) vmax = (float)luaL_checknumber(l, -1);
    lua_pop(l, 1);
  }
  m42_fog(b, (int)(len / 5), c, jitter, vmax);
  return 0;
}

/* poly(pts, [c], [fill]) : pts = {x1, y1, x2, y2, …} 또는 {{x, y}, …} */
static int l_poly(lua_State *l)
{
  luaL_checktype(l, 1, LUA_TTABLE);
  double     xy[2 * M42_POLY_MAX];
  lua_Integer len = luaL_len(l, 1);
  int        n    = 0;
  if (len > 0 && lua_rawgeti(l, 1, 1) == LUA_TTABLE)
  {
    lua_pop(l, 1);
    luaL_argcheck(l, len <= M42_POLY_MAX, 1, "too many points (64 max)");
    for (lua_Integer i = 1; i <= len; i++, n++)
    {
      luaL_argcheck(l, lua_rawgeti(l, 1, i) == LUA_TTABLE, 1, "point {x, y}");
      lua_rawgeti(l, -1, 1);
      lua_rawgeti(l, -2, 2);
      xy[2 * n]     = (double)luaL_checknumber(l, -2);
      xy[2 * n + 1] = (double)luaL_checknumber(l, -1);
      lua_pop(l, 3);
    }
  }
  else
  {
    if (len > 0) lua_pop(l, 1);
    luaL_argcheck(l, len % 2 == 0, 1, "x, y pairs");
    luaL_argcheck(l, len <= 2 * M42_POLY_MAX, 1, "too many points (64 max)");
    for (lua_Integer i = 1; i <= len; i++)
    {
      lua_rawgeti(l, 1, i);
      xy[i - 1] = (double)luaL_checknumber(l, -1);
      lua_pop(l, 1);
    }
    n = (int)(len / 2);
  }
  m42_poly(xy, n, opt_color(l, 2, 1), lua_toboolean(l, 3));
  return 0;
}

/* 글자 옵션: 숫자 = 색, 표 = {c=, font=, scale=, outline=, wrap=}. font 가 있으면 잠시 바꾼다 (*prev 에 이전 이름).
 * 표 안의 값은 모두 여기서 읽는다 (luaL_tolstring 이 스택에 값을 쌓기 전에). */
static m42_text_opt_t text_opt(lua_State *l, int i, const char **prev)
{
  m42_text_opt_t o = { .c = 1, .scale = 1, .outline = -1, .wrap = 0 };
  *prev            = NULL;
  if (!lua_istable(l, i))
  {
    o.c = opt_color(l, i, 1);
    return o;
  }
  lua_getfield(l, i, "c");
  o.c = opt_color(l, -1, 1);
  lua_getfield(l, i, "scale");
  if (!lua_isnil(l, -1)) o.scale = (int)luaL_checkinteger(l, -1);
  lua_getfield(l, i, "outline");
  if (!lua_isnil(l, -1)) o.outline = opt_color(l, -1, 0);
  lua_getfield(l, i, "wrap");
  if (!lua_isnil(l, -1)) o.wrap = (int)luaL_checkinteger(l, -1);
  lua_getfield(l, i, "font");
  if (!lua_isnil(l, -1))
  {
    const char *name = luaL_checkstring(l, -1);
    *prev            = m42_font_current();
    if (m42_font_use(name) != 0) luaL_error(l, "no font '%s'", name);
  }
  lua_pop(l, 5);
  return o;
}

/* text(x, y, s, [c | opt]) -> 폭 */
static int l_text(lua_State *l)
{
  int            x = geti(l, 1), y = geti(l, 2);
  const char    *prev;
  m42_text_opt_t o = text_opt(l, 4, &prev);
  const char    *s = luaL_tolstring(l, 3, NULL);
  int            w = m42_text_ex(x, y, s, &o);
  if (prev) m42_font_use(prev);
  lua_pushinteger(l, w);
  return 1;
}

/* text_width(s, [opt]) -> 폭, 높이 */
static int l_text_width(lua_State *l)
{
  const char    *prev;
  m42_text_opt_t o = text_opt(l, 2, &prev);
  int            w, h;
  m42_text_size(luaL_tolstring(l, 1, NULL), &o, &w, &h);
  if (prev) m42_font_use(prev);
  lua_pushinteger(l, w);
  lua_pushinteger(l, h);
  return 2;
}

/* font([name]) -> 이전 글꼴 이름. 인자가 없으면 지금 이름만. */
static int l_font(lua_State *l)
{
  const char *before = m42_font_current();
  lua_pushstring(l, before);
  if (!lua_isnoneornil(l, 1))
  {
    const char *name = luaL_checkstring(l, 1);
    if (m42_font_use(name) != 0) return luaL_error(l, "no font '%s'", name);
  }
  return 1;
}

/* font_height() -> 지금 글꼴의 줄 높이 */
static int l_font_height(lua_State *l)
{
  lua_pushinteger(l, m42_font_line_height());
  return 1;
}

/* ── 스프라이트 ── */

/* sprite(name, rows) → w, h
 * rows = 같은 길이 글 목록 {"..##..", ...} 또는 줄바꿈으로 나눈 글 하나 ([[ ... ]]).
 * 글 하나일 때는 줄마다 앞뒤 빈칸 · 탭 · \r 을 떼고 빈 줄은 건너뛴다 (Lua 파일 안에서 들여 써도 된다). */
static int l_sprite(lua_State *l)
{
  const char *name = luaL_checkstring(l, 1);
  luaL_argcheck(l, strlen(name) <= M42_SPR_NAME_MAX, 1, "name too long");
  int         h = 0, w = 0;
  luaL_Buffer b;
  if (lua_type(l, 2) == LUA_TSTRING)
  {
    size_t      len;
    const char *s = lua_tolstring(l, 2, &len), *end = s + len;
    luaL_buffinit(l, &b);
    while (s < end)
    {
      const char *e = memchr(s, '\n', (size_t)(end - s));
      if (!e) e = end;
      const char *a = s, *z = e;
      while (a < z && (*a == ' ' || *a == '\t' || *a == '\r')) a++;
      while (z > a && (z[-1] == ' ' || z[-1] == '\t' || z[-1] == '\r')) z--;
      if (z > a)
      {
        h++;
        if (h == 1) w = (int)(z - a);
        else if ((int)(z - a) != w)
          return luaL_error(l, "sprite '%s': row %d has %d chars, row 1 has %d", name, h, (int)(z - a), w);
        luaL_addlstring(&b, a, (size_t)(z - a));
      }
      s = e + 1;
    }
    luaL_argcheck(l, h > 0 && h <= M42_SPR_H_MAX, 2, "1..300 rows");
  }
  else
  {
    luaL_checktype(l, 2, LUA_TTABLE);
    h = (int)luaL_len(l, 2);
    luaL_argcheck(l, h > 0 && h <= M42_SPR_H_MAX, 2, "1..300 rows");
    for (int y = 1; y <= h; y++)
    {
      lua_geti(l, 2, y);
      size_t n;
      luaL_checklstring(l, -1, &n);
      if (y == 1) w = (int)n;
      else if ((int)n != w) return luaL_error(l, "sprite '%s': row %d has %d chars, row 1 has %d", name, y, (int)n, w);
      lua_pop(l, 1);
    }
    luaL_buffinit(l, &b);
    for (int y = 1; y <= h; y++)
    {
      lua_geti(l, 2, y);
      luaL_addvalue(&b);
    }
  }
  luaL_argcheck(l, w > 0 && w <= M42_SPR_W_MAX, 2, "1..400 columns");
  luaL_pushresult(&b);
  int r = m42_spr_def(name, w, h, lua_tostring(l, -1));
  if (r == -1) return luaL_error(l, "sprite '%s': no room (max %d sprites, %d bytes, 3 bits per pixel)", name, M42_SPR_MAX, (int)M42_SPR_POOL_BYTES);
  if (r != 0) return luaL_error(l, "sprite '%s': bad size", name);
  lua_pushinteger(l, w);
  lua_pushinteger(l, h);
  return 2;
}

static int l_spr(lua_State *l)
{
  const char *name = luaL_checkstring(l, 1);
  int         flip = 0, scale = 1;
  if (lua_istable(l, 4))
  {
    lua_getfield(l, 4, "flip");
    if (lua_toboolean(l, -1)) flip |= 1;
    lua_getfield(l, 4, "flipy");
    if (lua_toboolean(l, -1)) flip |= 2;
    lua_getfield(l, 4, "scale");
    if (!lua_isnil(l, -1)) scale = (int)luaL_checkinteger(l, -1);
    lua_pop(l, 3);
  }
  if (m42_spr(name, geti(l, 2), geti(l, 3), flip, scale) != 0) return luaL_error(l, "spr: no sprite '%s'", name);
  return 0;
}

/* ── 입력 · 시간 · 난수 · 기록 ── */

static int l_btn(lua_State *l)  { lua_pushboolean(l, m42_btn(check_btn(l, 1))); return 1; }
static int l_btnp(lua_State *l) { lua_pushboolean(l, m42_btnp(check_btn(l, 1))); return 1; }
static int push_touch(lua_State *l, int (*f)(int *, int *))
{
  int x, y;
  if (!f(&x, &y)) { lua_pushnil(l); return 1; }
  lua_pushinteger(l, x);
  lua_pushinteger(l, y);
  return 2;
}
static int l_touch(lua_State *l)  { return push_touch(l, m42_touch); }
static int l_touchp(lua_State *l) { return push_touch(l, m42_touchp); }
static int l_touchr(lua_State *l) { return push_touch(l, m42_touchr); }
static int l_time(lua_State *l) { lua_pushnumber(l, (lua_Number)frames / (lua_Number)fps); return 1; }
static int l_frame(lua_State *l) { lua_pushinteger(l, frames); return 1; }

static int l_rnd(lua_State *l)
{
  if (lua_isnoneornil(l, 1))
  {
    lua_pushnumber(l, (lua_Number)(m42_rnd_u32() >> 8) / (lua_Number)(1u << 24));
    return 1;
  }
  lua_Integer n = luaL_checkinteger(l, 1);
  luaL_argcheck(l, n > 0, 1, "must be > 0");
  lua_pushinteger(l, (lua_Integer)(m42_rnd_u32() % (uint32_t)n)); /* 0 .. n-1 */
  return 1;
}

/* print(...) : 값을 띄어 써서 한 줄. */
static int l_print(lua_State *l)
{
  int         n = lua_gettop(l);
  luaL_Buffer b;
  luaL_buffinit(l, &b);
  for (int i = 1; i <= n; i++)
  {
    if (i > 1) luaL_addchar(&b, ' ');
    luaL_tolstring(l, i, NULL);
    luaL_addvalue(&b);
  }
  luaL_pushresult(&b);
  m42_log("%s", lua_tostring(l, -1));
  return 0;
}

/* log(fmt, ...) : 인자가 둘 이상이면 string.format, 아니면 print 와 같다. */
static int l_logf(lua_State *l)
{
  if (lua_gettop(l) >= 2 && lua_type(l, 1) == LUA_TSTRING)
  {
    lua_getglobal(l, "string");
    lua_getfield(l, -1, "format");
    lua_remove(l, -2);
    lua_insert(l, 1);
    lua_call(l, lua_gettop(l) - 1, 1);
    m42_log("%s", lua_tostring(l, -1));
    return 0;
  }
  return l_print(l);
}

/* ── require ──
 * 이름 → 경로: 글자 · 숫자 · '_' 만, '.' 은 폴더 구분 ("data.items" → "data/items.lua"). '..' · '/' 등은 거부
 * (프로젝트 폴더 밖을 읽지 못하게). 한 번 불린 모듈은 package 없이 레지스트리 표에 둔다. */
#define LOADED_KEY "m42.loaded"

static int module_path(const char *name, char *out, size_t size)
{
  size_t n = 0;
  if (*name == '\0' || *name == '.') return -1;
  for (const char *p = name; *p; p++)
  {
    char c = *p;
    if (c == '.')
    {
      if (p[1] == '.' || p[1] == '\0') return -1;
      c = '/';
    }
    else if (!((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') || c == '_'))
      return -1;
    if (n + 1 >= size) return -1;
    out[n++] = c;
  }
  if (n + 5 >= size) return -1;
  memcpy(out + n, ".lua", 5);
  return 0;
}

static int l_require(lua_State *l)
{
  const char *name = luaL_checkstring(l, 1);
  char        path[96];
  if (module_path(name, path, sizeof(path)) != 0) return luaL_error(l, "bad module name '%s'", name);

  lua_getfield(l, LUA_REGISTRYINDEX, LOADED_KEY);
  if (lua_getfield(l, -1, name) != LUA_TNIL)
  {
    if (lua_islightuserdata(l, -1)) return luaL_error(l, "require loop: '%s'", name);
    return 1;
  }
  lua_pop(l, 1);

  size_t      len = 0;
  const char *src = reader ? reader(reader_ctx, path, &len) : NULL;
  if (src == NULL) return luaL_error(l, "module '%s' not found (%s)", name, path);
  char chunk[100];
  snprintf(chunk, sizeof(chunk), "@%s", path);
  if (luaL_loadbufferx(l, src, len, chunk, "t") != LUA_OK) return lua_error(l);

  /* 불리는 중 표시 (서로 require 하면 오류) */
  lua_pushlightuserdata(l, (void *)&reader);
  lua_setfield(l, -3, name);
  lua_pushstring(l, name);
  lua_call(l, 1, 1);
  if (lua_isnil(l, -1))
  {
    lua_pop(l, 1);
    lua_pushboolean(l, 1);
  }
  lua_pushvalue(l, -1);
  lua_setfield(l, -3, name);
  return 1;
}

void m42_vm_set_reader(m42_read_fn fn, void *ctx)
{
  reader     = fn;
  reader_ctx = ctx;
}

static const luaL_Reg api[] = {
  { "cls", l_cls },       { "pset", l_pset },   { "pget", l_pget },   { "line", l_line },
  { "rect", l_rect },     { "circ", l_circ },   { "poly", l_poly },   { "fog", l_fog },   { "clip", l_clip },   { "screen_save", l_screen_save },   { "screen_load", l_screen_load },   { "text", l_text },   { "text_width", l_text_width },
  { "sprite", l_sprite }, { "spr", l_spr },     { "btn", l_btn },     { "btnp", l_btnp },
  { "touch", l_touch }, { "touchp", l_touchp }, { "touchr", l_touchr },
  { "time", l_time },     { "frame", l_frame }, { "rnd", l_rnd },     { "log", l_logf },
  { "print", l_print },   { "gray", l_gray },   { "font", l_font },   { "font_height", l_font_height },
  { "require", l_require },
  { NULL, NULL },
};

/* ── VM ── */

static int msgh(lua_State *l)
{
  const char *msg = lua_tostring(l, 1);
  if (msg == NULL) msg = luaL_tolstring(l, 1, NULL);
  luaL_traceback(l, l, msg, 1);
  return 1;
}

static void set_error(const char *where)
{
  const char *m = lua_tostring(L, -1);
  snprintf(err_msg, sizeof(err_msg), "%s%s", where, m ? m : "(error object is not a string)");
  lua_pop(L, 1);
  running = 0;
  m42_log("ERROR %s", err_msg);
}

/* 전역 함수 name 이 있으면 부른다. 0 성공. */
static int call_global(const char *name)
{
  lua_pushcfunction(L, msgh);
  if (lua_getglobal(L, name) != LUA_TFUNCTION)
  {
    lua_pop(L, 2);
    return 0;
  }
  if (lua_pcall(L, 0, 0, -2) != LUA_OK)
  {
    lua_remove(L, -2);
    char where[32];
    snprintf(where, sizeof(where), "%s(): ", name);
    set_error(where);
    return 1;
  }
  lua_pop(L, 1);
  return 0;
}

void m42_vm_save_flush(void)
{
  if (L) m42_save_flush(L, 1, frames);
}

void m42_vm_close(void)
{
  m42_vm_save_flush(); /* 쓰지 않은 저장을 남기지 않는다 */
  m42_snd_reset();
  m42_vibe_reset();
  if (L) lua_close(L);
  L          = NULL;
  running    = 0;
  heap_used  = 0;
  heap_peak  = 0;
}

int m42_vm_load(const char *src, size_t len, const char *name)
{
  m42_vm_close();
  m42_spr_clear();
  m42_clip_reset();
  m42_log_clear();
  m42_font_use("default");
  m42_rnd_seed(0);
  err_msg[0]  = '\0';
  frames      = 0;
  instr_frame = instr_last = 0;

  L = lua_newstate(l_alloc, NULL);
  if (L == NULL)
  {
    snprintf(err_msg, sizeof(err_msg), "out of memory");
    return 1;
  }
  static const luaL_Reg libs[] = {
    { LUA_GNAME, luaopen_base },          { LUA_STRLIBNAME, luaopen_string }, { LUA_TABLIBNAME, luaopen_table },
    { LUA_MATHLIBNAME, luaopen_math },    { LUA_UTF8LIBNAME, luaopen_utf8 },  { LUA_COLIBNAME, luaopen_coroutine },
    { NULL, NULL },
  };
  for (const luaL_Reg *lib = libs; lib->func; lib++)
  {
    luaL_requiref(L, lib->name, lib->func, 1);
    lua_pop(L, 1);
  }
  /* 파일을 여는 base 함수는 막는다 */
  static const char *const banned[] = { "dofile", "loadfile", NULL };
  for (int i = 0; banned[i]; i++)
  {
    lua_pushnil(L);
    lua_setglobal(L, banned[i]);
  }
  lua_newtable(L);
  lua_setfield(L, LUA_REGISTRYINDEX, LOADED_KEY);
  lua_pushglobaltable(L);
  luaL_setfuncs(L, api, 0);
  lua_pop(L, 1);
#if M42_COUNT_INSTR
  lua_sethook(L, count_hook, LUA_MASKCOUNT, INSTR_STEP);
#endif
  interrupted = 0;
  /* 저장 파일도 명령 수 한도 안에서 읽는다 (파일 안의 끝없는 반복) */
  m42_save_open(L, reader, reader_ctx);
  m42_map_open(L);
  m42_ui_open(L);
  m42_snd_open(L);
  m42_io_open(L);
  instr_frame = 0;

  char chunk[64];
  snprintf(chunk, sizeof(chunk), "@%s", name ? name : "main.lua");
  lua_pushcfunction(L, msgh);
  if (luaL_loadbufferx(L, src, len, chunk, "t") != LUA_OK)
  {
    lua_remove(L, -2);
    set_error("");
    return 1;
  }
  running = 1;
  if (lua_pcall(L, 0, 0, -2) != LUA_OK)
  {
    lua_remove(L, -2);
    set_error("");
    return 1;
  }
  lua_pop(L, 1);
  instr_frame = 0;
  if (call_global("init")) return 1;
  m42_save_flush(L, 0, frames);
  instr_last = instr_frame;
  return 0;
}

int m42_vm_frame(void)
{
  if (!L || !running) return 1;
  hook_reset();
  instr_frame = 0;
  frames++;
  m42_draw_frame_begin();
  /* 대화창 · 메뉴 · ui.run 이 열려 있으면 그쪽이 입력을 받고, 게임 update() 는 쉰다 */
  int u = m42_ui_frame(L);
  if (u < 0)
  {
    set_error("ui: ");
    return 1;
  }
  if (u == 0 && call_global("update")) return 1;
  if (call_global("draw")) return 1;
  m42_ui_draw(L);
  m42_save_flush(L, 0, frames);
  m42_vibe_advance(1000 / fps);
  m42_clock_tick(fps);
  instr_last = instr_frame;
  m42_draw_frame_end();
  return 0;
}

int         m42_vm_running(void)                { return running; }
const char *m42_vm_error(void)                  { return err_msg; }
void        m42_vm_set_heap_limit(size_t bytes) { heap_limit = bytes; }
size_t      m42_vm_heap_used(void)              { return heap_used; }
size_t      m42_vm_heap_peak(void)              { return heap_peak; }
size_t      m42_vm_heap_limit(void)             { return heap_limit; }
uint32_t    m42_vm_instr(void)                  { return instr_last; }
uint32_t    m42_vm_frames(void)                 { return frames; }
void        m42_vm_set_fps(int f)               { fps = f > 0 ? f : 30; }
