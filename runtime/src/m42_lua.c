/*
 * Lua 5.4 VM 과 게임 API v1 바인딩.
 *
 * - 힙은 m42_vm_set_heap_limit 한도까지만 (기기 Lua 힙 한도를 시뮬레이터에서도 같게).
 * - 프레임마다 Lua 명령 수를 센다 (1000 단위 hook). M42_FRAME_INSTR_MAX 를 넘으면 오류로 멈춘다 (무한 반복).
 * - 여는 라이브러리: base(일부 제외) · string · table · math · utf8 · coroutine. 파일 · OS · 디버그는 열지 않는다.
 *
 * API (docs/00-handoff.md 5.4절 초안 중 지금 되는 것):
 *   cls([c])  pset(x,y,[c])  pget(x,y)  line(x0,y0,x1,y1,[c])
 *   rect(x,y,w,h,[c],[fill])  circ(x,y,r,[c],[fill])
 *   text(x,y,s,[c | {c=}]) -> w   text_width(s) -> w
 *   sprite(name, {"..##..", ...})   spr(name,x,y,[{flip=bool, flipy=bool, scale=n}])
 *   btn(k)  btnp(k)        k = "up" "down" "left" "right" "a" "b" "start" "select" (또는 0..7)
 *   time()  frame()  rnd([n])  log(fmt, ...)  print(...)
 *   색 c 는 0 흰색 / 1 검정, 생략하면 1 (cls 는 0).
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "m42.h"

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

static void count_hook(lua_State *l, lua_Debug *ar)
{
  (void)ar;
  instr_frame += INSTR_STEP;
  if (instr_frame > M42_FRAME_INSTR_MAX)
    luaL_error(l, "frame too long: more than %d Lua instructions (endless loop?)", (int)M42_FRAME_INSTR_MAX);
}

/* ── 인자 도우미 ── */

static int opt_color(lua_State *l, int i, int def)
{
  if (lua_isnoneornil(l, i)) return def;
  if (lua_isboolean(l, i)) return lua_toboolean(l, i);
  return (int)luaL_checkinteger(l, i) ? 1 : 0;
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

static int l_text(lua_State *l)
{
  int x = geti(l, 1), y = geti(l, 2);
  int c = 1;
  /* 색을 먼저 읽는다: luaL_tolstring 이 스택 맨 위에 값을 쌓아 4번 자리가 바뀔 수 있다 */
  if (lua_istable(l, 4))
  {
    lua_getfield(l, 4, "c");
    c = opt_color(l, -1, 1);
    lua_pop(l, 1);
  }
  else c = opt_color(l, 4, 1);
  const char *s = luaL_tolstring(l, 3, NULL);
  lua_pushinteger(l, m42_text(x, y, s, c));
  return 1;
}

static int l_text_width(lua_State *l)
{
  lua_pushinteger(l, m42_text_width(luaL_tolstring(l, 1, NULL)));
  return 1;
}

/* ── 스프라이트 ── */

static int l_sprite(lua_State *l)
{
  const char *name = luaL_checkstring(l, 1);
  luaL_argcheck(l, strlen(name) <= M42_SPR_NAME_MAX, 1, "name too long");
  luaL_checktype(l, 2, LUA_TTABLE);
  int h = (int)luaL_len(l, 2), w = 0;
  luaL_argcheck(l, h > 0 && h <= M42_SPR_SIZE_MAX, 2, "1..128 rows");
  for (int y = 1; y <= h; y++)
  {
    lua_geti(l, 2, y);
    size_t n;
    luaL_checklstring(l, -1, &n);
    if (y == 1) w = (int)n;
    else if ((int)n != w) return luaL_error(l, "sprite '%s': row %d has %d chars, row 1 has %d", name, y, (int)n, w);
    lua_pop(l, 1);
  }
  luaL_argcheck(l, w > 0 && w <= M42_SPR_SIZE_MAX, 2, "1..128 columns");
  luaL_Buffer b;
  luaL_buffinit(l, &b);
  for (int y = 1; y <= h; y++)
  {
    lua_geti(l, 2, y);
    luaL_addvalue(&b);
  }
  luaL_pushresult(&b);
  int r = m42_spr_def(name, w, h, lua_tostring(l, -1));
  if (r == -1) return luaL_error(l, "sprite '%s': no room (max %d sprites, %d bytes)", name, M42_SPR_MAX, (int)M42_SPR_POOL_BYTES);
  if (r != 0) return luaL_error(l, "sprite '%s': bad size", name);
  return 0;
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

static const luaL_Reg api[] = {
  { "cls", l_cls },       { "pset", l_pset },   { "pget", l_pget },   { "line", l_line },
  { "rect", l_rect },     { "circ", l_circ },   { "text", l_text },   { "text_width", l_text_width },
  { "sprite", l_sprite }, { "spr", l_spr },     { "btn", l_btn },     { "btnp", l_btnp },
  { "time", l_time },     { "frame", l_frame }, { "rnd", l_rnd },     { "log", l_logf },
  { "print", l_print },   { NULL, NULL },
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

void m42_vm_close(void)
{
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
  m42_log_clear();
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
  lua_pushglobaltable(L);
  luaL_setfuncs(L, api, 0);
  lua_pop(L, 1);
  lua_sethook(L, count_hook, LUA_MASKCOUNT, INSTR_STEP);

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
  instr_last = instr_frame;
  return 0;
}

int m42_vm_frame(void)
{
  if (!L || !running) return 1;
  instr_frame = 0;
  frames++;
  if (call_global("update")) return 1;
  if (call_global("draw")) return 1;
  instr_last = instr_frame;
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
