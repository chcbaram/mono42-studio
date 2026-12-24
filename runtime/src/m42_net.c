/*
 * 기기 둘이 같이 하기 — `net` 표와 프레임 맞추기 (docs/15-net.md).
 *
 * 버튼만 주고받는다. 두 기기가 같은 시작 상태에서 같은 버튼을 같은 프레임에 넣고 똑같이 계산한다:
 * 프레임 n 은 두 사람의 버튼 n 이 다 모여야 계산한다. 늦으면 추측하지 않고 기다린다.
 *
 * 이 파일은 통신을 모른다. 호스트(펌웨어: BLE, 시뮬레이터: TCP)가 순서대로 · 빠짐없이 메시지를 나르고
 * (m42_net_set_sender · m42_net_recv), 프레임마다 m42_net_step 에 물어본 뒤 m42_vm_frame 을 부른다.
 *
 * 메시지 (작은 끝 먼저, 첫 바이트 0x01 ~ 0x7F — 0x80 위는 호스트의 방 화면이 쓴다):
 *   INPUT 프레임 u16 · 버튼 u8 · 검사 u16      검사 = 프레임 (이 번호 - 늦춤 - 1) 의 것
 *   SYNC  다시 시작할 프레임 u32 · 난수 씨앗 u32 · 상태 글 길이 u16,  이어서 DATA 자리 u16 · 바이트…
 *   PAUSE 켬 u8,  BYE 까닭 u8,  MSG 바이트…
 */
#include <string.h>

#include "m42.h"
#include "m42_internal.h"

#include "lauxlib.h"

#define RING        16  /* 늦춤 최대 3 이라 둘이 벌어질 수 있는 프레임보다 넉넉 */
#define OUT_BYTES   1536 /* SYNC + 상태 글 1 KB + 남은 버튼 */
#define OUT_KEEP    64   /* net.send 가 남겨 둘 자리 */
#define IN_BYTES    1024
#define WAIT_LOST   5000  /* ms */
#define WAIT_FIRST  20000 /* 첫 버튼: 상대가 게임을 불러오는 동안 */
#define RESYNC_MAX  3     /* 1 분에 이만큼까지 맞춘다 */
#define NEVER       0xFFFFFFFFu

enum { T_INPUT = 0x01, T_SYNC, T_DATA, T_PAUSE, T_BYE, T_MSG };

typedef struct
{
  uint8_t *buf;
  uint16_t cap, head, used;
} ring_t; /* [길이 u8][바이트…] 의 고리 */

typedef struct
{
  uint8_t  on, mode, me, delay;
  uint8_t  end;       /* M42_NET_END_* : 끝났다 */
  uint8_t  gone;      /* 상대가 없다. 이미 온 버튼까지는 계산하고 끝낸다 */
  uint8_t  armed;     /* step 이 READY 를 주고 아직 계산하지 않았다 */
  uint8_t  peer_paused;
  uint8_t  t_ok, late_now;
  uint32_t t_last;    /* 마지막으로 나아간 때 (ms) */
  uint32_t now, seed;

  uint32_t cur, sub, got; /* 다음에 계산할 · 보낼 · 받을 프레임 */
  uint8_t  mine[RING], theirs[RING];
  uint16_t chk[RING], pchk[RING];
  uint32_t pchk_n, cmp_n; /* 받은 검사 · 견준 검사 수 */
  uint32_t valid_from;    /* 이 프레임부터 견준다 (맞추는 동안 NEVER) */
  uint32_t acc;           /* net.check */

  uint8_t  need_save, sync_on;
  uint32_t sync_at, sync_seed;
  uint16_t sync_len, sync_got;
  uint32_t resync_at[RESYNC_MAX], resyncs;
  uint32_t late;

  uint8_t  has_data, keep_data, has_next;
  uint16_t data_len, next_len;
  char     data[M42_NET_DATA_MAX];
  char     next[M42_NET_DATA_MAX]; /* net.start · net.stop 이 넘긴 글 */
  char     peer[M42_NET_NAME_MAX + 1];
  uint8_t  req, req_mode;

  ring_t   out, in;
  uint8_t  out_buf[OUT_BYTES], in_buf[IN_BYTES];
  char     sync[M42_NET_STATE_MAX];
} net_t;

static net_t           n M42_NET_ATTR;
static m42_net_send_fn sender;
static void           *sender_ctx;

/* ── 고리 ── */

static int ring_put(ring_t *r, const uint8_t *p, int len)
{
  if (len > 255 || r->used + 1 + len > r->cap) return -1;
  int at = (r->head + r->used) % r->cap;
  r->buf[at] = (uint8_t)len;
  for (int i = 0; i < len; i++) r->buf[(at + 1 + i) % r->cap] = p[i];
  r->used = (uint16_t)(r->used + 1 + len);
  return 0;
}

static int ring_peek(const ring_t *r, uint8_t *p) /* 길이, 없으면 -1 */
{
  if (!r->used) return -1;
  int len = r->buf[r->head];
  for (int i = 0; i < len; i++) p[i] = r->buf[(r->head + 1 + i) % r->cap];
  return len;
}

static void ring_drop(ring_t *r)
{
  int len = 1 + r->buf[r->head];
  r->head = (uint16_t)((r->head + len) % r->cap);
  r->used = (uint16_t)(r->used - len);
}

static void ring_clear(ring_t *r, uint8_t *buf, int cap)
{
  r->buf  = buf;
  r->cap  = (uint16_t)cap;
  r->head = r->used = 0;
}

/* ── 보내기 ── */

static void flush(void)
{
  uint8_t m[M42_NET_MSG_MAX];
  int     len;
  while (sender && n.out.buf && (len = ring_peek(&n.out, m)) >= 0)
  {
    if (sender(sender_ctx, m, len) != 0) return; /* 바쁘다: 다음에 */
    ring_drop(&n.out);
  }
}

static void put16(uint8_t *p, uint32_t v)
{
  p[0] = (uint8_t)v;
  p[1] = (uint8_t)(v >> 8);
}
static void put32(uint8_t *p, uint32_t v)
{
  put16(p, v);
  put16(p + 2, v >> 16);
}
static uint32_t get16(const uint8_t *p) { return (uint32_t)p[0] | (uint32_t)p[1] << 8; }
static uint32_t get32(const uint8_t *p) { return get16(p) | get16(p + 2) << 16; }

static void post(const uint8_t *m, int len)
{
  if (ring_put(&n.out, m, len) != 0 && !n.gone) n.gone = M42_NET_END_LOST; /* 보내기가 막혔다 */
}

static void finish(int why)
{
  if (!n.end) n.end = (uint8_t)why;
}

void m42_net_quit(int why)
{
  if (!n.on || n.end) return;
  uint8_t m[2] = { T_BYE, (uint8_t)why };
  post(m, 2);
  finish(why);
  flush();
}

/* ── 어긋남 ── */

static void desync_fail(void)
{
  m42_log("net: out of sync, giving up");
  m42_net_quit(M42_NET_END_DESYNC);
}

static void compare(void)
{
  while (n.cmp_n < n.cur && n.cmp_n < n.pchk_n)
  {
    uint32_t f = n.cmp_n++;
    uint16_t a = n.chk[f % RING], b = n.pchk[f % RING];
    if (n.valid_from == NEVER || f < n.valid_from || a == b) continue;
    m42_log("net: out of sync at frame %u (mine %04x, peer %04x)", (unsigned)f, a, b);
    n.valid_from = NEVER;             /* 맞출 때까지는 견주지 않는다 */
    if (n.me == 1) n.need_save = 1;   /* 방 주인의 상태로. 손님은 SYNC 를 기다린다 */
  }
}

/* 방 주인: 지금 상태를 글로 받아, 두 기기가 아직 계산하지 않은 프레임부터 다시 이어 간다. */
static int send_sync(lua_State *l, int fps)
{
  uint32_t span = 60u * (uint32_t)fps, recent = 0;
  for (uint32_t i = 0; i < RESYNC_MAX && i < n.resyncs; i++)
    if (n.cur - n.resync_at[i] < span) recent++;
  if (recent >= RESYNC_MAX)
  {
    desync_fail();
    return 0;
  }
  if (lua_getglobal(l, "net_save") != LUA_TFUNCTION)
  {
    lua_pop(l, 1);
    desync_fail();
    return 0;
  }
  if (lua_pcall(l, 0, 1, 0) != LUA_OK) return -1;
  size_t      len = 0;
  const char *s   = lua_type(l, -1) == LUA_TSTRING ? lua_tolstring(l, -1, &len) : NULL;
  if (!s || len > M42_NET_STATE_MAX)
  {
    lua_pop(l, 1);
    lua_pushfstring(l, "net_save must return a string (up to %d bytes)", M42_NET_STATE_MAX);
    return -1;
  }
  n.resync_at[n.resyncs++ % RESYNC_MAX] = n.cur;
  /* 상대는 내 버튼 없이 프레임 sub 를 계산할 수 없다. 이 글이 그 버튼보다 먼저 가므로 그 프레임부터면 늘 안전하다 */
  n.sync_at   = n.sub;
  n.sync_seed = m42_rnd_state() ^ (n.cur * 2654435761u);
  n.sync_len = n.sync_got = (uint16_t)len;
  memcpy(n.sync, s, len);
  lua_pop(l, 1);
  n.sync_on    = 1;
  n.valid_from = n.sync_at;

  uint8_t m[M42_NET_MSG_MAX] = { T_SYNC };
  put32(m + 1, n.sync_at);
  put32(m + 5, n.sync_seed);
  put16(m + 9, (uint32_t)len);
  post(m, 11);
  for (size_t at = 0; at < len;)
  {
    size_t k = len - at < M42_NET_MSG_MAX - 3 ? len - at : M42_NET_MSG_MAX - 3;
    m[0]     = T_DATA;
    put16(m + 1, (uint32_t)at);
    memcpy(m + 3, n.sync + at, k);
    post(m, (int)(3 + k));
    at += k;
  }
  flush();
  return 0;
}

static int apply_sync(lua_State *l)
{
  n.sync_on = 0;
  if (n.sync_got != n.sync_len || lua_getglobal(l, "net_load") != LUA_TFUNCTION)
  {
    lua_settop(l, 0);
    desync_fail();
    return 0;
  }
  m42_rnd_seed(n.sync_seed);
  m42_ui_reset(l);
  lua_pushlstring(l, n.sync, n.sync_len);
  if (lua_pcall(l, 1, 0, 0) != LUA_OK) return -1;
  m42_log("net: back in sync at frame %u", (unsigned)n.cur);
  return 0;
}

/* ── VM 이 부르는 것 ── */

int m42_net_lockstep(void) { return n.on && n.mode == M42_NET_INPUT; }

void m42_net_vm_load(void)
{
  if (m42_net_lockstep())
  {
    m42_input_reset();
    m42_rnd_seed(n.seed);
    m42_cls(0);
    m42_screen_save();
  }
  else if (n.keep_data) n.keep_data = 0; /* 2인용이 끝나고 다시 불러온 게임 하나에게만 */
  else if (!n.on) n.has_data = 0;
  n.req = n.has_next = 0;
}

int m42_net_frame_begin(lua_State *l, int fps)
{
  n.acc = 2166136261u;
  if (!m42_net_lockstep() || n.end) return 0;
  if (n.need_save)
  {
    n.need_save = 0;
    if (send_sync(l, fps) < 0) return -1;
  }
  if (n.sync_on && n.cur == n.sync_at) return apply_sync(l);
  return 0;
}

static void mix(uint32_t v)
{
  for (int i = 0; i < 4; i++, v >>= 8) n.acc = (n.acc ^ (v & 0xFF)) * 16777619u;
}

void m42_net_frame_end(void)
{
  if (!m42_net_lockstep() || !n.armed) return;
  mix(m42_rnd_state());
  n.chk[n.cur % RING] = (uint16_t)(n.acc ^ n.acc >> 16);
  n.armed             = 0;
  n.cur++;
  compare();
}

/* ── 호스트가 부르는 것 ── */

void m42_net_set_sender(m42_net_send_fn fn, void *ctx)
{
  sender     = fn;
  sender_ctx = ctx;
}

int m42_net_begin(const m42_net_cfg_t *c)
{
  if (c->me < 1 || c->me > M42_PLAYERS || c->delay < 1 || c->delay > M42_NET_DELAY_MAX || c->data_len > M42_NET_DATA_MAX) return -1;
  memset(&n, 0, sizeof(n));
  ring_clear(&n.out, n.out_buf, OUT_BYTES);
  ring_clear(&n.in, n.in_buf, IN_BYTES);
  n.on    = 1;
  n.mode  = c->mode;
  n.me    = c->me;
  n.delay = c->delay;
  n.seed  = c->seed;
  if (c->data)
  {
    n.has_data = 1;
    n.data_len = c->data_len;
    memcpy(n.data, c->data, c->data_len);
  }
  if (c->peer) strncpy(n.peer, c->peer, M42_NET_NAME_MAX);
  n.sub = n.got = c->delay; /* 처음 몇 프레임은 둘 다 아무것도 안 누른 것 */
  return 0;
}

void m42_net_end(void)
{
  int stop = n.on && n.mode == M42_NET_INPUT && n.end == M42_NET_END_STOP && n.has_next;
  n.on     = 0;
  n.has_data = n.keep_data = 0;
  if (stop)
  {
    memcpy(n.data, n.next, n.next_len);
    n.data_len  = n.next_len;
    n.has_data  = 1;
    n.keep_data = 1;
  }
  n.peer[0] = '\0';
}

static void bad_msg(void)
{
  m42_log("net: bad message");
  m42_net_quit(M42_NET_END_LOST);
}

void m42_net_recv(const uint8_t *m, int len)
{
  if (!n.on || n.end || len < 1) return;
  switch (m[0])
  {
  case T_INPUT:
    /* 순서대로 · 빠짐없이 온다. 번호가 다르면 통신이 약속을 어긴 것 */
    if (len != 6 || n.mode != M42_NET_INPUT || get16(m + 1) != (n.got & 0xFFFF) || n.got - n.cur >= RING - 1)
    {
      bad_msg();
      return;
    }
    n.theirs[n.got % RING] = m[3];
    if (n.got > n.delay) /* 프레임 got - delay - 1 의 검사. 첫 것은 계산한 프레임이 없다 */
    {
      n.pchk[n.pchk_n % RING] = (uint16_t)get16(m + 4);
      n.pchk_n++;
    }
    n.got++;
    compare();
    break;
  case T_SYNC:
    if (len != 11 || n.me == 1 || get16(m + 9) > M42_NET_STATE_MAX || get32(m + 1) < n.cur)
    {
      bad_msg();
      return;
    }
    n.sync_at    = get32(m + 1);
    n.sync_seed  = get32(m + 5);
    n.sync_len   = (uint16_t)get16(m + 9);
    n.sync_got   = 0;
    n.sync_on    = 1;
    n.valid_from = n.sync_at;
    n.resyncs++;
    break;
  case T_DATA:
    if (len < 4 || !n.sync_on || get16(m + 1) != n.sync_got || n.sync_got + len - 3 > n.sync_len)
    {
      bad_msg();
      return;
    }
    memcpy(n.sync + n.sync_got, m + 3, (size_t)(len - 3));
    n.sync_got = (uint16_t)(n.sync_got + len - 3);
    break;
  case T_PAUSE:
    if (len == 2) n.peer_paused = m[1] != 0;
    n.t_ok = 0; /* 다시 세기 */
    break;
  case T_BYE:
    if (len != 2) break;
    /* 상대가 net.stop 을 부른 프레임은 나도 곧 계산한다. 그 밖에는 이미 온 버튼까지만 */
    if (!n.gone) n.gone = m[1] == M42_NET_END_STOP ? M42_NET_END_LEFT : m[1];
    break;
  case T_MSG:
    if (n.mode == M42_NET_MSG && ring_put(&n.in, m + 1, len - 1) != 0) m42_log("net: message lost (net.recv every frame)");
    break;
  default: break; /* 새 판의 메시지는 모른 척 */
  }
}

void m42_net_lost(void)
{
  if (n.on && !n.gone) n.gone = M42_NET_END_LOST;
}

void m42_net_pause(int on)
{
  if (!n.on || n.end) return;
  uint8_t m[2] = { T_PAUSE, on != 0 };
  post(m, 2);
  n.t_ok = 0;
  flush();
}

void m42_net_poll(void) { flush(); }

int m42_net_step(uint8_t buttons, uint32_t now_ms)
{
  if (!n.on) return M42_NET_OFF;
  flush();
  n.now = now_ms;
  if (n.end) return M42_NET_ENDED;
  if (n.mode == M42_NET_MSG)
  {
    if (n.gone)
    {
      finish(n.gone);
      return M42_NET_ENDED;
    }
    m42_btn_set(buttons);
    return M42_NET_READY;
  }
  if (n.armed) return M42_NET_READY; /* 아직 계산하지 않았다 */

  if (n.sub == n.cur + n.delay)
  {
    uint8_t m[6] = { T_INPUT };
    put16(m + 1, n.sub);
    m[3] = buttons;
    put16(m + 4, n.cur ? n.chk[(n.cur - 1) % RING] : 0);
    n.mine[n.sub % RING] = buttons;
    n.sub++;
    post(m, 6);
    flush();
  }
  if (n.got > n.cur)
  {
    uint8_t a = n.mine[n.cur % RING], b = n.theirs[n.cur % RING];
    if (n.me == 1) m42_btn_set2(a, b);
    else m42_btn_set2(b, a);
    n.armed    = 1;
    n.t_ok     = 0;
    n.late_now = 0;
    return M42_NET_READY;
  }
  if (n.gone)
  {
    finish(n.gone);
    return M42_NET_ENDED;
  }
  if (!n.late_now)
  {
    n.late_now = 1;
    n.late++;
  }
  if (!n.t_ok)
  {
    n.t_ok   = 1;
    n.t_last = now_ms;
  }
  if (!n.peer_paused && now_ms - n.t_last > (n.got == n.delay ? WAIT_FIRST : WAIT_LOST))
  {
    m42_net_quit(M42_NET_END_LOST);
    return M42_NET_ENDED;
  }
  return M42_NET_WAIT;
}

int m42_net_request(m42_net_req_t *r)
{
  int k = n.req;
  n.req = 0;
  if (k && r)
  {
    r->mode     = n.req_mode;
    r->data_len = n.next_len;
    memcpy(r->data, n.next, n.next_len);
  }
  return k;
}

void m42_net_stat(m42_net_stat_t *s)
{
  s->on          = n.on;
  s->mode        = n.mode;
  s->me          = n.me;
  s->ended       = n.end;
  s->peer_paused = n.peer_paused;
  s->syncing     = n.sync_on || n.need_save || (n.on && n.valid_from == NEVER);
  s->wait_ms     = n.on && n.late_now && n.t_ok ? n.now - n.t_last : 0;
  s->frame       = n.cur;
  s->late        = n.late;
  s->resyncs     = n.resyncs;
  s->check       = n.cur ? n.chk[(n.cur - 1) % RING] : 0;
}

/* ── Lua ── */

static void take_text(lua_State *l, int i)
{
  size_t      len = 0;
  const char *s   = luaL_optlstring(l, i, "", &len);
  if (len > M42_NET_DATA_MAX) luaL_error(l, "net: data is too long (%d bytes max)", M42_NET_DATA_MAX);
  memcpy(n.next, s, len);
  n.next_len = (uint16_t)len;
}

static int l_start(lua_State *l)
{
  static const char *const modes[] = { "input", "msg", NULL };
  lua_settop(l, 1);
  if (lua_isnil(l, 1)) lua_newtable(l), lua_replace(l, 1);
  luaL_checktype(l, 1, LUA_TTABLE);
  if (n.on && !n.end) return luaL_error(l, "net.start: already connected");
  lua_getfield(l, 1, "mode");
  int mode = luaL_checkoption(l, 2, "input", modes);
  lua_getfield(l, 1, "data");
  take_text(l, 3);
  n.req_mode = (uint8_t)mode;
  n.req      = M42_NET_REQ_START;
  return 0;
}

static int l_stop(lua_State *l)
{
  if (!n.on || n.end) return 0;
  take_text(l, 1);
  n.has_next = 1;
  m42_net_quit(M42_NET_END_STOP);
  return 0;
}

static int l_on(lua_State *l)
{
  /* 버튼을 맞추는 게임은 끝나도 다시 불러올 때까지 참 — 마지막 프레임에 1인용 화면을 그리지 않게 */
  lua_pushboolean(l, n.on && (n.mode == M42_NET_INPUT || !n.end));
  return 1;
}
static int l_me(lua_State *l)
{
  lua_pushinteger(l, n.on ? n.me : 1);
  return 1;
}
static int l_data(lua_State *l)
{
  if (n.has_data) lua_pushlstring(l, n.data, n.data_len);
  else lua_pushnil(l);
  return 1;
}
static int l_peer(lua_State *l)
{
  if (n.on && n.peer[0]) lua_pushstring(l, n.peer);
  else lua_pushnil(l);
  return 1;
}

static int l_check(lua_State *l)
{
  int top = lua_gettop(l);
  for (int i = 1; i <= top; i++)
  {
    switch (lua_type(l, i))
    {
    case LUA_TNUMBER:
    {
      uint64_t v;
      if (lua_isinteger(l, i)) v = (uint64_t)lua_tointeger(l, i);
      else
      {
        double d = (double)lua_tonumber(l, i);
        if (d != d) v = 0x7FF8000000000000u; /* NaN 은 하나로 */
        else memcpy(&v, &d, 8);
      }
      mix((uint32_t)v);
      mix((uint32_t)(v >> 32));
      break;
    }
    case LUA_TBOOLEAN: mix(lua_toboolean(l, i) ? 0x54u : 0x46u); break;
    case LUA_TNIL: mix(0x4Eu); break;
    default: return luaL_argerror(l, i, "number, boolean or nil");
    }
  }
  return 0;
}

static int l_send(lua_State *l)
{
  size_t      len;
  const char *s = luaL_checklstring(l, 1, &len);
  if (len > M42_NET_DATA_MAX) return luaL_error(l, "net.send: %d bytes max", M42_NET_DATA_MAX);
  if (n.on && n.mode != M42_NET_MSG) return luaL_error(l, "net.send: only with net.start{ mode = \"msg\" }");
  int ok = n.on && !n.end && !n.gone && n.out.used + len + 2 + OUT_KEEP <= n.out.cap;
  if (ok)
  {
    uint8_t m[M42_NET_MSG_MAX] = { T_MSG };
    memcpy(m + 1, s, len);
    post(m, (int)len + 1);
    flush();
  }
  lua_pushboolean(l, ok);
  return 1;
}

static int l_recv(lua_State *l)
{
  uint8_t m[256];
  int     len = n.in.buf ? ring_peek(&n.in, m) : -1;
  if (len < 0) lua_pushnil(l);
  else
  {
    ring_drop(&n.in);
    lua_pushlstring(l, (const char *)m, (size_t)len);
  }
  return 1;
}

/* 2인용의 math.random: 원래 것은 켤 때마다 씨앗이 달라 rnd() 와 같은 난수로 바꾼다 (쓰는 법은 같다). */
static int l_random(lua_State *l)
{
  lua_Integer lo = 1, hi;
  switch (lua_gettop(l))
  {
  case 0: lua_pushnumber(l, (lua_Number)(m42_rnd_u32() >> 8) / (lua_Number)(1u << 24)); return 1;
  case 1:
    hi = luaL_checkinteger(l, 1);
    if (hi == 0)
    {
      uint64_t v = (uint64_t)m42_rnd_u32() << 32;
      lua_pushinteger(l, (lua_Integer)(v | m42_rnd_u32()));
      return 1;
    }
    break;
  case 2:
    lo = luaL_checkinteger(l, 1);
    hi = luaL_checkinteger(l, 2);
    break;
  default: return luaL_error(l, "wrong number of arguments");
  }
  luaL_argcheck(l, lo <= hi, lua_gettop(l), "interval is empty");
  uint64_t span = (uint64_t)hi - (uint64_t)lo + 1u, v = m42_rnd_u32();
  if (span == 0 || span > 0xFFFFFFFFu) v = v << 32 | m42_rnd_u32();
  lua_pushinteger(l, (lua_Integer)((uint64_t)lo + (span ? v % span : v)));
  return 1;
}

static int l_randomseed(lua_State *l)
{
  if (!lua_isnoneornil(l, 1)) m42_rnd_seed((uint32_t)(int64_t)luaL_checknumber(l, 1));
  return 0; /* 인자가 없으면 (아무 씨앗) 그대로 이어 쓴다 */
}

void m42_net_open(lua_State *l)
{
  static const luaL_Reg fns[] = {
    { "start", l_start }, { "stop", l_stop },   { "on", l_on },     { "me", l_me },     { "data", l_data },
    { "peer", l_peer },   { "check", l_check }, { "send", l_send }, { "recv", l_recv }, { NULL, NULL },
  };
  luaL_newlib(l, fns);
  lua_setglobal(l, "net");
  if (!m42_net_lockstep()) return;
  lua_getglobal(l, "math");
  lua_pushcfunction(l, l_random);
  lua_setfield(l, -2, "random");
  lua_pushcfunction(l, l_randomseed);
  lua_setfield(l, -2, "randomseed");
  lua_pop(l, 1);
}
