/*
 * 게임 저장: save.set(k, v) · save.get(k, [기본값]) · save.keys() · save.clear().
 *
 * - 값: nil(지우기) · 불 · 수 · 글 · 표(글 · 정수 열쇠, 안에 같은 값들). 함수 · 무한 · NaN · 자기를 담은 표는 안 된다.
 * - save.set 은 그 자리에서 값을 글로 바꿔 둔다 (스냅숏). 나중에 표를 고쳐도 저장은 그대로, 잘못된 값은 그 줄에서 오류.
 *   save.get 은 그 글을 다시 값으로 — 부를 때마다 새 표.
 * - 파일(M42_SAVE_FILE)은 Lua 값 글자다:
 *       -- MONO42 save
 *       return {
 *         best = 120,
 *         name = "기어",
 *       }
 *   열쇠는 정렬해서 쓴다 (같은 저장이면 같은 파일). 읽을 때는 빈 환경에서 텍스트 청크로만 돌린다.
 * - 쓰기: 바뀐 것이 있으면 프레임 끝에, M42_SAVE_EVERY 프레임에 한 번까지만 (SD 를 아끼려고). VM 을 닫을 때 남은 것.
 */
#include <math.h>
#include <stdio.h>
#include <string.h>

#include "m42.h"
#include "m42_internal.h"

#include "lauxlib.h"
#include "lua.h"

#define SAVE_KEY   "m42.save" /* 레지스트리: 열쇠 → 값 글 */
#define MAX_DEPTH  16
#define ENTRY_MORE 8 /* 파일에서 한 줄에 열쇠 · 값 말고 더 드는 글자 ("  " " = " ",\n") */

static m42_write_fn writer;
static void        *writer_ctx;
static size_t       total; /* 모든 줄의 대략 크기 (M42_SAVE_MAX 검사) */
static int          dirty;
static int          no_file; /* 2인용: 파일을 읽지도 쓰지도 않는다 */
static uint32_t     last_flush;
static char         err_buf[96];

void m42_vm_set_writer(m42_write_fn fn, void *ctx)
{
  writer     = fn;
  writer_ctx = ctx;
}

/* ── 값 → 글 ──
 * 버퍼는 Lua userdata (스택 slot 자리): 도중에 Lua 오류로 빠져나가도 GC 가 거둔다. */

typedef struct
{
  lua_State  *l;
  int         slot;
  char       *p;
  size_t      n, cap, max;
  const char *err;
} sbuf;

static void sb_init(sbuf *b, lua_State *l, size_t max)
{
  b->l    = l;
  b->cap  = 256;
  b->p    = lua_newuserdatauv(l, b->cap, 0);
  b->slot = lua_gettop(l);
  b->n    = 0;
  b->max  = max;
  b->err  = NULL;
}

static void put(sbuf *b, const char *s, size_t n)
{
  if (b->err) return;
  if (b->n + n > b->max)
  {
    b->err = "too big";
    return;
  }
  if (b->n + n > b->cap)
  {
    size_t c = b->cap * 2;
    while (c < b->n + n) c *= 2;
    char *q = lua_newuserdatauv(b->l, c, 0);
    memcpy(q, b->p, b->n);
    lua_replace(b->l, b->slot);
    b->p   = q;
    b->cap = c;
  }
  memcpy(b->p + b->n, s, n);
  b->n += n;
}

static void put_s(sbuf *b, const char *s) { put(b, s, strlen(s)); }

static void put_str(sbuf *b, const char *s, size_t n)
{
  put(b, "\"", 1);
  for (size_t i = 0; i < n; i++)
  {
    unsigned char c = (unsigned char)s[i];
    char          e[8];
    if (c == '"' || c == '\\')
    {
      e[0] = '\\';
      e[1] = (char)c;
      put(b, e, 2);
    }
    else if (c == '\n') put(b, "\\n", 2);
    else if (c == '\r') put(b, "\\r", 2);
    else if (c == '\t') put(b, "\\t", 2);
    else if (c < 0x20 || c == 0x7f)
    {
      snprintf(e, sizeof(e), "\\%03d", c); /* 늘 세 자리: 뒤에 숫자가 와도 안전 */
      put(b, e, 4);
    }
    else put(b, (const char *)&s[i], 1); /* UTF-8 (한글) 은 그대로 */
  }
  put(b, "\"", 1);
}

static int is_ident(const char *s, size_t n)
{
  static const char *const reserved[] = { "and",   "break", "do",     "else", "elseif", "end",   "false", "for",
                                          "function", "goto", "if",   "in",   "local",  "nil",   "not",   "or",
                                          "repeat", "return", "then", "true", "until",  "while", NULL };
  if (n == 0 || n > M42_SAVE_KEY_MAX) return 0;
  for (size_t i = 0; i < n; i++)
  {
    char c = s[i];
    int  alpha = (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || c == '_';
    if (!alpha && !(i > 0 && c >= '0' && c <= '9')) return 0;
  }
  for (int i = 0; reserved[i]; i++)
    if (strlen(reserved[i]) == n && memcmp(reserved[i], s, n) == 0) return 0;
  return 1;
}

static void put_int(sbuf *b, lua_Integer v)
{
  char e[48];
  if (v == LUA_MININTEGER) /* "-9223…808" 는 Lua 가 실수로 읽는다 */
    snprintf(e, sizeof(e), "(" LUA_INTEGER_FMT "-1)", (LUAI_UACINT)(v + 1));
  else
    snprintf(e, sizeof(e), LUA_INTEGER_FMT, (LUAI_UACINT)v);
  put_s(b, e);
}

/* 표 열쇠 · 파일의 맨 위 열쇠: 이름 꼴이면 그대로, 아니면 [..] */
static void put_key(sbuf *b, lua_State *l, int idx)
{
  if (lua_type(l, idx) == LUA_TNUMBER)
  {
    put(b, "[", 1);
    put_int(b, lua_tointeger(l, idx));
    put(b, "]", 1);
    return;
  }
  size_t      n;
  const char *s = lua_tolstring(l, idx, &n);
  if (is_ident(s, n)) put(b, s, n);
  else
  {
    put(b, "[", 1);
    put_str(b, s, n);
    put(b, "]", 1);
  }
}

/* 열쇠 순서: 정수(작은 것부터) 다음 글(바이트 순). */
static int key_less(lua_State *l, int a, int b)
{
  int na = lua_type(l, a) == LUA_TNUMBER, nb = lua_type(l, b) == LUA_TNUMBER;
  if (na != nb) return na;
  if (na) return lua_tointeger(l, a) < lua_tointeger(l, b);
  size_t      la, lb;
  const char *sa = lua_tolstring(l, a, &la), *sb = lua_tolstring(l, b, &lb);
  int         c  = memcmp(sa, sb, la < lb ? la : lb);
  return c < 0 || (c == 0 && la < lb);
}

/* 표 t 의 열쇠들을 정렬한 배열 표를 스택에 올리고 개수를 준다. 열쇠가 글 · 정수가 아니면 -1 (배열 표는 올라가 있다). */
static int sorted_keys(lua_State *l, int t)
{
  lua_newtable(l);
  int keys = lua_gettop(l);
  int n    = 0;
  lua_pushnil(l);
  while (lua_next(l, t))
  {
    lua_pop(l, 1);
    int kt = lua_type(l, -1);
    if (!(kt == LUA_TSTRING || (kt == LUA_TNUMBER && lua_isinteger(l, -1))))
    {
      lua_pop(l, 1);
      return -1;
    }
    lua_pushvalue(l, -1);
    lua_rawseti(l, keys, ++n);
  }
  /* 넣기 정렬 (저장 표는 작다) */
  for (int i = 2; i <= n; i++)
  {
    lua_rawgeti(l, keys, i);
    int x = lua_gettop(l);
    int j = i - 1;
    while (j >= 1)
    {
      lua_rawgeti(l, keys, j);
      if (key_less(l, x, -1))
      {
        lua_rawseti(l, keys, j + 1);
        j--;
      }
      else
      {
        lua_pop(l, 1);
        break;
      }
    }
    lua_rawseti(l, keys, j + 1);
  }
  return n;
}

static void ser(lua_State *l, int idx, sbuf *b, int depth);

static void ser_table(lua_State *l, int t, sbuf *b, int depth)
{
  if (depth > MAX_DEPTH)
  {
    b->err = "table too deep (does it contain itself?)";
    return;
  }
  luaL_checkstack(l, 8, "save");
  int n    = sorted_keys(l, t);
  int keys = lua_gettop(l);
  if (n < 0)
  {
    b->err = "table keys must be strings or integers";
    lua_pop(l, 1);
    return;
  }
  /* 1..n 정수 열쇠뿐이면 배열 꼴 {a, b, c} */
  int array = 1;
  if (n > 0)
  {
    lua_rawgeti(l, keys, 1);
    lua_rawgeti(l, keys, n);
    array = lua_type(l, -2) == LUA_TNUMBER && lua_tointeger(l, -2) == 1 && lua_type(l, -1) == LUA_TNUMBER &&
            lua_tointeger(l, -1) == n;
    lua_pop(l, 2);
  }
  put(b, "{", 1);
  for (int i = 1; i <= n && !b->err; i++)
  {
    if (i > 1) put(b, ", ", 2);
    lua_rawgeti(l, keys, i);
    if (!array)
    {
      put_key(b, l, -1);
      put(b, " = ", 3);
    }
    lua_pushvalue(l, -1);
    lua_rawget(l, t);
    ser(l, lua_gettop(l), b, depth + 1);
    lua_pop(l, 2);
  }
  put(b, "}", 1);
  lua_pop(l, 1);
}

static void ser(lua_State *l, int idx, sbuf *b, int depth)
{
  switch (lua_type(l, idx))
  {
  case LUA_TBOOLEAN: put_s(b, lua_toboolean(l, idx) ? "true" : "false"); break;
  case LUA_TNUMBER:
    if (lua_isinteger(l, idx)) put_int(b, lua_tointeger(l, idx));
    else
    {
      lua_Number x = lua_tonumber(l, idx);
      if (x != x || x == (lua_Number)HUGE_VAL || x == -(lua_Number)HUGE_VAL)
      {
        b->err = "can't save inf or nan";
        return;
      }
      char e[48];
      snprintf(e, sizeof(e), sizeof(lua_Number) == 4 ? "%.9g" : "%.17g", (double)x);
      put_s(b, e);
      if (!strpbrk(e, ".e")) put(b, ".0", 2); /* 실수로 남게 (3.0 → "3" 이면 정수가 된다) */
    }
    break;
  case LUA_TSTRING:
  {
    size_t      n;
    const char *s = lua_tolstring(l, idx, &n);
    put_str(b, s, n);
    break;
  }
  case LUA_TTABLE: ser_table(l, idx, b, depth); break;
  default:
    snprintf(err_buf, sizeof(err_buf), "can't save a %s", luaL_typename(l, idx));
    b->err = err_buf;
  }
}

/* idx 의 값을 글로 바꿔 스택에 올린다. 실패하면 아무것도 올리지 않고 까닭을 준다. */
static const char *ser_push(lua_State *l, int idx)
{
  idx = lua_absindex(l, idx);
  sbuf b;
  sb_init(&b, l, M42_SAVE_MAX);
  ser(l, idx, &b, 0);
  if (b.err)
  {
    lua_pop(l, 1);
    return b.err;
  }
  lua_pushlstring(l, b.p, b.n);
  lua_remove(l, -2);
  return NULL;
}

static size_t entry_size(size_t key, size_t val) { return val ? key + val + ENTRY_MORE : 0; }

/* ── 글 → 값 ── 빈 환경에서 텍스트 청크로 */

static int load_text(lua_State *l, const char *s, size_t n, const char *name)
{
  int r = luaL_loadbufferx(l, s, n, name, "t");
  if (r != LUA_OK) return r;
  lua_newtable(l);
  lua_setupvalue(l, -2, 1); /* _ENV = {} */
  return lua_pcall(l, 0, 1, 0);
}

/* ── Lua 함수 ── */

static int l_save_set(lua_State *l)
{
  size_t      kn;
  const char *k = luaL_checklstring(l, 1, &kn);
  if (kn == 0 || kn > M42_SAVE_KEY_MAX) return luaL_error(l, "save.set: key must be 1..%d bytes", M42_SAVE_KEY_MAX);
  lua_settop(l, 2);
  lua_getfield(l, LUA_REGISTRYINDEX, SAVE_KEY); /* 3 */
  lua_pushvalue(l, 1);
  lua_rawget(l, 3); /* 4 = 지금 글 또는 nil */
  size_t old = entry_size(kn, lua_isstring(l, 4) ? lua_rawlen(l, 4) : 0);
  if (lua_isnil(l, 2)) lua_pushnil(l);
  else
  {
    const char *e = ser_push(l, 2);
    if (e) return luaL_error(l, "save.set('%s'): %s", k, e);
  }
  /* 5 = 새 글 또는 nil */
  size_t now = entry_size(kn, lua_isstring(l, 5) ? lua_rawlen(l, 5) : 0);
  if (total - old + now > M42_SAVE_MAX)
    return luaL_error(l, "save.set('%s'): save is full (%d KB max)", k, (int)(M42_SAVE_MAX / 1024));
  if (!lua_rawequal(l, 4, 5))
  {
    lua_pushvalue(l, 1);
    lua_pushvalue(l, 5);
    lua_rawset(l, 3);
    total = total - old + now;
    dirty = 1;
  }
  return 0;
}

static int l_save_get(lua_State *l)
{
  luaL_checkstring(l, 1);
  lua_settop(l, 2);
  lua_getfield(l, LUA_REGISTRYINDEX, SAVE_KEY);
  lua_pushvalue(l, 1);
  if (lua_rawget(l, -2) != LUA_TSTRING)
  {
    lua_pushvalue(l, 2); /* 없으면 기본값 */
    return 1;
  }
  lua_pushliteral(l, "return ");
  lua_insert(l, -2);
  lua_concat(l, 2);
  size_t      n;
  const char *s = lua_tolstring(l, -1, &n);
  if (load_text(l, s, n, "=save") != LUA_OK) return lua_error(l);
  return 1;
}

static int l_save_keys(lua_State *l)
{
  lua_getfield(l, LUA_REGISTRYINDEX, SAVE_KEY);
  sorted_keys(l, lua_gettop(l));
  return 1;
}

static int l_save_clear(lua_State *l)
{
  if (total > 0) dirty = 1;
  lua_newtable(l);
  lua_setfield(l, LUA_REGISTRYINDEX, SAVE_KEY);
  total = 0;
  return 0;
}

/* ── 파일 ── */

/* 파일 글(1)을 읽어 저장 표에 넣는다 (보호 호출 안에서). */
static int read_file(lua_State *l)
{
  size_t      n;
  const char *s = lua_tolstring(l, 1, &n);
  if (load_text(l, s, n, "@" M42_SAVE_FILE) != LUA_OK) return lua_error(l);
  if (!lua_istable(l, -1)) return luaL_error(l, "not a table");
  int t = lua_gettop(l);
  lua_getfield(l, LUA_REGISTRYINDEX, SAVE_KEY);
  int store = lua_gettop(l);
  lua_pushnil(l);
  while (lua_next(l, t))
  {
    if (lua_type(l, -2) != LUA_TSTRING) return luaL_error(l, "keys must be strings");
    size_t kn = lua_rawlen(l, -2);
    if (kn == 0 || kn > M42_SAVE_KEY_MAX) return luaL_error(l, "bad key");
    const char *e = ser_push(l, -1);
    if (e) return luaL_error(l, "'%s': %s", lua_tostring(l, -3), e);
    total += entry_size(kn, lua_rawlen(l, -1));
    lua_pushvalue(l, -3);
    lua_insert(l, -2);
    lua_rawset(l, store);
    lua_pop(l, 1);
  }
  return 0;
}

void m42_save_open(lua_State *l, m42_read_fn reader, void *ctx, int temp)
{
  static const luaL_Reg fns[] = {
    { "set", l_save_set }, { "get", l_save_get }, { "keys", l_save_keys }, { "clear", l_save_clear }, { NULL, NULL },
  };
  lua_newtable(l);
  lua_setfield(l, LUA_REGISTRYINDEX, SAVE_KEY);
  total      = 0;
  dirty      = 0;
  no_file    = temp;
  last_flush = 0u - M42_SAVE_EVERY; /* 첫 저장은 바로 */
  luaL_newlib(l, fns);
  lua_setglobal(l, "save");

  size_t      len = 0;
  const char *src = reader && !temp ? reader(ctx, M42_SAVE_FILE, &len) : NULL;
  if (src == NULL) return;
  if (len > M42_SAVE_MAX + 1024)
  {
    m42_log("%s: too big, starting empty", M42_SAVE_FILE);
    return;
  }
  lua_pushcfunction(l, read_file);
  lua_pushlstring(l, src, len);
  if (lua_pcall(l, 1, 0, 0) != LUA_OK)
  {
    /* 깨진 파일: 빈 저장으로 (게임이 save.set 하기 전에는 파일을 덮어쓰지 않는다) */
    m42_log("%s: %s, starting empty", M42_SAVE_FILE, lua_tostring(l, -1));
    lua_pop(l, 1);
    lua_newtable(l);
    lua_setfield(l, LUA_REGISTRYINDEX, SAVE_KEY);
    total = 0;
  }
}

/* 보호 호출 안: 파일 글을 만들어 writer 로. */
static int write_file(lua_State *l)
{
  lua_getfield(l, LUA_REGISTRYINDEX, SAVE_KEY);
  int  store = lua_gettop(l);
  int  n     = sorted_keys(l, store);
  int  keys  = lua_gettop(l);
  sbuf b;
  sb_init(&b, l, M42_SAVE_MAX + 1024);
  put_s(&b, "-- MONO42 save (save.set / save.get)\nreturn {\n");
  for (int i = 1; i <= n; i++)
  {
    lua_rawgeti(l, keys, i);
    put(&b, "  ", 2);
    put_key(&b, l, -1);
    put(&b, " = ", 3);
    lua_rawget(l, store);
    size_t      vn;
    const char *v = lua_tolstring(l, -1, &vn);
    put(&b, v, vn);
    put(&b, ",\n", 2);
    lua_pop(l, 1);
  }
  put_s(&b, "}\n");
  if (b.err) return luaL_error(l, "%s", b.err);
  if (writer(writer_ctx, M42_SAVE_FILE, b.p, b.n) != 0) return luaL_error(l, "write failed");
  return 0;
}

void m42_save_flush(lua_State *l, int force, uint32_t frame)
{
  if (!dirty || !writer || no_file) return;
  if (!force && frame - last_flush < M42_SAVE_EVERY) return;
  dirty      = 0;
  last_flush = frame;
  lua_pushcfunction(l, write_file);
  if (lua_pcall(l, 0, 0, 0) != LUA_OK)
  {
    m42_log("%s: %s", M42_SAVE_FILE, lua_tostring(l, -1));
    lua_pop(l, 1);
  }
}
