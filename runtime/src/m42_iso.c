/*
 * 아이소 블록 세상: 칸마다 블록 모양 (스타일 번호) 을 넣어 두고, 어떤 각도에서든 한 번에 그린다.
 *
 *   local w = iso.new(-1, -1, -1, 14, 14, 5)          -- 칸 x -1 .. 12, y -1 .. 12, z -1 .. 3
 *   w:style(1, { top = 0, right = gray(8), left = gray(4) })   -- 보통 블록
 *   w:style(2, { top = 0, right = gray(8), left = gray(4), inset = { 0.2, 1 } })  -- 윗면에 검은 판
 *   w:set(3, 4, 0, 1)
 *   w:draw({ cs = cos(t), sn = sin(t), cx = 6, cy = 6, ox = 200, oy = 40, s = 24 },
 *          { k1, f1, a1, k2, f2, a2 }, 2)              -- 움직이는 것: 깊이 · 그리기 함수 · 인자
 *
 * 투영: (x, y) 를 (cx, cy) 둘레로 돌려 (a, b) = (cx + dx·cs − dy·sn, cy + dx·sn + dy·cs),
 *       화면 X = ox + (a − b)·s, Y = oy + (a + b)·s/2 − z·s. 격자점 X 는 반올림, Y 는 높이를 뺀 뒤 반올림.
 * 깊이: 칸 가운데를 돌린 a + b + z + 0.5. 작은 것부터 (뒤에서 앞으로) 그린다. 같으면 블록 먼저 · z 순.
 * 움직이는 것 (objs) 은 깊이 순으로 그 사이에 끼워 부른다 — 같은 깊이면 블록 다음.
 *
 * 면: 옆면 넷 (N −y, E +x, S +y, W −x) 중 화면 쪽을 보는 것 (돌린 법선 a + b > 0.02) 만. 화면 오른쪽으로
 * 보이면 (a ≥ b) right 무늬, 왼쪽이면 left. 옆 칸이 solid 블록이면 그 면은 가려져 안 그린다 (윗면은 위 칸).
 * 테두리: 보이는 옆면은 네 변, 윗면은 edges = "auto" 면 옆 칸 윗면과 이어지는 변 (옆 칸 z 는 solid, z + 1 은 아님) 을 뺀다.
 * 그리기 사각형 (clip) 밖 칸은 건너뛴다 — 배경 일부만 다시 그릴 때도 같은 함수.
 */
#include <math.h>
#include <stdlib.h>
#include <string.h>

#include "m42.h"
#include "m42_internal.h"

#include "lauxlib.h"
#include "lua.h"

#define ISO_MT     "m42.iso"
#define STYLE_MAX  64   /* 스타일 번호 1 .. 63 (0 = 빈 칸) */
#define SIDE_MAX   64   /* 축마다 칸 수 */
#define CELLS_MAX  (64 * 64 * 16)
#define OBJ_MAX    256
#define RING_MAX   4

enum { EDGE_AUTO, EDGE_ALL, EDGE_NONE };

typedef struct
{
  int16_t top, left, right; /* 색, -1 없음 */
  uint8_t used, solid, edges, nrings, has_inset, has_mark, has_win;
  float   h;                /* 높이 (칸 1) */
  float   bias;             /* 깊이에 더함 (움직이는 것과의 순서 맞추기) */
  float   inset;            /* 윗면 안쪽 채운 판 (u, v 의 inset ~ 1 − inset) */
  int16_t inset_c, win_c;
  float   rings[RING_MAX];  /* 윗면 안쪽 테두리 */
  float   mark[4];          /* 윗면 짧은 선: (u, v) 에서 (dx, dy) 픽셀 */
  float   win[4];           /* 보이는 옆면 안쪽 판: u0 u1 v0 v1 */
} style_t;

typedef struct
{
  float   k;
  int32_t i;
} ent_t;

typedef struct
{
  int     x0, y0, z0, nx, ny, nz, ncell;
  style_t st[STYLE_MAX];
  ent_t  *ent;  /* 그릴 칸 (ncell 개까지) */
  int    *gx;   /* 격자점 화면 X (nx+1)(ny+1) */
  float  *gy;   /* 격자점 z = 0 의 Y (반올림 전) */
  /* 캐시 (2026-12-18): w:draw 는 한 프레임에 여러 번 (clip 한 띠 · 바뀐 자리마다) 불린다. 칸마다 보이는 면이 있는지
   * (옆 칸 solid 검사 다섯 번) 를 비트로, 격자점 투영을 view 로 기억해 같은 것을 다시 계산하지 않는다.
   * 칸 · 모양이 바뀌면 (set · clear · rotate · style) 버린다. 결과 (그리는 것 · 순서) 는 캐시 없을 때와 같다. */
  uint8_t *vis;          /* 칸마다 1 비트: 보이는 면이 있음 (vis_ok 일 때) */
  uint8_t  vis_ok;       /* vis 가 아래 fvis · skip 에 맞음 */
  uint8_t  grid_ok;      /* gx · gy 가 grid_v 에 맞음 */
  int8_t   vis_fvis[4];
  uint8_t  vis_skip[STYLE_MAX];
  float    grid_v[7];    /* cs sn cx cy ox oy s */
  uint8_t c[];  /* 칸: (z · ny + y) · nx + x */
} iso_t;

static iso_t *check(lua_State *l) { return (iso_t *)luaL_checkudata(l, 1, ISO_MT); }

static int cell_at(const iso_t *w, int x, int y, int z) /* 세상 좌표, 밖이면 0 */
{
  x -= w->x0; y -= w->y0; z -= w->z0;
  if (x < 0 || y < 0 || z < 0 || x >= w->nx || y >= w->ny || z >= w->nz) return 0;
  return w->c[(z * w->ny + y) * w->nx + x];
}

static int solid_at(const iso_t *w, int x, int y, int z)
{
  int id = cell_at(w, x, y, z);
  return id && w->st[id].solid;
}

/* iso.new(x0, y0, z0, nx, ny, nz) */
static int l_new(lua_State *l)
{
  int x0 = (int)luaL_checkinteger(l, 1), y0 = (int)luaL_checkinteger(l, 2), z0 = (int)luaL_checkinteger(l, 3);
  int nx = (int)luaL_checkinteger(l, 4), ny = (int)luaL_checkinteger(l, 5), nz = (int)luaL_checkinteger(l, 6);
  luaL_argcheck(l, nx >= 1 && nx <= SIDE_MAX, 4, "1 .. 64");
  luaL_argcheck(l, ny >= 1 && ny <= SIDE_MAX, 5, "1 .. 64");
  luaL_argcheck(l, nz >= 1 && nz <= SIDE_MAX, 6, "1 .. 64");
  int ncell = nx * ny * nz;
  luaL_argcheck(l, ncell <= CELLS_MAX, 6, "too many cells (65536 max)");
  int    ng    = (nx + 1) * (ny + 1);
  size_t head  = sizeof(iso_t) + (size_t)ncell;
  head         = (head + 7) & ~(size_t)7;
  size_t bytes = head + sizeof(float) * ng + sizeof(ent_t) * ncell + sizeof(int) * ng + (size_t)(ncell + 7) / 8;
  iso_t *w     = (iso_t *)lua_newuserdatauv(l, bytes, 0);
  memset(w, 0, bytes);
  w->x0 = x0; w->y0 = y0; w->z0 = z0; w->nx = nx; w->ny = ny; w->nz = nz; w->ncell = ncell;
  uint8_t *p = (uint8_t *)w + head;
  w->gy      = (float *)p;
  w->ent     = (ent_t *)(p + sizeof(float) * ng);
  w->gx      = (int *)(p + sizeof(float) * ng + sizeof(ent_t) * ncell);
  w->vis     = p + sizeof(float) * ng + sizeof(ent_t) * ncell + sizeof(int) * ng;
  luaL_setmetatable(l, ISO_MT);
  return 1;
}

static int opt_color(lua_State *l, int t, const char *k, int def)
{
  int ty = lua_getfield(l, t, k), c = def;
  if (ty == LUA_TBOOLEAN && !lua_toboolean(l, -1)) c = -1;
  else if (ty != LUA_TNIL) c = (int)luaL_checkinteger(l, -1);
  lua_pop(l, 1);
  return c;
}

static int read_floats(lua_State *l, int t, const char *k, float *out, int max) /* 표 k 의 수들 → 개수 */
{
  int n = 0;
  if (lua_getfield(l, t, k) == LUA_TTABLE)
  {
    int len = (int)luaL_len(l, -1);
    for (int i = 1; i <= len && n < max; i++)
    {
      lua_rawgeti(l, -1, i);
      out[n++] = (float)luaL_checknumber(l, -1);
      lua_pop(l, 1);
    }
  }
  lua_pop(l, 1);
  return n;
}

/* w:style(id, { top =, left =, right = (색 또는 false), solid = true, edges = "auto" | "all" | "none", h = 1,
 *              bias = 0 (깊이에 더함), inset = { s, c }, rings = { s, ... }, mark = { u, v, dx, dy }, window = { u0, u1, v0, v1, c } }) */
static int l_style(lua_State *l)
{
  iso_t *w  = check(l);
  int    id = (int)luaL_checkinteger(l, 2);
  luaL_argcheck(l, id >= 1 && id < STYLE_MAX, 2, "1 .. 63");
  luaL_checktype(l, 3, LUA_TTABLE);
  style_t s;
  memset(&s, 0, sizeof(s));
  s.used  = 1;
  s.top   = (int16_t)opt_color(l, 3, "top", 0);
  s.left  = (int16_t)opt_color(l, 3, "left", 1);
  s.right = (int16_t)opt_color(l, 3, "right", 1);
  s.solid = lua_getfield(l, 3, "solid") == LUA_TNIL ? 1 : (uint8_t)lua_toboolean(l, -1);
  lua_pop(l, 1);
  s.edges = EDGE_AUTO;
  if (lua_getfield(l, 3, "edges") == LUA_TSTRING)
  {
    const char *e = lua_tostring(l, -1);
    if (strcmp(e, "all") == 0) s.edges = EDGE_ALL;
    else if (strcmp(e, "none") == 0) s.edges = EDGE_NONE;
    else if (strcmp(e, "auto") != 0) luaL_error(l, "edges: \"auto\", \"all\" or \"none\"");
  }
  lua_pop(l, 1);
  lua_getfield(l, 3, "h");
  s.h = (float)luaL_optnumber(l, -1, 1.0);
  lua_pop(l, 1);
  lua_getfield(l, 3, "bias");
  s.bias = (float)luaL_optnumber(l, -1, 0.0);
  lua_pop(l, 1);
  float v[5];
  if (read_floats(l, 3, "inset", v, 2) == 2) { s.has_inset = 1; s.inset = v[0]; s.inset_c = (int16_t)v[1]; }
  s.nrings = (uint8_t)read_floats(l, 3, "rings", s.rings, RING_MAX);
  if (read_floats(l, 3, "mark", s.mark, 4) == 4) s.has_mark = 1;
  if (read_floats(l, 3, "window", v, 5) == 5)
  {
    s.has_win = 1;
    memcpy(s.win, v, sizeof(float) * 4);
    s.win_c = (int16_t)v[4];
  }
  w->st[id]  = s;
  w->vis_ok  = 0;
  return 0;
}

static int cell_index(lua_State *l, iso_t *w)
{
  int x = (int)luaL_checkinteger(l, 2) - w->x0, y = (int)luaL_checkinteger(l, 3) - w->y0;
  int z = (int)luaL_checkinteger(l, 4) - w->z0;
  if (x < 0 || y < 0 || z < 0 || x >= w->nx || y >= w->ny || z >= w->nz) return -1;
  return (z * w->ny + y) * w->nx + x;
}

/* w:set(x, y, z, id) — 0 = 빈 칸 */
static int l_set(lua_State *l)
{
  iso_t *w  = check(l);
  int    i  = cell_index(l, w);
  int    id = (int)luaL_checkinteger(l, 5);
  luaL_argcheck(l, id >= 0 && id < STYLE_MAX, 5, "0 .. 63");
  luaL_argcheck(l, id == 0 || w->st[id].used, 5, "style not defined");
  if (i < 0) return luaL_error(l, "iso:set: cell out of range");
  if (w->c[i] != id) w->vis_ok = 0;
  w->c[i] = (uint8_t)id;
  return 0;
}

static int l_get(lua_State *l)
{
  iso_t *w = check(l);
  int    i = cell_index(l, w);
  lua_pushinteger(l, i < 0 ? 0 : w->c[i]);
  return 1;
}

/* w:rotate(d) — 격자를 xy 가운데 둘레로 90° 돌린다 (nx = ny 일 때). d > 0: 칸 (x, y) → (M − 1 − y, x), d < 0: → (y, M − 1 − x)
 * (격자 칸 번호 0 .. M − 1). 방을 돌린 뒤 격자를 다시 채우지 않고 — 장식 (모양 번호) 도 칸을 따라간다. */
static int l_rotate(lua_State *l)
{
  iso_t *w = check(l);
  int    d = (int)luaL_checkinteger(l, 2);
  if (w->nx != w->ny) return luaL_error(l, "iso:rotate: grid must be square (nx == ny)");
  int      M = w->nx, nxy = M * M;
  uint8_t *tmp = (uint8_t *)w->ent; /* 정렬 작업 공간 (칸 수 × 8 바이트) 을 잠깐 빌린다 */
  for (int z = 0; z < w->nz; z++)
  {
    uint8_t *c = w->c + z * nxy;
    memcpy(tmp, c, (size_t)nxy);
    for (int y = 0; y < M; y++)
      for (int x = 0; x < M; x++)
      {
        int a = d > 0 ? M - 1 - y : y, b = d > 0 ? x : M - 1 - x;
        c[b * M + a] = tmp[y * M + x];
      }
  }
  w->vis_ok = 0;
  return 0;
}

static int l_clear(lua_State *l)
{
  iso_t *w = check(l);
  memset(w->c, 0, (size_t)w->ncell);
  w->vis_ok = 0;
  return 0;
}

/* ── 그리기 ─────────────────────────────────────────────── */
/* 기기 M33 은 float 만 장치로 한다 (double 은 소프트웨어 — 수백 사이클) → 프레임 안 계산은 float · 정수 */
typedef struct
{
  float cs, sn, cx, cy, ox, oy, s;
} view_t;

static void projr(const view_t *v, float x, float y, float z, int *out) /* 반올림한 화면 점 */
{
  float dx = x - v->cx, dy = y - v->cy;
  float a = v->cx + dx * v->cs - dy * v->sn, b = v->cy + dx * v->sn + dy * v->cs;
  out[0] = (int)floorf(v->ox + (a - b) * v->s + 0.5f);
  out[1] = (int)floorf(v->oy + (a + b) * v->s / 2 - z * v->s + 0.5f);
}

/* 면 f (0 N · 1 E · 2 S · 3 W) 위의 점 (u 가로, v 세로) — 칸 (x, y, z), 높이 h */
static void face_pt(const view_t *v, int f, int x, int y, int z, float h, float u, float t, int *out)
{
  float zz = z + h * t;
  switch (f)
  {
    case 1: projr(v, x + 1, y + u, zz, out); break;
    case 3: projr(v, x, y + 1 - u, zz, out); break;
    case 2: projr(v, x + 1 - u, y + 1, zz, out); break;
    default: projr(v, x + u, y, zz, out); break;
  }
}

static void top_quad(const view_t *v, int x, int y, float zt, float s, int *q)
{
  projr(v, x + s, y + s, zt, q);
  projr(v, x + 1 - s, y + s, zt, q + 2);
  projr(v, x + 1 - s, y + 1 - s, zt, q + 4);
  projr(v, x + s, y + 1 - s, zt, q + 6);
}

/* 정수 점 넷 → 채우기 (Q8 정수 poly) */
static void fill4(const int *q, int c)
{
  int32_t fx[8];
  for (int k = 0; k < 8; k++) fx[k] = (int32_t)q[k] * 256;
  m42_poly_fx(fx, 4, c);
}

static void outline4(const int *q)
{
  for (int k = 0; k < 4; k++) m42_line(q[2 * k], q[2 * k + 1], q[(2 * k + 2) % 8], q[(2 * k + 3) % 8], 1);
}

static int ent_cmp(const void *a, const void *b)
{
  const ent_t *p = (const ent_t *)a, *q = (const ent_t *)b;
  if (p->k != q->k) return p->k < q->k ? -1 : 1;
  return p->i < q->i ? -1 : (p->i > q->i);
}

static const int FN[4][2] = { { 0, -1 }, { 1, 0 }, { 0, 1 }, { -1, 0 } }; /* N E S W 법선 */
static const int FC[4][2] = { { 0, 1 }, { 1, 2 }, { 2, 3 }, { 3, 0 } };   /* 면 = 기둥 c1 → c2 */

typedef struct
{
  view_t v;
  int    fvis[4]; /* 0 안 보임, 1 오른쪽 (right), 2 왼쪽 (left) */
} frame_t;

/* 칸 i 를 그린다 */
static void draw_cell(iso_t *w, const frame_t *fr, int i)
{
  int            x = i % w->nx, y = (i / w->nx) % w->ny, z = i / (w->nx * w->ny);
  const style_t *s = &w->st[w->c[i]];
  int            gw = w->nx + 1;
  int            g[4] = { y * gw + x, y * gw + x + 1, (y + 1) * gw + x + 1, (y + 1) * gw + x };
  x += w->x0; y += w->y0; z += w->z0;
  float S = fr->v.s, zb = z * S, zt = (z + s->h) * S;
  int   CX[4], CB[4], CT[4];
  for (int k = 0; k < 4; k++)
  {
    CX[k] = w->gx[g[k]];
    CB[k] = (int)floorf(w->gy[g[k]] - zb + 0.5f);
    CT[k] = (int)floorf(w->gy[g[k]] - zt + 0.5f);
  }
  int fp[4][8];
  int nf = 0, fid[4];
  for (int f = 0; f < 4; f++)
  {
    int side = fr->fvis[f];
    if (!side) continue;
    int c = side == 1 ? s->right : s->left;
    if (c < 0 || solid_at(w, x + FN[f][0], y + FN[f][1], z)) continue;
    int  c1 = FC[f][0], c2 = FC[f][1];
    int *p  = fp[nf];
    p[0] = CX[c1]; p[1] = CB[c1]; p[2] = CX[c2]; p[3] = CB[c2];
    p[4] = CX[c2]; p[5] = CT[c2]; p[6] = CX[c1]; p[7] = CT[c1];
    fill4(p, c);
    fid[nf++] = f;
  }
  int top   = s->top >= 0 && !solid_at(w, x, y, z + 1);
  int tp[8] = { CX[0], CT[0], CX[1], CT[1], CX[2], CT[2], CX[3], CT[3] };
  if (top)
  {
    fill4(tp, s->top);
    float ztop = z + s->h;
    int   q[8];
    if (s->has_inset)
    {
      top_quad(&fr->v, x, y, ztop, s->inset, q);
      fill4(q, s->inset_c);
    }
    for (int r = 0; r < s->nrings; r++)
    {
      top_quad(&fr->v, x, y, ztop, s->rings[r], q);
      outline4(q);
    }
    if (s->has_mark)
    {
      projr(&fr->v, x + s->mark[0], y + s->mark[1], ztop, q);
      m42_line(q[0], q[1], (int)(q[0] + s->mark[2]), (int)(q[1] + s->mark[3]), 1);
    }
  }
  if (s->has_win)
    for (int k = 0; k < nf; k++)
    {
      int q[8];
      face_pt(&fr->v, fid[k], x, y, z, s->h, s->win[0], s->win[2], q);
      face_pt(&fr->v, fid[k], x, y, z, s->h, s->win[1], s->win[2], q + 2);
      face_pt(&fr->v, fid[k], x, y, z, s->h, s->win[1], s->win[3], q + 4);
      face_pt(&fr->v, fid[k], x, y, z, s->h, s->win[0], s->win[3], q + 6);
      fill4(q, s->win_c);
    }
  if (s->edges == EDGE_NONE) return;
  for (int k = 0; k < nf; k++) outline4(fp[k]);
  if (top)
    for (int f = 0; f < 4; f++)
    {
      if (s->edges == EDGE_AUTO)
      {
        int nx = x + FN[f][0], ny = y + FN[f][1];
        if (solid_at(w, nx, ny, z) && !solid_at(w, nx, ny, z + 1)) continue;
      }
      int a = FC[f][0], b = FC[f][1];
      m42_line(tp[2 * a], tp[2 * a + 1], tp[2 * b], tp[2 * b + 1], 1);
    }
}

static float num_field(lua_State *l, int t, const char *k, float def)
{
  lua_getfield(l, t, k);
  float v = (float)luaL_optnumber(l, -1, def);
  lua_pop(l, 1);
  return v;
}

static float   obj_k[OBJ_MAX], obj_z[OBJ_MAX];
static int16_t obj_i[OBJ_MAX];

static void call_obj(lua_State *l, int objs, int j)
{
  lua_rawgeti(l, objs, 4 * j + 3);
  lua_rawgeti(l, objs, 4 * j + 4);
  lua_call(l, 1, 0);
}

/* 물체 (k, z) 가 칸 (k, z) 보다 먼저인가: 깊이가 작거나, 같으면 z 가 작을 때 */
static int obj_before(float ok, float oz, float ck, float cz) { return ok < ck || (ok == ck && oz < cz); }

/* w:draw(view, [objs, n]) → 그린 칸 수, 마지막 물체 뒤에 그린 칸 수.
 * view = { cs, sn, cx, cy, ox, oy, s = 24, skip = { 스타일, ... }, kmin = 이 깊이보다 뒤 칸은 빼기 },
 * objs = { 깊이, z, 함수, 인자, ... } (n 개 — z 는 같은 깊이 칸과의 순서, false = 칸 다음) */
static int l_draw(lua_State *l)
{
  iso_t *w = check(l);
  luaL_checktype(l, 2, LUA_TTABLE);
  frame_t fr;
  lua_getfield(l, 2, "cs");
  double dcs = luaL_optnumber(l, -1, 1);
  lua_getfield(l, 2, "sn");
  double dsn = luaL_optnumber(l, -1, 0);
  lua_pop(l, 2);
  fr.v.cs = (float)dcs;
  fr.v.sn = (float)dsn;
  fr.v.cx = num_field(l, 2, "cx", 0);
  fr.v.cy = num_field(l, 2, "cy", 0);
  fr.v.ox = num_field(l, 2, "ox", 0);
  fr.v.oy = num_field(l, 2, "oy", 0);
  fr.v.s  = num_field(l, 2, "s", 24);
  float kmin = num_field(l, 2, "kmin", -1e30f);
  uint8_t skip[STYLE_MAX] = { 0 };
  if (lua_getfield(l, 2, "skip") == LUA_TTABLE)
  {
    int len = (int)luaL_len(l, -1);
    for (int i = 1; i <= len; i++)
    {
      lua_rawgeti(l, -1, i);
      lua_Integer id = luaL_checkinteger(l, -1);
      if (id > 0 && id < STYLE_MAX) skip[id] = 1;
      lua_pop(l, 1);
    }
  }
  lua_pop(l, 1);
  int nobj = 0, objs = 3;
  if (!lua_isnoneornil(l, 3))
  {
    luaL_checktype(l, 3, LUA_TTABLE);
    nobj = (int)luaL_optinteger(l, 4, luaL_len(l, 3) / 4);
    luaL_argcheck(l, nobj >= 0 && nobj <= OBJ_MAX, 4, "0 .. 256 objects");
    for (int j = 0; j < nobj; j++)
    {
      lua_rawgeti(l, 3, 4 * j + 1);
      float k = (float)luaL_checknumber(l, -1);
      float z = lua_rawgeti(l, 3, 4 * j + 2) == LUA_TNUMBER ? (float)lua_tonumber(l, -1) : 1e30f;
      lua_pop(l, 2);
      int m = j; /* 넣기 정렬 (깊이, z, 같으면 넣은 순) */
      while (m > 0 && (obj_k[m - 1] > k || (obj_k[m - 1] == k && obj_z[m - 1] > z)))
      {
        obj_k[m] = obj_k[m - 1]; obj_z[m] = obj_z[m - 1]; obj_i[m] = obj_i[m - 1];
        m--;
      }
      obj_k[m] = k;
      obj_z[m] = z;
      obj_i[m] = (int16_t)j;
    }
  }
  const view_t *v = &fr.v;
  for (int f = 0; f < 4; f++)
  {
    /* 면 방향은 Lua 와 같은 double 로 (프레임에 네 번) — 45° 에서 cos · sin 이 float 으로는 같아져 오른쪽 · 왼쪽이 갈린다 */
    double a = FN[f][0] * dcs - FN[f][1] * dsn, b = FN[f][0] * dsn + FN[f][1] * dcs;
    fr.fvis[f] = a + b > 0.02 ? (a >= b ? 1 : 2) : 0;
  }
  /* 격자점 (view 가 앞 부름과 같으면 그대로) */
  int   gw = w->nx + 1;
  float gv[7] = { v->cs, v->sn, v->cx, v->cy, v->ox, v->oy, v->s };
  if (!w->grid_ok || memcmp(gv, w->grid_v, sizeof(gv)) != 0)
  {
    for (int gy = 0; gy <= w->ny; gy++)
    {
      float dy = w->y0 + gy - v->cy;
      for (int gx = 0; gx <= w->nx; gx++)
      {
        float dx = w->x0 + gx - v->cx;
        float a = v->cx + dx * v->cs - dy * v->sn, b = v->cy + dx * v->sn + dy * v->cs;
        w->gx[gy * gw + gx] = (int)floorf(v->ox + (a - b) * v->s + 0.5f);
        w->gy[gy * gw + gx] = v->oy + (a + b) * v->s / 2;
      }
    }
    memcpy(w->grid_v, gv, sizeof(gv));
    w->grid_ok = 1;
  }
  /* 보이는 면이 있는 칸 (칸 · 모양 · 면 방향 · skip 이 앞과 같으면 그대로) */
  int8_t fv[4] = { (int8_t)fr.fvis[0], (int8_t)fr.fvis[1], (int8_t)fr.fvis[2], (int8_t)fr.fvis[3] };
  if (!w->vis_ok || memcmp(fv, w->vis_fvis, 4) != 0 || memcmp(skip, w->vis_skip, STYLE_MAX) != 0)
  {
    memset(w->vis, 0, (size_t)(w->ncell + 7) / 8);
    for (int i = 0; i < w->ncell; i++)
    {
      int id = w->c[i];
      if (!id || skip[id]) continue;
      const style_t *s = &w->st[id];
      int            nxy0 = w->nx * w->ny;
      int            X = i % w->nx + w->x0, Y = (i / w->nx) % w->ny + w->y0, Z = i / nxy0 + w->z0;
      int            vis = s->top >= 0 && !solid_at(w, X, Y, Z + 1);
      for (int f = 0; f < 4 && !vis; f++)
      {
        int side = fr.fvis[f];
        if (side && (side == 1 ? s->right : s->left) >= 0 && !solid_at(w, X + FN[f][0], Y + FN[f][1], Z)) vis = 1;
      }
      if (vis) w->vis[i >> 3] |= (uint8_t)(1u << (i & 7));
    }
    memcpy(w->vis_fvis, fv, 4);
    memcpy(w->vis_skip, skip, STYLE_MAX);
    w->vis_ok = 1;
  }
  /* 그릴 칸 모으기: 보이는 칸 중 그리기 사각형에 닿는 것 */
  int    n = 0, nxy = w->nx * w->ny;
  float kx = v->cs + v->sn, ky = v->cs - v->sn; /* 칸 가운데 a + b = cx + cy + dx·kx + dy·ky */
  int    nb = (w->ncell + 7) / 8;
  for (int bi = 0; bi < nb; bi++)
  {
    unsigned bits = w->vis[bi];
    while (bits)
    {
      int bit = 0;
      while (!(bits & (1u << bit))) bit++;
      bits &= ~(1u << bit);
      int            i = bi * 8 + bit;
      const style_t *s = &w->st[w->c[i]];
      int            x = i % w->nx, y = (i / w->nx) % w->ny, z = i / nxy;
      int            X = x + w->x0, Y = y + w->y0, Z = z + w->z0;
      int    g[4] = { y * gw + x, y * gw + x + 1, (y + 1) * gw + x + 1, (y + 1) * gw + x };
      int    x0 = w->gx[g[0]], x1 = x0;
      float  y0 = w->gy[g[0]], y1 = y0;
      for (int k = 1; k < 4; k++)
      {
        if (w->gx[g[k]] < x0) x0 = w->gx[g[k]];
        if (w->gx[g[k]] > x1) x1 = w->gx[g[k]];
        if (w->gy[g[k]] < y0) y0 = w->gy[g[k]];
        if (w->gy[g[k]] > y1) y1 = w->gy[g[k]];
      }
      y0 -= (Z + s->h) * v->s;
      y1 -= Z * v->s;
      if (x1 < m42_clx0 - 1 || x0 > m42_clx1 + 1 || y1 < m42_cly0 - 1 || y0 > m42_cly1 + 1) continue;
      float ab = v->cx + v->cy + (X + 0.5f - v->cx) * kx + (Y + 0.5f - v->cy) * ky;
      float k  = ab + Z + 0.5f + s->bias;
      if (k < kmin) continue;
      w->ent[n].k = k;
      w->ent[n].i = i; /* z 가 큰 자리 → 같은 깊이는 z 순 */
      n++;
    }
  }
  M42_DRAW(iso_cells, n);
  qsort(w->ent, (size_t)n, sizeof(ent_t), ent_cmp);
  int j = 0, after = 0;
  for (int m = 0; m < n; m++)
  {
    int   i  = w->ent[m].i;
    float cz = (float)(i / nxy + w->z0);
    while (j < nobj && obj_before(obj_k[j], obj_z[j], w->ent[m].k, cz)) { call_obj(l, objs, obj_i[j++]); after = 0; }
    draw_cell(w, &fr, i);
    if (j > 0) after++;
  }
  while (j < nobj) { call_obj(l, objs, obj_i[j++]); after = 0; }
  lua_pushinteger(l, n);
  lua_pushinteger(l, after);
  return 2;
}

static const luaL_Reg methods[] = {
  { "style", l_style }, { "set", l_set }, { "get", l_get }, { "clear", l_clear }, { "rotate", l_rotate }, { "draw", l_draw },
  { NULL, NULL },
};

static int l_tostring(lua_State *l)
{
  iso_t *w = check(l);
  lua_pushfstring(l, "iso %dx%dx%d", w->nx, w->ny, w->nz);
  return 1;
}

void m42_iso_open(lua_State *l)
{
  luaL_newmetatable(l, ISO_MT);
  luaL_newlib(l, methods);
  lua_setfield(l, -2, "__index");
  lua_pushcfunction(l, l_tostring);
  lua_setfield(l, -2, "__tostring");
  lua_pop(l, 1);

  static const luaL_Reg fns[] = { { "new", l_new }, { NULL, NULL } };
  luaL_newlib(l, fns);
  lua_setglobal(l, "iso");
}
