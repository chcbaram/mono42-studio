/*
 * 대화창 · 메뉴: ui.dialog · ui.menu · ui.ask · ui.run · ui.wait · ui.busy · ui.close · ui.font.
 *
 * 런타임이 입력과 그리기를 맡는다. 열려 있는 동안은 게임의 update() 를 부르지 않고 (draw() 는 부른다),
 * draw() 뒤에 그 위로 그린다. 그래서 대화를 닫은 A 가 게임에 다시 들어가지 않는다.
 *
 * 결과 받기 세 가지:
 *   ui.dialog("기어", {"안녕!", "두 번째 쪽"})                 -- 띄우기만
 *   ui.menu({"예", "아니오"}, function(i, item) ... end)        -- 닫힐 때 부르는 함수
 *   ui.run(function()                                         -- 차례대로 (코루틴): 닫힐 때까지 기다린다
 *     ui.dialog("선배", {"printf 는 쓸 줄 알지?"})
 *     if ui.ask("선배", "커피 마실래?", {"응", "아니"}) == 1 then ... end
 *     ui.wait(30)                                             -- 30 프레임 쉬기
 *   end)
 *
 * 조작: 대화창 A = 다음 쪽 · 닫기. 메뉴 위 · 아래 = 고르기, A = 정하기, B = 그만 (cancel = false 면 막음).
 * 모양: 400×300 화면 아래 대화창 (글 3줄, 이름 꼬리표, 초상화 스프라이트), 메뉴는 가운데 (ui.ask 는 대화창 위 오른쪽).
 */
#include <string.h>

#include "m42.h"
#include "m42_internal.h"

#include "lauxlib.h"
#include "lua.h"

#define UI_FONT   "galmuri11" /* 기본. ui.font(name) 으로 바꾼다 */
#define FONT_MAX  31
#define PAD       8
#define LINES     3
#define CURSOR_W  14
#define WHO_MAX   63

static char ui_font[FONT_MAX + 1] = UI_FONT; /* 대화창 · 메뉴 글꼴 */

static struct
{
  /* 대화창 */
  int  dlg;
  int  pages, npages, page; /* pages = 레지스트리 ref (글 목록) */
  char who[WHO_MAX + 1];
  int  portrait;            /* 스프라이트 번호, -1 없음 */
  int  hold;                /* ui.ask: 마지막 쪽을 띄워 둔 채 메뉴가 입력을 받는다 */
  int  warned;              /* 쪽이 넘친다는 경고를 이 쪽에서 했나 */
  int  onpage;              /* 쪽이 보일 때 부를 함수 ref (opt.page) — 대사 음성 등 */
  /* 메뉴 */
  int  menu;
  int  items, nitems, sel, top, cancel;
  int  mx, my;              /* -1 = 저절로 */
  int  hx, hy, hw, hlh;     /* 마지막으로 그린 메뉴 칸 (터치로 고르기). hw = 0 이면 아직 안 그림 */
  /* 결과 · 기다리기 */
  int  done;                /* 닫힐 때 부를 함수 ref */
  int  wait;                /* ui.wait 남은 프레임 */
  int  co;                  /* ui.run 코루틴 ref */
  int  co_wait;             /* 코루틴이 대화 · 메뉴 · wait 를 기다리는 중 */
} ui;

static void unref(lua_State *l, int *r)
{
  luaL_unref(l, LUA_REGISTRYINDEX, *r);
  *r = LUA_NOREF;
}

static int busy(void) { return ui.dlg || ui.menu || ui.wait > 0 || ui.co != LUA_NOREF; }

static lua_State *co_thread(lua_State *l)
{
  if (ui.co == LUA_NOREF) return NULL;
  lua_rawgeti(l, LUA_REGISTRYINDEX, ui.co);
  lua_State *t = lua_tothread(l, -1);
  lua_pop(l, 1);
  return t;
}

/* ── 그리기 도우미 ── */

static void box(int x, int y, int w, int h)
{
  m42_rect(x, y, w, h, 0, 1);
  m42_rect(x, y, w, h, 1, 0);
  m42_rect(x + 1, y + 1, w - 2, h - 2, 1, 0);
}

static void tri_down(int cx, int y) /* ▼ */
{
  for (int i = 0; i < 5; i++) m42_line(cx - 4 + i, y + i, cx + 4 - i, y + i, 1);
}

static void tri_right(int x, int cy) /* ▶ */
{
  for (int i = 0; i < 5; i++) m42_line(x + i, cy - 4 + i, x + i, cy + 4 - i, 1);
}

/* 글꼴을 UI 글꼴로 바꾸고, 원래 이름을 prev 에 */
static void font_push(char *prev, size_t n)
{
  strncpy(prev, m42_font_current(), n - 1);
  prev[n - 1] = '\0';
  m42_font_use(ui_font); /* 없으면 지금 글꼴 그대로 */
}

/* 대화창 자리 */
static void dialog_rect(int *x, int *y, int *w, int *h)
{
  int ph = 0;
  if (ui.portrait >= 0) m42_spr_size(ui.portrait, NULL, &ph);
  int th = LINES * m42_font_line_height();
  *h     = (th > ph ? th : ph) + 2 * PAD;
  *x     = 8;
  *w     = M42_SCREEN_W - 16;
  *y     = M42_SCREEN_H - 8 - *h;
}

static void draw_dialog(lua_State *l)
{
  int x, y, w, h;
  dialog_rect(&x, &y, &w, &h);
  int lh = m42_font_line_height();
  box(x, y, w, h);
  if (ui.who[0])
  {
    int tw = m42_text_width(ui.who);
    /* 대화창 왼쪽 끝에 붙이고, 이름 글자는 본문과 같은 세로줄에서 시작 */
    m42_rect(x, y - lh - 4, tw + 2 * PAD, lh + 6, 1, 1);
    m42_text(x + PAD, y - lh - 1, ui.who, 0);
  }
  int tx = x + PAD;
  if (ui.portrait >= 0)
  {
    int pw;
    m42_spr_size(ui.portrait, &pw, NULL);
    m42_spr_draw(ui.portrait, x + PAD, y + PAD, 0, 1);
    tx += pw + PAD;
  }
  lua_rawgeti(l, LUA_REGISTRYINDEX, ui.pages);
  lua_rawgeti(l, -1, ui.page);
  const char    *s = lua_tostring(l, -1);
  m42_text_opt_t o = { .c = 1, .scale = 1, .outline = -1, .wrap = x + w - PAD - tx };
  if (s)
  {
    m42_text_ex(tx, y + PAD, s, &o);
    if (!ui.warned)
    {
      int sw, sh;
      m42_text_size(s, &o, &sw, &sh);
      if (sh > LINES * lh)
        m42_log("ui.dialog: page %d is %d lines, only %d fit - split it into more pages", ui.page, sh / lh, LINES);
      ui.warned = 1;
    }
  }
  lua_pop(l, 2);
  if (!ui.hold && (m42_vm_frames() / 8) % 2 == 0) tri_down(x + w - PAD - 6, y + h - PAD - 4);
}

static void draw_menu(lua_State *l)
{
  int lh = m42_font_line_height();
  lua_rawgeti(l, LUA_REGISTRYINDEX, ui.items);
  int t     = lua_gettop(l);
  int widest = 0;
  for (int i = 1; i <= ui.nitems; i++)
  {
    lua_rawgeti(l, t, i);
    int tw = m42_text_width(lua_tostring(l, -1));
    if (tw > widest) widest = tw;
    lua_pop(l, 1);
  }
  int vis = (M42_SCREEN_H - 16 - 2 * PAD) / lh;
  if (vis > ui.nitems) vis = ui.nitems;
  if (ui.sel < ui.top) ui.top = ui.sel;
  if (ui.sel >= ui.top + vis) ui.top = ui.sel - vis + 1;
  int w = widest + 2 * PAD + CURSOR_W, h = vis * lh + 2 * PAD;
  int x = ui.mx, y = ui.my;
  if (x < 0 || y < 0)
  {
    if (ui.hold) /* ui.ask: 대화창 위 오른쪽 */
    {
      int dx, dy, dw, dh;
      dialog_rect(&dx, &dy, &dw, &dh);
      x = dx + dw - w;
      y = dy - 6 - h;
    }
    else
    {
      x = (M42_SCREEN_W - w) / 2;
      y = (M42_SCREEN_H - h) / 2;
    }
  }
  box(x, y, w, h);
  ui.hx = x, ui.hy = y + PAD, ui.hw = w, ui.hlh = lh;
  for (int i = ui.top; i < ui.top + vis; i++)
  {
    int ry = y + PAD + (i - ui.top) * lh;
    lua_rawgeti(l, t, i + 1);
    m42_text(x + PAD + CURSOR_W, ry, lua_tostring(l, -1), 1);
    lua_pop(l, 1);
    if (i == ui.sel) tri_right(x + PAD, ry + lh / 2);
  }
  if (ui.top > 0) tri_down(x + w - PAD - 4, y + 2); /* 위에 더 있음 (작은 표시) */
  if (ui.top + vis < ui.nitems) tri_down(x + w - PAD - 4, y + h - 7);
  lua_pop(l, 1);
}

void m42_ui_draw(lua_State *l)
{
  if (!ui.dlg && !ui.menu) return;
  char prev[M42_FONT_NAME_MAX + 1];
  font_push(prev, sizeof(prev));
  if (ui.dlg) draw_dialog(l);
  if (ui.menu) draw_menu(l);
  m42_font_use(prev);
}

/* ── 닫기 · 결과 ── */

static int msgh(lua_State *l)
{
  const char *msg = lua_tostring(l, 1);
  if (msg == NULL) msg = luaL_tolstring(l, 1, NULL);
  luaL_traceback(l, l, msg, 1);
  return 1;
}

/* ui.run 코루틴을 이어서 돌린다 (넘길 값 nargs 개는 이미 코루틴 스택에). 오류면 -1, 메시지는 l 맨 위. */
static int resume_co(lua_State *l, lua_State *co, int nargs)
{
  int nres = 0;
  int st   = lua_resume(co, l, nargs, &nres);
  if (st == LUA_YIELD)
  {
    lua_pop(co, nres);
    if (!ui.co_wait) /* coroutine.yield() 를 직접 불렀다 */
    {
      unref(l, &ui.co);
      lua_pushliteral(l, "ui.run: the script yielded without waiting (use ui.dialog / ui.menu / ui.ask / ui.wait)");
      return -1;
    }
    return 0;
  }
  if (st == LUA_OK)
  {
    lua_pop(co, nres);
    unref(l, &ui.co);
    return 0;
  }
  const char *msg = lua_tostring(co, -1);
  luaL_traceback(l, co, msg ? msg : "(error object is not a string)", 0);
  unref(l, &ui.co);
  return -1;
}

/* 결과 n 개(l 맨 위)를 받을 쪽에: done 함수 또는 기다리던 코루틴. 오류면 -1. */
static int deliver(lua_State *l, int n)
{
  int cb  = ui.done;
  ui.done = LUA_NOREF;
  if (cb != LUA_NOREF)
  {
    lua_pushcfunction(l, msgh);
    lua_rawgeti(l, LUA_REGISTRYINDEX, cb);
    luaL_unref(l, LUA_REGISTRYINDEX, cb);
    lua_rotate(l, -(n + 2), 2); /* msgh fn 결과… */
    int base = lua_gettop(l) - n - 1;
    if (lua_pcall(l, n, 0, base) != LUA_OK)
    {
      lua_remove(l, -2); /* msgh */
      return -1;
    }
    lua_pop(l, 1);
    return 0;
  }
  if (ui.co_wait)
  {
    ui.co_wait    = 0;
    lua_State *co = co_thread(l);
    if (co)
    {
      lua_xmove(l, co, n);
      return resume_co(l, co, n);
    }
  }
  lua_pop(l, n);
  return 0;
}

static void close_dialog(lua_State *l)
{
  ui.dlg = 0;
  ui.hold = 0;
  unref(l, &ui.pages);
  unref(l, &ui.onpage);
}

/* opt.page(i, 글) 을 부른다. safe = 1 이면 보호해서 (오류면 -1, 메시지가 스택 맨 위) */
static int call_page(lua_State *l, int safe)
{
  if (ui.onpage == LUA_NOREF) return 0;
  lua_rawgeti(l, LUA_REGISTRYINDEX, ui.onpage);
  lua_pushinteger(l, ui.page);
  lua_rawgeti(l, LUA_REGISTRYINDEX, ui.pages);
  lua_rawgeti(l, -1, ui.page);
  lua_remove(l, -2);
  if (!safe)
  {
    lua_call(l, 2, 0);
    return 0;
  }
  return lua_pcall(l, 2, 0, 0) == LUA_OK ? 0 : -1;
}

static void close_menu(lua_State *l)
{
  ui.menu = 0;
  unref(l, &ui.items);
}

/* 메뉴 결과: 고른 번호(1부터)와 글, 그만두면 nil */
static int finish_menu(lua_State *l, int pick)
{
  int n = 1;
  if (pick > 0)
  {
    lua_pushinteger(l, pick);
    lua_rawgeti(l, LUA_REGISTRYINDEX, ui.items);
    lua_rawgeti(l, -1, pick);
    lua_remove(l, -2);
    n = 2;
  }
  else lua_pushnil(l);
  close_menu(l);
  if (ui.hold) close_dialog(l);
  return deliver(l, n);
}

int m42_ui_frame(lua_State *l)
{
  if (!busy()) return 0;
  int r = 0;
  if (ui.menu)
  {
    if (m42_btnp(M42_BTN_UP)) ui.sel = (ui.sel + ui.nitems - 1) % ui.nitems;
    if (m42_btnp(M42_BTN_DOWN)) ui.sel = (ui.sel + 1) % ui.nitems;
    int tx, ty, row = -1;
    /* 터치: 보이는 항목을 톡 = 그것을 고름 */
    if (ui.hw && m42_touchp(&tx, &ty) && tx >= ui.hx && tx < ui.hx + ui.hw && ty >= ui.hy)
    {
      int i = ui.top + (ty - ui.hy) / ui.hlh;
      if (i < ui.nitems && (ty - ui.hy) / ui.hlh < (M42_SCREEN_H - 16 - 2 * PAD) / ui.hlh) row = i;
    }
    if (row >= 0) r = finish_menu(l, (ui.sel = row) + 1);
    else if (m42_btnp(M42_BTN_A)) r = finish_menu(l, ui.sel + 1);
    else if (ui.cancel && m42_btnp(M42_BTN_B)) r = finish_menu(l, 0);
  }
  else if (ui.dlg)
  {
    if (m42_btnp(M42_BTN_A) || m42_touchp(NULL, NULL)) /* 화면 어디든 톡 = A */
    {
      if (ui.page < ui.npages)
      {
        ui.page++;
        ui.warned = 0;
        if (call_page(l, 1) < 0) return -1;
      }
      else
      {
        close_dialog(l);
        r = deliver(l, 0);
      }
    }
  }
  else if (ui.wait > 0)
  {
    if (--ui.wait == 0) r = deliver(l, 0);
  }
  return r < 0 ? -1 : 1;
}

/* ── 여는 함수들 ── */

/* idx 의 값: nil · 함수(= done) · 표 {done=, …}. done 을 ref 로. */
static void take_done(lua_State *l, int idx)
{
  if (lua_isfunction(l, idx)) lua_pushvalue(l, idx);
  else if (lua_istable(l, idx))
  {
    if (lua_getfield(l, idx, "done") != LUA_TFUNCTION && !lua_isnil(l, -1))
      luaL_error(l, "ui: done must be a function");
  }
  else lua_pushnil(l);
  if (lua_isnil(l, -1)) lua_pop(l, 1);
  else ui.done = luaL_ref(l, LUA_REGISTRYINDEX);
}

static void check_free(lua_State *l, const char *what)
{
  if (ui.dlg || ui.menu)
    luaL_error(l, "%s: a dialog or menu is already open (chain them inside ui.run, or open the next one in the done function)", what);
}

/* 대화창 열기: who(nil · 글), pages(글 · 글 목록), opt 표의 portrait */
static void open_dialog(lua_State *l, int who, int pages, int opt, int hold)
{
  ui.who[0] = '\0';
  if (!lua_isnoneornil(l, who))
  {
    strncpy(ui.who, luaL_checkstring(l, who), WHO_MAX);
    ui.who[WHO_MAX] = '\0';
  }
  if (lua_type(l, pages) == LUA_TSTRING)
  {
    lua_createtable(l, 1, 0);
    lua_pushvalue(l, pages);
    lua_rawseti(l, -2, 1);
  }
  else if (lua_istable(l, pages))
  {
    int n = (int)lua_rawlen(l, pages);
    if (n < 1) luaL_error(l, "ui.dialog: pages must not be empty");
    for (int i = 1; i <= n; i++)
    {
      if (lua_rawgeti(l, pages, i) != LUA_TSTRING && !lua_isnumber(l, -1))
        luaL_error(l, "ui.dialog: page %d is not a string", i);
      lua_pop(l, 1);
    }
    lua_pushvalue(l, pages);
  }
  else luaL_error(l, "ui.dialog: pages must be a string or a list of strings");
  ui.npages   = (int)lua_rawlen(l, -1);
  ui.pages    = luaL_ref(l, LUA_REGISTRYINDEX);
  ui.portrait = -1;
  if (opt && lua_istable(l, opt))
  {
    if (lua_getfield(l, opt, "portrait") != LUA_TNIL)
    {
      const char *name = luaL_checkstring(l, -1);
      ui.portrait      = m42_spr_find(name);
      if (ui.portrait < 0) luaL_error(l, "ui.dialog: no sprite '%s' for portrait", name);
    }
    lua_pop(l, 1);
    if (lua_getfield(l, opt, "page") != LUA_TNIL)
    {
      luaL_checktype(l, -1, LUA_TFUNCTION);
      ui.onpage = luaL_ref(l, LUA_REGISTRYINDEX);
    }
    else lua_pop(l, 1);
  }
  ui.page   = 1;
  ui.warned = 0;
  ui.hold   = hold;
  ui.dlg    = 1;
  call_page(l, 0);
}

static void open_menu(lua_State *l, int items, int opt)
{
  luaL_checktype(l, items, LUA_TTABLE);
  int n = (int)lua_rawlen(l, items);
  if (n < 1) luaL_error(l, "ui.menu: items must not be empty");
  for (int i = 1; i <= n; i++)
  {
    if (lua_rawgeti(l, items, i) != LUA_TSTRING && !lua_isnumber(l, -1)) luaL_error(l, "ui.menu: item %d is not a string", i);
    lua_pop(l, 1);
  }
  lua_pushvalue(l, items);
  ui.items  = luaL_ref(l, LUA_REGISTRYINDEX);
  ui.nitems = n;
  ui.sel    = 0;
  ui.top    = 0;
  ui.cancel = 1;
  ui.mx = ui.my = -1;
  ui.hw = 0;
  if (lua_istable(l, opt))
  {
    if (lua_getfield(l, opt, "index") != LUA_TNIL)
    {
      int i  = (int)luaL_checkinteger(l, -1);
      ui.sel = (i >= 1 && i <= n) ? i - 1 : 0;
    }
    lua_pop(l, 1);
    if (lua_getfield(l, opt, "cancel") != LUA_TNIL) ui.cancel = lua_toboolean(l, -1);
    lua_pop(l, 1);
    if (lua_getfield(l, opt, "x") != LUA_TNIL) ui.mx = (int)luaL_checkinteger(l, -1);
    lua_pop(l, 1);
    if (lua_getfield(l, opt, "y") != LUA_TNIL) ui.my = (int)luaL_checkinteger(l, -1);
    lua_pop(l, 1);
  }
  ui.menu = 1;
}

/* ui.run 안에서, 받을 함수 없이 불렀으면 닫힐 때까지 기다린다 */
static int maybe_wait(lua_State *l)
{
  if (ui.done == LUA_NOREF && co_thread(l) == l)
  {
    ui.co_wait = 1;
    return lua_yield(l, 0);
  }
  return 0;
}

/* ui.dialog(who, pages, [done 또는 {portrait=, done=}]) */
static int l_dialog(lua_State *l)
{
  check_free(l, "ui.dialog");
  lua_settop(l, 3);
  open_dialog(l, 1, 2, 3, 0);
  take_done(l, 3);
  return maybe_wait(l);
}

/* ui.menu(items, [done 또는 {index=, cancel=, x=, y=, done=}]) → 번호, 글 (그만두면 nil) */
static int l_menu(lua_State *l)
{
  check_free(l, "ui.menu");
  lua_settop(l, 2);
  open_menu(l, 1, 2);
  take_done(l, 2);
  return maybe_wait(l);
}

/* ui.ask(who, text, items, [done 또는 {portrait=, index=, cancel=, done=}]) — 대화창 + 고르기 */
static int l_ask(lua_State *l)
{
  check_free(l, "ui.ask");
  lua_settop(l, 4);
  luaL_checkstring(l, 2);
  open_dialog(l, 1, 2, 4, 1);
  open_menu(l, 3, 4);
  take_done(l, 4);
  return maybe_wait(l);
}

/* ui.wait(frames) — ui.run 안에서만 */
static int l_wait(lua_State *l)
{
  int n = (int)luaL_checkinteger(l, 1);
  if (co_thread(l) != l) return luaL_error(l, "ui.wait: only inside ui.run(function() ... end)");
  if (n < 1) return 0;
  ui.wait    = n;
  ui.co_wait = 1;
  return lua_yield(l, 0);
}

/* ui.run(fn) — fn 을 차례대로 돌린다 (그동안 update() 는 쉰다) */
static int l_run(lua_State *l)
{
  luaL_checktype(l, 1, LUA_TFUNCTION);
  if (ui.co != LUA_NOREF) return luaL_error(l, "ui.run: a script is already running (check ui.busy())");
  check_free(l, "ui.run");
  lua_State *co = lua_newthread(l);
  ui.co         = luaL_ref(l, LUA_REGISTRYINDEX);
  lua_pushvalue(l, 1);
  lua_xmove(l, co, 1);
  if (resume_co(l, co, 0) < 0) return lua_error(l);
  return 0;
}

static int l_busy(lua_State *l)
{
  lua_pushboolean(l, busy());
  return 1;
}

/* ui.close() — 모두 닫는다 (받을 함수는 부르지 않고, ui.run 도 끝낸다) */
static int l_close(lua_State *l)
{
  if (co_thread(l) == l) return luaL_error(l, "ui.close: can't close the running ui.run script from inside");
  m42_ui_reset(l);
  return 0;
}

/* 열린 대화창 · 메뉴 · ui.run 을 모두 닫는다 (2인용에서 다시 맞출 때) */
void m42_ui_reset(lua_State *l)
{
  close_dialog(l);
  close_menu(l);
  unref(l, &ui.done);
  unref(l, &ui.co);
  ui.wait    = 0;
  ui.co_wait = 0;
}

/* ui.font([name]) → 이전 이름 — 대화창 · 메뉴 글꼴 ("default" · "galmuri11" · "galmuri11b" · "galmuri9" · "neodgm") */
static int l_ui_font(lua_State *l)
{
  lua_pushstring(l, ui_font);
  if (!lua_isnoneornil(l, 1))
  {
    const char *name = luaL_checkstring(l, 1);
    char        prev[FONT_MAX + 1];
    strncpy(prev, m42_font_current(), FONT_MAX);
    prev[FONT_MAX] = '\0';
    if (strlen(name) > FONT_MAX || m42_font_use(name) != 0) return luaL_error(l, "ui.font: no font '%s'", name);
    m42_font_use(prev);
    strcpy(ui_font, name);
  }
  return 1;
}

void m42_ui_open(lua_State *l)
{
  memset(&ui, 0, sizeof(ui));
  strcpy(ui_font, UI_FONT);
  ui.pages = ui.items = ui.done = ui.co = ui.onpage = LUA_NOREF;
  ui.portrait = -1;
  static const luaL_Reg fns[] = {
    { "dialog", l_dialog }, { "menu", l_menu }, { "ask", l_ask },     { "run", l_run },
    { "wait", l_wait },     { "busy", l_busy }, { "close", l_close }, { "font", l_ui_font }, { NULL, NULL },
  };
  luaL_newlib(l, fns);
  lua_setglobal(l, "ui");
}
