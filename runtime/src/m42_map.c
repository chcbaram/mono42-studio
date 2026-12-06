/*
 * 타일 맵: 글자 한 개 = 칸 한 개.
 *
 *   local room = map.new({
 *     "TTTTTTTTTTTT",
 *     "T....,.....T",
 *     "T..~~~.....T",
 *     "TTTTTTTTTTTT",
 *   }, {
 *     T = { spr = "tree", solid = true },
 *     [","] = { spr = "flower" },
 *     ["~"] = { fill = gray(8), solid = true },
 *   }, { tile = 16 })
 *   room:draw(0, 20)                -- 칸 (0,0) 의 화면 위치
 *   if not room:hit(px, py, 16, 16) then ... end   -- 맵 안 픽셀 상자가 막힌 칸에 닿나
 *
 * - 칸 좌표는 0부터 (cx = 0 .. w-1, cy = 0 .. h-1). 픽셀 → 칸은 px // tile.
 * - 범례 값: spr (스프라이트 이름) · fill (칸을 채울 색) · solid (막힘) · flip · scale. 둘 다 없으면 빈 칸.
 *   '.' 와 ' ' 은 범례에 없으면 빈 칸 (지나갈 수 있음). 그 밖의 글자는 범례에 꼭 있어야 한다.
 * - opt: tile (칸 크기 px, 기본 16), solid_edges (맵 밖을 막힌 칸으로 볼지, 기본 true. 방 출구가 있으면 false).
 * - 칸 내용은 바이트 하나 (글자). 맵은 Lua userdata 라 Lua 힙 한도에 든다 (w × h 바이트 + 약 1 KB).
 */
#include <string.h>

#include "m42.h"
#include "m42_internal.h"

#include "lauxlib.h"
#include "lua.h"

#define MAP_MT    "m42.map"
#define CH_FIRST  32
#define CH_COUNT  95 /* ' ' .. '~' */
#define SIDE_MAX  255

typedef struct
{
  int16_t spr;   /* 스프라이트 번호, -1 없음 */
  uint8_t used;  /* 범례에 있는 글자 */
  uint8_t solid;
  uint8_t flip;
  uint8_t scale;
  int     fill;  /* 채울 색, -1 없음 */
} legend_t;

typedef struct
{
  int      w, h, tile, solid_edges;
  legend_t leg[CH_COUNT];
  uint8_t  c[]; /* w * h 글자, 줄 순서 */
} map_t;

static map_t *check(lua_State *l) { return (map_t *)luaL_checkudata(l, 1, MAP_MT); }

static int floordiv(int a, int b) { return a >= 0 ? a / b : -((-a + b - 1) / b); }

static int inside(const map_t *m, int cx, int cy) { return cx >= 0 && cy >= 0 && cx < m->w && cy < m->h; }

static int is_solid(const map_t *m, int cx, int cy)
{
  if (!inside(m, cx, cy)) return m->solid_edges;
  return m->leg[m->c[cy * m->w + cx] - CH_FIRST].solid;
}

/* 한 글자 열쇠 → 범례 칸 번호, 아니면 -1 */
static int key_char(lua_State *l, int idx)
{
  if (lua_type(l, idx) != LUA_TSTRING) return -1;
  size_t      n;
  const char *s = lua_tolstring(l, idx, &n);
  if (n != 1 || (unsigned char)s[0] < CH_FIRST || (unsigned char)s[0] >= CH_FIRST + CH_COUNT) return -1;
  return s[0] - CH_FIRST;
}

static int opt_int(lua_State *l, int t, const char *k, int def)
{
  int r = def;
  if (lua_getfield(l, t, k) != LUA_TNIL) r = (int)luaL_checkinteger(l, -1);
  lua_pop(l, 1);
  return r;
}

static int opt_bool(lua_State *l, int t, const char *k, int def)
{
  int r = def;
  if (lua_getfield(l, t, k) != LUA_TNIL) r = lua_toboolean(l, -1);
  lua_pop(l, 1);
  return r;
}

/* map.new(rows, legend, [opt]) */
static int l_new(lua_State *l)
{
  luaL_checktype(l, 1, LUA_TTABLE);
  luaL_checktype(l, 2, LUA_TTABLE);
  int h = (int)lua_rawlen(l, 1);
  if (h < 1 || h > SIDE_MAX) return luaL_error(l, "map.new: rows must be a list of 1..%d strings", SIDE_MAX);
  lua_rawgeti(l, 1, 1);
  size_t w = 0;
  if (lua_type(l, -1) == LUA_TSTRING) lua_tolstring(l, -1, &w);
  lua_pop(l, 1);
  if (w < 1 || w > SIDE_MAX) return luaL_error(l, "map.new: row 1 must be a string of 1..%d characters", SIDE_MAX);

  map_t *m = (map_t *)lua_newuserdatauv(l, sizeof(map_t) + w * (size_t)h, 0);
  int    ud = lua_gettop(l);
  m->w = (int)w;
  m->h = h;
  for (int i = 0; i < CH_COUNT; i++)
  {
    m->leg[i] = (legend_t){ .spr = -1, .used = 0, .solid = 0, .flip = 0, .scale = 1, .fill = -1 };
  }
  m->leg['.' - CH_FIRST].used = 1;
  m->leg[' ' - CH_FIRST].used = 1;

  m->tile        = 16;
  m->solid_edges = 1;
  if (lua_istable(l, 3))
  {
    m->tile        = opt_int(l, 3, "tile", 16);
    m->solid_edges = opt_bool(l, 3, "solid_edges", 1);
  }
  if (m->tile < 1 || m->tile > 128) return luaL_error(l, "map.new: tile must be 1..128");

  /* 범례 */
  lua_pushnil(l);
  while (lua_next(l, 2))
  {
    int k = key_char(l, -2);
    if (k < 0) return luaL_error(l, "map.new: legend keys must be one ASCII character (like T or \".\")");
    if (!lua_istable(l, -1)) return luaL_error(l, "map.new: legend '%c' must be a table like { spr = \"wall\", solid = true }", k + CH_FIRST);
    int       v = lua_gettop(l);
    legend_t *g = &m->leg[k];
    g->used     = 1;
    if (lua_getfield(l, v, "spr") != LUA_TNIL)
    {
      const char *name = luaL_checkstring(l, -1);
      g->spr           = (int16_t)m42_spr_find(name);
      if (g->spr < 0)
        return luaL_error(l, "map.new: legend '%c': no sprite '%s' (define it with sprite() first)", k + CH_FIRST, name);
    }
    lua_pop(l, 1);
    if (lua_getfield(l, v, "fill") != LUA_TNIL)
    {
      lua_Integer c = luaL_checkinteger(l, -1);
      g->fill       = (c >= M42_GRAY(0) && c <= M42_GRAY(M42_GRAY_LEVELS)) ? (int)c : (c ? 1 : 0);
    }
    lua_pop(l, 1);
    g->solid = (uint8_t)opt_bool(l, v, "solid", 0);
    g->flip  = (uint8_t)(opt_bool(l, v, "flip", 0) ? 1 : 0) | (uint8_t)(opt_bool(l, v, "flipy", 0) ? 2 : 0);
    int sc   = opt_int(l, v, "scale", 1);
    g->scale = (uint8_t)(sc < 1 ? 1 : sc > 8 ? 8 : sc);
    lua_pop(l, 1);
  }

  /* 칸 */
  for (int y = 0; y < h; y++)
  {
    lua_rawgeti(l, 1, y + 1);
    size_t      n = 0;
    const char *s = lua_type(l, -1) == LUA_TSTRING ? lua_tolstring(l, -1, &n) : NULL;
    if (!s || n != w) return luaL_error(l, "map.new: row %d must be a string of %d characters (like row 1)", y + 1, (int)w);
    for (size_t x = 0; x < w; x++)
    {
      unsigned char ch = (unsigned char)s[x];
      if (ch < CH_FIRST || ch >= CH_FIRST + CH_COUNT)
        return luaL_error(l, "map.new: row %d column %d: only ASCII characters (not Hangul) in map rows", y + 1, (int)x + 1);
      if (!m->leg[ch - CH_FIRST].used)
        return luaL_error(l, "map.new: row %d column %d: no legend for '%c'", y + 1, (int)x + 1, ch);
      m->c[y * (int)w + (int)x] = ch;
    }
    lua_pop(l, 1);
  }
  luaL_setmetatable(l, MAP_MT);
  lua_settop(l, ud);
  return 1;
}

/* room:draw([ox, oy]) — 칸 (0,0) 을 화면 (ox, oy) 에. 화면에 보이는 칸만 그린다. */
static int l_draw(lua_State *l)
{
  map_t *m  = check(l);
  int    ox = (int)luaL_optnumber(l, 2, 0);
  int    oy = (int)luaL_optnumber(l, 3, 0);
  int    t  = m->tile;
  int    x0 = floordiv(-ox, t), x1 = floordiv(M42_SCREEN_W - 1 - ox, t);
  int    y0 = floordiv(-oy, t), y1 = floordiv(M42_SCREEN_H - 1 - oy, t);
  if (x0 < 0) x0 = 0;
  if (y0 < 0) y0 = 0;
  if (x1 >= m->w) x1 = m->w - 1;
  if (y1 >= m->h) y1 = m->h - 1;
  for (int cy = y0; cy <= y1; cy++)
    for (int cx = x0; cx <= x1; cx++)
    {
      const legend_t *g = &m->leg[m->c[cy * m->w + cx] - CH_FIRST];
      int             px = ox + cx * t, py = oy + cy * t;
      if (g->fill >= 0) m42_rect(px, py, t, t, g->fill, 1);
      if (g->spr >= 0) m42_spr_draw(g->spr, px, py, g->flip, g->scale);
    }
  return 0;
}

static int l_get(lua_State *l)
{
  map_t *m  = check(l);
  int    cx = (int)luaL_checkinteger(l, 2), cy = (int)luaL_checkinteger(l, 3);
  if (!inside(m, cx, cy))
  {
    lua_pushnil(l);
    return 1;
  }
  char ch = (char)m->c[cy * m->w + cx];
  lua_pushlstring(l, &ch, 1);
  return 1;
}

static int l_set(lua_State *l)
{
  map_t *m  = check(l);
  int    cx = (int)luaL_checkinteger(l, 2), cy = (int)luaL_checkinteger(l, 3);
  int    k  = key_char(l, 4);
  if (!inside(m, cx, cy)) return luaL_error(l, "map:set: cell (%d, %d) is outside the %dx%d map", cx, cy, m->w, m->h);
  if (k < 0 || !m->leg[k].used) return luaL_error(l, "map:set: '%s' is not in the legend", luaL_tolstring(l, 4, NULL));
  m->c[cy * m->w + cx] = (uint8_t)(k + CH_FIRST);
  return 0;
}

static int l_solid(lua_State *l)
{
  map_t *m = check(l);
  lua_pushboolean(l, is_solid(m, (int)luaL_checkinteger(l, 2), (int)luaL_checkinteger(l, 3)));
  return 1;
}

/* room:hit(px, py, w, h) — 맵 안 픽셀 상자(맵 왼쪽 위 = 0,0)가 막힌 칸에 닿나 */
static int l_hit(lua_State *l)
{
  map_t *m  = check(l);
  int    px = (int)luaL_checknumber(l, 2), py = (int)luaL_checknumber(l, 3);
  int    w  = (int)luaL_optinteger(l, 4, 1), h = (int)luaL_optinteger(l, 5, 1);
  if (w < 1) w = 1;
  if (h < 1) h = 1;
  int x0 = floordiv(px, m->tile), x1 = floordiv(px + w - 1, m->tile);
  int y0 = floordiv(py, m->tile), y1 = floordiv(py + h - 1, m->tile);
  for (int cy = y0; cy <= y1; cy++)
    for (int cx = x0; cx <= x1; cx++)
      if (is_solid(m, cx, cy))
      {
        lua_pushboolean(l, 1);
        return 1;
      }
  lua_pushboolean(l, 0);
  return 1;
}

/* room:cell(px, py) → cx, cy */
static int l_cell(lua_State *l)
{
  map_t *m = check(l);
  lua_pushinteger(l, floordiv((int)luaL_checknumber(l, 2), m->tile));
  lua_pushinteger(l, floordiv((int)luaL_checknumber(l, 3), m->tile));
  return 2;
}

/* room:find(ch) → cx, cy (줄 순서로 처음), 없으면 nil */
static int l_find(lua_State *l)
{
  map_t      *m = check(l);
  const char *s = luaL_checkstring(l, 2);
  for (int i = 0; i < m->w * m->h; i++)
    if (m->c[i] == (uint8_t)s[0])
    {
      lua_pushinteger(l, i % m->w);
      lua_pushinteger(l, i / m->w);
      return 2;
    }
  lua_pushnil(l);
  return 1;
}

/* room:all(ch) → { {x=, y=}, ... } (줄 순서) */
static int l_all(lua_State *l)
{
  map_t      *m = check(l);
  const char *s = luaL_checkstring(l, 2);
  lua_newtable(l);
  int n = 0;
  for (int i = 0; i < m->w * m->h; i++)
    if (m->c[i] == (uint8_t)s[0])
    {
      lua_createtable(l, 0, 2);
      lua_pushinteger(l, i % m->w);
      lua_setfield(l, -2, "x");
      lua_pushinteger(l, i / m->w);
      lua_setfield(l, -2, "y");
      lua_rawseti(l, -2, ++n);
    }
  return 1;
}

static const luaL_Reg methods[] = {
  { "draw", l_draw }, { "get", l_get },   { "set", l_set },   { "solid", l_solid },
  { "hit", l_hit },   { "cell", l_cell }, { "find", l_find }, { "all", l_all },
  { NULL, NULL },
};

/* room.w · room.h · room.tile, 그 밖은 메서드 */
static int l_index(lua_State *l)
{
  map_t      *m = check(l);
  const char *k = luaL_checkstring(l, 2);
  if (strcmp(k, "w") == 0) lua_pushinteger(l, m->w);
  else if (strcmp(k, "h") == 0) lua_pushinteger(l, m->h);
  else if (strcmp(k, "tile") == 0) lua_pushinteger(l, m->tile);
  else lua_getfield(l, lua_upvalueindex(1), k);
  return 1;
}

static int l_tostring(lua_State *l)
{
  map_t *m = check(l);
  lua_pushfstring(l, "map %dx%d (tile %d)", m->w, m->h, m->tile);
  return 1;
}

void m42_map_open(lua_State *l)
{
  luaL_newmetatable(l, MAP_MT);
  luaL_newlib(l, methods);
  lua_pushcclosure(l, l_index, 1);
  lua_setfield(l, -2, "__index");
  lua_pushcfunction(l, l_tostring);
  lua_setfield(l, -2, "__tostring");
  lua_pop(l, 1);

  static const luaL_Reg fns[] = { { "new", l_new }, { NULL, NULL } };
  luaL_newlib(l, fns);
  lua_setglobal(l, "map");
}
