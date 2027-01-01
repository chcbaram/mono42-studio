/*
 * 3D 카메라: 점 · 선 · 면을 화면으로. 걸어 다니는 코트 · 도로 · 상자처럼 Lua 로 점마다 투영하던 것을 한 번에.
 *
 *   local v = cam.new({ yaw = 0.3, pitch = 0.38, zoom = 54, tx = 9, ty = 7, tz = 1 })
 *   v:set({ tx = px, ty = py })                       -- 적은 칸만 바뀐다
 *   local X, Y, depth, k = v:point(x, y, z)           -- k = 그 자리에서 1 단위의 px (0 = 카메라 뒤)
 *   v:points(pts, SX, SY, SD, SK, x, y, z, rot, scale) -- pts = { x, y, z, x, y, z, … } → 표 넷에
 *   v:line(x0, y0, z0, x1, y1, z1, c)
 *   v:path(pts, c, x, y, z, rot, scale)               -- 이어진 선
 *   v:poly(pts, c, fill, x, y, z, rot, scale)         -- 볼록한 면
 *   local man = cam.shape({ joints = 19, mix = {…}, parts = {…} })   -- 둥근 막대를 이어 만든 몸 (아래 "몸")
 *   v:shapes({ { man, pts, x, y, z, rot, scale, 색1, 색2, … }, … })   -- 여러 몸을 깊이에 맞춰 한 번에
 *
 * 세상: x · y 는 바닥, z 는 위. yaw 0 이면 +x 가 화면 오른쪽, +y 가 화면 앞 (아래) 쪽. pitch 는 내려다보는 각.
 *   a = cos(yaw)·dx + sin(yaw)·dy, b = sin(yaw)·dx − cos(yaw)·dy   (dx = x − tx …)
 *   깊이 = b·cos(pitch) − dz·sin(pitch)   (바라보는 점이 0, 클수록 멀다)
 *   k = zoom·dist / (dist + 깊이), X = ox + a·k, Y = oy − (dz·cos(pitch) + b·sin(pitch))·k
 *   dist = 0 이면 평행 투영 (k = zoom).
 * 좌표 모양 (x, y, z, rot, scale): 점을 scale 배 하고 z 축 둘레로 rot 돌린 뒤 (x, y, z) 만큼 옮긴다.
 * 카메라에서 near 보다 가까운 (뒤쪽 포함) 부분은 선 · 면을 잘라 낸다.
 *
 * 계산은 float (M33 은 double 이 소프트웨어). 마지막 비트는 기기 · PC 가 다를 수 있다 — 그리기에만 쓴다
 * (2인용에서 v:point 값으로 게임을 계산하면 어긋난다).
 */
#include <math.h>
#include <string.h>

#include "m42.h"
#include "m42_internal.h"

#include "lauxlib.h"
#include "lua.h"

#define CAM_MT "m42.cam"
#define SHAPE_MT "m42.shape"

typedef struct
{
  float yaw, pitch, zoom, dist, tx, ty, tz, ox, oy, near; /* 게임이 정하는 값 (FIELD 순서) */
  float c, s, cp, sp, ax, ay, zd;                         /* 각도가 바뀔 때 미리 계산 */
} cam_t;

static const char *const FIELD[] = { "yaw", "pitch", "zoom", "dist", "tx", "ty", "tz", "ox", "oy", "near" };
#define NFIELD ((int)(sizeof(FIELD) / sizeof(FIELD[0])))

/* 모양의 좌표 → 카메라 좌표 (a, b, dz) 로 한 번에: a = m1·x + m2·y + m3 … */
typedef struct
{
  float m1, m2, m3, n1, n2, n3, sc, z;
} xf_t;

typedef struct
{
  float a, h, d; /* 가로, 세로 (위 +), 깊이 */
} cp_t;

static cam_t *check(lua_State *l) { return (cam_t *)luaL_checkudata(l, 1, CAM_MT); }

static float num(lua_State *l, int i) { return (float)luaL_checknumber(l, i); }
static float optnum(lua_State *l, int i, float def) { return lua_isnoneornil(l, i) ? def : (float)luaL_checknumber(l, i); }

static void prepare(cam_t *v)
{
  v->c  = cosf(v->yaw);
  v->s  = sinf(v->yaw);
  v->cp = cosf(v->pitch);
  v->sp = sinf(v->pitch);
  v->ax = v->c * v->tx + v->s * v->ty;
  v->ay = v->s * v->tx - v->c * v->ty;
  v->zd = v->zoom * v->dist;
}

static void read_fields(lua_State *l, int t, cam_t *v)
{
  float *f = &v->yaw;
  for (int i = 0; i < NFIELD; i++)
  {
    if (lua_getfield(l, t, FIELD[i]) != LUA_TNIL)
    {
      if (!lua_isnumber(l, -1)) luaL_error(l, "cam: %s must be a number", FIELD[i]);
      f[i] = (float)lua_tonumber(l, -1);
    }
    lua_pop(l, 1);
  }
  luaL_argcheck(l, v->zoom > 0, t, "zoom > 0");
  luaL_argcheck(l, v->dist >= 0, t, "dist >= 0");
  luaL_argcheck(l, v->near > 0, t, "near > 0");
  prepare(v);
}

/* cam.new([opt]) */
static int l_new(lua_State *l)
{
  int    has = !lua_isnoneornil(l, 1);
  if (has) luaL_checktype(l, 1, LUA_TTABLE);
  cam_t *v = (cam_t *)lua_newuserdatauv(l, sizeof(cam_t), 0);
  memset(v, 0, sizeof(*v));
  v->pitch = 0.5f;
  v->zoom  = 40;
  v->dist  = 16;
  v->ox    = M42_SCREEN_W / 2;
  v->oy    = M42_SCREEN_H / 2;
  v->near  = 1;
  luaL_setmetatable(l, CAM_MT);
  if (has) read_fields(l, 1, v);
  else prepare(v);
  return 1;
}

/* v:set(opt) → v */
static int l_set(lua_State *l)
{
  cam_t *v = check(l);
  luaL_checktype(l, 2, LUA_TTABLE);
  read_fields(l, 2, v);
  lua_settop(l, 1);
  return 1;
}

/* 인자 i 부터 x, y, z, rot, scale (모두 없어도 된다) */
static xf_t read_xf(lua_State *l, int i, const cam_t *v)
{
  float x = optnum(l, i, 0), y = optnum(l, i + 1, 0), z = optnum(l, i + 2, 0), rot = optnum(l, i + 3, 0), sc = optnum(l, i + 4, 1);
  float a = sc, b = 0;
  if (rot != 0) { a = cosf(rot) * sc; b = sinf(rot) * sc; }
  xf_t t;
  t.m1 = v->c * a + v->s * b;
  t.m2 = v->s * a - v->c * b;
  t.m3 = v->c * x + v->s * y - v->ax;
  t.n1 = v->s * a - v->c * b;
  t.n2 = -(v->c * a + v->s * b);
  t.n3 = v->s * x - v->c * y - v->ay;
  t.sc = sc;
  t.z  = z - v->tz;
  return t;
}

static inline cp_t to_cam(const cam_t *v, const xf_t *t, float x, float y, float z)
{
  float b = t->n1 * x + t->n2 * y + t->n3, dz = t->sc * z + t->z;
  cp_t  p = { t->m1 * x + t->m2 * y + t->m3, dz * v->cp + b * v->sp, b * v->cp - dz * v->sp };
  return p;
}

static inline int behind(const cam_t *v, float d) { return v->dist > 0 && v->dist + d < v->near; }
static inline float scale_at(const cam_t *v, float d) { return v->dist > 0 ? v->zd / (v->dist + d) : v->zoom; }

/* 표 t 의 i 번째부터 수 셋 */
static void read3(lua_State *l, int t, lua_Integer i, float *o)
{
  for (int k = 0; k < 3; k++)
  {
    int ok;
    lua_rawgeti(l, t, i + k);
    o[k] = (float)lua_tonumberx(l, -1, &ok);
    if (!ok) luaL_error(l, "points: number expected at [%d]", (int)(i + k));
    lua_pop(l, 1);
  }
}

static lua_Integer npoints(lua_State *l, int t)
{
  luaL_checktype(l, t, LUA_TTABLE);
  lua_Integer len = (lua_Integer)lua_rawlen(l, t);
  luaL_argcheck(l, len % 3 == 0, t, "x, y, z triples");
  return len / 3;
}

/* v:point(x, y, z) → X, Y, 깊이, k. 카메라 뒤면 k = 0 */
static int l_point(lua_State *l)
{
  cam_t *v = check(l);
  xf_t   t = { v->c, v->s, -v->ax, v->s, -v->c, -v->ay, 1, -v->tz };
  cp_t   p = to_cam(v, &t, num(l, 2), num(l, 3), num(l, 4));
  int    b = behind(v, p.d);
  float  k = scale_at(v, b ? v->near - v->dist : p.d);
  M42_DRAW(cam_pts, 1);
  lua_pushnumber(l, v->ox + p.a * k);
  lua_pushnumber(l, v->oy - p.h * k);
  lua_pushnumber(l, p.d);
  lua_pushnumber(l, b ? 0 : k);
  return 4;
}

/* v:points(pts, X, Y, [D], [K], [x, y, z, rot, scale]) → 점 수 */
static int l_points(lua_State *l)
{
  cam_t      *v = check(l);
  lua_Integer n = npoints(l, 2);
  luaL_checktype(l, 3, LUA_TTABLE);
  luaL_checktype(l, 4, LUA_TTABLE);
  int has_d = !lua_isnoneornil(l, 5), has_k = !lua_isnoneornil(l, 6);
  if (has_d) luaL_checktype(l, 5, LUA_TTABLE);
  if (has_k) luaL_checktype(l, 6, LUA_TTABLE);
  xf_t t = read_xf(l, 7, v);
  for (lua_Integer i = 1; i <= n; i++)
  {
    float q[3];
    read3(l, 2, i * 3 - 2, q);
    cp_t  p = to_cam(v, &t, q[0], q[1], q[2]);
    int   b = behind(v, p.d);
    float k = scale_at(v, b ? v->near - v->dist : p.d);
    lua_pushnumber(l, v->ox + p.a * k); lua_rawseti(l, 3, i);
    lua_pushnumber(l, v->oy - p.h * k); lua_rawseti(l, 4, i);
    if (has_d) { lua_pushnumber(l, p.d); lua_rawseti(l, 5, i); }
    if (has_k) { lua_pushnumber(l, b ? 0 : k); lua_rawseti(l, 6, i); }
  }
  M42_DRAW(cam_pts, n);
  lua_pushinteger(l, n);
  return 1;
}

/* near 면과 만나는 점 */
static cp_t cut(const cam_t *v, cp_t p, cp_t q)
{
  float d = v->near - v->dist, u = (d - p.d) / (q.d - p.d);
  cp_t  r = { p.a + (q.a - p.a) * u, p.h + (q.h - p.h) * u, d };
  return r;
}

static void line3(const cam_t *v, cp_t p, cp_t q, int c)
{
  int bp = behind(v, p.d), bq = behind(v, q.d);
  if (bp && bq) return;
  if (bp) p = cut(v, p, q);
  else if (bq) q = cut(v, p, q);
  float kp = scale_at(v, p.d), kq = scale_at(v, q.d);
  /* 화면 밖 먼 끝점은 m42_line_d 가 먼저 자른다 */
  m42_line_d(floorf(v->ox + p.a * kp), floorf(v->oy - p.h * kp), floorf(v->ox + q.a * kq), floorf(v->oy - q.h * kq), c);
}

/* v:line(x0, y0, z0, x1, y1, z1, [c]) */
static int l_line(lua_State *l)
{
  cam_t *v = check(l);
  xf_t   t = { v->c, v->s, -v->ax, v->s, -v->c, -v->ay, 1, -v->tz };
  cp_t   p = to_cam(v, &t, num(l, 2), num(l, 3), num(l, 4)), q = to_cam(v, &t, num(l, 5), num(l, 6), num(l, 7));
  M42_DRAW(cam_pts, 2);
  line3(v, p, q, m42_opt_color(l, 8, 1));
  return 0;
}

/* v:path(pts, [c], [x, y, z, rot, scale]) */
static int l_path(lua_State *l)
{
  cam_t      *v = check(l);
  lua_Integer n = npoints(l, 2);
  int         c = m42_opt_color(l, 3, 1);
  xf_t        t = read_xf(l, 4, v);
  cp_t        last = { 0, 0, 0 };
  for (lua_Integer i = 1; i <= n; i++)
  {
    float q[3];
    read3(l, 2, i * 3 - 2, q);
    cp_t p = to_cam(v, &t, q[0], q[1], q[2]);
    if (i > 1) line3(v, last, p, c);
    last = p;
  }
  M42_DRAW(cam_pts, n);
  return 0;
}

/* v:poly(pts, [c], [fill], [x, y, z, rot, scale]) — near 면으로 자르면 점이 하나 늘 수 있다 */
static int l_poly(lua_State *l)
{
  cam_t      *v = check(l);
  lua_Integer n = npoints(l, 2);
  luaL_argcheck(l, n <= M42_POLY_MAX - 1, 2, "too many points (63 max)");
  int    c    = m42_opt_color(l, 3, 1), fill = lua_toboolean(l, 4);
  xf_t   t    = read_xf(l, 5, v);
  double xy[2 * M42_POLY_MAX + 2];
  int    m = 0;
  if (n < 1) return 0;
  float q[3];
  read3(l, 2, n * 3 - 2, q);
  cp_t prev = to_cam(v, &t, q[0], q[1], q[2]);
  int  bprev = behind(v, prev.d);
  for (lua_Integer i = 1; i <= n && m < M42_POLY_MAX; i++)
  {
    read3(l, 2, i * 3 - 2, q);
    cp_t p = to_cam(v, &t, q[0], q[1], q[2]);
    int  b = behind(v, p.d);
    if (b != bprev)
    {
      cp_t  r = cut(v, prev, p);
      float k = scale_at(v, r.d);
      xy[2 * m] = v->ox + r.a * k; xy[2 * m + 1] = v->oy - r.h * k; m++;
    }
    if (!b && m < M42_POLY_MAX)
    {
      float k = scale_at(v, p.d);
      xy[2 * m] = v->ox + p.a * k; xy[2 * m + 1] = v->oy - p.h * k; m++;
    }
    prev = p; bprev = b;
  }
  M42_DRAW(cam_pts, n);
  if (m >= 2) m42_poly(xy, m, c, fill);
  return 0;
}

/* ── 몸: 둥근 막대 (캡슐) 를 이어 만든 모양을 줄 단위 깊이 버퍼로 ──
 *
 * 모양 (cam.shape): 관절 joints 개 + 섞은 점 mix (관절 a 에서 b 쪽으로 u 만큼) 를 막대 parts (점 a · b, 반 굵기 ra · rb, 재질) 로
 * 잇는다. 그리기 (v:shapes): 여러 몸의 막대를 모두 모아 위 줄부터 — 줄마다 막대가 차지하는 구간에 깊이를 견주어 쓰고
 * (앞의 것이 남는다), 위 · 아래 줄까지 보고 바깥 · 깊이가 갑자기 달라지는 곳 · 재질이 바뀌는 곳에 1 px 선을 긋는다.
 * 깊이 버퍼는 세 줄뿐이다 (화면 전체는 240 KB). 깊이는 부를 때마다 가장 가까운 ~ 먼 막대를 0 ~ 65535 로 (16 비트).
 * 자리: 점마다 만지는 세 줄 (3.6 KB) 만 고정 RAM, 막대 표는 쓰는 게임만 Lua 힙에 — 고정 RAM 은 모든 게임의 힙을 줄인다.
 *
 * 막대 표면의 깊이는 원 (√(r² − d²)) 대신 포물선 (r − d²/r): 한 줄에서 x 의 이차식이라 덧셈 두 번으로 이어 간다.
 */
#define CAPS_MAX 250   /* 한 번에 그리는 막대 (번호 1 바이트) */
#define SHAPE_PTS 64   /* 관절 + 섞은 점 */
#define SHAPE_MATS 8

typedef struct { uint8_t a, b; float u; } mix_t;
typedef struct { uint8_t a, b, mat; float ra, rb; } part_t;
typedef struct
{
  int     joints, nmix, nparts;
  uint32_t soft; /* 재질 비트: 다른 재질과 닿는 곳에 선을 긋지 않는다 (손) */
  uint32_t seam; /* 재질 비트: 공 솔기 */
  float   edge;  /* 이보다 깊이 차이가 크면 선 (세상 단위) */
  mix_t  *mix;
  part_t *parts;
} shape_t;

/* 막대 표. Lua 가 가진다 (registry), 막대가 모자라면 더 크게 새로 잡는다 */
typedef struct
{
  int      max;
  uint8_t  ord[CAPS_MAX], act[CAPS_MAX];
  m42_cap_t cap[1]; /* 1 부터 max 까지 */
} work_t;
static work_t *s_w;

static void need_caps(lua_State *l, int n)
{
  if (s_w && s_w->max >= n) return;
  n = (n + 15) & ~15;
  work_t *w = (work_t *)lua_newuserdatauv(l, sizeof(work_t) + sizeof(m42_cap_t) * (size_t)n, 0);
  memset(w, 0, sizeof(work_t));
  w->max = n;
  lua_rawsetp(l, LUA_REGISTRYINDEX, &s_w);
  s_w = w;
}

static shape_t *check_shape(lua_State *l, int i)
{
  shape_t *s = (shape_t *)luaL_testudata(l, i, SHAPE_MT);
  if (!s) luaL_error(l, "shapes: [1] must be a cam.shape");
  return s;
}

/* opt 표 (1 번) 의 배열 name 을 스택에 올리고 길이 / step */
static int field_list(lua_State *l, const char *name, int step)
{
  if (lua_getfield(l, 1, name) == LUA_TNIL) { lua_pop(l, 1); lua_newtable(l); }
  if (!lua_istable(l, -1)) luaL_error(l, "shape: %s must be a table", name);
  int n = (int)lua_rawlen(l, -1);
  if (n % step) luaL_error(l, "shape: %s needs groups of %d", name, step);
  return n / step;
}
static float item(lua_State *l, int t, int i, const char *name)
{
  int ok;
  lua_rawgeti(l, t, i);
  float v = (float)lua_tonumberx(l, -1, &ok);
  if (!ok) luaL_error(l, "shape: %s[%d] must be a number", name, i);
  lua_pop(l, 1);
  return v;
}
static int point_no(lua_State *l, int t, int i, const char *name, int max)
{
  float v = item(l, t, i, name);
  if (!(v >= 1 && v <= max)) luaL_error(l, "shape: %s[%d]: no point %d (1 ~ %d)", name, i, (int)v, max);
  return (int)v - 1;
}

/* cam.shape({ joints, mix = { a, b, u, … }, parts = { a, b, ra, rb, 재질, … }, soft = { 재질, … }, seam = 재질, edge = 0.09 }) */
static int l_shape(lua_State *l)
{
  luaL_checktype(l, 1, LUA_TTABLE);
  lua_settop(l, 1);
  lua_getfield(l, 1, "joints");
  int joints = (int)luaL_optinteger(l, -1, 0);
  lua_settop(l, 1);
  int nmix = field_list(l, "mix", 3), nparts = field_list(l, "parts", 5); /* 2 · 3 번 */
  luaL_argcheck(l, joints >= 1 && joints + nmix <= SHAPE_PTS, 1, "1 ~ 64 points");
  luaL_argcheck(l, nparts >= 1 && nparts <= CAPS_MAX, 1, "1 ~ 250 parts");
  size_t   mb = sizeof(mix_t) * (size_t)nmix;
  shape_t *s  = (shape_t *)lua_newuserdatauv(l, sizeof(shape_t) + mb + sizeof(part_t) * (size_t)nparts, 0);
  s->joints = joints; s->nmix = nmix; s->nparts = nparts;
  s->soft = s->seam = 0;
  s->mix   = (mix_t *)(s + 1);
  s->parts = (part_t *)((char *)(s + 1) + mb);
  for (int i = 0; i < nmix; i++)
  {
    s->mix[i].a = (uint8_t)point_no(l, 2, 3 * i + 1, "mix", joints + i); /* 앞에서 만든 섞은 점도 쓸 수 있다 */
    s->mix[i].b = (uint8_t)point_no(l, 2, 3 * i + 2, "mix", joints + i);
    s->mix[i].u = item(l, 2, 3 * i + 3, "mix");
  }
  for (int i = 0; i < nparts; i++)
  {
    part_t *p = &s->parts[i];
    p->a   = (uint8_t)point_no(l, 3, 5 * i + 1, "parts", joints + nmix);
    p->b   = (uint8_t)point_no(l, 3, 5 * i + 2, "parts", joints + nmix);
    p->ra  = item(l, 3, 5 * i + 3, "parts");
    p->rb  = item(l, 3, 5 * i + 4, "parts");
    float m = item(l, 3, 5 * i + 5, "parts");
    if (!(m >= 1 && m <= SHAPE_MATS)) luaL_error(l, "shape: material 1 ~ 8");
    p->mat = (uint8_t)m;
  }
  int n = field_list(l, "soft", 1);
  for (int i = 1; i <= n; i++) s->soft |= 1u << ((int)item(l, lua_gettop(l), i, "soft") & 31);
  lua_getfield(l, 1, "seam");
  if (!lua_isnil(l, -1)) s->seam = 1u << (luaL_checkinteger(l, -1) & 31);
  lua_getfield(l, 1, "edge");
  s->edge = optnum(l, -1, 0.09f);
  lua_settop(l, 4);
  luaL_setmetatable(l, SHAPE_MT);
  need_caps(l, nparts * 4 < 96 ? nparts * 4 : 96); /* 네 몸까지는 힙이 비었을 때 미리 (기기에서 빠른 메모리에 들게) */
  return 1;
}

static float bnum(lua_State *l, int t, int i, float def)
{
  int ok;
  if (lua_rawgeti(l, t, i) == LUA_TNIL) { lua_pop(l, 1); return def; }
  float v = (float)lua_tonumberx(l, -1, &ok);
  if (!ok) luaL_error(l, "shapes: body [%d] must be a number", i);
  lua_pop(l, 1);
  return v;
}

/* 막대 하나 (화면 좌표) 준비. 화면 밖이면 0 */
static int cap_setup(m42_cap_t *c)
{
  if (!(fabsf(c->x0) < 1e5f && fabsf(c->y0) < 1e5f && fabsf(c->x1) < 1e5f && fabsf(c->y1) < 1e5f && c->r0 < 1e4f && c->r1 < 1e4f)) return 0;
  float lo = c->y0 - c->r0, hi = c->y0 + c->r0;
  if (c->y1 - c->r1 < lo) lo = c->y1 - c->r1;
  if (c->y1 + c->r1 > hi) hi = c->y1 + c->r1;
  float xl = c->x0 - c->r0 < c->x1 - c->r1 ? c->x0 - c->r0 : c->x1 - c->r1;
  float xr = c->x0 + c->r0 > c->x1 + c->r1 ? c->x0 + c->r0 : c->x1 + c->r1;
  if (xr < m42_clx0 || xl > m42_clx1 + 1 || hi < m42_cly0 || lo > m42_cly1 + 1) return 0;
  int ya = (int)ceilf(lo - 0.5f), yb = (int)floorf(hi - 0.5f);
  if (ya < m42_cly0) ya = m42_cly0;
  if (yb > m42_cly1) yb = m42_cly1;
  if (ya > yb) return 0;
  c->ya = (int16_t)ya; c->yb = (int16_t)yb;
  c->dx = c->x1 - c->x0; c->dy = c->y1 - c->y0;
  c->l2 = c->dx * c->dx + c->dy * c->dy;
  c->k0 = c->ik / c->r0; c->k1 = c->ik / c->r1;
  float len = sqrtf(c->l2);
  c->line = len > fabsf(c->r0 - c->r1) + 1e-3f && len > 0.05f;
  if (c->line)
  {
    c->il = 1 / len;
    c->il2 = c->il * c->il;
    c->ix = fabsf(c->dx) > 0.02f ? 1 / c->dx : 0;
    c->dz = (c->z1 - c->z0) * c->il2;
    float ux = c->dx * c->il, uy = c->dy * c->il, sn = (c->r0 - c->r1) * c->il, cs = sqrtf(1 - sn * sn);
    for (int i = 0; i < 2; i++)
    {
      float s = i ? -cs : cs, nx = -uy * s + ux * sn, ny = ux * s + uy * sn;
      float ax = c->x0 + nx * c->r0, ay = c->y0 + ny * c->r0, bx = c->x1 + nx * c->r1, by = c->y1 + ny * c->r1;
      if (ay > by) { float t = ax; ax = bx; bx = t; t = ay; ay = by; by = t; }
      c->sx[i] = ax; c->sy[i] = ay; c->ey[i] = by;
      c->sl[i] = by - ay > 1e-4f ? (bx - ax) / (by - ay) : 0;
    }
  }
  return 1;
}

/* v:shapes(list, [n]) — list[i] = { 모양, 관절 표, x, y, z, rot, scale, 재질 1 의 색, 재질 2 의 색, … } */
static int l_shapes(lua_State *l)
{
  cam_t *v = check(l);
  luaL_checktype(l, 2, LUA_TTABLE);
  int nb = (int)luaL_optinteger(l, 3, (lua_Integer)lua_rawlen(l, 2)), n = 0;
  lua_settop(l, 2);
  int total = 0;
  for (int b = 0; b < nb; b++)
  {
    lua_rawgeti(l, 2, b + 1);
    if (!lua_istable(l, 3)) return luaL_error(l, "shapes: [%d] must be a table", b + 1);
    lua_rawgeti(l, 3, 1);
    total += check_shape(l, 4)->nparts;
    lua_settop(l, 2);
  }
  if (total > CAPS_MAX) return luaL_error(l, "shapes: too many parts (250 max)");
  if (total) need_caps(l, total);
  for (int b = 0; b < nb; b++)
  {
    lua_rawgeti(l, 2, b + 1); /* 3: 몸 */
    lua_rawgeti(l, 3, 1);     /* 4: 모양 */
    lua_rawgeti(l, 3, 2);     /* 5: 관절 */
    const shape_t *s = check_shape(l, 4);
    if (!lua_istable(l, 5)) return luaL_error(l, "shapes: [%d][2] must be a table of points", b + 1);
    float x = bnum(l, 3, 3, 0), y = bnum(l, 3, 4, 0), z = bnum(l, 3, 5, 0), rot = bnum(l, 3, 6, 0), sc = bnum(l, 3, 7, 1);
    int   col[SHAPE_MATS + 1];
    for (int i = 1; i <= SHAPE_MATS; i++)
    {
      lua_rawgeti(l, 3, 7 + i);
      col[i] = m42_opt_color(l, 6, 0);
      lua_settop(l, 5);
    }
    lua_pushnumber(l, x); lua_pushnumber(l, y); lua_pushnumber(l, z); lua_pushnumber(l, rot); lua_pushnumber(l, sc);
    xf_t t = read_xf(l, 6, v);
    lua_settop(l, 5);
    cp_t pt[SHAPE_PTS];
    for (int i = 0; i < s->joints; i++)
    {
      float q[3];
      read3(l, 5, i * 3 + 1, q);
      pt[i] = to_cam(v, &t, q[0], q[1], q[2]);
    }
    for (int i = 0; i < s->nmix; i++)
    {
      cp_t a = pt[s->mix[i].a], c = pt[s->mix[i].b];
      float u = s->mix[i].u;
      cp_t  r = { a.a + (c.a - a.a) * u, a.h + (c.h - a.h) * u, a.d + (c.d - a.d) * u };
      pt[s->joints + i] = r;
    }
    M42_DRAW(cam_pts, s->joints);
    for (int i = 0; i < s->nparts; i++)
    {
      const part_t *p = &s->parts[i];
      cp_t a = pt[p->a], c = pt[p->b];
      if (behind(v, a.d) || behind(v, c.d)) continue;
      float  ka = scale_at(v, a.d), kb = scale_at(v, c.d);
      m42_cap_t *o = &s_w->cap[n + 1];
      o->x0 = v->ox + a.a * ka; o->y0 = v->oy - a.h * ka; o->z0 = a.d;
      o->x1 = v->ox + c.a * kb; o->y1 = v->oy - c.h * kb; o->z1 = c.d;
      o->r0 = fmaxf(1.2f, p->ra * sc * ka + 0.7f); /* 먼 것도 선이 남게 */
      o->r1 = fmaxf(1.2f, p->rb * sc * kb + 0.7f);
      o->ik = 2 / (ka + kb);
      o->edge = s->edge;
      o->col  = (int16_t)col[p->mat];
      o->key  = (uint8_t)((b & 31) << 3 | (p->mat - 1));
      o->soft = (s->soft >> p->mat) & 1;
      o->seam = (s->seam >> p->mat) & 1;
      if (cap_setup(o)) n++;
    }
    lua_settop(l, 2);
  }
  M42_DRAW(caps, n);
  if (n) m42_caps(s_w->cap, n, s_w->ord, s_w->act);
  return 0;
}

static const luaL_Reg fns[] = { { "new", l_new }, { "shape", l_shape }, { NULL, NULL } };
static const luaL_Reg methods[] = {
  { "set", l_set }, { "point", l_point }, { "points", l_points }, { "line", l_line }, { "path", l_path }, { "poly", l_poly }, { "shapes", l_shapes }, { NULL, NULL },
};

void m42_cam_open(lua_State *l)
{
  luaL_newmetatable(l, CAM_MT);
  lua_newtable(l);
  luaL_setfuncs(l, methods, 0);
  lua_setfield(l, -2, "__index");
  lua_pop(l, 1);
  s_w = NULL; /* 새 VM: 앞 VM 의 자리는 닫힐 때 사라졌다 */
  luaL_newmetatable(l, SHAPE_MT);
  lua_pop(l, 1);
  lua_newtable(l);
  luaL_setfuncs(l, fns, 0);
  lua_setglobal(l, "cam");
}
