/*
 * 글자: 글꼴 등록 · 고르기, 비례 폭, 정수 배, 테두리, 줄바꿈.
 *
 * 글꼴 두 종류
 *   - "default": 내장 16px. 영문 8x16 · 한글 음절 16x16 조합형 (nu40dk-kit han.c 의 UTF-8 경로를 옮김).
 *     그 밖의 글자 (· × → ★ …) 는 등록된 galmuri11 (없으면 다른 글꼴) 에서 빌린다.
 *   - .m42f 덩어리 (호스트가 m42_font_add 로 등록, 형식은 docs/05-fonts.md · crates/assets/src/m42f.rs).
 */
#include <string.h>

#include "m42.h"
#include "m42_internal.h"
#include "m42_font_data.h"

/* ── 글꼴 등록 ── */

typedef struct
{
  char           name[M42_FONT_NAME_MAX + 1];
  const uint8_t *data;
  size_t         len;
  uint32_t       count;    /* 글자 수 */
  uint32_t       bitmaps;  /* 비트맵 시작 위치 */
  uint8_t        line_h;
  uint8_t        ascent;
} font_t;

static font_t fonts[M42_FONT_MAX];
static int    font_count;
static int    cur = -1; /* -1 = default */

#define DEFAULT_LINE_H 16

static uint32_t rd32(const uint8_t *p)
{
  return (uint32_t)p[0] | ((uint32_t)p[1] << 8) | ((uint32_t)p[2] << 16) | ((uint32_t)p[3] << 24);
}

static int find_font(const char *name)
{
  for (int i = 0; i < font_count; i++)
    if (strcmp(fonts[i].name, name) == 0) return i;
  return -2;
}

int m42_font_add(const char *name, const uint8_t *data, size_t len)
{
  if (!name || !data || len < 16 || memcmp(data, "M42F", 4) != 0 || data[4] != 1) return -1;
  uint32_t count = rd32(data + 8), bitmaps = rd32(data + 12);
  if ((uint64_t)count * 12 + 16 > bitmaps || bitmaps > len) return -1;
  if (strcmp(name, "default") == 0 || strlen(name) > M42_FONT_NAME_MAX) return -1;

  int i = find_font(name);
  if (i < 0)
  {
    if (font_count >= M42_FONT_MAX) return -2;
    i = font_count++;
  }
  font_t *f = &fonts[i];
  strncpy(f->name, name, M42_FONT_NAME_MAX);
  f->name[M42_FONT_NAME_MAX] = '\0';
  f->data    = data;
  f->len     = len;
  f->count   = count;
  f->bitmaps = bitmaps;
  f->line_h  = data[5];
  f->ascent  = data[6];
  return 0;
}

int m42_font_use(const char *name)
{
  if (strcmp(name, "default") == 0)
  {
    cur = -1;
    return 0;
  }
  int i = find_font(name);
  if (i < 0) return -1;
  cur = i;
  return 0;
}

const char *m42_font_current(void)
{
  return cur < 0 ? "default" : fonts[cur].name;
}

int m42_font_line_height(void)
{
  return cur < 0 ? DEFAULT_LINE_H : fonts[cur].line_h;
}

/* ── UTF-8 ── */

/* 한 글자를 읽는다. 돌려주는 값: 다음 위치. 잘못된 바이트는 '?' 로. */
static const char *utf8_next(const char *s, uint32_t *cp)
{
  const uint8_t *p = (const uint8_t *)s;
  if (p[0] < 0x80) { *cp = p[0]; return s + 1; }
  if ((p[0] & 0xE0) == 0xC0 && (p[1] & 0xC0) == 0x80)
  {
    *cp = ((uint32_t)(p[0] & 0x1F) << 6) | (p[1] & 0x3F);
    return s + 2;
  }
  if ((p[0] & 0xF0) == 0xE0 && (p[1] & 0xC0) == 0x80 && (p[2] & 0xC0) == 0x80)
  {
    *cp = ((uint32_t)(p[0] & 0x0F) << 12) | ((uint32_t)(p[1] & 0x3F) << 6) | (p[2] & 0x3F);
    return s + 3;
  }
  if ((p[0] & 0xF8) == 0xF0 && (p[1] & 0xC0) == 0x80 && (p[2] & 0xC0) == 0x80 && (p[3] & 0xC0) == 0x80)
  {
    *cp = ((uint32_t)(p[0] & 0x07) << 18) | ((uint32_t)(p[1] & 0x3F) << 12) | ((uint32_t)(p[2] & 0x3F) << 6) | (p[3] & 0x3F);
    return s + 4;
  }
  *cp = '?';
  return s + 1;
}

/* ── 글자 하나 ── */

typedef struct
{
  int            adv;     /* 펜 이동 폭 */
  int            w, h;    /* 비트맵 크기 */
  int            left;    /* 펜에서 비트맵 왼쪽까지 */
  int            top;     /* 줄 위에서 비트맵 위까지 */
  int            stride;  /* 비트맵 한 줄 바이트 */
  const uint8_t *bits;    /* NULL 이면 빈 상자 */
  uint8_t        tmp[32]; /* 조합형 한글을 조합한 자리 */
} glyph_t;

/* 한글 음절 하나를 32바이트(16x16) 로 조합한다. */
static void hangul_glyph(uint32_t cp, uint8_t out[32])
{
  uint32_t u   = cp - 0xAC00;
  int      jon = (int)(u % 28);
  u /= 28;
  int jung = (int)(u % 21);
  int cho  = (int)(u / 21);

  cho  = UniChoIdxTbl[cho];
  jung = UniJooIdxTbl[jung];
  jon  = UniJonIdxTbl[jon];

  int cho_type  = jon ? ChoTypeCaseJongYes[jung] : ChoTypeCaseJongNo[jung];
  int jung_type = ((cho == 0 || cho == 1 || cho == 16) ? 0 : 1) + (jon ? 2 : 0);
  int jon_type  = JonType[jung];

  for (int i = 0; i < 32; i++)
  {
    out[i] = (uint8_t)(han_font[cho_type * 20 + cho][i] | han_font[160 + jung_type * 22 + jung][i]);
    if (jon) out[i] |= han_font[248 + jon_type * 28 + jon][i];
  }
}

static int default_glyph(uint32_t cp, glyph_t *g)
{
  if (cp >= 0x20 && cp < 0x7F)
  {
    *g = (glyph_t){ .adv = 8, .w = 8, .h = 16, .stride = 1, .bits = eng_font[cp - 0x20] };
    return 1;
  }
  if (cp >= 0xAC00 && cp <= 0xD7A3)
  {
    g->adv = 16, g->w = 16, g->h = 16, g->left = 0, g->top = 0, g->stride = 2;
    hangul_glyph(cp, g->tmp);
    g->bits = g->tmp;
    return 1;
  }
  return 0;
}

static int m42f_glyph(const font_t *f, uint32_t cp, glyph_t *g)
{
  uint32_t lo = 0, hi = f->count;
  while (lo < hi)
  {
    uint32_t       mid = (lo + hi) / 2;
    const uint8_t *e   = f->data + 16 + mid * 12;
    uint32_t       c   = rd32(e);
    if (c == cp)
    {
      uint32_t off = rd32(e + 4);
      g->adv    = (int)(off >> 24);
      g->w      = e[8];
      g->h      = e[9];
      g->left   = (int8_t)e[10];
      g->top    = f->ascent - ((int8_t)e[11] + g->h);
      g->stride = (g->w + 7) / 8;
      g->bits   = f->data + f->bitmaps + (off & 0xFFFFFF);
      if (g->bits + (size_t)g->stride * g->h > f->data + f->len) return 0; /* 깨진 파일 */
      return 1;
    }
    if (c < cp) lo = mid + 1;
    else hi = mid;
  }
  return 0;
}

static int lookup(uint32_t cp, glyph_t *g)
{
  if (cur >= 0) return m42f_glyph(&fonts[cur], cp, g);
  if (default_glyph(cp, g)) return 1;
  /* default 는 영문 · 한글 음절뿐이다. · × → ★ 같은 기호는 galmuri11 (없으면 다른 글꼴) 에서 빌린다 */
  int fb = find_font("galmuri11");
  if (fb >= 0 && m42f_glyph(&fonts[fb], cp, g)) return 1;
  for (int i = 0; i < font_count; i++)
    if (i != fb && m42f_glyph(&fonts[i], cp, g)) return 1;
  return 0;
}

/* 글자를 찾는다. 없으면 '?', 그것도 없으면 빈 상자. */
static void get_glyph(uint32_t cp, glyph_t *g)
{
  if (lookup(cp, g) || lookup('?', g)) return;
  int lh = m42_font_line_height();
  *g = (glyph_t){ .adv = lh * 3 / 4, .w = lh / 2, .h = lh / 2, .left = lh / 8, .top = lh / 4, .bits = NULL };
}

/* 글자 하나를 그린다. grow > 0 이면 픽셀마다 둘레 grow 만큼 넓혀 칠한다 (테두리 그리기). */
static void draw_glyph(int x, int y, const glyph_t *g, int c, int scale, int grow)
{
  M42_DRAW(glyph, 1);
  if (!g->bits)
  {
    m42_rect(x + g->left * scale - grow, y + g->top * scale - grow, g->w * scale + grow * 2, g->h * scale + grow * 2, c, 0);
    return;
  }
  if (scale == 1 && grow == 0)
  {
    /* 한 줄씩 바이트 단위로 */
    for (int r = 0; r < g->h; r++)
    {
      int py = y + g->top + r;
      m42_fb_bits(x + g->left, py, g->bits + r * g->stride, g->w, m42_fb_pat(c, py, m42_pat_ox, m42_pat_oy));
    }
    return;
  }
  for (int r = 0; r < g->h; r++)
    for (int b = 0; b < g->w; b++)
    {
      if (!(g->bits[r * g->stride + (b >> 3)] & (0x80 >> (b & 7)))) continue;
      int px = x + (g->left + b) * scale, py = y + (g->top + r) * scale;
      m42_rect(px - grow, py - grow, scale + grow * 2, scale + grow * 2, c, 1);
    }
}

/* ── 줄 나누기 ── */

/* s 에서 한 줄을 고른다: [s, *end) 를 그리고 *next 에서 다음 줄. 돌려주는 값: 그 줄의 폭 (scale 1). */
static int line_span(const char *s, int wrap, const char **end, const char **next)
{
  int         w = 0, space_w = 0;
  const char *space = NULL;
  const char *p     = s;
  while (*p)
  {
    uint32_t    cp;
    const char *q = utf8_next(p, &cp);
    if (cp == '\n')
    {
      *end  = p;
      *next = q;
      return w;
    }
    glyph_t g;
    get_glyph(cp, &g);
    if (wrap > 0 && w + g.adv > wrap && p != s)
    {
      if (space)
      {
        *end  = space;
        *next = space + 1;
        return space_w;
      }
      *end  = p;
      *next = p;
      return w;
    }
    if (cp == ' ')
    {
      space   = p;
      space_w = w;
    }
    w += g.adv;
    p = q;
  }
  *end  = p;
  *next = p;
  return w;
}

/* 줄마다 (그리기 · 재기). draw 가 0 이면 재기만. pass_c · grow 는 그리기 색 · 넓힘. */
static void layout(int x, int y, const char *s, int wrap, int scale, int draw, int pass_c, int grow, int *out_w, int *out_lines)
{
  int lh = m42_font_line_height();
  int maxw = 0, lines = 0;
  while (s && *s)
  {
    const char *end, *next;
    int         w = line_span(s, wrap, &end, &next);
    if (draw)
    {
      int pen = x;
      for (const char *p = s; p < end;)
      {
        uint32_t cp;
        p = utf8_next(p, &cp);
        glyph_t g;
        get_glyph(cp, &g);
        if (cp != ' ') draw_glyph(pen, y + lines * lh * scale, &g, pass_c, scale, grow);
        pen += g.adv * scale;
      }
    }
    if (w > maxw) maxw = w;
    lines++;
    s = next;
  }
  if (out_w) *out_w = maxw * scale;
  if (out_lines) *out_lines = lines;
}

static m42_text_opt_t fix_opt(const m42_text_opt_t *opt)
{
  m42_text_opt_t o = { .c = 1, .scale = 1, .outline = -1, .wrap = 0 };
  if (opt) o = *opt;
  if (o.scale < 1) o.scale = 1;
  return o;
}

int m42_text_ex(int x, int y, const char *s, const m42_text_opt_t *opt)
{
  m42_text_opt_t o = fix_opt(opt);
  int            wrap = o.wrap > 0 ? o.wrap / o.scale : 0;
  int            w;
  if (o.outline >= 0) layout(x, y, s, wrap, o.scale, 1, o.outline, o.scale, NULL, NULL);
  layout(x, y, s, wrap, o.scale, 1, o.c, 0, &w, NULL);
  return w;
}

int m42_text(int x, int y, const char *s, int c)
{
  m42_text_opt_t o = { .c = c, .scale = 1, .outline = -1, .wrap = 0 };
  return m42_text_ex(x, y, s, &o);
}

void m42_text_size(const char *s, const m42_text_opt_t *opt, int *w, int *h)
{
  m42_text_opt_t o = fix_opt(opt);
  int            lines;
  layout(0, 0, s, o.wrap > 0 ? o.wrap / o.scale : 0, o.scale, 0, 0, 0, w, &lines);
  if (h) *h = lines * m42_font_line_height() * o.scale;
}

int m42_text_width(const char *s)
{
  int w;
  m42_text_size(s, NULL, &w, NULL);
  return w;
}
