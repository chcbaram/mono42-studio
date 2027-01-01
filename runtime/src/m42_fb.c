/* 1비트 프레임버퍼 — 점 · 선 · 사각형 · 원. */
#include <math.h>
#include <stdlib.h>
#include <string.h>

#include "m42.h"
#include "m42_internal.h"

static uint8_t fb[M42_FB_BYTES];
static uint8_t saved[M42_FB_BYTES] M42_SCREEN_SAVE_ATTR; /* screen_save · screen_load */
int            m42_pat_ox, m42_pat_oy; /* 회색 무늬 기준점 (pattern_origin) */

void m42_pattern_origin(int ox, int oy) { m42_pat_ox = ox, m42_pat_oy = oy; }
void m42_pattern_origin_get(int *ox, int *oy)
{
  if (ox) *ox = m42_pat_ox;
  if (oy) *oy = m42_pat_oy;
}

/* ── 그리기 일 세기 ── */
#if M42_COUNT_DRAW
m42_draw_stat_t        m42_draw_cur;
static m42_draw_stat_t draw_last;
#else
static const m42_draw_stat_t draw_last;
#endif
void m42_draw_frame_begin(void)
{
#if M42_COUNT_DRAW
  memset(&m42_draw_cur, 0, sizeof(m42_draw_cur));
#endif
}
void m42_draw_frame_end(void)
{
#if M42_COUNT_DRAW
  draw_last = m42_draw_cur;
#endif
}
const m42_draw_stat_t *m42_draw_stat(void) { return &draw_last; }

/* 그리기 사각형 (안쪽 끝 포함). cls · pget 은 따르지 않는다. */
int m42_clx0 = 0, m42_cly0 = 0, m42_clx1 = M42_SCREEN_W - 1, m42_cly1 = M42_SCREEN_H - 1;
#define clx0 m42_clx0
#define cly0 m42_cly0
#define clx1 m42_clx1
#define cly1 m42_cly1

/* Bayer 4x4 (nu40dk-kit canvas.c 와 같은 표). 회색 n 은 표 값이 n 보다 작은 칸을 검정으로: n 개 / 16 칸. */
static const uint8_t bayer4[4][4] = {
  {  0,  8,  2, 10 },
  { 12,  4, 14,  6 },
  {  3, 11,  1,  9 },
  { 15,  7, 13,  5 },
};

/* 색 c 를 (x, y) 에서 0 / 1 로. (ax, ay) = 회색 무늬 원점. */
static inline int ink(int x, int y, int c, int ax, int ay)
{
  if (c < M42_GRAY_BASE) return c ? 1 : 0;
  return bayer4[(y - ay) & 3][(x - ax) & 3] < (c - M42_GRAY_BASE);
}

uint32_t m42_api_version(void)
{
  return M42_API_VERSION;
}

uint8_t *m42_fb(void)
{
  return fb;
}

void m42_cls(int c)
{
  if (c < M42_GRAY_BASE)
  {
    M42_DRAW(cls, 1);
    memset(fb, c ? 0xFF : 0x00, sizeof(fb));
    return;
  }
  M42_DRAW(cls_gray, 1);
  /* 회색: 무늬가 4픽셀마다 되풀이되므로 줄마다 한 바이트 무늬로 채운다 */
  for (int y = 0; y < M42_SCREEN_H; y++)
  {
    uint8_t b = 0;
    for (int x = 0; x < 8; x++)
      if (ink(x, y, c, m42_pat_ox, m42_pat_oy)) b |= (uint8_t)(0x80u >> x);
    memset(&fb[y * M42_FB_STRIDE], b, M42_FB_STRIDE);
  }
}

void m42_clip(int x, int y, int w, int h)
{
  int x1 = x + w - 1, y1 = y + h - 1;
  clx0 = x < 0 ? 0 : x;
  cly0 = y < 0 ? 0 : y;
  clx1 = x1 >= M42_SCREEN_W ? M42_SCREEN_W - 1 : x1;
  cly1 = y1 >= M42_SCREEN_H ? M42_SCREEN_H - 1 : y1;
}

void m42_clip_reset(void)
{
  m42_clip(0, 0, M42_SCREEN_W, M42_SCREEN_H);
}

void m42_screen_save(void) { M42_DRAW(copy, 1); memcpy(saved, fb, sizeof(fb)); }
void m42_screen_load(void) { M42_DRAW(copy, 1); memcpy(fb, saved, sizeof(fb)); }

/* 둔 화면을 (dx, dy) 만큼 밀어서 되살린다 — 화면 (x, y) = 둔 화면 (x − dx, y − dy), 밖에서 들어온 곳은 흰색.
   카메라가 정수 점만큼 움직였을 때 배경을 다시 그리지 않고 드러난 띠만 그린다. */
static inline uint8_t saved_byte(const uint8_t *row, int q) { return (q >= 0 && q < M42_FB_STRIDE) ? row[q] : 0; }
/* 둔 화면의 줄 sy 를 dx 만큼 밀어 d 에 (밖은 0) */
static void shifted_row(uint8_t *d, int sy, int dx)
{
  if (sy < 0 || sy >= M42_SCREEN_H)
  {
    memset(d, 0, M42_FB_STRIDE);
    return;
  }
  const uint8_t *src = &saved[sy * M42_FB_STRIDE];
  int            s = -dx, q0 = s >> 3, r = s & 7;
  for (int i = 0; i < M42_FB_STRIDE; i++)
  {
    int q = i + q0;
    d[i] = r ? (uint8_t)((saved_byte(src, q) << r) | (saved_byte(src, q + 1) >> (8 - r))) : saved_byte(src, q);
  }
}
void m42_screen_load_rect(int dx, int dy, int x, int y, int w, int h)
{
  int x0 = x < 0 ? 0 : x, y0 = y < 0 ? 0 : y;
  int x1 = x + w - 1, y1 = y + h - 1;
  if (x1 > M42_SCREEN_W - 1) x1 = M42_SCREEN_W - 1;
  if (y1 > M42_SCREEN_H - 1) y1 = M42_SCREEN_H - 1;
  if (x0 > x1 || y0 > y1) return;
  M42_DRAW(span, y1 - y0 + 1);
  M42_DRAW(span_bytes, (uint32_t)(y1 - y0 + 1) * (uint32_t)((x1 >> 3) - (x0 >> 3) + 1));
  uint8_t row[M42_FB_STRIDE];
  int     b0 = x0 >> 3, b1 = x1 >> 3;
  for (int py = y0; py <= y1; py++)
  {
    shifted_row(row, py - dy, dx);
    uint8_t *d = &fb[py * M42_FB_STRIDE];
    for (int b = b0; b <= b1; b++)
    {
      uint8_t m = 0xFF;
      if (b == b0) m &= (uint8_t)(0xFFu >> (x0 & 7));
      if (b == b1) m &= (uint8_t)(0xFF00u >> ((x1 & 7) + 1));
      d[b] = (uint8_t)((d[b] & ~m) | (row[b] & m));
    }
  }
}
void m42_screen_load_at(int dx, int dy)
{
  if (dx == 0 && dy == 0)
  {
    m42_screen_load();
    return;
  }
  M42_DRAW(copy, 2);
  int s = -dx, q0 = s >> 3, r = s & 7; /* 점 x 의 원본 = x + s, 바이트 q0 · 비트 r 부터 (내림 나눗셈) */
  for (int y = 0; y < M42_SCREEN_H; y++)
  {
    uint8_t *d = &fb[y * M42_FB_STRIDE];
    int      sy = y - dy;
    if (sy < 0 || sy >= M42_SCREEN_H)
    {
      memset(d, 0, M42_FB_STRIDE);
      continue;
    }
    const uint8_t *src = &saved[sy * M42_FB_STRIDE];
    for (int i = 0; i < M42_FB_STRIDE; i++)
    {
      int q = i + q0;
      d[i] = r ? (uint8_t)((saved_byte(src, q) << r) | (saved_byte(src, q + 1) >> (8 - r))) : saved_byte(src, q);
    }
  }
}

/* 화면 바이트 bx 안에서 그리기 사각형에 드는 비트 */
static inline uint8_t clip_mask(int bx)
{
  int x0 = bx * 8;
  if (x0 >= clx0 && x0 + 7 <= clx1) return 0xFF;
  int lo = clx0 - x0, hi = clx1 - x0;
  if (lo < 0) lo = 0;
  if (hi > 7) hi = 7;
  if (lo > hi) return 0;
  return (uint8_t)((0xFFu >> lo) & (0xFF00u >> (hi + 1)));
}

void m42_pset_at(int x, int y, int c, int ax, int ay)
{
  M42_DRAW(pset, 1);
  if (x < clx0 || y < cly0 || x > clx1 || y > cly1) return;
  uint8_t *p = &fb[y * M42_FB_STRIDE + (x >> 3)];
  uint8_t  m = (uint8_t)(0x80u >> (x & 7));
  if (ink(x, y, c, ax, ay)) *p |= m;
  else                      *p &= (uint8_t)~m;
}

void m42_pset(int x, int y, int c)
{
  m42_pset_at(x, y, c, m42_pat_ox, m42_pat_oy);
}

int m42_pget(int x, int y)
{
  if (x < 0 || y < 0 || x >= M42_SCREEN_W || y >= M42_SCREEN_H) return 0;
  return (fb[y * M42_FB_STRIDE + (x >> 3)] >> (7 - (x & 7))) & 1;
}

#define R2(n) n, n + 2 * 64, n + 1 * 64, n + 3 * 64
#define R4(n) R2(n), R2(n + 2 * 16), R2(n + 1 * 16), R2(n + 3 * 16)
#define R6(n) R4(n), R4(n + 2 * 4), R4(n + 1 * 4), R4(n + 3 * 4)
const uint8_t m42_rev8[256] = { R6(0), R6(2), R6(1), R6(3) };

/* ── 바이트 단위 (점마다 pset 보다 수십 배 빠르다) ── */

uint8_t m42_fb_pat(int c, int y, int ax, int ay)
{
  if (c < M42_GRAY_BASE) return c ? 0xFF : 0x00;
  /* 무늬가 4 픽셀마다 되풀이되고 한 바이트는 8 픽셀이라, 화면 바이트마다 같은 무늬다 */
  const uint8_t *row = bayer4[(y - ay) & 3];
  int            n   = c - M42_GRAY_BASE;
  uint8_t        b   = 0;
  for (int i = 0; i < 8; i++)
    if (row[(i - ax) & 3] < n) b |= (uint8_t)(0x80u >> i);
  return b;
}

static inline void put8(uint8_t *p, uint8_t m, uint8_t pat)
{
  *p = (uint8_t)((*p & ~m) | (pat & m));
}

void m42_fb_span(int x0, int x1, int y, uint8_t pat)
{
  if (y < cly0 || y > cly1) return;
  if (x0 > x1) { int t = x0; x0 = x1; x1 = t; }
  if (x0 < clx0) x0 = clx0;
  if (x1 > clx1) x1 = clx1;
  if (x0 > x1) return;
  uint8_t *row = &fb[y * M42_FB_STRIDE];
  int      b0 = x0 >> 3, b1 = x1 >> 3;
  M42_DRAW(span, 1);
  M42_DRAW(span_bytes, b1 - b0 + 1);
  uint8_t  m0 = (uint8_t)(0xFFu >> (x0 & 7)), m1 = (uint8_t)(0xFF00u >> ((x1 & 7) + 1));
  if (b0 == b1)
  {
    put8(&row[b0], m0 & m1, pat);
    return;
  }
  put8(&row[b0], m0, pat);
  if (b1 - b0 > 1) memset(&row[b0 + 1], pat, (size_t)(b1 - b0 - 1));
  put8(&row[b1], m1, pat);
}

void m42_fb_bits(int x, int y, const uint8_t *bits, int w, uint8_t pat)
{
  if (y < cly0 || y > cly1 || w <= 0) return;
  M42_DRAW(bits, 1);
  uint8_t *row = &fb[y * M42_FB_STRIDE];
  int      sh  = x & 7;
  int      nb  = (w + 7) >> 3;
  for (int k = 0; k < nb; k++)
  {
    uint8_t src = bits[k];
    if (k == nb - 1 && (w & 7)) src &= (uint8_t)(0xFF00u >> (w & 7));
    if (!src) continue;
    int bx = (x >> 3) + k; /* x 가 음수여도 >> 는 내림 (산술 이동) */
    if (bx >= -1 && bx < M42_FB_STRIDE)
    {
      uint8_t m = (uint8_t)(src >> sh);
      if (bx >= 0 && m) put8(&row[bx], m & clip_mask(bx), pat);
      if (sh)
      {
        uint8_t m2 = (uint8_t)(src << (8 - sh));
        if (bx + 1 >= 0 && bx + 1 < M42_FB_STRIDE && m2) put8(&row[bx + 1], m2 & clip_mask(bx + 1), pat);
      }
    }
  }
}

/* 가로줄 (사각형 채우기 · 원 채우기의 바탕). */
static void hline(int x0, int x1, int y, int c)
{
  if (y < cly0 || y > cly1) return;
  m42_fb_span(x0, x1, y, m42_fb_pat(c, y, m42_pat_ox, m42_pat_oy));
}

/* 끝점이 그리기 사각형에서 이만큼 넘게 나가면 점을 따라가기 전에 선을 자른다.
   그 안쪽 선은 예전 그대로 (Bresenham 을 끝점부터 — 화면 안 점이 한 점도 바뀌지 않는다). */
#define LINE_FAR 4096
/* 잘라 낸 선의 새 끝점은 사각형보다 이만큼 바깥 (들어오는 기울기가 화면 안에서 어긋나지 않게) */
#define LINE_MARGIN 64

static int line_far(double x, double y)
{
  return x < clx0 - LINE_FAR || x > clx1 + LINE_FAR || y < cly0 - LINE_FAR || y > cly1 + LINE_FAR;
}

/* Liang–Barsky: 선을 [xa, xb] × [ya, yb] 로 자른다. 남는 것이 없으면 0. */
static int clip_line(double *x0, double *y0, double *x1, double *y1, double xa, double ya, double xb, double yb)
{
  double dx = *x1 - *x0, dy = *y1 - *y0, t0 = 0.0, t1 = 1.0;
  double p[4] = { -dx, dx, -dy, dy };
  double q[4] = { *x0 - xa, xb - *x0, *y0 - ya, yb - *y0 };
  for (int i = 0; i < 4; i++)
  {
    if (p[i] == 0.0)
    {
      if (q[i] < 0.0) return 0;
      continue;
    }
    double r = q[i] / p[i];
    if (p[i] < 0.0)
    {
      if (r > t1) return 0;
      if (r > t0) t0 = r;
    }
    else
    {
      if (r < t0) return 0;
      if (r < t1) t1 = r;
    }
  }
  double ox = *x0, oy = *y0;
  *x0 = ox + t0 * dx;
  *y0 = oy + t0 * dy;
  *x1 = ox + t1 * dx;
  *y1 = oy + t1 * dy;
  return 1;
}

static void line_core(int x0, int y0, int x1, int y1, int c);

/* 실수 끝점 선 (poly 외곽선): 가까우면 예전처럼 (int) 로 자르고, 멀면 사각형 둘레로 먼저 자른다.
   투영 꼭짓점이 카메라 면 가까이에서 수백만 px 가 되면 점마다 따라가다 한 프레임을 넘기고,
   int 로 바꿀 수 없는 값은 정의되지 않은 동작이라서. */
void m42_line_d(double x0, double y0, double x1, double y1, int c)
{
  if (x0 != x0 || y0 != y0 || x1 != x1 || y1 != y1) return; /* NaN */
  if (!line_far(x0, y0) && !line_far(x1, y1))
  {
    line_core((int)x0, (int)y0, (int)x1, (int)y1, c);
    return;
  }
  if (!clip_line(&x0, &y0, &x1, &y1, clx0 - LINE_MARGIN, cly0 - LINE_MARGIN, clx1 + LINE_MARGIN, cly1 + LINE_MARGIN)) return;
  line_core((int)floor(x0 + 0.5), (int)floor(y0 + 0.5), (int)floor(x1 + 0.5), (int)floor(y1 + 0.5), c);
}

void m42_line(int x0, int y0, int x1, int y1, int c)
{
  if (line_far(x0, y0) || line_far(x1, y1))
  {
    m42_line_d(x0, y0, x1, y1, c);
    return;
  }
  line_core(x0, y0, x1, y1, c);
}

static void line_core(int x0, int y0, int x1, int y1, int c)
{
  /* 그리기 사각형 밖이면 점을 하나씩 따라가지 않는다 (찍힐 점이 없다) */
  if ((x0 < x1 ? x1 : x0) < clx0 || (x0 < x1 ? x0 : x1) > clx1 || (y0 < y1 ? y1 : y0) < cly0 || (y0 < y1 ? y0 : y1) > cly1)
    return;
  if (y0 == y1)
  {
    hline(x0, x1, y0, c);
    return;
  }
  int dx = abs(x1 - x0), sx = x0 < x1 ? 1 : -1;
  int dy = -abs(y1 - y0), sy = y0 < y1 ? 1 : -1;
  int err = dx + dy;
  for (;;)
  {
    m42_pset(x0, y0, c);
    if (x0 == x1 && y0 == y1) break;
    int e2 = 2 * err;
    if (e2 >= dy) { err += dy; x0 += sx; }
    if (e2 <= dx) { err += dx; y0 += sy; }
  }
}

void m42_rect(int x, int y, int w, int h, int c, int fill)
{
  if (w <= 0 || h <= 0) return;
  if (fill)
  {
    for (int j = 0; j < h; j++) hline(x, x + w - 1, y + j, c);
    return;
  }
  hline(x, x + w - 1, y, c);
  hline(x, x + w - 1, y + h - 1, c);
  for (int j = 1; j < h - 1; j++)
  {
    m42_pset(x, y + j, c);
    m42_pset(x + w - 1, y + j, c);
  }
}

void m42_circ(int cx, int cy, int r, int c, int fill)
{
  if (r < 0) return;
  int x = r, y = 0, err = 1 - r;
  while (x >= y)
  {
    if (fill)
    {
      hline(cx - x, cx + x, cy + y, c);
      hline(cx - x, cx + x, cy - y, c);
      hline(cx - y, cx + y, cy + x, c);
      hline(cx - y, cx + y, cy - x, c);
    }
    else
    {
      m42_pset(cx + x, cy + y, c); m42_pset(cx - x, cy + y, c);
      m42_pset(cx + x, cy - y, c); m42_pset(cx - x, cy - y, c);
      m42_pset(cx + y, cy + x, c); m42_pset(cx - y, cy + x, c);
      m42_pset(cx + y, cy - x, c); m42_pset(cx - y, cy - x, c);
    }
    y++;
    if (err < 0) err += 2 * y + 1;
    else { x--; err += 2 * (y - x) + 1; }
  }
}

/* 굵은 선 한 마디: 반 굵기 r0 · r1 인 두 원과 그 바깥 접선을 둘러싼 볼록한 모양. cap 비트 0 · 1 = 시작 · 끝을 둥글게.
 * 줄마다 가장 왼쪽 · 오른쪽을 구해 가로줄 하나 (원 둘 + 네모를 따로 칠하면 같은 점을 두세 번 칠한다).
 * 점 규칙은 poly 와 같다: 줄 y 의 가운데 (y + 0.5) 에서 점 가운데가 안에 드는 것. */
static void stroke_seg(float x0, float y0, float r0, float x1, float y1, float r1, int cap, int c)
{
  if (!(r0 > 0)) r0 = 0;
  if (!(r1 > 0)) r1 = 0;
  float dx = x1 - x0, dy = y1 - y0, l = sqrtf(dx * dx + dy * dy);
  if (!(l < 1e6f) || fabsf(x0) > 1e6f || fabsf(y0) > 1e6f || r0 > 1e4f || r1 > 1e4f) return; /* NaN · 아주 먼 점 */
  float ex[5], ey[5]; /* 접선이 닿는 점: 시작 왼쪽 → 끝 왼쪽 → 끝 오른쪽 → 시작 오른쪽 */
  int   quad = 0;
  if (l > fabsf(r0 - r1) && l > 1e-3f)
  {
    float ux = dx / l, uy = dy / l, sn = cap == 3 ? (r0 - r1) / l : 0, cs = sqrtf(1 - sn * sn);
    float ax = -uy * cs + ux * sn, ay = ux * cs + uy * sn, bx = uy * cs + ux * sn, by = -ux * cs + uy * sn;
    ex[0] = x0 + ax * r0; ey[0] = y0 + ay * r0;
    ex[1] = x1 + ax * r1; ey[1] = y1 + ay * r1;
    ex[2] = x1 + bx * r1; ey[2] = y1 + by * r1;
    ex[3] = x0 + bx * r0; ey[3] = y0 + by * r0;
    ex[4] = ex[0]; ey[4] = ey[0];
    quad = 1;
  }
  float lo = 1e9f, hi = -1e9f;
  if (cap & 1) { lo = y0 - r0; hi = y0 + r0; }
  if (cap & 2) { if (y1 - r1 < lo) lo = y1 - r1; if (y1 + r1 > hi) hi = y1 + r1; }
  if (quad) for (int i = 0; i < 4; i++) { if (ey[i] < lo) lo = ey[i]; if (ey[i] > hi) hi = ey[i]; }
  if (lo > hi || hi < cly0 || lo > cly1 + 1) return;
  int ya = lo < cly0 ? cly0 : (int)ceilf(lo - 0.5f), yb = hi > cly1 + 1 ? cly1 : (int)floorf(hi - 0.5f);
  if (ya < cly0) ya = cly0;
  if (yb > cly1) yb = cly1;
  if (ya > yb) return;
  uint8_t pats[4];
  for (int i = 0; i < 4; i++) pats[(ya + i) & 3] = m42_fb_pat(c, ya + i, m42_pat_ox, m42_pat_oy);
  M42_DRAW(strokes, 1);
  M42_DRAW(stroke_rows, yb - ya + 1);
  for (int y = ya; y <= yb; y++)
  {
    float py = y + 0.5f, xl = 1e9f, xr = -1e9f;
    if (cap & 1)
    {
      float q = r0 * r0 - (py - y0) * (py - y0);
      if (q >= 0) { q = sqrtf(q); xl = x0 - q; xr = x0 + q; }
    }
    if (cap & 2)
    {
      float q = r1 * r1 - (py - y1) * (py - y1);
      if (q >= 0) { q = sqrtf(q); if (x1 - q < xl) xl = x1 - q; if (x1 + q > xr) xr = x1 + q; }
    }
    if (quad) for (int i = 0; i < 4; i++)
    {
      float a = ey[i], b = ey[i + 1];
      if ((a <= py) == (b <= py)) continue;
      float x = ex[i] + (py - a) * (ex[i + 1] - ex[i]) / (b - a);
      if (x < xl) xl = x;
      if (x > xr) xr = x;
    }
    if (xl > xr || xr < clx0 || xl > clx1 + 1) continue;
    if (xl < clx0) xl = (float)clx0;
    if (xr > clx1 + 1) xr = (float)(clx1 + 1);
    int fa = (int)ceilf(xl - 0.5f), fb_ = (int)floorf(xr - 0.5f);
    if (fa <= fb_) m42_fb_span(fa, fb_, y, pats[y & 3]);
  }
}

/* 굵은 선: p = { x, y, 반 굵기, … } n 점. edge ≥ 0 이면 1 px 테두리 — 마디를 모두 테두리 색으로 그린 뒤
 * 1 px 가늘게 다시 그리므로 이음매에 줄이 생기지 않는다. 안 둥근 끝도 테두리가 남게 1 px 짧게. */
void m42_stroke(const float *p, int n, int c, int edge, int cap)
{
  for (int pass = edge >= 0 ? 0 : 1; pass < 2; pass++)
  {
    float in = pass == 1 && edge >= 0 ? 1 : 0;
    int   col = pass == 0 ? edge : c;
    for (int i = 0; i + 1 < n || (n == 1 && i == 0); i++)
    {
      const float *a = &p[3 * i], *b = n == 1 ? a : a + 3;
      float ra = a[2] - in, rb = b[2] - in, x0 = a[0], y0 = a[1], x1 = b[0], y1 = b[1];
      if (in > 0 && ra <= 0 && rb <= 0) continue;
      int k = 3; /* 가운데 이음매는 늘 둥글다 */
      if (i == 0 && !(cap & 1)) k &= ~1;
      if (i + 2 >= n && !(cap & 2)) k &= ~2;
      if (in > 0 && k != 3)
      {
        float dx = x1 - x0, dy = y1 - y0, l = sqrtf(dx * dx + dy * dy);
        if (!(l > 1)) continue;
        dx /= l; dy /= l;
        if (!(k & 1)) { x0 += dx; y0 += dy; }
        if (!(k & 2)) { x1 -= dx; y1 -= dy; }
      }
      stroke_seg(x0, y0, ra, x1, y1, rb, k, col);
    }
  }
}

/* poly 채우기 (double, 옛 길) — 좌표가 아주 클 때 (|x| 8000 px 넘음) · 64 점 넘을 때만 (테스트가 정수 길과 맞대어 본다). 아래 정수 길과 같은 규칙. */
void m42_poly_dbl(const double *xy, int n, int c)
{
  double ymin = xy[1], ymax = xy[1], xmin = xy[0], xmax = xy[0];
  for (int i = 1; i < n; i++)
  {
    double q = xy[2 * i + 1], p = xy[2 * i];
    if (q < ymin) ymin = q;
    if (q > ymax) ymax = q;
    if (p < xmin) xmin = p;
    if (p > xmax) xmax = p;
  }
  if (xmax < clx0 || xmin > clx1 + 1) return;
  int y0 = (int)floor(ymin), y1 = (int)ceil(ymax);
  if (y0 < cly0) y0 = cly0;
  if (y1 > cly1) y1 = cly1;
  if (y0 > y1) return;
  M42_DRAW(polys, 1);
  M42_DRAW(poly_rows, y1 - y0 + 1);
  M42_DRAW(poly_edges, (y1 - y0 + 1) * n);
  for (int y = y0; y <= y1; y++)
  {
    double py = y + 0.5, xl = 1e9, xr = -1e9;
    for (int i = 0; i < n; i++)
    {
      int    j = (i + 1) % n;
      double ax = xy[2 * i], ay = xy[2 * i + 1], bx = xy[2 * j], by = xy[2 * j + 1];
      if ((ay <= py && by > py) || (by <= py && ay > py))
      {
        double x = ax + (py - ay) * (bx - ax) / (by - ay);
        if (x < xl) xl = x;
        if (x > xr) xr = x;
      }
    }
    if (xl <= xr)
    {
      double fa = ceil(xl - 0.5), fb = floor(xr - 0.5);
      if (fa < 0) fa = 0;
      if (fb > M42_SCREEN_W - 1) fb = M42_SCREEN_W - 1;
      if (fa <= fb) m42_fb_span((int)fa, (int)fb, y, m42_fb_pat(c, y, m42_pat_ox, m42_pat_oy));
    }
  }
}

/* poly 채우기 (정수): 좌표는 1/256 점 (Q8). 기기 M33 에는 double 장치가 없어 (소프트 double 은 줄마다 변마다 수백 사이클)
 * 변마다 교점을 몫 · 나머지로 한 줄씩 정확히 따라간다 — 규칙은 double 길과 같다: 줄 y 의 가운데 (y + 0.5) 를 지나는 변
 * (위 끝 포함 · 아래 끝 뺌) 의 교점 중 가장 왼쪽 xl · 오른쪽 xr, 점 ceil(xl − 0.5) ~ floor(xr − 0.5).
 * 교점을 유리수 그대로 비교 · 반올림해서 정수 · 1/256 꼭짓점이면 double 길과 점 하나까지 같다. */
typedef struct
{
  int     ylo, yhi; /* 이 변이 지나는 줄 (안쪽 끝 포함) */
  int32_t q, r, d;  /* 지금 줄 교점 (Q8) = q + r / d, 0 ≤ r < d */
  int32_t dq, dr;   /* 한 줄마다 */
} pedge_t;

#define FLOOR256(v) ((v) >> 8) /* 산술 밀기 = 내림 */

static int rat_lt(int32_t qa, int32_t ra, int32_t da, int32_t qb, int32_t rb, int32_t db)
{
  if (qa != qb) return qa < qb;
  return (int64_t)ra * db < (int64_t)rb * da;
}

void m42_poly_fx(const int32_t *xy, int n, int c)
{
  if (n < 1) return;
  int32_t ymin = xy[1], ymax = xy[1], xmin = xy[0], xmax = xy[0];
  for (int i = 1; i < n; i++)
  {
    int32_t q = xy[2 * i + 1], p = xy[2 * i];
    if (q < ymin) ymin = q;
    if (q > ymax) ymax = q;
    if (p < xmin) xmin = p;
    if (p > xmax) xmax = p;
  }
  /* 그리기 사각형 밖 줄 · 밖 다각형은 계산하지 않는다 (가로줄이 어차피 잘린다) */
  if (xmax < clx0 * 256 || xmin > (clx1 + 1) * 256) return;
  int y0 = FLOOR256(ymin), y1 = -FLOOR256(-ymax);
  if (y0 < cly0) y0 = cly0;
  if (y1 > cly1) y1 = cly1;
  if (y0 > y1) return; /* 화면 위 · 아래 밖 */
  M42_DRAW(polys, 1);
  M42_DRAW(poly_rows, y1 - y0 + 1);
  M42_DRAW(poly_edges, (y1 - y0 + 1) * n);
  pedge_t e[64];
  int     ne = 0;
  for (int i = 0; i < n && ne < 64; i++)
  {
    int     j  = (i + 1) % n;
    int32_t ax = xy[2 * i], ay = xy[2 * i + 1], bx = xy[2 * j], by = xy[2 * j + 1];
    if (ay == by) continue;
    int32_t lo = ay < by ? ay : by, hi = ay < by ? by : ay;
    /* lo ≤ y·256 + 128 < hi */
    int ylo = -FLOOR256(-(lo - 128)), yhi = -FLOOR256(-(hi - 128)) - 1;
    if (ylo < y0) ylo = y0;
    if (yhi > y1) yhi = y1;
    if (ylo > yhi) continue;
    pedge_t *g = &e[ne++];
    /* 줄 ylo 의 교점 x = ax + (py − ay)·(bx − ax) / (by − ay) — 분모를 양수로 맞춰 몫 (내림) · 나머지 */
    int64_t num = ((int64_t)ylo * 256 + 128 - ay) * (int64_t)(bx - ax);
    int32_t st  = 256 * (bx - ax); /* 한 줄 (py + 256) 마다 분자 증가 (|bx − ax| < 2^22 라 int32) */
    int32_t den = by - ay;
    if (den < 0) { den = -den; num = -num; st = -st; }
    if (num > -(1 << 30) && num < (1 << 30)) /* 보통: 32 비트 나누기 (M33 장치 나누기, 64 비트는 소프트웨어) */
    {
      int32_t n32 = (int32_t)num, fq = n32 >= 0 ? n32 / den : -((-n32 + den - 1) / den);
      g->q = ax + fq;
      g->r = n32 - fq * den;
    }
    else
    {
      int64_t fq = num >= 0 ? num / den : -((-num + den - 1) / den);
      g->q       = ax + (int32_t)fq;
      g->r       = (int32_t)(num - fq * den);
    }
    int32_t sq = st >= 0 ? st / den : -((-st + den - 1) / den);
    g->d       = den;
    g->dq      = sq;
    g->dr      = st - sq * den;
    if (ylo == yhi) g->dq = g->dr = 0; /* 한 줄뿐 (거의 가로인 변은 한 줄 증가가 int32 를 넘을 수 있다) */
    g->ylo = ylo;
    g->yhi = yhi;
  }
  /* 회색 무늬는 4 줄마다 되풀이 → 줄마다 만들지 않고 네 줄 몫을 먼저 (줄 y 는 pats[y & 3]) */
  uint8_t pats[4];
  for (int i = 0; i < 4; i++) pats[(y0 + i) & 3] = m42_fb_pat(c, y0 + i, m42_pat_ox, m42_pat_oy);
  for (int y = y0; y <= y1; y++)
  {
    int     found = 0;
    int32_t lq = 0, lr = 0, ld = 1, rq = 0, rr = 0, rd = 1;
    for (int k = 0; k < ne; k++)
    {
      pedge_t *g = &e[k];
      if (y < g->ylo || y > g->yhi) continue;
      if (!found || rat_lt(g->q, g->r, g->d, lq, lr, ld)) { lq = g->q; lr = g->r; ld = g->d; }
      if (!found || rat_lt(rq, rr, rd, g->q, g->r, g->d)) { rq = g->q; rr = g->r; rd = g->d; }
      found = 1;
      g->q += g->dq;
      g->r += g->dr;
      if (g->r >= g->d) { g->r -= g->d; g->q++; }
    }
    if (!found) continue;
    /* fa = ceil((xl − 128) / 256), fb = floor((xr − 128) / 256) — xl = lq + lr/ld */
    int32_t t  = lq - 128;
    int     fa = lr == 0 ? -FLOOR256(-t) : FLOOR256(t) + 1;
    int     xb = FLOOR256(rq - 128);
    /* 가로줄 (m42_fb_span 과 같은 결과 — 줄 y 는 이미 그리기 사각형 안) */
    if (fa < clx0) fa = clx0;
    if (xb > clx1) xb = clx1;
    if (fa > xb) continue;
    uint8_t *row = &fb[y * M42_FB_STRIDE];
    int      b0 = fa >> 3, b1 = xb >> 3;
    uint8_t  pat = pats[y & 3];
    M42_DRAW(span_bytes, b1 - b0 + 1); /* 줄 몫은 poly_rows 에 (가로줄 span 으로 세지 않는다) */
    uint8_t m0 = (uint8_t)(0xFFu >> (fa & 7)), m1 = (uint8_t)(0xFF00u >> ((xb & 7) + 1));
    if (b0 == b1) { put8(&row[b0], m0 & m1, pat); continue; }
    put8(&row[b0], m0, pat);
    for (int b = b0 + 1; b < b1; b++) row[b] = pat; /* 컴파일러가 memset 으로 */
    put8(&row[b1], m1, pat);
  }
}

void m42_poly(const double *xy, int n, int c, int fill)
{
  if (n < 1) return;
  if (!fill)
  {
    for (int i = 0; i < n; i++)
    {
      int j = (i + 1) % n;
      m42_line_d(xy[2 * i], xy[2 * i + 1], xy[2 * j], xy[2 * j + 1], c);
    }
    return;
  }
  int32_t fx[128];
  if (n > 64)
  {
    m42_poly_dbl(xy, n, c);
    return;
  }
  for (int i = 0; i < 2 * n; i++)
  {
    double v = xy[i];
    if (!(v > -8000.0 && v < 8000.0)) /* 아주 큰 좌표 (Q8 이 넘친다) · NaN */
    {
      m42_poly_dbl(xy, n, c);
      return;
    }
    fx[i] = (int32_t)floor(v * 256.0 + 0.5);
  }
  m42_poly_fx(fx, n, c);
}

/* ── fog ──────────────────────────────────────────────────── */
static const uint8_t bayer8[8][8] = {
  {  0, 32,  8, 40,  2, 34, 10, 42 }, { 48, 16, 56, 24, 50, 18, 58, 26 },
  { 12, 44,  4, 36, 14, 46,  6, 38 }, { 60, 28, 52, 20, 62, 30, 54, 22 },
  {  3, 35, 11, 43,  1, 33,  9, 41 }, { 51, 19, 59, 27, 49, 17, 57, 25 },
  { 15, 47,  7, 39, 13, 45,  5, 37 }, { 63, 31, 55, 23, 61, 29, 53, 21 },
};
static int8_t fog_noise[64 * 64] M42_FOG_ATTR; /* 결 잡음 × 32 */
static float  fog_pow[257] M42_FOG_ATTR;       /* t^1.2, t = i / 256 */
static int    fog_ready;

/* 결 잡음: LCG 64×64 를 5×5 상자 평균. 줄 순서로 만들며 처음 네 줄 (아래쪽이 감싸 쓴다) 과 최근 다섯 줄만 둔다
 * (64×64 float 버퍼 16 KB 를 쓰지 않게 — 2026-12-18, 값 · 더하는 순서는 그대로라 결과가 같다). */
static float fog_rows[9][64]; /* 0 ~ 3 = 줄 0 ~ 3, 4 ~ 8 = 줄 r (r % 5) */

static const float *fog_row(int r)
{
  r &= 63;
  return r < 4 ? fog_rows[r] : fog_rows[4 + r % 5];
}

static void fog_blur_row(int y)
{
  for (int x = 0; x < 64; x++)
  {
    float a = 0;
    for (int j = -2; j <= 2; j++)
    {
      const float *row = fog_row(y + j);
      for (int i = -2; i <= 2; i++) a += row[(x + i) & 63];
    }
    float v = (a / 25.0f - 0.5f) * 17.3f * 32.0f;
    fog_noise[y * 64 + x] = (int8_t)(v > 127 ? 127 : v < -127 ? -127 : lrintf(v));
  }
}

static void fog_init(void)
{
  uint32_t s = 12345;
  for (int r = 0; r < 64; r++)
  {
    float *row = r < 4 ? fog_rows[r] : fog_rows[4 + r % 5];
    for (int x = 0; x < 64; x++)
    {
      s      = (s * 1103515245u + 12345u) & 0x7fffffffu;
      row[x] = (float)s / (float)0x7fffffff;
    }
    if (r >= 4) fog_blur_row(r - 2); /* 줄 r − 4 ~ r 가 있다 */
  }
  /* 감싸는 줄: 62 · 63 (줄 60 ~ 63 · 0 ~ 1), 0 · 1 (줄 62 ~ 63 · 0 ~ 3) */
  for (int y = 62; y < 66; y++) fog_blur_row(y & 63);
  for (int i = 0; i <= 256; i++) fog_pow[i] = powf((float)i / 256.0f, 1.2f);
  fog_ready = 1;
}

void m42_fog(const float *b, int n, int c, float jitter, float vmax)
{
  if (n <= 0) return;
  if (!fog_ready) fog_init();
  /* 전체 범위 (clip 안) */
  float fx0 = 1e9f, fy0 = 1e9f, fx1 = -1e9f, fy1 = -1e9f;
  for (int k = 0; k < n; k++)
  {
    const float *e = &b[k * 5];
    if (e[2] <= 0 || e[3] <= 0 || e[4] == 0) continue;
    if (e[0] - e[2] < fx0) fx0 = e[0] - e[2];
    if (e[0] + e[2] > fx1) fx1 = e[0] + e[2];
    if (e[1] - e[3] < fy0) fy0 = e[1] - e[3];
    if (e[1] + e[3] > fy1) fy1 = e[1] + e[3];
  }
  if (fx0 > fx1) return;
  int x0 = (int)floorf(fx0), x1 = (int)ceilf(fx1), y0 = (int)floorf(fy0), y1 = (int)ceilf(fy1);
  if (x0 < clx0) x0 = clx0;
  if (x1 > clx1) x1 = clx1;
  if (y0 < cly0) y0 = cly0;
  if (y1 > cly1) y1 = cly1;
  if (x0 > x1 || y0 > y1) return;

  float row[M42_SCREEN_W];
  float jit = jitter / 32.0f;
  for (int y = y0; y <= y1; y++)
  {
    int lo = x1 + 1, hi = x0 - 1;
    for (int k = 0; k < n; k++)
    {
      const float *e = &b[k * 5];
      if (e[2] <= 0 || e[3] <= 0 || e[4] == 0) continue;
      float dy = ((float)y - e[1]) / e[3];
      float ty = dy * dy;
      if (ty >= 1.0f) continue;
      float w  = e[2] * sqrtf(1.0f - ty);
      int   a  = (int)ceilf(e[0] - w), z = (int)floorf(e[0] + w);
      if (a < x0) a = x0;
      if (z > x1) z = x1;
      M42_DRAW(fog_rows, 1);
      if (a > z) continue;
      M42_DRAW(fog_px, z - a + 1);
      /* 새로 넓어진 칸은 0 으로 */
      if (lo > hi) { for (int x = a; x <= z; x++) row[x] = 0; lo = a; hi = z; }
      else
      {
        for (int x = a; x < lo; x++) row[x] = 0;
        for (int x = hi + 1; x <= z; x++) row[x] = 0;
        if (a < lo) lo = a;
        if (z > hi) hi = z;
      }
      float irx = 1.0f / e[2], amp = e[4];
      for (int x = a; x <= z; x++)
      {
        float dx = ((float)x - e[0]) * irx;
        float r2 = dx * dx + ty;
        if (r2 < 1.0f)
        {
          float t = (1.0f - r2) * 256.0f;
          int   i = (int)t;
          row[x] += (fog_pow[i] + (fog_pow[i + (i < 256)] - fog_pow[i]) * (t - (float)i)) * amp;
        }
      }
    }
    if (lo > hi) continue;
    M42_DRAW(fog_px, hi - lo + 1);
    const uint8_t *bz = bayer8[(y - m42_pat_oy) & 7];
    const int8_t  *nz = &fog_noise[((y - m42_pat_oy) & 63) * 64];
    uint8_t       *line = &fb[y * M42_FB_STRIDE];
    for (int x = lo; x <= hi; x++)
    {
      float d = row[x];
      if (d <= 0) continue;
      float v = d * (1.0f + jit * (float)nz[(x - m42_pat_ox) & 63]);
      if (v > vmax) v = vmax;
      if (v * 64.0f > (float)bz[(x - m42_pat_ox) & 7] + 0.5f)
      {
        uint8_t m = (uint8_t)(0x80u >> (x & 7));
        if (c) line[x >> 3] |= m;
        else   line[x >> 3] &= (uint8_t)~m;
      }
    }
  }
}

/* ── 둥근 막대 여러 개: 줄 단위 깊이 버퍼 (v:shapes) ── 설명은 m42_cam.c 의 "몸".
 * 여기 두는 까닭: 펌웨어가 이 파일을 SRAM 에서 돌린다 (기기에서 재니 두 사람 3.1 → 2.6 ms, 12 문서) */
#define ROW_W (M42_SCREEN_W + 2)
static const m42_cap_t *s_cap;
static uint16_t s_z[3][ROW_W];              /* 깊이 (작을수록 앞), 빈 곳 0xFFFF */
static uint32_t s_ids[3][(ROW_W + 7) / 4];  /* 막대 번호 (바이트), 빈 곳 0. 네 칸씩 읽으려고 끝에 여유 */
static int      s_lo[3] = { 1, 1, 1 }, s_hi[3] = { ROW_W - 2, ROW_W - 2, ROW_W - 2 }; /* 줄마다 쓴 구간 (열 + 1) */
static const uint32_t s_none[(ROW_W + 7) / 4];
#define ROW_ID(r) ((uint8_t *)s_ids[r])

/* 구간 [xa, xb) (실수, 점 가운데가 안에 드는 열) 에 깊이 z(u) = c0 + c1·u + c2·u², u = 점 가운데 − xr */
static __attribute__((noinline)) void zspan(uint16_t *z, uint8_t *id, uint8_t me, float xa, float xb, float xr, float c0, float c1, float c2)
{
  int a = (int)ceilf(xa - 0.5f), b = (int)ceilf(xb - 0.5f) - 1; /* 이웃 구간과 겹치지 않게 */
  if (a > b) return;
  /* 덧셈 두 번으로 이어 가는 이차식, 16.16 고정 소수 (값은 0 ~ 65535) */
  float    u = a + 0.5f - xr, f = (c0 + (c1 + c2 * u) * u) * 65536.0f, e = (c1 + c2 * (2 * u + 1)) * 65536.0f;
  /* 아주 가파르면 (한 점 안에서 앞뒤로 뻗은 막대) 넘친다 → 자른다. 더하기는 부호 없이 (넘쳐도 돌아온다) */
  uint32_t v = f <= 0 ? 0 : f >= 4294901760.0f ? 0xFFFF0000u : (uint32_t)f;
  uint32_t d = (uint32_t)(int32_t)(e < -2147483520.0f ? -2147483520.0f : e > 2147483520.0f ? 2147483520.0f : e);
  uint32_t dd = (uint32_t)(int32_t)(2 * c2 * 65536.0f);
  uint16_t *zp = z + a + 1, *ze = z + b + 1;
  uint8_t  *ip = id + a + 1;
  for (; zp <= ze; zp++, ip++)
  {
    uint32_t q = v >> 16;
    if (q < *zp) { *zp = (uint16_t)q; *ip = me; }
    v += d;
    d += dd;
  }
}

/* 막대 하나의 줄 y 를 버퍼 줄 r 에 */
static inline void cap_row(const m42_cap_t *c, uint8_t me, int y, int r)
{
  float py = y + 0.5f, xl = 1e9f, xr = -1e9f, e0 = py - c->y0;
  int   side = 0; /* 이 줄을 지나는 접선 수: 둘이면 끝 원을 볼 것이 없다 */
  if (c->line)
  {
    for (int i = 0; i < 2; i++)
      if (py >= c->sy[i] && py <= c->ey[i])
      {
        float x = c->sx[i] + (py - c->sy[i]) * c->sl[i];
        if (x < xl) xl = x;
        if (x > xr) xr = x;
        side++;
      }
    if (side < 2)
    {
      float e1 = py - c->y1, q = c->r1 * c->r1 - e1 * e1;
      if (q >= 0) { q = sqrtf(q); if (c->x1 - q < xl) xl = c->x1 - q; if (c->x1 + q > xr) xr = c->x1 + q; }
    }
  }
  if (side < 2)
  {
    float q = c->r0 * c->r0 - e0 * e0;
    if (q >= 0) { q = sqrtf(q); if (c->x0 - q < xl) xl = c->x0 - q; if (c->x0 + q > xr) xr = c->x0 + q; }
  }
  if (xl < clx0) xl = (float)clx0;
  if (xr > clx1 + 1) xr = (float)(clx1 + 1);
  if (!(xl < xr)) return;
  uint16_t *z  = s_z[r];
  uint8_t  *id = ROW_ID(r);
  int lo = (int)ceilf(xl - 0.5f) + 1, hi = (int)ceilf(xr - 0.5f); /* 열 + 1 */
  if (lo > hi) return;
  if (lo < s_lo[r]) s_lo[r] = lo;
  if (hi > s_hi[r]) s_hi[r] = hi;
  M42_DRAW(cap_rows, 1);
  M42_DRAW(cap_px, hi - lo + 1);

  if (!c->line) /* 공 하나: z = z0 − (r − d²/r)·ik */
  {
    zspan(z, id, me, xl, xr, c->x0, c->z0 - c->r0 * c->ik + e0 * e0 * c->k0, 0, c->k0);
    return;
  }
  /* 축을 따라간 자리 t(x) = ((x − x0)·dx + e0·dy) / l2 가 0 · 1 이 되는 x 에서 끝 원 · 몸통으로 나눈다 */
  float a = xl, b = xr;
  if (c->ix != 0)
  {
    float xt = c->x0 - e0 * c->dy * c->ix, xe = xt + c->l2 * c->ix, e1 = py - c->y1;
    int   fwd = c->dx > 0;
    float p = fwd ? xt : xe, s = fwd ? xe : xt; /* 왼쪽 · 오른쪽 경계 */
    float h0 = c->z0 - c->r0 * c->ik + e0 * e0 * c->k0, h1 = c->z1 - c->r1 * c->ik + e1 * e1 * c->k1;
    if (p > xl)
    {
      a = p < xr ? p : xr;
      if (fwd) zspan(z, id, me, xl, a, c->x0, h0, 0, c->k0);
      else     zspan(z, id, me, xl, a, c->x1, h1, 0, c->k1);
    }
    if (s < xr)
    {
      b = s > a ? s : a;
      if (fwd) zspan(z, id, me, b, xr, c->x1, h1, 0, c->k1);
      else     zspan(z, id, me, b, xr, c->x0, h0, 0, c->k0);
    }
    if (a >= b) return;
  }
  /* 몸통: 축까지 거리 d(u) = (u·dy − e0·dx)·il, u = x − x0 */
  float t = (((a + b) * 0.5f - c->x0) * c->dx + e0 * c->dy) * c->il2;
  t = t < 0 ? 0 : t > 1 ? 1 : t;
  float rm = c->r0 + (c->r1 - c->r0) * t, k = c->ik / rm;
  float g = c->dy * c->il, h = -e0 * c->dx * c->il, top = h * h * k - rm * c->ik + c->z0;
  if (c->ix != 0) zspan(z, id, me, a, b, c->x0, top + e0 * c->dy * c->dz, c->dx * c->dz + 2 * g * h * k, g * g * k);
  else zspan(z, id, me, a, b, c->x0, top + (c->z1 - c->z0) * t, 2 * g * h * k, g * g * k);
}

static inline uint32_t id4(const uint8_t *p) { uint32_t v; memcpy(&v, p, 4); return v; }

/* 점 a ~ b (열) 를 줄 비트에: m = 칠할 점, v = 값 (맨 왼쪽 점이 비트 31) */
static inline void bits_fill(uint32_t *m, uint32_t *v, int a, int b, uint32_t pat)
{
  int      wa = a >> 5, wb = b >> 5;
  uint32_t ma = 0xFFFFFFFFu >> (a & 31), mb = 0xFFFFFFFFu << (31 - (b & 31));
  if (wa == wb) ma &= mb;
  m[wa] |= ma; v[wa] |= pat & ma;
  if (wa == wb) return;
  for (int w = wa + 1; w < wb; w++) { m[w] = 0xFFFFFFFFu; v[w] = pat; }
  m[wb] |= mb; v[wb] |= pat & mb;
}

/* 점 x 의 색: 이웃 가운데 다른 것이 있을 때 (위 · 아래 줄 = up · dn) */
static inline int edge_color(const m42_cap_t *c, int me, const uint16_t *z, const uint16_t *zu, const uint16_t *zd, const uint8_t *id, int iu, int in, int x)
{
  int n[4] = { id[x - 1], id[x + 1], iu, in };
  if (!n[0] || !n[1] || !iu || !in) return 1; /* 바깥 윤곽이 먼저 */
  for (int i = 0; i < 4; i++)
  {
    if (n[i] == me) continue;
    const m42_cap_t *o = &s_cap[n[i]];
    int dz = (i == 0 ? z[x - 1] : i == 1 ? z[x + 1] : i == 2 ? zu[x] : zd[x]) - z[x];
    if (dz <= 0) continue;
    int diff = o->key ^ c->key;
    if (dz > c->edge || diff >> 3) return c->col == 1 && o->col == 1 ? 0 : 1; /* 깊이 차이 · 다른 몸. 검정끼리는 흰 선 */
    if (diff && o->col != 1 && c->col != 1 && !o->soft && !c->soft) return 1;
  }
  return c->col;
}

/* 줄 y 를 화면에: 앞의 것 · 선 고르기. up · dn = 위 · 아래 줄 번호 (-1 = 빈 줄).
   한 줄을 비트로 모아 한 번에 쓴다 (막대가 바뀔 때마다 가로줄을 부르지 않게). 이웃이 모두 같은 속은 네 점씩 건너뛴다 */
static void row_out(int y, int r, int up, int dn)
{
  const uint16_t *z = s_z[r], *zu = s_z[up < 0 ? r : up], *zd = s_z[dn < 0 ? r : dn];
  uint8_t       *id = ROW_ID(r);
  const uint8_t *iu = up < 0 ? (const uint8_t *)s_none : ROW_ID(up), *idn = dn < 0 ? (const uint8_t *)s_none : ROW_ID(dn);
  int lo = s_lo[r], hi = s_hi[r];
  if (lo > hi) return;
  M42_DRAW(cap_out, hi - lo + 1);
  /* 그리기 사각형 밖은 모르는 곳이다 — 안쪽과 같다고 보아 가장자리에 선이 생기지 않게 */
  if (lo == clx0 + 1) id[lo - 1] = id[lo];
  if (hi == clx1 + 1) id[hi + 1] = id[hi];
  uint32_t m[(M42_SCREEN_W + 31) / 32], v[(M42_SCREEN_W + 31) / 32];
  int      w0 = (lo - 1) >> 5, w1 = (hi - 1) >> 5;
  for (int w = w0; w <= w1; w++) m[w] = v[w] = 0;
  int      pc = 0; /* 마지막으로 쓴 회색과 그 무늬 */
  uint32_t pw = 0;
  for (int x = lo; x <= hi;)
  {
    int me = id[x];
    if (!me)
    {
      for (x++; x <= hi && !id4(id + x); x += 4) {}
      while (x <= hi && !id[x]) x++;
      continue;
    }
    const m42_cap_t *c = &s_cap[me];
    int a = x, col = c->col;
    if (c->seam)
    {
      float py = y + 0.5f - c->y0, px = x - 0.5f - c->x0;
      if (fabsf(py) < 0.5f || fabsf(px - 0.45f * sqrtf(fmaxf(0, c->r0 * c->r0 - py * py))) < 0.5f) col = 1;
      if (!(id[x - 1] == me && id[x + 1] == me && iu[x] == me && idn[x] == me))
      {
        int e = edge_color(c, me, z, zu, zd, id, iu[x], idn[x], x);
        if (e != c->col) col = e;
      }
      x++;
    }
    else if (id[x - 1] == me && id[x + 1] == me && iu[x] == me && idn[x] == me)
    { /* 속: 같은 것이 이어지는 만큼 */
      uint32_t w = (uint32_t)me * 0x01010101u;
      x++;
      while (x + 3 <= hi && id4(id + x) == w && id4(iu + x) == w && id4(idn + x) == w && id[x + 4] == me) x += 4;
      while (x <= hi && id[x] == me && id[x + 1] == me && iu[x] == me && idn[x] == me) x++;
    }
    else { col = edge_color(c, me, z, zu, zd, id, iu[x], idn[x], x); x++; }
    if (col > 1 && col != pc) { pc = col; pw = m42_fb_pat(col, y, m42_pat_ox, m42_pat_oy) * 0x01010101u; }
    bits_fill(m, v, a - 1, x - 2, col > 1 ? pw : col ? 0xFFFFFFFFu : 0);
  }
  uint8_t *row = fb + y * M42_FB_STRIDE;
  for (int w = w0; w <= w1; w++)
    for (int k = 0; k < 4 && m[w]; k++, m[w] <<= 8, v[w] <<= 8)
    {
      uint8_t mm = (uint8_t)(m[w] >> 24), *p = &row[w * 4 + k];
      if (mm) *p = (uint8_t)((*p & ~mm) | (v[w] >> 24));
    }
}

static void row_clear(int r)
{
  int n = s_hi[r] - s_lo[r] + 3;
  if (n > 2)
  {
    memset(&s_z[r][s_lo[r] - 1], 0xFF, sizeof(uint16_t) * (size_t)n);
    memset(ROW_ID(r) + s_lo[r] - 1, 0, (size_t)n);
  }
  s_lo[r] = ROW_W; s_hi[r] = 0;
}

void m42_caps(m42_cap_t *cap, int n, uint8_t *ord, uint8_t *act)
{
  s_cap = cap;
  for (int r = 0; r < 3; r++) row_clear(r);
  { /* 깊이를 0 ~ 65535 로: 구간의 가장 앞 · 뒤 (굵기가 변하는 막대의 어림이 넘칠 수 있어 여유를 둔다) */
    float za = 1e30f, zb = -1e30f;
    for (int i = 1; i <= n; i++)
    {
      const m42_cap_t *c = &cap[i];
      float m = 2 * c->ik * (c->r0 > c->r1 ? c->r0 : c->r1), a = c->z0 < c->z1 ? c->z0 : c->z1, b = c->z0 + c->z1 - a;
      if (a - m < za) za = a - m;
      if (b + m > zb) zb = b + m;
    }
    float k = 65000 / (zb - za);
    for (int i = 1; i <= n; i++)
    {
      m42_cap_t *c = &cap[i];
      c->z0 = (c->z0 - za) * k; c->z1 = (c->z1 - za) * k;
      c->dz *= k; c->ik *= k; c->k0 *= k; c->k1 *= k; c->edge *= k;
    }
  }
  int bot = -1;
  for (int i = 0; i < n; i++) /* 위에서 시작하는 것부터 (삽입 정렬 — 막대 수십 개) */
  {
    int j = i, ya = cap[i + 1].ya;
    while (j > 0 && cap[ord[j - 1]].ya > ya) { ord[j] = ord[j - 1]; j--; }
    ord[j] = (uint8_t)(i + 1);
    if (cap[i + 1].yb > bot) bot = cap[i + 1].yb;
  }
  int top = cap[ord[0]].ya, next = 0, na = 0;
  for (int y = top; y <= bot + 1; y++)
  {
    int r = y % 3;
    row_clear(r);
    if (y <= bot)
    {
      while (next < n && cap[ord[next]].ya <= y) act[na++] = ord[next++];
      int k = 0;
      for (int i = 0; i < na; i++)
      {
        uint8_t id = act[i];
        if (cap[id].yb < y) continue;
        act[k++] = id;
        cap_row(&cap[id], id, y, r);
      }
      na = k;
    }
    if (y > top)
    { /* 윗줄을 내보낸다. 그리기 사각형 위 · 아래 밖은 같은 것으로 본다 */
      int c = (y - 1) % 3;
      row_out(y - 1, c, y - 1 == top ? (top == cly0 ? c : -1) : (y - 2) % 3, y > bot ? (bot == cly1 ? c : -1) : r);
    }
  }
}
